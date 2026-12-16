//! The record of takes: start a take, collect what the engine captures,
//! close it, and make clips of it.
//!
//! A take goes through three states, and no state waits for the engine:
//!
//! 1. It records while [`Recorder::take`] holds it. The engine captures
//!    into its rings, and [`Session::flush`] collects the notes.
//! 2. A stop, a seek or a punch out closes it ([`Session::close_take`]):
//!    the kernel sends `SetTake(None)`, moves the take to
//!    [`Recorder::closing`] and returns at once.
//! 3. The engine lets go of the take at its next block and marks it
//!    closed, and each writer thread then finishes its file.
//!    [`Session::poll_takes`], called from `idle`, makes the clips of each
//!    take that is [done](Take::is_done), as one undo step, and emits
//!    `transport.recorded`.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use paw_engine::record::{self, TakeShared, WriterEnd, Written};
use paw_engine::{Msg, PartSlot};
use rtrb::RingBuffer;

use super::*;
use crate::clock::Agenda;
use crate::doorbell::Woken;
use crate::events::{KernelEvent as E, Lost, Record, Recorded};
use crate::model::arm::Records;
use crate::model::{LaneId, LostSound, Notes};
use crate::model::takes::{ClipTake, ClipTakes};

mod take;

use take::{Behind, Pass, Take, TakeFile, TakeStart};
pub(super) use take::Recorder;
pub(crate) use take::TakeFaults;

/// How a take's sound lies on the timeline: its passes, the loop it went
/// round, whether it was punched in, the seconds it is behind the song
/// (left off the front of its file), and the sound that its file lost.
#[derive(Clone, Copy)]
struct Laid<'a> {
    passes: &'a [Pass],
    looped: Option<(f64, f64)>,
    punched: bool,
    behind: f64,
    lost: &'a [LostSound],
}

/// The lane that a take records into, and its part.
#[derive(Clone, Copy)]
struct TakeLane {
    part: Id,
    lane: LaneId,
}

impl Session {
    /// Where new recordings go: `media` beside the project file, or the user's
    /// data directory for a project that has never been saved.
    pub(crate) fn media_dir(&self) -> PathBuf {
        match &self.opened.path {
            Some(path) => std::path::absolute(path)
                .unwrap_or_else(|_| path.clone())
                .with_file_name(folder::MEDIA_DIR),
            None => scratch_media_dir(&self.places.dirs),
        }
    }

    /// Say which armed MIDI lane records nothing: each one of a part but
    /// the one that the part plays (ADR 0081).
    fn warn_silent_midi_lanes(&mut self) {
        for part in &self.doc.project.parts {
            let Some(heard) = part.heard_midi() else { continue };
            for lane in part.silent_midi_lanes() {
                self.doc.warnings.push(format!(
                    "{} records nothing: {} records MIDI into {}, one lane at a time",
                    lane.label(part),
                    part.name,
                    heard.label(part)
                ));
            }
        }
    }

    /// Start capturing every armed lane: audio from each audio lane with
    /// an input, notes into the armed MIDI lane of each part. An armed
    /// audio lane with no input records nothing, and so does each armed
    /// MIDI lane of a part but the one that the part plays; a warning says
    /// so.
    ///
    /// With no punch range, `from` is the playhead that a pre-roll moved
    /// the song back from: the take keeps only what is played from there
    /// on, and it has no end.
    pub(super) fn start_take(&mut self, from: Option<f64>) {
        if self.rec.is_recording() {
            return;
        }
        // The engine has to know the parts before it can capture them.
        self.flush();
        let number = self.rec.next_number();
        let faults = self.rec.take_faults();
        let shared = Arc::new(TakeShared::with_bell(self.clock.bell.bell(Woken::TAKES)));
        let sample_rate = self.engine.handle.sample_rate as u32;
        let inputs = self.engine.stream.info.input_channels as usize;
        let dir = self.media_dir();
        let mut audio = Vec::new();
        let mut captures = Vec::new();
        let midi_lanes: HashMap<Id, LaneId> = self
            .doc
            .project
            .parts
            .iter()
            .filter_map(|t| t.heard_midi().filter(|l| l.arm.armed).map(|l| (t.id(), l.id)))
            .collect();
        self.warn_silent_midi_lanes();
        let armed_audio = self.doc.project.parts.iter().flat_map(|t| {
            t.recording_lanes().filter(|l| l.arm.armed && l.records() == Some(Records::Audio)).map(move |l| (t, l))
        });
        for (part, lane) in armed_audio {
            let Some(input) = lane.audio_input() else {
                self.doc.warnings.push(format!("{} has no input: I picks one", lane.label(part)));
                continue;
            };
            let (first, channels) = (usize::from(input.first), usize::from(input.count));
            if first + channels > inputs {
                self.doc.warnings.push(format!(
                    "{} records input {input} but the audio device has {inputs} input channels",
                    part.name
                ));
            }
            let started = std::fs::create_dir_all(&dir)
                .with_context(|| format!("creating {}", dir.display()))
                .and_then(|()| {
                    let stem = if lane.name == "Audio" { part.name.clone() } else { lane.label(part).replace('/', "-") };
                    let file = self.files_watch.own().new_wav(&dir, &format!("{}-take{number}", file_safe(&stem)));
                    // Two seconds of room for the writer to fall behind by.
                    let (mut capture, input) = record::audio_capture(first, channels, sample_rate as usize * 2);
                    let faults = faults.filter(|faults| faults.part == part.id());
                    capture.forced_full = faults.and_then(|faults| faults.forced_full);
                    let writer_faults = faults.map(|faults| faults.writer).unwrap_or_default();
                    let writer = file.spawn_take(sample_rate, channels as u16, input, shared.clone(), writer_faults)?;
                    Ok((file, writer, capture))
                });
            match started {
                Ok((file, writer, capture)) => {
                    let lost = capture.lost();
                    audio.push(TakeFile { part: part.id(), lane: lane.id, file, writer, lost, told_lost: false });
                    captures.push(capture);
                }
                Err(err) => self.doc.warnings.push(format!("cannot record {}: {err:#}", part.name)),
            }
        }
        let channels: usize = captures.iter().map(|c| c.channels).sum();
        let (midi_tx, midi_rx) = RingBuffer::new(16384);
        let (wraps_tx, wraps_rx) = RingBuffer::new(4096);
        let t = &self.transport;
        let looped = (t.loop_enabled && t.loop_end > t.loop_start).then_some((t.loop_start, t.loop_end));
        let punch = self.punch_range().or(from.map(|from| (from, f64::INFINITY)));
        let mut capture = record::Take::new(captures, midi_tx, shared.clone(), wraps_tx);
        let behind = Behind { audio: self.record_latency(true), notes: self.record_latency(false) };
        if let Some((from, to)) = punch {
            // What is played at the punch out arrives as late as the
            // recording is behind the song: capture that much past it.
            let map = self.doc.project.tempo_map();
            let end = if to.is_finite() { map.beat(map.seconds(to) + behind.audio) } else { to };
            capture.punch = Some((from, end));
            let at = self.position();
            let comes_round = looped.is_some_and(|(start, end)| at < end && start < to);
            if at >= to - 1e-9 && !comes_round {
                self.doc.warnings.push(format!(
                    "the playhead is past the punch out (bar {}): nothing will be recorded",
                    map.bar_of(to) + 1
                ));
            }
        }
        self.engine.handle.send(Msg::SetTake(Some(Box::new(capture))));
        // Where the files go and how fast they grow, for a warning when
        // the disk is nearly full; and the files, for a safety copy.
        let files: Vec<PathBuf> = audio.iter().map(|take| take.file.path().to_path_buf()).collect();
        self.rec.start(Take::new(TakeStart {
            number,
            shared,
            audio,
            midi: midi_rx,
            midi_lanes,
            looped,
            punch,
            wraps: wraps_rx,
            behind,
        }));
        let record = Record {
            position: self.position(),
            take: number,
            free: crate::safe::free_space(&dir),
            dir,
            bytes_per_second: channels * 4 * sample_rate as usize,
            files,
        };
        self.doc.emit(E::TransportRecord(record));
    }

    /// Make the next take go wrong as `faults` say, for a test.
    pub(crate) fn set_record_faults(&mut self, faults: TakeFaults) {
        self.rec.set_faults(faults);
    }

    /// Collect the notes the engine has captured for the take so far.
    pub(super) fn collect_take(&mut self) {
        let parts = self.engine.mirror.map.part_slots();
        self.rec.collect(|slot| slot_part(parts, slot));
    }

    /// End the take being recorded, if one is: the engine lets go of it at
    /// its next block, and [`poll_takes`](Self::poll_takes) makes its clips
    /// after that. This returns at once.
    pub(super) fn close_take(&mut self) {
        if self.rec.close() {
            self.engine.handle.send(Msg::SetTake(None));
        }
    }

    /// How many closing takes the engine has let go of, whose writer
    /// threads still write their files: work on the wall clock that ends
    /// on its own.
    pub(crate) fn takes_writing(&self) -> usize {
        self.rec.writing()
    }

    /// Make the clips of each closing take that is done, in the order the
    /// takes stopped. Called regularly, from [`idle`](Self::idle). Gives
    /// true when one was done.
    pub(super) fn poll_takes(&mut self) -> bool {
        let done = self.rec.take_done();
        let any = !done.is_empty();
        for take in done {
            self.finish_take(take);
        }
        any
    }

    /// What the closing takes leave for the loop: the writers that still
    /// write are in flight, and while the engine has not let go of a take
    /// (the audio thread only marks it), the loop looks each frame.
    pub(super) fn takes_agenda(&self) -> Agenda {
        let letting_go = self.rec.letting_go();
        Agenda {
            in_flight: u32::try_from(self.takes_writing()).unwrap_or(u32::MAX),
            tick: letting_go.then_some(super::upkeep::FRAME),
            ..Agenda::default()
        }
    }

    /// The engine that held the closing takes is gone (it was restarted):
    /// nothing will let go of them but this. They end at `position`.
    pub(super) fn takes_let_go(&mut self, position: f64) {
        self.rec.let_go(position);
    }

    /// Make the clips of every closing take now, for when the project they
    /// belong to goes away: another project opens, or the program ends.
    /// A take that the engine has not let go of yet ends here, and what the
    /// engine captures in its last block is lost. This waits for the writer
    /// threads to finish their files.
    pub(super) fn finish_takes_now(&mut self) {
        let position = self.position();
        self.takes_let_go(position);
        for take in self.rec.take_closing() {
            self.finish_take(take);
        }
    }

    /// Turn what a closed take captured into clips where it began, as one
    /// undo step, and say that it is done.
    fn finish_take(&mut self, mut take: Take) {
        let parts = self.engine.mirror.map.part_slots();
        take.collect(|slot| slot_part(parts, slot));
        let shared = take.shared().clone();
        let (start, end) = (shared.start(), shared.end());
        take.end_held(end);
        let rate = self.engine.handle.sample_rate;
        let map = self.doc.project.tempo_map().clone();
        // A take that never played captured nothing.
        let (passes, looped) = start.map_or((Vec::new(), None), |start| take.passes(start, end, &map, rate));

        self.checkpoint();
        let name = format!("take {}", take.number());
        for TakeFile { part, lane, file, writer, .. } in take.take_files() {
            let written = writer.join().unwrap_or_else(|_| Written::lost("its thread stopped"));
            let part_name = self.doc.project.part(part).map_or_else(|| format!("part {part}"), |p| p.name.clone());
            let Some(kept) = self.keep_take_file(&part_name, &file, &written, rate) else {
                continue;
            };
            if passes.is_empty() {
                self.doc.warnings.push(format!("{part_name}: the take never played; {} is kept", kept.display()));
                continue;
            }
            let lost: Vec<LostSound> = written
                .gaps
                .iter()
                .map(|gap| LostSound { start: gap.start as f64 / rate, end: gap.end as f64 / rate })
                .collect();
            let laid = Laid { passes: &passes, looped, punched: take.is_punched(), behind: take.behind().audio, lost: &lost };
            match self.add_recorded_audio(TakeLane { part, lane }, &kept, &name, &laid) {
                Ok(()) => self.warn_lost(&part_name, &name, &lost),
                Err(err) => self.doc.warnings.push(format!("{part_name}: recorded {} but could not add it: {err:#}", kept.display())),
            }
        }
        if let Some(start) = start.filter(|_| !passes.is_empty()) {
            // Notes are only late by what the player heard late.
            let late = start - map.beat(map.seconds(start) - take.behind().notes);
            for part in take.played_parts() {
                let Some(lane) = take.midi_lane(part) else { continue };
                if let Err(err) = self.add_recorded_notes(TakeLane { part, lane }, &mut take, &name, &passes, looped, late) {
                    self.doc.warnings.push(format!("could not add the recorded notes: {err:#}"));
                }
            }
        }
        self.doc.emit(E::TransportRecorded(Recorded { take: take.number() }));
        self.checkpoint();
    }

    /// The file of a take that a clip can play, as its writer left it, or
    /// `None` when there is no sound to place. A file is removed only when
    /// its writer finished it with no frame. A file that its writer did not
    /// finish stays as it is: a copy of its whole frames is what is placed.
    /// Each case but a finished file says what happened to the part.
    fn keep_take_file(&mut self, part: &str, file: &OwnFile, written: &Written, rate: f64) -> Option<PathBuf> {
        let path = file.path();
        match &written.end {
            WriterEnd::Finished if written.frames == 0 => {
                let _ = self.files_watch.own().remove(path);
                None
            }
            WriterEnd::Finished => Some(path.to_path_buf()),
            WriterEnd::Stopped(err) if written.frames == 0 => {
                self.doc.warnings.push(format!("{part}: recording stopped at once: writing {} failed ({err}); the file has no sound", path.display()));
                None
            }
            WriterEnd::Stopped(err) => {
                self.doc.warnings.push(format!(
                    "{part}: recording stopped early: writing {} failed ({err}); the clip has the {:.1} s before that",
                    path.display(),
                    written.frames as f64 / rate
                ));
                Some(path.to_path_buf())
            }
            WriterEnd::Unfinished(err) => self.recover_take_file(part, path, err, rate),
        }
    }

    /// Copy the whole frames of the take file `path`, which its writer did
    /// not finish, to a new file beside it, and give the copy. The file
    /// itself is never changed: its header can name fewer frames than it
    /// holds.
    fn recover_take_file(&mut self, part: &str, path: &Path, err: &str, rate: f64) -> Option<PathBuf> {
        let stem = path.file_stem().map_or_else(|| "take".into(), |stem| stem.to_string_lossy().into_owned());
        let dir = path.parent().map_or_else(|| self.media_dir(), Path::to_path_buf);
        let copy = self.files_watch.own().new_wav(&dir, &format!("{stem}-recovered"));
        let unfinished = format!("{part}: the recording of {} did not finish ({err}). paw keeps the file as it is", path.display());
        match copy.recover_take(path) {
            Ok(0) => {
                let _ = copy.remove();
                self.doc.warnings.push(format!("{unfinished}; it holds no sound"));
                None
            }
            Ok(frames) => {
                self.doc.warnings.push(format!(
                    "{unfinished}, and the clip plays a copy of the {:.1} s that it holds, {}",
                    frames as f64 / rate,
                    copy.path().display()
                ));
                Some(copy.path().to_path_buf())
            }
            Err(copy_err) => {
                let _ = copy.remove();
                self.doc.warnings.push(format!("{unfinished}; it could not be copied ({copy_err:#}): open it in a program that repairs WAV files"));
                None
            }
        }
    }

    /// Say where the clips of `take` on `part` lost sound, if they did.
    fn warn_lost(&mut self, part: &str, take: &str, lost: &[LostSound]) {
        if lost.is_empty() {
            return;
        }
        let ranges: Vec<String> = lost.iter().map(|gap| format!("{:.2} to {:.2} s", gap.start, gap.end)).collect();
        self.doc.warnings.push(format!(
            "{part}: the disk fell behind and {take} lost its sound at {} of the file; K on the clip shows where",
            ranges.join(", ")
        ));
    }

    /// Say once for each input of the take that records now when it first
    /// loses frames because the disk falls behind.
    pub(super) fn warn_losing(&mut self) {
        let Some(number) = self.rec.take_number() else {
            return;
        };
        let rate = self.engine.handle.sample_rate;
        for (part, frames) in self.rec.newly_lost() {
            let name = self.doc.project.part(part).map_or_else(|| format!("part {part}"), |p| p.name.clone());
            let seconds = frames as f64 / rate;
            self.doc.warnings.push(format!(
                "the disk falls behind: {name} lost {seconds:.2} s of take {number}; paw records silence there so the rest stays in time"
            ));
            self.doc.emit(E::TransportLost(Lost { take: number, part, seconds }));
        }
    }

    /// Put in `view` the sound that `clip` lost while it recorded, where
    /// the clip plays it: each stretch that the clip plays a part of, cut
    /// to what it plays.
    pub(super) fn note_lost(&self, clip: &Clip, view: &mut ClipView<'_>) {
        let map = self.doc.project.tempo_map();
        let (from, to) = (clip.start, clip.start + clip.length);
        let lost: Vec<LostView> = clip
            .lost
            .iter()
            .filter_map(|gap| {
                let (beat, beat_end) = (crate::warp::beat_of(clip, map, gap.start), crate::warp::beat_of(clip, map, gap.end));
                (beat < to && beat_end > from).then(|| LostView {
                    start: gap.start,
                    stop: gap.end,
                    beat: beat.max(from),
                    beat_end: beat_end.min(to),
                })
            })
            .collect();
        if !lost.is_empty() {
            view.lost = Some(lost);
        }
    }

    /// The take being recorded, or else one that closes, as a safety copy
    /// keeps it: its files, which part each is for and where it starts, so
    /// that the take can be put back as clips if the program never gets to
    /// finish it.
    pub(super) fn take_in_progress(&self) -> Value {
        let Some(take) = self.rec.in_progress() else {
            return Value::Null;
        };
        let start = take.shared().start().unwrap_or_else(|| self.position());
        let files: Vec<Value> = take
            .files()
            .iter()
            .map(|take| json!({ "part": take.part, "lane": take.lane, "file": take.file.path() }))
            .collect();
        json!({
            "name": format!("take {}", take.number()), "start": start,
            "offset": take.behind().audio, "files": files,
        })
    }

    /// A take that was being recorded when a safety copy was made, put back
    /// as clips from whatever its files hold.
    pub(super) fn restore_take(&mut self, take: &Value) {
        let Some(files) = take["files"].as_array() else {
            return;
        };
        let start = take["start"].as_f64().unwrap_or(0.0);
        for entry in files {
            let (Some(part), Some(file)) = (entry["part"].as_u64(), entry["file"].as_str()) else {
                continue;
            };
            // The project's folder may have moved since: look in its `media`.
            let mut path = PathBuf::from(file);
            if !path.exists()
                && let Some(name) = path.file_name()
                && self.media_dir().join(name).exists()
            {
                path = self.media_dir().join(name);
            }
            let lane = entry["lane"].as_u64().map(LaneId::new).filter(|&lane| {
                self.doc.project.part(part as Id).is_some_and(|t| t.clip_lane(lane).is_some())
            });
            let opts = ClipOpts {
                lane,
                name: take["name"].as_str().map(String::from),
                start,
                file: Some(path),
                offset: take["offset"].as_f64().unwrap_or(0.0),
                source_tempo: Some(self.doc.project.tempo_map().tempo(start)),
                ..ClipOpts::default()
            };
            if let Err(err) = self.clip_add(part as Id, opts) {
                self.doc.warnings
                    .push(format!("the take in {file} could not be put back: {err:#}"));
            }
        }
    }

    /// Add a recorded clip to `lane` of `part`: the lane that was armed.
    /// A lane that went while the take recorded leaves the clip to the
    /// first lane of its kind.
    fn record_clip(&mut self, TakeLane { part, lane }: TakeLane, opts: ClipOpts) -> Result<Id> {
        let there = self.doc.project.part(part).is_some_and(|t| t.clip_lane(lane).is_some());
        self.clip_add(part, ClipOpts { lane: there.then_some(lane), ..opts })
    }

    /// Turn a lane's recorded file into clips. A take that never went
    /// round the loop is one clip where it began. One that did becomes a
    /// clip over the loop whose takes are the times round, the last of them
    /// the one that plays (`Clip::takes`, see `paw.takes`), and a clip
    /// before the loop for what was played on the way in.
    fn add_recorded_audio(
        &mut self,
        into: TakeLane,
        path: &Path,
        name: &str,
        laid: &Laid<'_>,
    ) -> Result<()> {
        let Laid { passes, looped, punched, behind: latency, lost } = *laid;
        let Some((loop_start, loop_end)) = looped else {
            let pass = &passes[0];
            let opts = ClipOpts {
                name: Some(name.to_string()),
                start: pass.start,
                // A punched take covers its punch range exactly; its file
                // holds a little more, for the latency.
                length: punched.then_some(pass.end - pass.start),
                file: Some(path.to_path_buf()),
                offset: latency + pass.seconds,
                source_tempo: Some(self.doc.project.tempo_map().tempo(pass.start)),
                lost: lost.to_vec(),
                ..ClipOpts::default()
            };
            return self.record_clip(into, opts).map(|_| ());
        };
        let map = self.doc.project.tempo_map().clone();
        let first = &passes[0];
        let last = &passes[passes.len() - 1];
        let whole = loop_end - loop_start;
        // The first time round counts from the loop's start if it began
        // there or before; the last if it got at least half way.
        let from_start = first.start <= loop_start + 1e-6;
        let lead = map.seconds_between(first.start.min(loop_start), loop_start);
        let mut kept: Vec<(&Pass, f64)> = Vec::new();
        if from_start {
            kept.push((first, latency + lead));
        }
        for pass in &passes[1..passes.len() - 1] {
            kept.push((pass, latency + pass.seconds));
        }
        let complete = !kept.is_empty();
        if last.end - loop_start >= whole / 2.0 || !complete {
            kept.push((last, latency + last.seconds));
        }
        let length = if complete { whole } else { last.end - loop_start };
        if from_start && first.start < loop_start - 1e-6 {
            // What was played on the way into the loop.
            let opts = ClipOpts {
                name: Some(format!("{name} lead-in")),
                start: first.start,
                length: Some(loop_start - first.start),
                file: Some(path.to_path_buf()),
                offset: latency,
                source_tempo: Some(map.tempo(first.start)),
                lost: lost.to_vec(),
                ..ClipOpts::default()
            };
            self.record_clip(into, opts)?;
        } else if !from_start {
            if first.start >= loop_start + length - 1e-6 {
                // It began after everything else ends: a clip of its own.
                let opts = ClipOpts {
                    name: Some(name.to_string()),
                    start: first.start,
                    length: Some(loop_end - first.start),
                    file: Some(path.to_path_buf()),
                    offset: latency,
                    source_tempo: Some(map.tempo(first.start)),
                    lost: lost.to_vec(),
                    ..ClipOpts::default()
                };
                self.record_clip(into, opts)?;
            } else {
                self.doc.warnings.push(format!(
                    "{name}: the first time round began in the middle of the loop and is left out; its sound is the first {:.1} s of {}",
                    map.seconds_between(first.start, loop_end),
                    path.display()
                ));
            }
        }
        if length <= 1e-6 {
            return Ok(());
        }
        let takes = (kept.len() > 1).then(|| {
            let list = kept
                .iter()
                .enumerate()
                .map(|(i, (_, offset))| ClipTake {
                    name: format!("{name}.{}", i + 1),
                    provenance: None,
                    rendered: None,
                    content: (i + 1 < kept.len()).then(|| ClipContent::Audio {
                        file: path.to_path_buf(),
                        offset: *offset,
                        gain: 0.0,
                        edits: Vec::new(),
                    }),
                })
                .collect();
            ClipTakes { active: kept.len() - 1, origin: Some(kept[kept.len() - 1].1), list }
        });
        let opts = ClipOpts {
            name: Some(name.to_string()),
            start: loop_start,
            length: Some(length),
            file: Some(path.to_path_buf()),
            offset: kept[kept.len() - 1].1,
            takes,
            source_tempo: Some(map.tempo(loop_start)),
            lost: lost.to_vec(),
            ..ClipOpts::default()
        };
        self.record_clip(into, opts).map(|_| ())
    }

    /// Turn the notes and controller moves recorded for a part into clips,
    /// as [`add_recorded_audio`](Self::add_recorded_audio) does for sound:
    /// every time round the loop that something was played in is a take.
    fn add_recorded_notes(
        &mut self,
        into: TakeLane,
        take: &mut Take,
        name: &str,
        passes: &[Pass],
        looped: Option<(f64, f64)>,
        late: f64,
    ) -> Result<()> {
        let mut played: Vec<(u32, Vec<Note>, Vec<Control>)> = Vec::new();
        for pass in passes {
            let (notes, controls) = take.take_played(into.part, pass.index);
            if !notes.is_empty() || !controls.is_empty() {
                played.push((pass.index, notes, controls));
            }
        }
        // Count from where a clip starts, moved earlier by the latency. A
        // punched take keeps what falls inside its range, and notes held
        // across the punch out end there.
        let punch = take
            .is_punched()
            .then(|| looped.map_or(passes[0].end - passes[0].start, |(start, end)| end - start));
        let place = |notes: &mut Vec<Note>, controls: &mut Vec<Control>, origin: f64| {
            for note in notes.iter_mut() {
                note.start = (note.start - origin - late).max(0.0);
            }
            for control in controls.iter_mut() {
                control.start = (control.start - origin - late).max(0.0);
            }
            if let Some(length) = punch {
                notes.retain(|n| n.start < length - 1e-9);
                for note in notes.iter_mut() {
                    note.length = note.length.min(length - note.start);
                }
                controls.retain(|c| c.start < length - 1e-9);
            }
        };
        let Some((loop_start, loop_end)) = looped else {
            let Some((_, mut notes, mut controls)) = played.pop() else {
                return Ok(());
            };
            let (start, end) = (passes[0].start, passes[0].end);
            place(&mut notes, &mut controls, start);
            let last = notes.iter().map(|n| n.start + n.length).fold(0.0, f64::max);
            let opts = ClipOpts {
                kind: Some(ClipKind::Midi),
                name: Some(name.to_string()),
                start,
                length: Some(punch.unwrap_or((end - start).max(last))),
                notes,
                controls,
                ..ClipOpts::default()
            };
            return self.record_clip(into, opts).map(|_| ());
        };
        // What was played on the way into the loop is a clip before it.
        let start = passes[0].start;
        if start < loop_start - 1e-6
            && let Some((0, notes, controls)) = played.first_mut()
        {
            let (mut before, inside): (Vec<Note>, Vec<Note>) =
                std::mem::take(notes).into_iter().partition(|n| n.start - late < loop_start);
            let (mut moves, later): (Vec<Control>, Vec<Control>) =
                std::mem::take(controls).into_iter().partition(|c| c.start - late < loop_start);
            *notes = inside;
            *controls = later;
            if !before.is_empty() || !moves.is_empty() {
                place(&mut before, &mut moves, start);
                for note in &mut before {
                    note.length = note.length.min(loop_start - start - note.start).max(1.0 / 128.0);
                }
                let opts = ClipOpts {
                    kind: Some(ClipKind::Midi),
                    name: Some(format!("{name} lead-in")),
                    start,
                    length: Some(loop_start - start),
                    notes: before,
                    controls: moves,
                    ..ClipOpts::default()
                };
                self.record_clip(into, opts)?;
            }
        }
        played.retain(|(_, notes, controls)| !notes.is_empty() || !controls.is_empty());
        let Some((_, mut notes, mut controls)) = played.pop() else {
            return Ok(());
        };
        place(&mut notes, &mut controls, loop_start);
        for (_, notes, controls) in &mut played {
            place(notes, controls, loop_start);
        }
        let takes = note_takes(name, played.into_iter().map(|(_, notes, controls)| (notes, controls)).collect());
        let opts = ClipOpts {
            kind: Some(ClipKind::Midi),
            name: Some(name.to_string()),
            start: loop_start,
            length: Some(loop_end - loop_start),
            notes,
            controls,
            takes,
            ..ClipOpts::default()
        };
        self.record_clip(into, opts).map(|_| ())
    }

    /// Seconds by which what is recorded is behind the song it was played
    /// to: the delays of the engine ([`delays`](Self::delays)), without
    /// the input for notes, and the offset set by hand for what the system
    /// does not report.
    pub(super) fn record_latency(&self, audio: bool) -> f64 {
        let delays = self.delays();
        let input = if audio { delays.input } else { 0.0 };
        (self.rec.offset() / 1000.0 + delays.devices + delays.output + input).max(0.0)
    }

    /// Recordings made before the project had a file live in the user's data
    /// directory. Saving links or copies them into the `media` directory
    /// beside the project and points the clips there. The originals stay,
    /// because earlier undo steps still refer to them.
    pub(super) fn adopt_recordings(&mut self, path: &Path) -> Result<()> {
        let scratch = scratch_media_dir(&self.places.dirs);
        let media = std::path::absolute(path)?.with_file_name(folder::MEDIA_DIR);
        let mut moved: HashMap<PathBuf, PathBuf> = HashMap::new();
        for file in media::files(&self.doc.project) {
            if !file.starts_with(&scratch) || moved.contains_key(&file) {
                continue;
            }
            std::fs::create_dir_all(&media).with_context(|| format!("creating {}", media.display()))?;
            let stem = file.file_stem().unwrap_or_default().to_string_lossy();
            let target = self.files_watch.own().new_wav(&media, &stem);
            self.files_watch.own().hard_link(&file, target.path())
                .or_else(|_| self.files_watch.own().copy(&file, target.path()).map(|_| ()))
                .with_context(|| format!("copying {} to {}", file.display(), target.path().display()))?;
            moved.insert(file, target.path().to_path_buf());
        }
        if moved.is_empty() {
            return Ok(());
        }
        for project in [&mut self.doc.project, &mut self.doc.undo.checkpoint] {
            media::map_files(project, |file| moved.get(file).cloned());
        }
        self.doc.dirty = true;
        Ok(())
    }
}

/// Where recordings go while the project has no file.
fn scratch_media_dir(dirs: &Dirs) -> PathBuf {
    dirs.paw_data().join("recordings")
}

/// The part that plays in engine slot `slot`.
fn slot_part(parts: &HashMap<Id, PartSlot>, slot: PartSlot) -> Option<Id> {
    parts.iter().find(|(_, s)| **s == slot).map(|(id, _)| *id)
}

/// The takes of a loop recording of notes: one for each earlier time
/// round (`earlier`, placed from the loop start), and the last, which
/// plays. `None` when there was only one time round.
fn note_takes(name: &str, earlier: Vec<(Vec<Note>, Vec<Control>)>) -> Option<ClipTakes> {
    if earlier.is_empty() {
        return None;
    }
    let mut list: Vec<ClipTake> = earlier
        .into_iter()
        .enumerate()
        .map(|(i, (notes, controls))| {
            let mut kept = Notes::new();
            kept.assign(sorted(notes));
            ClipTake {
                name: format!("{name}.{}", i + 1),
                provenance: None,
                rendered: None,
                content: Some(ClipContent::Midi { notes: kept, controls }),
            }
        })
        .collect();
    list.push(ClipTake { name: format!("{name}.{}", list.len() + 1), provenance: None, rendered: None, content: None });
    Some(ClipTakes { active: list.len() - 1, origin: None, list })
}
