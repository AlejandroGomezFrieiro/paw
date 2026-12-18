//! Stretched, warped, shifted and looped clips: the fields that set them,
//! the versions of files made for them (`stretched.rs`) put in place as
//! they are started, the decodes of long files, and their waveforms. The
//! warp markers are in `clips/warp.rs`.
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
#![cfg_attr(test, expect(clippy::float_cmp, reason = "debt: pay down"))]

use crate::session::deadline::Deadline;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};

use crate::document::{ClipChange, check_pitch, check_ratio, check_tempo, check_warp};
use super::{Change as _, ClipKind, Session};
use crate::model::{Clip, ClipContent, Id, Project, Timebase};
use crate::peaks::{self, Span};
use crate::sync::{Ask, PlayedKey};
use crate::bake::Freshness;
use crate::bake::scheduler::{Busy, Gate, Priority, Status};
use crate::clock::Agenda;
use crate::doorbell::Woken;
use crate::jobs::Handle;
use crate::events::{BakeProgress, KernelEvent as E};
use crate::stretched::{Key, SETTLE};
use crate::warp;

mod bakes;
mod waveform;

pub(crate) use bakes::{BakeRow, state_name};
use bakes::{rank, wanted};
use waveform::{Played, merge};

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

impl Session {
    /// Make a change of how clip `id` plays ([`ClipChange::is_playing`]).
    pub(super) fn set_playing(&mut self, id: Id, change: ClipChange) -> Result<()> {
        let clip = self.doc.project.need_clip(id)?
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
                        let Some(beats) = natural.filter(|l| *l >= crate::model::MIN_LOOP_LENGTH) else {
                            bail!("the clip has nothing to repeat");
                        };
                        c.loop_length = Some(beats);
                    }
                    c.looped = on;
                }
                ClipChange::LoopLength(beats) => {
                    c.loop_length = finite(beats)?.map(crate::model::check_loop_length).transpose()?;
                }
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
        let tidy = self.jobs().submit(Woken::BAKES, "tidy", move || store.tidy(&pins));
        self.sounds.audio.upkeep.tidying = tidy
            .map_err(|err| self.doc.warnings.push(format!("the bake cache is not tidied: {err:#}")))
            .ok();
    }

    /// Take in a tidy that ended: when the pinned bakes alone are over
    /// the cache's limit, say so, once. Gives true when one ended.
    fn poll_tidy(&mut self) -> bool {
        let Some(tidied) = self.sounds.audio.upkeep.tidying.as_ref().and_then(Handle::take) else {
            return false;
        };
        self.sounds.audio.upkeep.tidying = None;
        let Ok(tidied) = tidied else {
            return true;
        };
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
        self.engine.mirror.resend_clips(|c| {
            Key::of(c, rate, &map, sources).is_some_and(|k| finished.contains(&k) || hashed.contains(&k.file))
        });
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
        self.engine.mirror.resend_clips(|c| sound_file(c).is_some_and(|f| files.contains(&f)));
        self.engine.mirror.resend_frozen(|part| crate::model::freeze::frozen_file(part).is_some_and(|f| files.contains(&f)));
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
            || self.audition.in_trial()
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
        self.doc.checkpoint(self.clock.now, crate::clock::unix_seconds());
    }

    /// Wait up to `limit` until each sound file that `project` plays at
    /// `rate` is decoded, or could not be, so that a render plays none of
    /// them as silence. A short file is decoded here. A long file asks
    /// again for its decode at `rate` after each end of a decode: a decode
    /// of it at another rate (for the engine, say) runs first. The wait is
    /// for the end of a decode, not a sleep.
    pub(super) fn await_decodes(&mut self, project: &Project, rate: u32, limit: Duration) -> Result<()> {
        let files = sound_files(project, |_| true);
        let deadline = Deadline::after(limit);
        loop {
            let mut missing = false;
            for file in &files {
                let played = self.sounds.audio.get(file, rate, self.clock.now, &mut self.doc.warnings);
                missing |= played.is_none() && !self.sounds.audio.unreadable(file);
            }
            if !missing {
                return Ok(());
            }
            if self.poll_decodes() {
                continue;
            }
            if !deadline.left().is_some_and(|left| self.sounds.audio.decodes.wait_for_an_end(Some(left))) {
                bail!("the long sound files are still being decoded");
            }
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
            .flat_map(|part| part.clips.iter().chain(&part.cues).filter_map(|c| sound_file(c)).chain(crate::model::freeze::frozen_file(part)))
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
        let deadline = Deadline::after(limit);
        loop {
            let wants = self.bake_wants();
            self.sounds.audio.renders.poll(&wants, Duration::ZERO, self.clock.now);
            if !self.sounds.audio.renders.making(keys.iter()) {
                break;
            }
            if !deadline.left().is_some_and(|left| self.sounds.audio.renders.wait_for_an_end(Some(left))) {
                bail!("the stretched clips are still being made");
            }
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
            let Some(drawn) = audio.peaks_in(file, source, &in_file, ask)? else {
                return Ok(Arc::new(vec![[0.0; 3]; n]));
            };
            if !drawn.exact {
                return Ok(Arc::new(merge(n, &pieces, &drawn.peaks)));
            }
            drawn.peaks
        };
        let peaks = Arc::new(merge(n, &pieces, &found));
        audio.played.insert(kept, peaks.clone());
        Ok(peaks)
    }
}

/// The sound file that `clip` plays.
/// The sound files that `project` plays: those of its clips for which
/// `plays` holds, of its cues, and of its frozen parts.
pub(super) fn sound_files(project: &Project, plays: impl Fn(&Clip) -> bool) -> HashSet<std::path::PathBuf> {
    project
        .all_parts()
        .flat_map(|part| {
            let clips = part.clips.iter().filter(|c| plays(c)).chain(&part.cues);
            clips.filter_map(|c| sound_file(c)).chain(crate::model::freeze::frozen_file(part))
        })
        .collect()
}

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

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;

    use super::*;
    use crate::doorbell::Waiter;
    use crate::document::{ClipOpts, PartOpts};

    /// A session on the null backend whose bakes ring `waiter`, and that
    /// decodes apart each sound file, however short.
    fn decoding_apart(waiter: &Waiter) -> Session {
        let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
        session.set_doorbell(waiter.doorbell().clone(), crate::jobs::Mode::Threads);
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
}
