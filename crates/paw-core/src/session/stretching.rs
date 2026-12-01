//! Stretched, warped, shifted and looped clips: the fields that set them,
//! warp markers, the versions of files made for them (`stretched.rs`) put
//! in place as they are started, and their waveforms.
//!
//! A clip's `stretch` is the ratio it plays its file at, whatever its
//! timebase: a clip in [`Timebase::Stretch`] has it set again whenever the
//! tempo changes (`Project::retime`), and its `source_tempo` says what its
//! sound's own tempo is, so that `stretch = source_tempo / tempo` at its
//! start (where the tempo changes inside it, it is bent along the tempo
//! instead: `warp.rs`). Until a version's bake starts its clip plays a
//! rough preview; then it plays the version as far as it is made. The
//! bakes are wanted in the order they are heard: what the playhead is
//! about to play first, a render's next, the rest after.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
#![expect(clippy::float_cmp, reason = "debt: pay down")]

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};

use super::document::{ClipChange, check_pitch, check_ratio, check_tempo, check_warp};
use super::{Change as _, ClipKind, Session};
use crate::model::{Clip, ClipContent, Id, Project, Timebase, WarpMarker};
use crate::peaks::{self, Span};
use crate::sync::{Ask, PlayedKey};
use crate::bake::Freshness;
use crate::bake::scheduler::{Busy, Gate, Priority, Status};
use crate::clock::Agenda;
use crate::doorbell::Woken;
use crate::events::{BakeProgress, KernelEvent as E, ModelEvent};
use crate::stretched::{Key, SETTLE, ViewRange};
use crate::media::Sources;
use crate::warp;

/// One delivery of events to the handlers of Lua (`deliver` in
/// runtime/lua/paw/init.lua, from the end of a turn, `paw.flush` or a
/// handler), for as long as it lives: each exit ends it, also a panic.
pub(crate) struct Delivery<'a>(&'a RefCell<Session>);

impl<'a> Delivery<'a> {
    pub(crate) fn begin(session: &'a RefCell<Session>) -> Self {
        session.borrow_mut().delivery_begins();
        Self(session)
    }
}

impl Drop for Delivery<'_> {
    fn drop(&mut self) {
        if let Ok(mut session) = self.0.try_borrow_mut() {
            session.delivery_ends();
        }
    }
}

/// The refusal of an audio-only field (`what` is `have ...`) on a clip that
/// has no audio sound: for a custom clip, it says what the clip has.
pub(super) fn not_audio(clip: &Clip, what: &str) -> anyhow::Error {
    match &clip.content {
        ClipContent::Custom(custom) => anyhow::anyhow!(
            "clip {} is a clip of the kind `{}` with no audio sound: only clips that play audio {what}",
            clip.id,
            custom.kind
        ),
        _ => anyhow::anyhow!("only audio clips {what}"),
    }
}

/// The seconds after the playhead whose bakes are made first.
const AHEAD: f64 = 10.0;

/// How often `bake.progress` is sent at most.
const REPORT: Duration = Duration::from_millis(250);

/// The undo states whose bakes stay in the cache, as the versions do in
/// memory (`bake::scheduler`).
const UNDO_PINS: usize = 8;

/// The versions every stretched clip of `project` plays at `rate`.
fn wanted(project: &Project, rate: u32, sources: &Sources) -> HashSet<Key> {
    let map = project.tempo_map();
    project
        .all_parts()
        .flat_map(|t| t.clips.iter().chain(&t.cues))
        .filter_map(|c| Key::of(c, rate, map, sources))
        .collect()
}

/// One bake, as `paw.api.bakes_list` gives it.
#[derive(Debug, serde::Serialize)]
pub(crate) struct BakeRow {
    pub what: String,
    /// `running`, `waiting`, `held`, `failed` or `ready`.
    pub state: &'static str,
    /// `playing`, `visible`, `export` or `background`.
    pub why: &'static str,
    pub progress: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The input key of its job (`bake::BakeJob::input_key`), in hex.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// Made: found kept in the bake cache, not made in this run.
    pub kept: bool,
    /// The kept result was made from other bytes of its file: it waits to
    /// be made again.
    pub stale: bool,
}

/// The place of a state in the list of the bakes: the ones at work first.
fn rank(status: Status) -> u8 {
    match status {
        Status::Running => 0,
        Status::Waiting => 1,
        Status::Held => 2,
        Status::Failed => 3,
        Status::Ready => 4,
        Status::Unknown => 5,
    }
}

pub(super) fn state_name(status: Status) -> &'static str {
    match status {
        Status::Running => "running",
        Status::Waiting => "waiting",
        Status::Held => "held",
        Status::Failed => "failed",
        Status::Ready => "ready",
        Status::Unknown => "unknown",
    }
}

impl Session {
    /// Make a change of how clip `id` plays ([`ClipChange::is_playing`]).
    pub(super) fn set_playing(&mut self, id: Id, change: ClipChange) -> Result<()> {
        let clip = self
            .doc.project
            .clip(id)
            .with_context(|| format!("no clip {id}"))?
            .clone();
        let audio = matches!(clip.playable(), Some(ClipContent::Audio { .. }));
        let key = change.key();
        if !audio && !key.starts_with("loop") {
            return Err(not_audio(&clip, &format!("have `{key}`")));
        }
        let tempo = self.doc.project.tempo_map().tempo(clip.start);
        // What a loop turned on repeats unless it was given a length: a
        // MIDI clip what it holds now, an audio clip its file from where
        // it starts playing it.
        let natural = match change {
            ClipChange::Loop(true) if clip.loop_length.is_none() => Some(if audio {
                self.clip_source_length(id)?
            } else {
                clip.length
            }),
            _ => None,
        };
        let finite = |value: Option<f64>| -> Result<Option<f64>> {
            match value {
                Some(n) if !n.is_finite() => bail!("`{key}` is a number, not {n}"),
                value => Ok(value),
            }
        };
        self.doc.edit(|p| {
            let c = p.clip_in(id)?;
            match change {
                ClipChange::Stretch(ratio) => {
                    c.stretch = crate::model::Factor(check_ratio(finite(ratio)?.unwrap_or(1.0))?);
                    // Its sound's own tempo is as much faster as it is slowed.
                    if c.timebase == Some(Timebase::Stretch) {
                        c.source_tempo = Some(tempo * c.stretch.0);
                    }
                }
                ClipChange::Pitch(semitones) => c.pitch = check_pitch(finite(semitones)?.unwrap_or(0.0))?,
                ClipChange::StretchMode(mode) => c.stretch_mode = mode,
                ClipChange::SourceTempo(bpm) => match finite(bpm)? {
                    None => c.source_tempo = None,
                    Some(bpm) => {
                        let bpm = check_tempo(bpm)?;
                        if c.timebase == Some(Timebase::Stretch) {
                            c.stretch = crate::model::Factor(check_ratio(bpm / tempo).context(
                                "the clip would be stretched too far to follow the tempo",
                            )?);
                        }
                        c.source_tempo = Some(bpm);
                    }
                },
                ClipChange::Timebase(timebase) => {
                    if timebase == Timebase::Stretch && c.source_tempo.is_none() {
                        c.source_tempo = Some(tempo * c.stretch.0);
                    }
                    c.timebase = Some(timebase);
                }
                ClipChange::Loop(on) => {
                    if on && c.loop_length.is_none() {
                        let Some(beats) = natural.filter(|l| *l > 1e-9) else {
                            bail!("the clip has nothing to repeat");
                        };
                        c.loop_length = Some(beats);
                    }
                    c.looped = on;
                }
                ClipChange::LoopLength(beats) => match finite(beats)? {
                    Some(beats) if beats <= 0.0 => bail!("a loop is longer than 0 beats"),
                    beats => c.loop_length = beats,
                },
                ClipChange::LoopStart(beats) => c.loop_start = finite(beats)?.unwrap_or(0.0),
                ClipChange::Warp(markers) => {
                    check_warp(ClipKind::Audio, &markers)?;
                    c.warp = markers;
                }
                ClipChange::Formants(on) => c.formants = on,
                other => unreachable!("`{}` is not a change of how a clip plays", other.key()),
            }
            Ok(())
        })
    }

    /// Note on a clip's description that its version is still being made
    /// (and plays a rough `preview` until its bake starts), and where its
    /// warp markers are, as beats of the song.
    pub(super) fn note_stretching(&self, clip: &Clip, view: &mut super::ClipView<'_>) {
        let map = self.doc.project.tempo_map();
        let key = Key::of(clip, self.engine.handle.sample_rate as u32, map, &self.sounds.sources);
        if let Some(key) = key.as_ref() {
            // A file with no hash in the bakes yet waits for it, as a bake
            // waits to start: also when the hash came this turn, and the
            // next poll of the bakes asks for the bake.
            let status = match self.sounds.audio.renders.status(key) {
                Status::Unknown if self.sounds.audio.upkeep.unhashed.contains(&key.file) => Status::Waiting,
                status => status,
            };
            if matches!(status, Status::Waiting | Status::Held | Status::Running) {
                // Played as far as it is made: how far that is.
                view.stretching = Some(true);
                view.made = Some(self.sounds.audio.renders.progress(key));
            }
            if matches!(status, Status::Waiting | Status::Held) {
                view.preview = Some(true);
            }
            if status != Status::Ready && self.sounds.audio.upkeep.stale.contains(key) {
                view.stale = Some(true);
            }
        }
        if warp::is_bent(clip, map) {
            view.bent = Some(true);
        }
        if clip.formants {
            view.formants = Some(true);
        }
        if !clip.warp.is_empty() {
            view.warp = Some(
                clip.warp
                    .iter()
                    .map(|m| super::WarpView {
                        source: m.source,
                        target: m.target,
                        beat: warp::beat_of(clip, map, m.source),
                    })
                    .collect(),
            );
        }
    }

    /// Put a warp marker on audio clip `id` at `beat`, pinning the moment of
    /// its file that plays there; nothing moves. Returns its index among
    /// the clip's markers (one already there is found again).
    pub(crate) fn warp_add(&mut self, id: Id, beat: f64) -> Result<usize> {
        let clip = self.audio_clip_ref(id)?;
        if !beat.is_finite() || beat < clip.start - 1e-9 || beat > clip.start + clip.length + 1e-9 {
            bail!("a warp marker goes inside its clip");
        }
        let map = self.doc.project.tempo_map().clone();
        let source = warp::source_at(&clip, &map, beat);
        if source < 0.0 {
            bail!("the clip plays nothing of its file there");
        }
        if let Some(i) = clip.warp.iter().position(|m| (m.source - source).abs() < 1e-6) {
            return Ok(i);
        }
        let target = warp::Warp::new(
            clip.warp.iter().map(|m| (m.source, m.target)).collect(),
            1.0,
            1.0,
        )
        .forward(source);
        let index = clip.warp.partition_point(|m| m.source < source);
        self.doc.edit(|p| {
            let c = p.clip_in(id)?;
            c.warp.insert(index, WarpMarker { source, target });
            Ok(())
        })?;
        Ok(index)
    }

    /// Move warp marker `index` of clip `id` to play at `beat`, stretching
    /// the sound between it and its neighbours and nowhere else: the clip's
    /// start and end are pinned with markers of their own when no marker is
    /// between them and it. It goes no further than a stretch of a quarter
    /// to four times on either side allows. Returns its index, which
    /// pinning may have changed.
    pub(crate) fn warp_move(&mut self, id: Id, index: usize, beat: f64) -> Result<usize> {
        let clip = self.audio_clip_ref(id)?;
        let Some(&marker) = clip.warp.get(index) else {
            bail!("clip {id} has no warp marker {}", index + 1);
        };
        if !beat.is_finite() {
            bail!("a beat is a number");
        }
        let map = self.doc.project.tempo_map().clone();
        let Some(&ClipContent::Audio { offset, .. }) = clip.playable() else {
            unreachable!("an audio clip")
        };
        let end = warp::source_at(&clip, &map, clip.start + clip.length);
        let mut markers = clip.warp.clone();
        let unstretched = warp::Warp::new(markers.iter().map(|m| (m.source, m.target)).collect(), 1.0, 1.0);
        let pin = |markers: &mut Vec<WarpMarker>, source: f64| {
            let at = markers.partition_point(|m| m.source < source);
            markers.insert(
                at,
                WarpMarker {
                    source,
                    target: unstretched.forward(source),
                },
            );
        };
        if offset < marker.source - 1e-6 && !markers.iter().any(|m| m.source >= offset - 1e-9 && m.source < marker.source) {
            pin(&mut markers, offset);
        }
        if end > marker.source + 1e-6 && !markers.iter().any(|m| m.source > marker.source && m.source <= end + 1e-9) {
            pin(&mut markers, end);
        }
        let index = markers
            .iter()
            .position(|m| m.source == marker.source)
            .expect("the marker moved is there");
        let pinned = Clip {
            warp: markers.clone(),
            ..(*clip).clone()
        };
        let (lo, hi) = warp::target_range(&markers, index, clip.stretch.0);
        let target = warp::target_for(&pinned, &map, beat).clamp(lo, hi);
        markers[index].target = target;
        self.doc.edit(|p| {
            p.clip_in(id)?.warp = markers;
            Ok(())
        })?;
        Ok(index)
    }

    /// Take warp marker `index` off clip `id`: the sound between its
    /// neighbours is stretched evenly again.
    pub(crate) fn warp_remove(&mut self, id: Id, index: usize) -> Result<()> {
        let clip = self.audio_clip_ref(id)?;
        if index >= clip.warp.len() {
            bail!("clip {id} has no warp marker {}", index + 1);
        }
        self.doc.edit(|p| {
            p.clip_in(id)?.warp.remove(index);
            Ok(())
        })
    }

    fn audio_clip_ref(&self, id: Id) -> Result<Arc<Clip>> {
        let clip = self
            .doc.project
            .clip(id)
            .with_context(|| format!("no clip {id}"))?;
        if !matches!(clip.playable(), Some(ClipContent::Audio { .. })) {
            return Err(not_audio(clip, "have warp markers"));
        }
        Ok(clip.clone())
    }

    /// What the windows on screen show now: the bakes of the clips there
    /// start before the rest (`bake_wants`), at the next poll.
    pub(crate) fn view_ranges_set(&mut self, ranges: Vec<ViewRange>) {
        self.sounds.audio.upkeep.views = ranges;
    }

    /// What the windows on screen show, as they told it last.
    pub(crate) fn view_ranges(&self) -> &[ViewRange] {
        &self.sounds.audio.upkeep.views
    }

    /// What the bakes of stretched clips are wanted for: those the
    /// playhead (or, stopped, the cursor) reaches in the next seconds
    /// first, then those a window shows, then those a running render
    /// waits for, then the rest. While the gate of the bakes is closed,
    /// the cursor of a stopped song wants nothing first: only a song that
    /// plays is an action that waits for its bakes.
    fn bake_wants(&self) -> HashMap<Key, Priority> {
        let rate = self.engine.handle.sample_rate as u32;
        let map = self.doc.project.tempo_map();
        let from = self.position();
        let ahead = self.play.playing || self.sounds.audio.renders.gate() == Gate::Open;
        let to = if ahead { map.beat(map.seconds(from) + AHEAD) } else { from };
        let mut wants: HashMap<Key, Priority> = HashMap::new();
        let mut want = |key: Key, priority: Priority| {
            let was = wants.entry(key).or_default();
            *was = (*was).max(priority);
        };
        let views = &self.sounds.audio.upkeep.views;
        for part in self.doc.project.all_parts() {
            for clip in &part.clips {
                if let Some(key) = Key::of(clip, rate, map, &self.sounds.sources) {
                    let end = clip.start + clip.length;
                    let priority = if clip.start < to && end > from {
                        Priority::Playing
                    } else if views.iter().any(|view| view.shows(part.id(), clip.start, end)) {
                        Priority::Visible
                    } else {
                        Priority::Background
                    };
                    want(key, priority);
                }
            }
            // Clips off the timeline play when they are launched: any time.
            for key in part.cues.iter().filter_map(|c| Key::of(c, rate, map, &self.sounds.sources)) {
                want(key, Priority::Background);
            }
        }
        for key in &self.sounds.audio.upkeep.exporting {
            want(key.clone(), Priority::Export);
        }
        wants
    }

    /// The cache entries kept whatever the cache's size: those of the
    /// project as it is, of the last undo states, and of a running render.
    pub(crate) fn bake_pins(&self) -> HashSet<String> {
        let rate = self.engine.handle.sample_rate as u32;
        let mut keys = wanted(&self.doc.project, rate, &self.sounds.sources);
        let mut states: Vec<_> = self.doc.undo.history.states().collect();
        states.sort_by_key(|s| std::cmp::Reverse(s.id));
        for state in states.into_iter().take(UNDO_PINS) {
            keys.extend(wanted(&state.snapshot, rate, &self.sounds.sources));
        }
        keys.extend(self.sounds.audio.upkeep.exporting.iter().cloned());
        self.sounds.audio.renders.entries(keys.iter()).cloned().collect()
    }

    /// Tidy the bake cache on a thread of its own, with its pins.
    fn tidy_bakes(&mut self) {
        let Some(store) = self.sounds.audio.bakes.clone() else {
            return;
        };
        if self.sounds.audio.upkeep.tidying.is_some() {
            self.sounds.audio.upkeep.tidy_again = true;
            return;
        }
        let pins = self.bake_pins();
        let (tell, told) = std::sync::mpsc::channel();
        let bell = self.clock.bell.bell(Woken::BAKES);
        let thread = std::thread::Builder::new().name("tidy".into()).spawn(move || {
            let _ = tell.send(store.tidy(&pins));
            bell.ring();
        });
        if thread.is_ok() {
            self.sounds.audio.upkeep.tidying = Some(told);
        }
    }

    /// Take in a tidy that ended: when the pinned bakes alone are over
    /// the cache's limit, say so, once. Gives true when one ended.
    fn poll_tidy(&mut self) -> bool {
        let Some(told) = &self.sounds.audio.upkeep.tidying else {
            return false;
        };
        let tidied = match told.try_recv() {
            Ok(tidied) => tidied,
            Err(std::sync::mpsc::TryRecvError::Empty) => return false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.sounds.audio.upkeep.tidying = None;
                return true;
            }
        };
        self.sounds.audio.upkeep.tidying = None;
        let limit = self.sounds.audio.bakes.as_ref().map_or(u64::MAX, |s| s.limit);
        if tidied.over(limit) && !self.sounds.audio.upkeep.told_over {
            self.sounds.audio.upkeep.told_over = true;
            let gb = |bytes: u64| bytes as f64 / 1_073_741_824.0;
            self.doc.warnings.push(format!(
                "the bakes this project needs now take {:.1} GB, more than the cache's limit of {:.1} GB: \
                 none of them is removed. Raise paw.opt.media_cache to make room",
                gb(tidied.pinned),
                gb(limit)
            ));
        }
        if std::mem::take(&mut self.sounds.audio.upkeep.tidy_again) {
            self.tidy_bakes();
        }
        true
    }

    /// Send `bake.progress` when it changed: at most 4 times a second of
    /// schedule time, and at once when the bakes start or all end.
    fn report_bakes(&mut self) {
        let busy = self.sounds.audio.renders.summary() + self.freezes.summary();
        let idle = |b: &Busy| b.running + b.waiting == 0;
        let upkeep = &mut self.sounds.audio.upkeep;
        let due = match &upkeep.reported {
            None => !idle(&busy),
            Some((at, was)) => *was != busy && (idle(was) != idle(&busy) || self.clock.now - *at >= REPORT),
        };
        if !due {
            return;
        }
        upkeep.reported = Some((self.clock.now, busy));
        let Busy { running, waiting, held, fraction } = busy;
        self.doc.emit(E::BakeProgress(BakeProgress { running, waiting, held, fraction }));
    }

    /// A project opened: from now until its first edit, no bake starts
    /// that no action of the user waits for ([`Gate::Closed`]).
    pub(super) fn close_bakes(&mut self) {
        self.sounds.audio.renders.set_gate(Gate::Closed);
        self.freezes.set_gate(Gate::Closed);
        self.sounds.audio.upkeep.closed_at = Some(self.doc.changes());
        self.sounds.audio.upkeep.opening = true;
        self.sounds.audio.upkeep.opening_from = None;
    }

    fn delivery_begins(&mut self) {
        self.sounds.audio.upkeep.delivery_depth += 1;
    }

    /// The events to deliver next (`paw.api.events_take`). Inside a
    /// delivery, when they hold the `project.loaded` of the project that
    /// opened, the changes from now until the outermost delivery ends are
    /// part of the opening. Outside a delivery they leave no mark.
    pub(crate) fn take_events(&mut self) -> Vec<ModelEvent> {
        let events = std::mem::take(&mut self.doc.events);
        let changes = self.doc.changes();
        let upkeep = &mut self.sounds.audio.upkeep;
        let marks = upkeep.opening && upkeep.opening_from.is_none() && upkeep.delivery_depth > 0;
        if marks && events.iter().any(|e| matches!(e.event, E::ProjectLoaded(_))) {
            upkeep.opening_from = upkeep.closed_at.map(|at| (changes, at));
        }
        events
    }

    /// When the outermost delivery ends, the changes that its handlers made
    /// since the `project.loaded` of the project that opened fix that
    /// project (a kind of clip that migrates its clips), and are not an
    /// action of the user: they do not open the gate. That ends the
    /// opening.
    fn delivery_ends(&mut self) {
        let changes = self.doc.changes();
        let upkeep = &mut self.sounds.audio.upkeep;
        upkeep.delivery_depth = upkeep.delivery_depth.saturating_sub(1);
        if upkeep.delivery_depth > 0 {
            return;
        }
        let Some((before, base)) = upkeep.opening_from.take() else {
            return;
        };
        upkeep.opening = false;
        if let Some(at) = upkeep.closed_at.as_mut() {
            *at = (*at).max(base + changes.saturating_sub(before));
        }
        self.open_bakes_after_an_edit();
    }

    /// Open the gate when the user changed the project since it opened.
    pub(super) fn open_bakes_after_an_edit(&mut self) {
        let upkeep = &self.sounds.audio.upkeep;
        if !upkeep.opening && upkeep.closed_at.is_some_and(|at| at != self.doc.changes()) {
            self.open_bakes();
        }
    }

    /// The changes made until now in the turn that opened the project (a
    /// recovered safety copy counts as changed) are part of the opening,
    /// not an action of the user.
    pub(super) fn count_as_opening(&mut self) {
        if self.sounds.audio.upkeep.opening {
            self.sounds.audio.upkeep.closed_at = Some(self.doc.changes());
        }
    }

    /// Open the gate when the user changed the project, then give whether
    /// it lets every bake start: kept over a project put aside and brought
    /// back.
    pub(super) fn settle_gate(&mut self) -> bool {
        self.open_bakes_after_an_edit();
        self.sounds.audio.renders.gate() == Gate::Open
    }

    /// Note the versions of `project` whose kept result was made from the
    /// bytes that a file of `changed` had: they are stale until made again.
    pub(super) fn note_stale(&mut self, project: &Project, changed: &[crate::media::Changed]) {
        let rate = self.engine.handle.sample_rate as u32;
        let bakes = self.sounds.audio.bakes.as_ref();
        for key in wanted(project, rate, &self.sounds.sources) {
            let Some(change) = changed.iter().find(|c| c.path == key.file) else {
                continue;
            };
            let kept = key.with_source(change.was).kept(bakes);
            if kept.is_some_and(|kept| key.freshness(&kept) == Some(Freshness::StaleSources)) {
                self.sounds.audio.upkeep.stale.insert(key);
            }
        }
    }

    /// Let every bake start (`:bakes run`), as the first edit does. Gives
    /// how many the gate held.
    pub(crate) fn bakes_run(&mut self) -> usize {
        let held = self.sounds.audio.renders.summary().held + self.freezes.summary().held;
        self.open_bakes();
        held
    }

    pub(super) fn open_bakes(&mut self) {
        self.sounds.audio.renders.set_gate(Gate::Open);
        self.freezes.set_gate(Gate::Open);
        self.sounds.audio.upkeep.closed_at = None;
        self.sounds.audio.upkeep.opening = false;
        self.sounds.audio.upkeep.opening_from = None;
    }

    /// Forget the bakes that failed: the clips that play them ask for them
    /// again (`:bakes retry`). Gives how many.
    pub(crate) fn bakes_retry(&mut self) -> usize {
        self.sounds.audio.renders.retry()
    }

    /// Each bake that is wanted or kept: what it makes, its state, why it
    /// is wanted, how far it is, and the input key of its job once its file
    /// has a hash. The ones at work first, then the ones that wait, are
    /// held, failed and made; each group by how much it is wanted.
    pub(crate) fn bakes_list(&self) -> Vec<BakeRow> {
        let mut rows: Vec<_> = self.sounds.audio.renders.rows().collect();
        rows.sort_by(|a, b| {
            rank(a.status).cmp(&rank(b.status)).then(b.priority.cmp(&a.priority)).then(a.what.cmp(b.what))
        });
        let freezes = self.freezes.rows();
        freezes.chain(rows.into_iter().map(|row| BakeRow {
                what: row.what.to_owned(),
                state: state_name(row.status),
                why: row.priority.why(),
                progress: row.progress,
                error: row.error.map(str::to_owned),
                key: row.key.job().map(|job| job.input_key().to_string()),
                kept: row.kept,
                stale: row.status != Status::Ready && self.sounds.audio.upkeep.stale.contains(row.key),
            }))
            .collect()
    }

    /// Take in the bakes that ended or started, start those that have
    /// waited long enough, drop those no clip wants any more, and build
    /// again the parts whose clips play one that changed. Called
    /// regularly, from [`idle`](Self::idle). Gives true when a bake or a
    /// tidy ended, or a bake has sound to play: the news that they ring
    /// for.
    pub(super) fn poll_bakes(&mut self) -> bool {
        let decoded = self.poll_decodes();
        self.open_bakes_after_an_edit();
        let renders = &self.sounds.audio.renders;
        self.sounds.audio.upkeep.stale.retain(|key| renders.status(key) != Status::Ready);
        let tidied = self.poll_tidy();
        if self.render_job.is_none() {
            self.sounds.audio.upkeep.exporting.clear();
        }
        let hashed: HashSet<std::path::PathBuf> = self
            .sounds.audio
            .upkeep
            .unhashed
            .extract_if(|file| self.sounds.sources.record(file).is_some())
            .collect();
        let renders = &self.sounds.audio.renders;
        if !renders.busy() && renders.finished.is_empty() && hashed.is_empty() {
            return tidied || decoded;
        }
        let rate = self.engine.handle.sample_rate as u32;
        let wants = self.bake_wants();
        let news = self.sounds.audio.renders.poll(&wants, SETTLE, self.clock.now) || tidied || decoded;
        self.doc.warnings.append(&mut self.sounds.audio.renders.failures);
        self.report_bakes();
        let finished: HashSet<Key> = self.sounds.audio.renders.finished.drain(..).collect();
        if finished.is_empty() && hashed.is_empty() {
            return news;
        }
        if finished.iter().any(|k| self.sounds.audio.renders.status(k) == Status::Ready) {
            self.tidy_bakes();
        }
        let map = self.doc.project.tempo_map().clone();
        let sources = &self.sounds.sources;
        self.engine.mirror.forget(|synced| super::editing::build_again(synced, |c| {
            Key::of(c, rate, &map, sources).is_some_and(|k| finished.contains(&k) || hashed.contains(&k.file))
        }));
        self.doc.dirty = true;
        self.flush();
        news
    }

    /// What the bakes leave for the loop: those on threads and in helpers
    /// are in flight, with a tidy of the cache and the decodes of long
    /// files; those that wait for their settle are due then, and a decode
    /// that waits is due at once.
    pub(super) fn bakes_agenda(&self) -> Agenda {
        let decodes = &self.sounds.audio.decodes;
        let running = self.sounds.audio.renders.summary().running
            + decodes.summary().running
            + usize::from(self.sounds.audio.upkeep.tidying.is_some());
        let next_due = [self.sounds.audio.renders.next_due(SETTLE), decodes.next_due(Duration::ZERO)].into_iter().flatten().min();
        Agenda { in_flight: u32::try_from(running).unwrap_or(u32::MAX), next_due, ..Agenda::default() }
    }

    /// When a decode apart is asked for now, and the rate the engine plays
    /// at: for the waveforms, whose decode makes what plays too.
    pub(super) fn decode_ask(&self) -> Ask {
        Ask { now: self.clock.now, rate: self.engine.handle.sample_rate as u32 }
    }

    /// Take in the decodes of long files that ended, and start those asked
    /// for. The clips that play a file decoded, or that could not be, are
    /// built again: they played silence meanwhile. A clip that took a
    /// length the decode found wrong is corrected at the end of the turn
    /// ([`correct_lengths`](Self::correct_lengths)). Gives true when a
    /// decode ended.
    fn poll_decodes(&mut self) -> bool {
        if self.sounds.audio.decodes.is_empty() {
            return false;
        }
        let files: HashSet<std::path::PathBuf> = self.sounds.audio.poll_decodes(self.clock.now).into_iter().collect();
        self.doc.warnings.append(&mut self.sounds.audio.decodes.failures);
        if files.is_empty() {
            return false;
        }
        self.engine.mirror.forget(|synced| {
            super::editing::build_again(synced, |c| sound_file(c).is_some_and(|f| files.contains(&f)));
            build_frozen_again(synced, |part| crate::freeze::frozen_file(part).is_some_and(|f| files.contains(&f)));
        });
        self.doc.dirty = true;
        self.flush();
        true
    }

    /// Give each clip that plays a file to the end the file was told to
    /// have before its decode ended (`AudioCache::length`) the length that
    /// the decode found: a header that told too much would leave silence at
    /// the clip's end, and one that told too little would cut it. A clip
    /// trimmed or looped since keeps its length. Called when a turn's undo
    /// step is closed; while an undo group or a trial is open, the
    /// correction waits for a later turn, so that it closes no open edit.
    /// The correction joins the current undo step when that step added
    /// every clip it corrects, and is a step of its own, named, when not.
    /// Each file corrected says so.
    pub(super) fn correct_lengths(&mut self) {
        if self.sounds.audio.corrections.is_empty()
            || self.audition.trial.is_some()
            || self.doc.undo.group.is_some()
            || self.doc.undo.touched
        {
            return;
        }
        let corrections = std::mem::take(&mut self.sounds.audio.corrections);
        let fixes = length_fixes(&self.doc.project, &corrections);
        if fixes.is_empty() {
            return;
        }
        let history = &self.doc.undo.history;
        let current = history.current();
        let before = history.get(current).and_then(|state| state.parent).and_then(|parent| history.get(parent));
        let added_here = before.is_some_and(|before| fixes.iter().all(|(id, _)| before.snapshot.clip(*id).is_none()));
        let fixed = self.doc.edit(|p| {
            for (id, length) in &fixes {
                p.clip_mut(*id).context("the clip went away")?.length = *length;
            }
            Ok(())
        });
        if let Err(err) = fixed {
            self.doc.warnings.push(format!("{err:#}"));
            return;
        }
        if !(added_here && self.doc.undo_join(current)) {
            let names: Vec<String> = fixes
                .iter()
                .filter_map(|(id, _)| self.doc.project.clip(*id).map(|c| c.name.clone()))
                .collect();
            self.doc.undo_label(Some(format!("set the length of {} from its decoded file", names.join(", "))));
        }
        for fix in corrections.iter().filter(|c| fixes.iter().any(|(id, _)| plays(&self.doc.project, *id, &c.file))) {
            let name = fix.file.file_name().unwrap_or(fix.file.as_os_str()).to_string_lossy();
            self.doc.warnings.push(format!(
                "{name}: length set from the decoded file (was {}, now {})",
                minutes(fix.told),
                minutes(fix.seconds)
            ));
        }
        self.doc.checkpoint(self.clock.now, crate::history::now());
    }

    /// Wait up to `limit` until each sound file that `project` plays at
    /// `rate` is decoded, or could not be, so that a render plays none of
    /// them as silence. A short file is decoded here. A long file asks
    /// again for its decode at `rate` each time round: a decode of it at
    /// another rate (for the engine, say) runs first.
    #[expect(clippy::disallowed_methods, reason = "a budget of wall time for the decodes of a render")]
    pub(super) fn await_decodes(&mut self, project: &Project, rate: u32, limit: Duration) -> Result<()> {
        let files: HashSet<std::path::PathBuf> = project
            .all_parts()
            .flat_map(|part| part.clips.iter().chain(&part.cues).filter_map(|c| sound_file(c)).chain(crate::freeze::frozen_file(part)))
            .collect();
        let deadline = Instant::now() + limit;
        loop {
            let mut missing = false;
            for file in &files {
                let played = self.sounds.audio.get(file, rate, self.clock.now, &mut self.doc.warnings);
                missing |= played.is_none() && !self.sounds.audio.unreadable(file);
            }
            if !missing {
                return Ok(());
            }
            if Instant::now() > deadline {
                bail!("the long sound files are still being decoded");
            }
            self.poll_decodes();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// Whether each sound that a render of `project` at `rate` plays is
    /// ready, with no wait: each file decoded, and each version of a
    /// stretched or edited clip made. What is missing is asked for: a
    /// decode apart, a hash in the background, a bake. Each rings the loop
    /// when it ends.
    pub(super) fn render_sounds_ready(&mut self, project: &Project, rate: u32) -> bool {
        let files: HashSet<std::path::PathBuf> = project
            .all_parts()
            .flat_map(|part| part.clips.iter().chain(&part.cues).filter_map(|c| sound_file(c)).chain(crate::freeze::frozen_file(part)))
            .collect();
        let mut ready = true;
        for file in &files {
            let played = self.sounds.audio.get(file, rate, self.clock.now, &mut self.doc.warnings);
            ready &= played.is_some() || self.sounds.audio.unreadable(file);
        }
        if !ready {
            return false;
        }
        let keys = wanted(project, rate, &self.sounds.sources);
        let unhashed: Vec<std::path::PathBuf> = keys.iter().filter(|key| key.source.is_none()).map(|key| key.file.clone()).collect();
        if !unhashed.is_empty() {
            self.sounds.sources.notice(unhashed.iter().map(std::path::PathBuf::as_path));
            return false;
        }
        for key in &keys {
            self.sounds.audio.stretched(key, self.clock.now, &mut self.doc.warnings);
        }
        self.sounds.audio.upkeep.exporting.extend(keys.iter().cloned());
        !self.sounds.audio.renders.making(keys.iter())
    }

    /// Wait up to `limit` for every version `project`'s clips play at
    /// `rate`: for rendering, which needs them all. They are made before
    /// the rest, and pinned in the cache while the render runs.
    pub(super) fn await_stretches(
        &mut self,
        project: &Project,
        rate: u32,
        limit: Duration,
    ) -> Result<()> {
        // A render cannot wait for the background hashing: its files are
        // hashed now, so that each stretched clip has a key.
        let files: Vec<std::path::PathBuf> = project
            .all_parts()
            .flat_map(|t| t.clips.iter().chain(&t.cues))
            .filter_map(|c| match c.playable() {
                Some(ClipContent::Audio { file, .. }) => Some(file.clone()),
                _ => None,
            })
            .collect();
        let changed = self.sounds.sources.complete(files.iter().map(std::path::PathBuf::as_path));
        if !changed.is_empty() {
            self.tell_changed(changed);
        }
        let keys = wanted(project, rate, &self.sounds.sources);
        if keys.is_empty() {
            return Ok(());
        }
        for key in &keys {
            self.sounds.audio.stretched(key, self.clock.now, &mut self.doc.warnings);
        }
        self.sounds.audio.upkeep.exporting.extend(keys.iter().cloned());
        // A wait for other threads and processes: a budget of wall time.
        #[expect(clippy::disallowed_methods, reason = "a budget of wall time for the bakes of an export")]
        let deadline = Instant::now() + limit;
        while self.sounds.audio.renders.making(keys.iter()) {
            #[expect(clippy::disallowed_methods, reason = "a budget of wall time for the bakes of an export")]
            let late = Instant::now() > deadline;
            if late {
                bail!("the stretched clips are still being made");
            }
            let wants = self.bake_wants();
            self.sounds.audio.renders.poll(&wants, Duration::ZERO, self.clock.now);
            std::thread::sleep(Duration::from_millis(5));
        }
        self.doc.warnings.append(&mut self.sounds.audio.renders.failures);
        Ok(())
    }

    /// An audio clip's waveform as [`clip_peaks`](Self::clip_peaks) gives
    /// it, before its gain, for `n` equal stretches of the clip's beats
    /// `beats` (from its start): of the version it plays once that is made
    /// (of its file squeezed or spread in time until then), and repeated as
    /// a looped clip repeats. A stretch goes through the tempo map, so the
    /// sound is under the beat it plays on where the tempo changes too.
    /// Kept: a view or an extension can ask for it each frame.
    pub(super) fn playing_peaks(&mut self, clip: &Clip, n: usize, beats: (f64, f64)) -> Result<Arc<Vec<[f32; 3]>>> {
        let Some(ClipContent::Audio { file, offset, .. }) = clip.playable() else {
            return Err(not_audio(clip, "have a waveform"));
        };
        let map = self.doc.project.tempo_map().clone();
        let key = Key::of(clip, self.engine.handle.sample_rate as u32, &map, &self.sounds.sources);
        let source = self.sounds.sources.record(file).map(|r| r.hash);
        let tempo = self.doc.project.tempo_stamp();
        let ask = self.decode_ask();
        let audio = &mut self.sounds.audio;
        let ready = key.as_ref().and_then(|k| audio.renders.ready(k));
        let kept = PlayedKey::of(clip, key.clone(), source, tempo, ready.is_some(), n, beats);
        if let Some(peaks) = audio.played.get(&kept) {
            return Ok(peaks);
        }
        let warp = warp::of(clip, &map).unwrap_or_else(|| warp::Warp::even(1.0));
        let pieces = Played::new(clip, &map, warp.forward(*offset)).pieces(beats, n);
        let found = if let Some(ready) = ready
            && let Some(summary) = ready.summary()
            && let Some(data) = ready.sound()
        {
            let rate = data.sample_rate as f64;
            peaks::peaks_in(data, &summary, pieces.iter().map(|p| (p.span.from * rate, p.span.to * rate)))
        } else {
            let in_file: Vec<Span> = pieces
                .iter()
                .map(|p| {
                    let from = warp.inverse(p.span.from).max(0.0);
                    let width = warp.inverse(p.span.from + p.span.width) - warp.inverse(p.span.from);
                    Span { from, to: warp.inverse(p.span.to).max(from), width }
                })
                .collect();
            let Some(found) = audio.peaks_in(file, source, &in_file, ask)? else {
                return Ok(Arc::new(vec![[0.0; 3]; n]));
            };
            found
        };
        let peaks = Arc::new(merge(n, &pieces, &found));
        audio.played.insert(kept, peaks.clone());
        Ok(peaks)
    }
}

impl PlayedKey {
    /// What the waveform of the audio clip `clip` depends on: its file and
    /// the fields that change what it plays, and not its name or `meta`, so
    /// that the key is cheap to make on each draw.
    fn of(
        clip: &Clip,
        render: Option<Key>,
        source: Option<crate::media::SourceHash>,
        tempo: u64,
        ready: bool,
        n: usize,
        beats: (f64, f64),
    ) -> Self {
        let (file, offset) = match clip.playable() {
            Some(ClipContent::Audio { file, offset, .. }) => (file.clone(), *offset),
            _ => Default::default(),
        };
        Self {
            file,
            source,
            tempo,
            render,
            ready,
            place: [clip.start.to_bits(), clip.length.to_bits(), offset.to_bits()],
            repeat: clip.repeat().map(|(from, length)| (from.to_bits(), length.to_bits())),
            n,
            beats: (beats.0.to_bits(), beats.1.to_bits()),
        }
    }
}

/// Where in time each moment of a clip plays from: in seconds of what it
/// plays (its file, or the version made of it), as the engine plays it.
struct Played<'m> {
    map: &'m paw_types::TempoMap,
    start: f64,
    /// Seconds of the clip.
    length: f64,
    /// Where in what it plays the clip's start is.
    begin: f64,
    /// For a looped clip: seconds into the clip where a repeat starts, and
    /// the seconds of a repeat.
    repeat: Option<(f64, f64)>,
}

/// A stretch of what a clip plays, for point `point` of its waveform.
struct Piece {
    point: usize,
    span: Span,
}

impl<'m> Played<'m> {
    fn new(clip: &Clip, map: &'m paw_types::TempoMap, begin: f64) -> Self {
        let seconds = |beats: f64| map.seconds_between(clip.start, clip.start + beats);
        let repeat = clip.repeat().and_then(|(from, beats)| {
            let period = seconds(beats);
            (period > 1e-9).then(|| (from / beats * period, period))
        });
        Self { map, start: clip.start, length: seconds(clip.length), begin, repeat }
    }

    /// Seconds from the clip's start to beat `beat` of it.
    fn at(&self, beat: f64) -> f64 {
        self.map.seconds_between(self.start, self.start + beat)
    }

    /// What `n` equal stretches of the beats `from..to` of the clip play:
    /// none for a stretch outside the clip, two for one across the end of a
    /// repeat.
    fn pieces(&self, (from, to): (f64, f64), n: usize) -> Vec<Piece> {
        let mut out = Vec::with_capacity(n);
        for (point, (a, b)) in peaks::even(from, to, n).enumerate() {
            let width = self.at(b) - self.at(a);
            let mut push = |from: f64, to: f64| out.push(Piece { point, span: Span { from, to, width } });
            let (s0, s1) = (self.at(a).max(0.0), self.at(b).min(self.length));
            if s1 <= s0 {
                continue;
            }
            let Some((lead, period)) = self.repeat else {
                push(self.begin + s0, self.begin + s1);
                continue;
            };
            let base = self.begin + lead;
            if s1 - s0 >= period {
                push(base, base + period);
                continue;
            }
            let into = (s0 - lead).rem_euclid(period);
            let u0 = if into < period { into } else { 0.0 };
            let u1 = u0 + (s1 - s0);
            if u1 <= period {
                push(base + u0, base + u1);
            } else {
                push(base + u0, base + period);
                push(base, base + u1 - period);
            }
        }
        out
    }
}

/// The waveform of `n` points from the peaks `found` of each piece: a
/// point of two pieces has the range of both and their mean loudness, and a
/// point of none is silent.
fn merge(n: usize, pieces: &[Piece], found: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; n];
    let mut seconds = vec![0.0f64; n];
    for (piece, peak) in pieces.iter().zip(found) {
        let (point, length) = (piece.point, piece.span.to - piece.span.from);
        let squares = |rms: f32, seconds: f64| f64::from(rms) * f64::from(rms) * seconds;
        let total = seconds[point] + length;
        let p = &mut out[point];
        if seconds[point] == 0.0 {
            *p = *peak;
        } else if total > 0.0 {
            let mean = (squares(p[2], seconds[point]) + squares(peak[2], length)) / total;
            *p = [p[0].min(peak[0]), p[1].max(peak[1]), mean.sqrt() as f32];
        }
        seconds[point] = total;
    }
    out
}

/// The sound file that `clip` plays.
fn sound_file(clip: &Clip) -> Option<std::path::PathBuf> {
    match clip.playable() {
        Some(ClipContent::Audio { file, .. }) => Some(file.clone()),
        _ => None,
    }
}

/// The clips of `project` that play a file to the end told of it in one of
/// `corrections`, with the length in beats that they take to play it to
/// the end its decode found.
pub(super) fn length_fixes(project: &Project, corrections: &[crate::sync::Correction]) -> Vec<(Id, f64)> {
    let map = project.tempo_map();
    project
        .all_parts()
        .flat_map(|part| part.clips.iter().chain(&part.cues))
        .filter_map(|clip| {
            let ClipContent::Audio { file, .. } = &clip.content else { return None };
            let fix = corrections.iter().find(|c| c.file == *file)?;
            let told = super::clips::beats_to_end(clip, map, fix.told)?;
            if (clip.length - told).abs() >= 1e-6 {
                return None;
            }
            Some((clip.id, super::clips::beats_to_end(clip, map, fix.seconds)?))
        })
        .collect()
}

/// Whether the clip `id` of `project` plays the sound file `file`.
fn plays(project: &Project, id: Id, file: &std::path::Path) -> bool {
    project.clip(id).is_some_and(|clip| matches!(&clip.content, ClipContent::Audio { file: f, .. } if f == file))
}

/// Seconds as minutes and seconds to a tenth: `2:10.0`.
fn minutes(seconds: f64) -> String {
    let tenths = (seconds.max(0.0) * 10.0).round();
    let minutes = (tenths / 600.0).floor();
    format!("{minutes}:{:04.1}", (tenths - minutes * 600.0) / 10.0)
}

/// Make the engine build again each part of `synced` that `frozen` takes,
/// as `editing::build_again` does a clip: a frozen part plays its file in
/// place of its clips, and is built again when one of them differs.
fn build_frozen_again(synced: &mut Project, frozen: impl Fn(&crate::model::Part) -> bool) {
    for part in std::iter::once(&mut synced.master).chain(synced.parts.iter_mut()) {
        if frozen(part) {
            let part = Arc::make_mut(part);
            for clip in part.clips.iter_mut().chain(part.cues.iter_mut()) {
                *clip = Arc::new((**clip).clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::{BackendChoice, BackendOptions};
    use paw_types::TempoMap;

    use super::*;
    use crate::doorbell::Waiter;
    use crate::session::document::{ClipOpts, PartOpts};

    /// A session on the null backend whose bakes ring `waiter`, and that
    /// decodes apart each sound file, however short.
    fn decoding_apart(waiter: &Waiter) -> Session {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        let mut session = Session::new(&backend, Registry::with_builtins()).unwrap();
        session.set_doorbell(waiter.doorbell().clone());
        session.sounds.audio.decode_apart_past(0.0);
        session
    }

    /// A clip of the sound file `file` at the start of a new part, as one
    /// undo step.
    fn clip_of(session: &mut Session, file: &std::path::Path) -> Id {
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        let clip = session.clip_add(part, ClipOpts { file: Some(file.to_path_buf()), ..ClipOpts::default() }).unwrap();
        session.checkpoint();
        session.flush();
        clip
    }

    #[test]
    fn a_render_at_another_rate_than_the_engine_s_waits_for_the_decode_at_its_own() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("half.wav");
        let mut w = paw_engine::wav::Writer::create(&wav, 44_100, paw_engine::wav::WavFormat::Int16).unwrap();
        for _ in 0..44_100 {
            w.write(0.5).unwrap();
        }
        w.finish().unwrap();
        let waiter = Waiter::new().unwrap();
        let mut session = decoding_apart(&waiter);
        clip_of(&mut session, &wav);
        let engine = session.engine.handle.sample_rate as u32;
        let rate = if engine == 22_050 { 32_000 } else { 22_050 };
        let project = session.doc.project.clone();
        session.await_decodes(&project, rate, Duration::from_secs(600)).unwrap();
        let played = session.sounds.audio.get(&wav, rate, session.clock.now, &mut Vec::new()).expect("decoded at the render's rate");
        assert_eq!(played.sample_rate, rate);
    }

    #[test]
    fn a_clip_of_a_file_with_no_length_in_its_header_takes_the_decoded_length_in_the_undo_step_that_added_it() {
        let dir = tempfile::tempdir().unwrap();
        let (mut session, waiter, mp3) = with_an_mp3_with_no_length(dir.path());
        let id = clip_of(&mut session, &mp3);
        let guessed = session.doc.project.clip(id).unwrap().length;
        let step = session.doc.undo.history.current();
        end_the_decode(&mut session, &waiter);
        session.checkpoint();
        let length = session.doc.project.clip(id).unwrap().length;
        assert!(length < guessed, "the guess was too long");
        assert!((length - decoded_beats(&mut session, id, &mp3)).abs() < 1e-9, "the decoded length");
        assert_eq!(session.doc.undo.history.current(), step, "no undo step of its own");
        let said = session.doc.warnings.last().cloned().unwrap_or_default();
        assert!(said.starts_with("stream.mp3: length set from the decoded file (was 0:01.0, now 0:00."), "{said}");
        assert!(session.undo());
        assert!(session.doc.project.clip(id).is_none(), "one undo takes the clip away");
    }

    #[test]
    fn a_correction_after_another_edit_is_a_named_step_that_undoes_alone() {
        let dir = tempfile::tempdir().unwrap();
        let (mut session, waiter, mp3) = with_an_mp3_with_no_length(dir.path());
        let id = clip_of(&mut session, &mp3);
        let guessed = session.doc.project.clip(id).unwrap().length;
        let other = session.doc.part_add(PartOpts::default()).unwrap();
        session.checkpoint();
        let edited = session.doc.undo.history.current();
        end_the_decode(&mut session, &waiter);
        session.checkpoint();
        let step = session.doc.undo.history.current();
        assert_ne!(step, edited, "a step of its own");
        let label = session.doc.undo.history.get(step).unwrap().label.clone().unwrap_or_default();
        assert!(label.starts_with("set the length of ") && label.ends_with(" from its decoded file"), "{label}");
        let decoded = decoded_beats(&mut session, id, &mp3);
        session.doc.part_add(PartOpts::default()).unwrap();
        session.checkpoint();
        assert!(session.undo());
        assert!((session.doc.project.clip(id).unwrap().length - decoded).abs() < 1e-9, "an edit after it undoes and the length stays");
        assert!(session.undo());
        assert!((session.doc.project.clip(id).unwrap().length - guessed).abs() < 1e-9, "the correction undoes alone");
        assert!(session.doc.project.part(other).is_some(), "and leaves the other edit");
    }

    #[test]
    fn a_correction_waits_while_an_undo_group_is_open_and_closes_none_of_it() {
        let dir = tempfile::tempdir().unwrap();
        let (mut session, waiter, mp3) = with_an_mp3_with_no_length(dir.path());
        let id = clip_of(&mut session, &mp3);
        let guessed = session.doc.project.clip(id).unwrap().length;
        let group = session.doc.undo_group_open().unwrap();
        session.doc.part_add(PartOpts::default()).unwrap();
        session.checkpoint();
        end_the_decode(&mut session, &waiter);
        session.checkpoint();
        assert!(session.doc.undo.group.is_some(), "the group stays open");
        assert!((session.doc.project.clip(id).unwrap().length - guessed).abs() < 1e-9, "the correction waits");
        session.doc.undo_group_close(group);
        session.checkpoint();
        assert!((session.doc.project.clip(id).unwrap().length - decoded_beats(&mut session, id, &mp3)).abs() < 1e-9, "then it is made");
    }

    /// A session that decodes apart, and an MP3 file in `dir` whose header
    /// gives no length.
    fn with_an_mp3_with_no_length(dir: &std::path::Path) -> (Session, Waiter, std::path::PathBuf) {
        let mp3 = dir.join("stream.mp3");
        crate::sync::an_mp3_with_no_length(&mp3);
        let waiter = Waiter::new().unwrap();
        (decoding_apart(&waiter), waiter, mp3)
    }

    /// Start the decode that `session` asked for, wait for its end, and
    /// take it in.
    fn end_the_decode(session: &mut Session, waiter: &Waiter) {
        session.poll_bakes();
        assert!(session.sounds.audio.decodes.making_any(|_| true), "a decode runs, whose end rings");
        waiter.wait(None).unwrap();
        session.poll_bakes();
    }

    /// The beats that the clip `id` takes to play `file` to its decoded end.
    fn decoded_beats(session: &mut Session, id: Id, file: &std::path::Path) -> f64 {
        let seconds = session.sounds.audio.length(file).unwrap();
        let map = session.doc.project.tempo_map().clone();
        super::super::clips::beats_to_end(session.doc.project.clip(id).unwrap(), &map, seconds).unwrap()
    }

    fn clip(fields: serde_json::Value) -> Clip {
        let mut clip = serde_json::json!({
            "id": 1, "name": "c", "start": 0.0, "length": 4.0, "muted": false,
            "content": { "kind": "audio", "file": "/x.wav", "offset": 0.0, "gain": 0.0 },
        });
        clip.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        serde_json::from_value(clip).unwrap()
    }

    fn spans(pieces: &[Piece]) -> Vec<(usize, f64, f64)> {
        pieces.iter().map(|p| (p.point, p.span.from, p.span.to)).collect()
    }

    #[test]
    fn a_point_across_the_end_of_a_repeat_plays_both_ends_of_it() {
        let map = TempoMap::constant(120.0, 4, 4);
        let looped = clip(serde_json::json!({ "loop": true, "loop_start": 1.0, "loop_length": 2.0 }));
        let played = Played::new(&looped, &map, 0.0);
        assert_eq!(
            spans(&played.pieces((0.5, 1.5), 1)),
            [(0, 1.25, 1.5), (0, 0.5, 0.75)],
            "the repeat, a second from half a second into the file, starts at its middle and again at beat 1"
        );
        assert_eq!(spans(&played.pieces((0.0, 4.0), 1)), [(0, 0.5, 1.5)], "a point wider than a repeat plays all of it");
    }

    #[test]
    fn a_point_that_starts_a_hair_before_a_repeat_starts_it_and_reads_no_further() {
        let map = TempoMap::constant(120.0, 4, 4);
        let lead = 0.3f64.next_up();
        let played = Played { map: &map, start: 0.0, length: 4.0, begin: 0.0, repeat: Some((lead, 1.0)) };
        let pieces = played.pieces((0.6, 0.8), 1);
        assert_eq!(pieces.len(), 1, "one piece: {:?}", spans(&pieces));
        let p = &pieces[0].span;
        assert_eq!(p.from, lead, "from the start of the repeat");
        assert!(p.to > p.from && p.to <= lead + 1.0, "inside the repeat: {p:?}");
    }

    #[test]
    fn a_kept_waveform_outlives_a_change_of_meta_but_not_of_offset() {
        let key = |clip: &Clip| PlayedKey::of(clip, None, None, 7, false, 100, (0.0, 4.0));
        let before = clip(serde_json::json!({}));
        let tagged = clip(serde_json::json!({ "name": "other", "meta": { "notes": "x".repeat(10_000) } }));
        let moved = clip(serde_json::json!({
            "content": { "kind": "audio", "file": "/x.wav", "offset": 0.25, "gain": 0.0 },
        }));
        assert!(key(&before) == key(&tagged), "a new name or meta keeps the waveform");
        assert!(key(&before) != key(&moved), "a new offset draws it again");
    }
}
