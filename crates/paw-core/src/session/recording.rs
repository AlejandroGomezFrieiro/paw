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

use std::collections::{BTreeSet, HashMap, HashSet};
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
use crate::model::nest::{Place, Span};
use crate::model::{LaneId, LostSound, Notes};
use crate::model::takes::{ClipTake, ClipTakes};

mod take;

/// The shortest length of a recorded note, in beats.
const SHORTEST: f64 = 1.0 / 128.0;

/// The shortest time past the end of a subproject that a message tells, in
/// seconds: it shows as 0.1 s.
const TOLD: f64 = 0.05;

use take::{Behind, Pass, Take, TakeFile, TakeStart};
pub(super) use take::Recorder;
pub(crate) use take::{TakeClip, TakeFaults};

/// How a take's sound lies on the timeline: its number, its passes, the loop it went
/// round, whether it was punched in, the seconds it is behind the song
/// (left off the front of its file), the sound that its file lost, and
/// where its part is in the song.
#[derive(Clone, Copy)]
struct Laid<'a> {
    number: u32,
    passes: &'a [Pass],
    looped: Option<(f64, f64)>,
    punched: bool,
    behind: f64,
    lost: &'a [LostSound],
    place: &'a Place,
}

/// A clip of the sound of a take: the beats of the song that it covers, to
/// the end of the file with no `to`, and the seconds of the file at `from`.
struct SoundClip {
    name: String,
    from: f64,
    to: Option<f64>,
    offset: f64,
    takes: Option<ClipTakes>,
}

/// A clip of the notes of a take, in beats of the song, the beats of the
/// song that it was played over, and the span that it covers in the beats
/// of its part.
struct NotesClip {
    name: String,
    played: (f64, f64),
    span: Span,
    /// The clip is as long as `span`; else it is long enough for its notes
    /// too.
    exact: bool,
    notes: Vec<Note>,
    controls: Vec<Control>,
    earlier: Vec<(Vec<Note>, Vec<Control>)>,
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

    /// The armed lane of notes of each part that has one.
    fn armed_midi_lanes(&self) -> HashMap<Id, LaneId> {
        let parts = self.doc.project.parts.iter();
        parts.filter_map(|t| t.heard_midi().filter(|l| l.arm.armed).map(|l| (t.id(), l.id))).collect()
    }

    /// Where each part of `armed` that is in a subproject is in the song,
    /// for a take that begins at the beat `at` of the song.
    fn places_at(&self, at: f64, armed: impl Iterator<Item = Id>) -> HashMap<Id, Place> {
        let project = &self.doc.project;
        let armed: HashSet<Id> = armed.filter(|&part| project.part(part).is_some_and(|held| held.nest.is_some())).collect();
        armed.into_iter().map(|part| (part, Place::of(project, part, at, self.rec.through()))).collect()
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
        let midi_lanes = self.armed_midi_lanes();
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
                    let file = self.files_watch.own().new_wav(&dir, &format!("{}-take{number}", super::folder::file_name(&stem)));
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
        let begins = punch.map_or_else(|| self.position(), |(from, _)| self.position().max(from));
        let places = self.places_at(begins, midi_lanes.keys().copied().chain(audio.iter().map(|file| file.part)));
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
            places,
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
        let parts = self.engine.mirror.map().part_slots();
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
        let parts = self.engine.mirror.map().part_slots();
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
            let place = take.place(part).cloned().unwrap_or_else(|| Place::song(map.clone()));
            let laid = Laid { number: take.number(), passes: &passes, looped, punched: take.is_punched(), behind: take.behind().audio, lost: &lost, place: &place };
            match self.add_recorded_audio(TakeLane { part, lane }, &kept, &name, &laid) {
                Ok(()) => self.warn_lost(&part_name, &name, &lost),
                Err(err) => self.doc.warnings.push(format!("{part_name}: recorded {} but could not add it: {err:#}", kept.display())),
            }
        }
        let played = if passes.is_empty() { BTreeSet::default() } else { take.played_parts() };
        for part in played {
            let Some(lane) = take.midi_lane(part) else { continue };
            if let Err(err) = self.add_recorded_notes(TakeLane { part, lane }, &mut take, &name, &passes, looped) {
                self.doc.warnings.push(format!("could not add the recorded notes: {err:#}"));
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

    /// The take being recorded, or else one that closes, as a safety copy
    /// keeps it: its files, which part each is for, and what a stop makes
    /// their clips from (the beat of the song where the take starts, the
    /// seconds it is behind the song and the place of the part), so that the
    /// take can be put back as clips if the program never gets to finish it.
    pub(super) fn take_in_progress(&self) -> Value {
        let Some(take) = self.rec.in_progress() else {
            return Value::Null;
        };
        let start = take.shared().start().unwrap_or_else(|| self.position());
        let files: Vec<Value> = take
            .files()
            .iter()
            .map(|file| {
                let place = take.place(file.part).filter(|place| !place.path.is_empty());
                json!({ "part": file.part, "lane": file.lane, "file": file.file.path(), "place": place })
            })
            .collect();
        json!({ "number": take.number(), "start": start, "behind": take.behind().audio, "files": files })
    }

    /// A take that was being recorded when a safety copy was made, put back
    /// as clips from whatever its files hold.
    pub(super) fn restore_take(&mut self, take: &Value) {
        let Some(files) = take["files"].as_array() else {
            return;
        };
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
            if let Err(err) = self.restore_sound(part as Id, &path, take, entry) {
                self.doc.warnings
                    .push(format!("the take in {file} could not be put back: {err:#}"));
            }
        }
    }

    /// Put back one file of the take `take` as a clip, from its `entry` in
    /// the safety copy ([`Session::take_in_progress`]), as
    /// [`record_sound`](Self::record_sound) puts it there at a stop.
    fn restore_sound(&mut self, part: Id, path: &Path, take: &Value, entry: &Value) -> Result<()> {
        let place: Option<Place> = serde_json::from_value(entry["place"].clone()).context("reading its place in the song")?;
        let place = place.unwrap_or_else(|| Place::song(self.doc.project.tempo_map().clone()));
        let number = take["number"].as_u64().and_then(|number| u32::try_from(number).ok()).unwrap_or(1);
        let (start, behind) = (take["start"].as_f64().unwrap_or(0.0), take["behind"].as_f64().unwrap_or(0.0));
        let into = TakeLane { part, lane: LaneId::new(entry["lane"].as_u64().unwrap_or_default()) };
        let laid = Laid { number, passes: &[], looped: None, punched: false, behind, lost: &[], place: &place };
        let sound = SoundClip { name: format!("take {number}"), from: start, to: None, offset: behind, takes: None };
        self.record_sound(into, path, &laid, sound)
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
        let Laid { passes, looped, punched, behind: latency, .. } = *laid;
        let Some((loop_start, loop_end)) = looped else {
            let pass = &passes[0];
            // A punched take covers its punch range exactly; its file
            // holds a little more, for the latency.
            let to = punched.then_some(pass.end);
            let sound = SoundClip { name: name.to_owned(), from: pass.start, to, offset: latency + pass.seconds, takes: None };
            return self.record_sound(into, path, laid, sound);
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
            let sound = SoundClip {
                name: format!("{name} lead-in"),
                from: first.start,
                to: Some(loop_start),
                offset: latency,
                takes: None,
            };
            self.record_sound(into, path, laid, sound)?;
        } else if !from_start {
            if first.start >= loop_start + length - 1e-6 {
                // It began after everything else ends: a clip of its own.
                let sound = SoundClip { name: name.to_owned(), from: first.start, to: Some(loop_end), offset: latency, takes: None };
                self.record_sound(into, path, laid, sound)?;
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
        let offset = kept[kept.len() - 1].1;
        let sound = SoundClip { name: name.to_owned(), from: loop_start, to: Some(loop_start + length), offset, takes };
        self.record_sound(into, path, laid, sound)
    }

    /// Add a clip of the sound of a take, in the beats of its part.
    fn record_sound(&mut self, into: TakeLane, path: &Path, laid: &Laid<'_>, sound: SoundClip) -> Result<()> {
        let SoundClip { name, from, to, offset, mut takes } = sound;
        let to = match to {
            Some(to) => to,
            None => {
                let map = self.doc.project.tempo_map();
                map.beat(map.seconds(from) + (self.sounds.audio.length(path)? - offset).max(0.0))
            }
        };
        let played = (from, to);
        let span = self.span_of_take(into.part, laid.place, &name, played);
        if let Some(takes) = &mut takes {
            takes.origin = takes.origin.map(|origin| origin + span.cut);
            for take in &mut takes.list {
                if let Some(ClipContent::Audio { offset, .. }) = &mut take.content {
                    *offset += span.cut;
                }
            }
        }
        let opts = ClipOpts {
            name: Some(name),
            start: span.start,
            length: Some(span.length),
            file: Some(path.to_path_buf()),
            offset: offset + span.cut,
            takes,
            source_tempo: Some(laid.place.tempo(from)),
            lost: laid.lost.to_vec(),
            ..ClipOpts::default()
        };
        let id = self.record_clip(into, opts)?;
        self.rec.keep(id, TakeClip::new(laid.number, laid.place, played, span), laid.place);
        Ok(())
    }

    /// The beats of `part` that the beats `from` to `to` of the song are,
    /// for the clip `name` of a take. A warning says what of it was played
    /// outside the time of the subproject of the part.
    fn span_of_take(&mut self, part: Id, place: &Place, name: &str, (from, to): (f64, f64)) -> Span {
        let span = place.span(from, to);
        let Some(nest) = self.doc.project.part(part).and_then(|held| self.doc.project.nest(held.nest?)) else {
            return span;
        };
        let title = &nest.name;
        let before = if span.cut > 0.0 {
            Some(format!("{name}: its first {:.1} s were played before {title} starts, and are not in the clip", span.cut))
        } else {
            (span.origin < span.start).then(|| format!("{name} was played before {title} starts: its clip is at the start of {title}"))
        };
        let after = if from >= place.to {
            Some(format!("{name} was played after {title} ends: its clip is after the end of {title}, where it does not sound"))
        } else {
            (span.past >= TOLD).then(|| format!("{name}: its last {:.1} s were played after {title} ends, and do not sound there", span.past))
        };
        self.doc.warnings.extend(before.into_iter().chain(after));
        span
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
    ) -> Result<()> {
        let map = self.doc.project.tempo_map().clone();
        let place = take.place(into.part).cloned().unwrap_or_else(|| Place::song(map.clone()));
        let behind = take.behind().notes;
        let punched = take.is_punched();
        // The beat of the song that the player heard when the note came.
        let heard = |beat: f64| if behind > 0.0 { map.beat(map.seconds(beat) - behind) } else { beat };
        let mut played: Vec<(u32, Vec<Note>, Vec<Control>)> = Vec::new();
        for pass in passes {
            let (mut notes, mut controls) = take.take_played(into.part, pass.index);
            for note in &mut notes {
                let start = heard(note.start);
                note.length = heard(note.start + note.length) - start;
                note.start = start;
            }
            for control in &mut controls {
                control.start = heard(control.start);
            }
            if !notes.is_empty() || !controls.is_empty() {
                played.push((pass.index, notes, controls));
            }
        }
        let Some((loop_start, loop_end)) = looped else {
            let Some((_, notes, controls)) = played.pop() else {
                return Ok(());
            };
            let played = (passes[0].start, passes[0].end);
            let span = self.span_of_take(into.part, &place, name, played);
            let clip = NotesClip { name: name.to_owned(), played, span, exact: punched, notes, controls, earlier: Vec::new() };
            return self.record_notes(into, take.number(), &place, clip);
        };
        // What was played on the way into the loop is a clip before it.
        let start = passes[0].start;
        if start < loop_start - 1e-6
            && let Some((0, notes, controls)) = played.first_mut()
        {
            let (before, inside): (Vec<Note>, Vec<Note>) = std::mem::take(notes).into_iter().partition(|n| n.start < loop_start);
            let (moves, later): (Vec<Control>, Vec<Control>) =
                std::mem::take(controls).into_iter().partition(|c| c.start < loop_start);
            *notes = inside;
            *controls = later;
            if !before.is_empty() || !moves.is_empty() {
                let name = format!("{name} lead-in");
                let played = (start, loop_start);
                let span = self.span_of_take(into.part, &place, &name, played);
                let clip = NotesClip { name, played, span, exact: true, notes: before, controls: moves, earlier: Vec::new() };
                self.record_notes(into, take.number(), &place, clip)?;
            }
        }
        played.retain(|(_, notes, controls)| !notes.is_empty() || !controls.is_empty());
        let Some((_, notes, controls)) = played.pop() else {
            return Ok(());
        };
        let over = (loop_start, loop_end);
        let span = self.span_of_take(into.part, &place, name, over);
        let earlier = played.into_iter().map(|(_, notes, controls)| (notes, controls)).collect();
        let clip = NotesClip { name: name.to_owned(), played: over, span, exact: true, notes, controls, earlier };
        self.record_notes(into, take.number(), &place, clip)
    }

    /// Add a clip of the notes of a take, in the beats of its part. A clip
    /// that covers its span exactly keeps what falls inside it, and a note
    /// held across its end ends there. A note from before the time of a
    /// subproject stays in the clip, before its start, where it is silent.
    fn record_notes(&mut self, into: TakeLane, number: u32, place: &Place, clip: NotesClip) -> Result<()> {
        let NotesClip { name, played, span, exact, notes, controls, earlier } = clip;
        let end = if exact { span.length } else { f64::INFINITY };
        let from_start = |beat: f64| {
            let at = place.beat(beat) - span.origin;
            if span.cut > 0.0 { at } else { at.max(0.0) }
        };
        let placed = |notes: Vec<Note>, controls: Vec<Control>| -> (Vec<Note>, Vec<Control>) {
            let notes = notes.into_iter().map(|note| {
                let start = from_start(note.start);
                let length = place.beat(note.start + note.length) - place.beat(note.start);
                Note { start, length: length.min(end - start).max(SHORTEST), ..note }
            });
            let controls = controls.into_iter().map(|control| Control { start: from_start(control.start), ..control });
            (notes.filter(|n| n.start < end - 1e-9).collect(), controls.filter(|c| c.start < end - 1e-9).collect())
        };
        let (notes, controls) = placed(notes, controls);
        let last = notes.iter().map(|n| n.start + n.length).fold(0.0, f64::max);
        let takes = note_takes(&name, earlier.into_iter().map(|(notes, controls)| placed(notes, controls)).collect());
        let opts = ClipOpts {
            kind: Some(ClipKind::Midi),
            name: Some(name),
            start: span.start,
            length: Some(if exact { span.length } else { span.length.max(last) }),
            notes,
            controls,
            takes,
            ..ClipOpts::default()
        };
        let id = self.record_clip(into, opts)?;
        self.rec.keep(id, TakeClip::new(number, place, played, span), place);
        Ok(())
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
