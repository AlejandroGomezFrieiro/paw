//! Writing automation by moving things while the song plays.
//!
//! Each part has a mode (`Part::automation`). In `touch`, `latch` and
//! `write`, and on every part while the transport's `write` switch is on
//! (which latches), a fader, pan or parameter that is moved (from a script,
//! a frontend, a controller, or a plugin's own window) is held: every turn
//! its value is written into its lane at the playhead, over whatever the
//! lane held there.
//!
//! - `latch` holds from the first move until playback stops.
//! - `touch` holds while the control is held ([`Session::automation_hold`])
//!   or rides while changes come, until none came for the ride
//!   (`paw.opt.touch_ride`), then lets the lane take over again: the lane is
//!   joined back to what it held before.
//! - `write` holds everything the part's lanes move from where playback
//!   began, moved or not.
//!
//! The stop writes what is held up to where the song stops, so a move in
//! the turn of the stop is in its lane too, in the undo step of its pass.
//!
//! A pass of a control ends when its ride ends, or when the song stops.
//! The control then gets back the value that it had before the pass, in the
//! undo step of the pass: the lane holds the pass, not the control. The end
//! of a pass is the event `automation.pass`.

use std::time::Duration;

use crate::clock::ScheduleTime;
use crate::history::StateId;

use anyhow::Result;
use paw_types::automation::value_at;

use super::{LaneKind, LaneOpts, PartPatch, Session, TakeClip};
use crate::events::{AutomationPass, KernelEvent as E, Nothing};
use crate::model::graph::Body;
use crate::model::nest::Place;
use crate::model::{AutoMode, Id, Project, SendParam, Target};

/// Whether moving a fader or a parameter while playing writes automation,
/// and the values being written.
pub(super) struct Writing {
    /// The transport's `write` switch: every part latches.
    pub on: bool,
    /// How long a control in touch mode rides after its last change, unless
    /// something holds it. Set from `paw.opt.touch_ride`.
    pub ride: Duration,
    pub latched: Vec<Latch>,
    /// The writes of one pass of the song are one undo step: the state that
    /// the first write made, once a later turn knows it, and whether the
    /// pass wrote yet.
    pass: Option<StateId>,
    wrote: bool,
    /// The step of this turn's writes is open: see [`Session::open_write_step`].
    opened: bool,
    /// The song stops in this turn: each pass ends.
    stopping: bool,
}

impl Default for Writing {
    fn default() -> Self {
        Self {
            on: false,
            ride: DEFAULT_RIDE,
            latched: Vec::new(),
            pass: None,
            wrote: false,
            opened: false,
            stopping: false,
        }
    }
}

/// A value being written into a lane as the song plays.
pub(super) struct Latch {
    part: Id,
    target: Target,
    value: f64,
    /// What it was before it was first moved, for the start of a new lane.
    before: f64,
    /// Where and what was last written.
    last: Option<(f64, f64)>,
    /// The last point written only marks how far a run of one value has got,
    /// and moves on with the playhead.
    moving: bool,
    /// When it was last moved, and whether something still holds it.
    touched: ScheduleTime,
    held: bool,
    /// Let go by hand: it stops at the next turn, however lately it moved.
    let_go: bool,
    /// The lane's points before anything was written, to join back to.
    original: Option<Vec<(f64, f64)>>,
    /// The beat of the first point that the pass wrote, and the count of
    /// the points that it wrote.
    first: Option<f64>,
    points: u32,
    /// Where the part is in the song: the block that plays it at the start
    /// of the pass, or else the next one. None when no block comes.
    place: Option<Place>,
    /// Where the song was at the last turn.
    seen: f64,
}

impl Latch {
    /// The beat of the part to write at when the song is at `now`. None
    /// while the block of the pass does not play.
    fn writes_at(&self, now: f64) -> Option<f64> {
        let place = self.place.as_ref()?;
        (now >= place.from && now < place.to).then(|| place.beat(now))
    }

    /// The end of the block of the pass and the last value written in it,
    /// when the song at `now` is past that end: the value that the block
    /// ends with, whatever moved since.
    fn ends_at(&self, now: f64) -> Option<(f64, f64)> {
        let place = self.place.as_ref().filter(|place| now >= place.to)?;
        self.last.map(|(_, value)| (place.beat(place.to), value))
    }

    /// Go to the next block that plays the part, for a pass that wrote
    /// nothing yet: the song jumped back, or the block ended.
    fn follow(&mut self, project: &Project, now: f64, through: &[Id]) {
        let ended = self.place.as_ref().is_some_and(|place| now >= place.to);
        if self.last.is_none() && (now < self.seen || ended) {
            self.place = Place::next(project, self.part, now, through);
        }
        self.seen = now;
    }
}

/// The shortest step between two points written while a value is held, in beats.
const STEP: f64 = 1.0 / 16.0;

/// How long after its last change a control in touch mode rides, when
/// `paw.opt.touch_ride` does not say.
pub(super) const DEFAULT_RIDE: Duration = Duration::from_secs(2);

/// Beats over which a lane goes back to what it held when a control is let go.
const RETURN: f64 = 1.0 / 8.0;

impl Session {
    /// How moves on a part are treated right now.
    pub(super) fn auto_mode(&self, part: Id) -> AutoMode {
        let mode = self
            .doc.project
            .part(part)
            .map_or(AutoMode::Read, |t| t.automation());
        // The transport's switch latches every part that does not write
        // in a way of its own.
        if self.writing.on && !mode.writes() {
            return AutoMode::Latch;
        }
        mode
    }

    /// Note that something was moved from `before` to `value`.
    pub(super) fn touch(&mut self, part: Id, target: Target, before: f64, value: f64) {
        if !self.play.playing || !self.auto_mode(part).writes() {
            return;
        }
        match self
            .writing
            .latched
            .iter_mut()
            .find(|l| l.part == part && l.target == target)
        {
            Some(latch) => {
                latch.value = value;
                latch.touched = self.clock.now;
                latch.let_go = false;
            }
            None => {
                let seen = self.position();
                let place = Place::next(&self.doc.project, part, seen, self.through());
                self.writing.latched.push(Latch {
                    part,
                    target,
                    value,
                    before,
                    last: None,
                    moving: false,
                    touched: self.clock.now,
                    held: false,
                    let_go: false,
                    original: None,
                    first: None,
                    points: 0,
                    place,
                    seen,
                });
            }
        }
    }

    /// Where `part` is in the song at the beat `at`: while a take records,
    /// through the blocks that the take records through, and else through
    /// the block that plays the part there.
    pub(crate) fn place_of(&self, part: Id, at: f64) -> Place {
        Place::of(&self.doc.project, part, at, self.through())
    }

    /// The blocks that the take which records now was started through.
    fn through(&self) -> &[Id] {
        if self.rec.is_recording() { self.rec.through() } else { &[] }
    }

    /// The value that the lane `id` gives at the playhead.
    pub(crate) fn lane_value_now(&self, id: Id) -> Result<Option<f64>> {
        let at = self.position();
        self.doc.lane_value_at(id, self.place_of(self.doc.lane_part(id)?, at).beat(at))
    }

    /// What the last take was for its clip `id`, or None for another clip.
    pub(crate) fn take_clip(&self, id: Id) -> Option<TakeClip> {
        self.rec.clip(id).cloned()
    }

    /// The beat of the song at which the last take played the beat `beat`
    /// of the part of its clip `id`.
    pub(crate) fn take_beat(&self, id: Id, beat: f64) -> Option<f64> {
        self.rec.played_at(id, beat)
    }

    /// Take the blocks `through` for the takes of the next record.
    pub(crate) fn record_through(&mut self, through: Vec<Id>) {
        if !self.rec.is_recording() {
            self.rec.enter(through);
        }
    }

    /// Say that a control is being held (a fader under the pointer), or has
    /// been let go. In touch mode it writes for as long as it is held, moved
    /// or not, and stops when it is let go.
    pub(crate) fn automation_hold(&mut self, part: Id, target: Target, on: bool) {
        if on {
            let Some(value) = self.target_value(part, &target) else {
                return;
            };
            self.touch(part, target.clone(), value, value);
        }
        if let Some(latch) = self
            .writing
            .latched
            .iter_mut()
            .find(|l| l.part == part && l.target == target)
        {
            latch.held = on;
            if !on {
                // Let go: as if its moment had passed.
                latch.held = false;
                latch.let_go = true;
            }
        }
    }

    /// [`automation_hold`](Self::automation_hold) with the control named
    /// as a lane's target is: "volume", "pan", or "param" with its device
    /// and parameter.
    pub(crate) fn automation_hold_named(
        &mut self,
        part: Id,
        target: &str,
        device: Option<Id>,
        param: Option<String>,
        on: bool,
    ) -> Result<()> {
        let target = match (target, device, param) {
            ("volume", _, _) => Target::Volume,
            ("pan", _, _) => Target::Pan,
            ("mute", _, _) => Target::Mute,
            ("param", Some(device), Some(param)) => Target::Param { device, param },
            ("param", _, _) => anyhow::bail!("a parameter is named by its device and its key"),
            (other, _, _) => anyhow::bail!("`{other}` is not something automation moves"),
        };
        if self.doc.project.part(part).is_none() {
            anyhow::bail!("no part {part}");
        }
        self.automation_hold(part, target, on);
        Ok(())
    }

    /// The value that a lane of `part` gives `target` at the playhead, when
    /// a lane drives it: the lane is on, has points, and the automation of
    /// the part is not off.
    pub(crate) fn lane_value(&self, part: &crate::model::Part, target: &Target) -> Option<f64> {
        if part.automation() == AutoMode::Off {
            return None;
        }
        let lane = part.curve_for(target).filter(|lane| lane.enabled)?;
        let at = self.position();
        value_at(&lane.points, self.place_of(part.id(), at).beat(at))
    }

    /// What a fader, pan or parameter is set to in the project.
    fn target_value(&self, part: Id, target: &Target) -> Option<f64> {
        let t = self.doc.project.part(part)?;
        match target {
            Target::Volume => Some(t.volume()),
            Target::Pan => Some(t.pan()),
            Target::Mute => Some(f64::from(u8::from(t.is_muted()))),
            Target::Param { device, param } => {
                self.doc.project.device(*device)?.params.get(param).copied()
            }
            Target::State { .. } => None,
            Target::Macro { node } => t.chain().map(|c| &**c)?.find_macro((*node).into()).map(|m| m.value),
            Target::Send { node, param } => {
                let found = t.graph.nodes.get(node)?;
                match (&found.body, param) {
                    (Body::Send(send), SendParam::Level) => Some(send.level_db),
                    (Body::Send(_), SendParam::Mute) => Some(f64::from(u8::from(found.mute))),
                    _ => None,
                }
            }
        }
    }

    /// In write mode everything a part's lanes move is held from the start.
    fn hold_written_parts(&mut self) {
        let mut wanted = Vec::new();
        for part in self.doc.project.all_parts() {
            if part.automation() != AutoMode::Write {
                continue;
            }
            for (_, target) in part.targeted_lanes() {
                let known = self.writing.latched.iter().any(|l| l.part == part.id() && l.target == target);
                if !known && let Some(value) = self.target_value(part.id(), &target) {
                    wanted.push((part.id(), target, value));
                }
            }
        }
        for (part, target, value) in wanted {
            self.touch(part, target, value, value);
        }
    }

    /// Write what is being held into its lanes at the playhead. Called once a turn.
    pub(crate) fn write_automation(&mut self) {
        if !self.play.playing {
            self.writing.latched.clear();
            self.writing.pass = None;
            self.writing.wrote = false;
            return;
        }
        self.hold_written_parts();
        if self.writing.latched.is_empty() {
            return;
        }
        self.writing.opened = false;
        let edits = self.doc.undo.edits;
        let now = self.position();
        let mut latched = std::mem::take(&mut self.writing.latched);
        latched.retain_mut(|latch| {
            let mode = self.auto_mode(latch.part);
            if !mode.writes() {
                return false;
            }
            let rode = self.clock.now - latch.touched >= self.writing.ride;
            let let_go = mode == AutoMode::Touch && !latch.held && (latch.let_go || rode);
            let ends = let_go || self.writing.stopping;
            let through = if self.rec.is_recording() { self.rec.through() } else { &[] };
            latch.follow(&self.doc.project, now, through);
            let written = match (latch.writes_at(now), latch.ends_at(now)) {
                (Some(at), _) => self.write_or_release(latch, at, let_go),
                (None, Some((end, value))) => {
                    let ridden = std::mem::replace(&mut latch.value, value);
                    let written = self.write_or_release(latch, end, let_go);
                    latch.value = ridden;
                    written
                }
                (None, None) => Ok(()),
            };
            let ended = if ends { self.end_pass(latch, mode) } else { Ok(()) };
            for err in [written.err(), ended.err()].into_iter().flatten() {
                self.doc.warnings
                    .push(format!("could not write automation: {err:#}"));
            }
            !ends
        });
        // Whatever was moved while these were written is held too.
        latched.append(&mut self.writing.latched);
        self.writing.latched = latched;
        self.writing.wrote |= self.doc.undo.edits != edits;
    }

    /// Write the value of `latch` at the beat `at` of its part, and with
    /// `let_go` join the lane back to what it held.
    fn write_or_release(&mut self, latch: &mut Latch, at: f64, let_go: bool) -> Result<()> {
        if let_go { self.release_latch(latch, at) } else { self.write_latch(latch, at) }
    }

    /// Write what is held up to where the song stops, before it stops:
    /// a move in the turn of the stop, or in a turn of keys typed ahead
    /// with the stop, is in the lane and not only on the control. In touch
    /// mode each control is let go there, as if its moment had passed.
    pub(super) fn write_automation_at_stop(&mut self) {
        for latch in &mut self.writing.latched {
            latch.let_go = true;
        }
        self.writing.stopping = true;
        self.write_automation();
        self.writing.stopping = false;
    }

    /// The pass of `latch` ended: the control gets back its value from
    /// before the pass, the undo step of the pass is named, and the event
    /// `automation.pass` tells what the pass wrote.
    fn end_pass(&mut self, latch: &Latch, mode: AutoMode) -> Result<()> {
        let mode = match mode {
            AutoMode::Touch => "touch",
            AutoMode::Latch => "latch",
            AutoMode::Write => "write",
            AutoMode::Read | AutoMode::Off => "read",
        }
        .to_owned();
        let Some(from) = latch.first else {
            self.warn_no_block(latch, &mode);
            return Ok(());
        };
        self.open_write_step();
        self.restore_base(latch)?;
        let Some(part) = self.doc.project.part(latch.part) else {
            return Ok(());
        };
        let control = match &latch.target {
            Target::Volume => "volume".to_owned(),
            Target::Pan => "pan".to_owned(),
            Target::Mute => "mute".to_owned(),
            other => part.curve_for(other).map_or_else(|| "a control".to_owned(), |lane| lane.name.clone()),
        };
        let label = format!("{mode} pass on {}: {control}", part.name);
        match self.writing.pass {
            Some(state) => {
                self.doc.undo.history.set_label(state, Some(label));
            }
            None => self.doc.undo_label(Some(label)),
        }
        let to = latch.last.map_or(from, |(at, _)| at);
        self.doc.emit(E::AutomationPass(AutomationPass { part: latch.part, control, mode, from, to, points: latch.points, path: latch.place.as_ref().map(|place| place.path.clone()).unwrap_or_default() }));
        Ok(())
    }

    /// Say for a part of a subproject that a pass on it wrote nothing,
    /// because the song played no block of the subproject in it. The event
    /// makes the runtime show the message now: nothing else changed.
    fn warn_no_block(&mut self, latch: &Latch, mode: &str) {
        let Some(part) = self.doc.project.part(latch.part) else { return };
        let Some(nest) = part.nest.and_then(|nest| self.doc.project.nest(nest)) else { return };
        let nearest = Place::of(&self.doc.project, latch.part, latch.seen, &[]);
        let ended = latch.place.is_none() && !nearest.path.is_empty() && latch.seen >= nearest.to;
        let why = if ended {
            format!("the block of {} has ended", nest.name)
        } else {
            format!("the song played no block of {} in it", nest.name)
        };
        let said = format!("the {mode} pass on {} wrote nothing: {why}", part.name);
        self.doc.warnings.push(said);
        self.doc.emit(E::Changed(Nothing {}));
    }

    /// Give the control of `latch` back the value it had before the pass,
    /// with no touch: the stop and the end of a ride do not start a pass.
    fn restore_base(&mut self, latch: &Latch) -> Result<()> {
        if self.target_value(latch.part, &latch.target) == Some(latch.before) {
            return Ok(());
        }
        let patch = match &latch.target {
            Target::Volume => serde_json::json!({ "volume": latch.before }),
            Target::Pan => serde_json::json!({ "pan": latch.before }),
            Target::Mute => serde_json::json!({ "mute": latch.before >= 0.5 }),
            Target::Param { device, param } => {
                return self.doc.edit(|p| {
                    p.device_in(*device)?.params.insert(param.clone(), latch.before);
                    Ok(())
                });
            }
            Target::State { .. } | Target::Macro { .. } | Target::Send { .. } => return Ok(()),
        };
        let patch: PartPatch = serde_json::from_value(patch)?;
        for change in patch.changes()? {
            self.doc.part_set(latch.part, change)?;
        }
        Ok(())
    }

    /// Open the undo step of what this turn writes, before its first write.
    /// An edit of this turn that a command or a key made, and that is not a
    /// move of a control, is the user's own step, so it is closed first.
    /// Another edit joins the pass. The writes then join the step of the
    /// pass: the turn after the first write finds the state that the write
    /// made. An undo step between two writes starts a new pass. While an undo
    /// group or a trial is open, the writes go in its step.
    fn open_write_step(&mut self) {
        if std::mem::replace(&mut self.writing.opened, true)
            || self.doc.undo.group.is_some()
            || self.audition.in_trial()
        {
            return;
        }
        if self.writing.wrote && self.writing.pass.is_none() {
            self.writing.pass = Some(self.doc.undo.history.current());
        }
        let sweep = &self.doc.undo.sweep;
        if sweep.edits > sweep.moves && self.doc.undo.history.step_named() {
            self.doc.checkpoint(self.clock.now, crate::clock::unix_seconds());
        }
        if let Some(state) = self.writing.pass
            && !self.doc.undo_join(state)
        {
            self.writing.pass = None;
        }
    }

    /// While a pass writes, an edit that no command or key of the user
    /// made (an extension that keeps its data, a render that ends) joins
    /// the step of the pass, so that the pass stays one undo step.
    pub(super) fn join_write_pass(&mut self) {
        if !self.play.playing
            || self.doc.undo.history.step_named()
            || self.doc.undo.join.is_some()
            || self.doc.undo.group.is_some()
        {
            return;
        }
        if let Some(state) = self.writing.pass {
            self.doc.undo_join(state);
        }
    }

    /// The lane a latch writes into, made if the target has none yet.
    fn latch_lane(&mut self, latch: &Latch) -> Result<Option<Id>> {
        let Some(part) = self.doc.project.part(latch.part) else {
            return Ok(None);
        };
        if let Some(lane) = part.curve_for(&latch.target) {
            return Ok(Some(lane.id));
        }
        let (target, device, param, node) = match &latch.target {
            Target::Volume => (LaneKind::Volume, None, None, None),
            Target::Pan => (LaneKind::Pan, None, None, None),
            Target::Mute => (LaneKind::Mute, None, None, None),
            Target::Param { device, param } => (LaneKind::Param, Some(*device), Some(param.clone()), None),
            Target::Macro { node } => (LaneKind::Macro, None, None, Some(*node)),
            Target::Send { node, param } => (LaneKind::Send, None, Some(param.key().to_owned()), Some(node.get())),
            // Nothing moves a state lane but its points.
            Target::State { .. } => return Ok(None),
        };
        self.lane_add(
            latch.part,
            LaneOpts {
                target: Some(target),
                to: None,
                name: None,
                device,
                param,
                enabled: Some(true),
                points: Vec::new(),
                states: Vec::new(),
                node,
            },
        )
        .map(Some)
    }

    #[expect(clippy::float_cmp, reason = "a value is the one that the pass wrote before only when it is bit for bit the same")]
    fn write_latch(&mut self, latch: &mut Latch, now: f64) -> Result<()> {
        // A loop or a jump back starts a new pass.
        if latch.last.is_some_and(|(at, _)| now < at) {
            latch.last = None;
            latch.moving = false;
            latch.original = None;
            latch.first = None;
            latch.points = 0;
        }
        let same = latch.last.is_some_and(|(_, value)| value == latch.value);
        if let Some((at, _)) = latch.last
            && same
            && now - at < STEP
        {
            return Ok(());
        }
        self.open_write_step();
        let Some(lane) = self.latch_lane(latch)? else {
            return Ok(());
        };
        let mut points = self.doc.lane_points(lane)?.to_vec();
        if latch.original.is_none() {
            latch.original = Some(points.clone());
        }
        if points.is_empty() {
            // Up to here the song keeps the value it had.
            points.push(((now - STEP).max(0.0), latch.before));
        } else if latch.last.is_none() {
            // The first move: up to here the lane keeps what it held, so
            // that the move is a step and not a slope from the point before.
            let just_before = (now - STEP).max(0.0);
            let held = points
                .iter()
                .any(|(beat, _)| *beat >= just_before && *beat <= now);
            if !held && let Some(value) = value_at(&points, just_before) {
                points.push((just_before, value));
            }
        }
        // What the lane held between the last point written and here gives
        // way, and so does that point if it only marked how far a held value
        // had got.
        let from = latch.last.map_or(now, |(at, _)| at);
        let moving = latch.moving;
        points.retain(|(beat, _)| {
            let passed = *beat > from && *beat <= now;
            let marker = moving && same && *beat == from;
            !passed && !marker
        });
        points.push((now, latch.value));
        self.lane_set_points(lane, points, false)?;
        latch.first.get_or_insert(now);
        if !(same && moving) {
            latch.points += 1;
        }
        latch.moving = same;
        latch.last = Some((now, latch.value));
        Ok(())
    }

    /// A control in touch mode was let go: write up to here, then join the
    /// lane back to what it held before it was touched. A control that was
    /// moved and let go before a turn wrote it is written here first.
    fn release_latch(&mut self, latch: &mut Latch, now: f64) -> Result<()> {
        if latch.last.is_none() {
            self.write_latch(latch, now)?;
        }
        let Some((from, _)) = latch.last else {
            return Ok(());
        };
        if now < from {
            return Ok(());
        }
        self.open_write_step();
        let Some(lane) = self.latch_lane(latch)? else {
            return Ok(());
        };
        let back = now + RETURN;
        let to = latch
            .original
            .as_deref()
            .and_then(|points| value_at(points, back))
            .unwrap_or(latch.before);
        let mut points = self.doc.lane_points(lane)?.to_vec();
        points.retain(|(beat, _)| !(*beat > from && *beat <= back));
        if now > from {
            points.push((now, latch.value));
        }
        points.push((back, to));
        self.lane_set_points(lane, points, false)
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;
    use serde_json::json;

    use super::*;

    use crate::document::PartOpts;

    /// Change part `part` as `paw.api.part_set` does with the table `patch`.
    fn set(session: &mut Session, part: Id, patch: serde_json::Value) {
        session.part_patch(part, serde_json::from_value(patch).unwrap()).unwrap();
    }

    /// A session on the null backend, playing, with one part in touch mode.
    fn touching() -> (Session, Id) {
        let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        set(&mut session, part, json!({ "automation": "touch" }));
        session.play.playing = true;
        (session, part)
    }

    fn at(ms: u64) -> ScheduleTime {
        ScheduleTime::from_start(Duration::from_millis(ms))
    }

    /// The passes that ended, as `automation.pass` tells them: the control,
    /// the mode and the count of points.
    fn passes(session: &mut Session) -> Vec<(String, String, u32)> {
        session
            .doc.events
            .drain(..)
            .filter_map(|e| match e.event {
                E::AutomationPass(pass) => Some((pass.control, pass.mode, pass.points)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn keys_a_second_apart_in_touch_mode_ride_as_one_pass_until_the_ride_ends() {
        let (mut session, part) = touching();
        for second in 0..=8 {
            session.set_now(at(second * 1000));
            set(&mut session, part, json!({ "volume": -1.0 - second as f64 }));
            session.write_automation();
        }
        assert_eq!(session.writing.latched.len(), 1, "changes 1 s apart hold the control");
        assert!(passes(&mut session).is_empty(), "no pass ended between the keys");

        session.set_now(at(8000) + (DEFAULT_RIDE - Duration::from_millis(1)));
        session.write_automation();
        assert_eq!(session.writing.latched.len(), 1, "the ride counts from the last change");

        session.set_now(at(8000) + DEFAULT_RIDE);
        session.write_automation();
        assert!(session.writing.latched.is_empty(), "a ride of {DEFAULT_RIDE:?} with no change ends the pass");
        assert_eq!(passes(&mut session), [("volume".to_owned(), "touch".to_owned(), 9)], "one pass of nine changes");
        assert_eq!(session.doc.project.part(part).unwrap().volume(), 0.0, "the fader is back where the pass found it");
    }

    #[test]
    fn a_stop_gives_the_control_back_its_value_from_before_the_pass_in_the_step_of_the_pass() {
        for mode in ["touch", "latch"] {
            let (mut session, part) = touching();
            set(&mut session, part, json!({ "automation": mode, "name": "Bass" }));
            session.checkpoint();
            session.set_now(at(0));
            set(&mut session, part, json!({ "volume": -6.0 }));
            session.write_automation();
            session.checkpoint();
            session.set_now(at(100));
            session.stop();
            session.checkpoint();
            let volume = |session: &Session| session.doc.project.part(part).unwrap().volume();
            let lane = |session: &Session| session.doc.project.part(part).unwrap().curve_for(&Target::Volume).is_some();
            let label = session.doc.undo.history.get(session.doc.undo.history.current()).and_then(|s| s.label.clone());

            assert_eq!(volume(&session), 0.0, "{mode}: the stop gives the fader its value from before the pass");
            assert!(lane(&session), "{mode}: the lane holds the pass");
            assert_eq!(label.as_deref(), Some(format!("{mode} pass on Bass: volume").as_str()), "{mode}: the step");
            assert!(session.undo(), "{mode}: the pass is a step");
            assert!(!lane(&session), "{mode}: one undo takes the pass back");
            assert_eq!(volume(&session), 0.0, "{mode}: and keeps the value from before the pass");
        }
    }

    #[test]
    fn a_pass_whose_last_write_fails_still_gives_the_control_back_its_value_and_says_why() {
        let (mut session, part) = touching();
        set(&mut session, part, json!({ "automation": "latch" }));
        session.set_now(at(0));
        set(&mut session, part, json!({ "volume": -6.0 }));
        session.write_automation();
        session.writing.latched[0].value = f64::NAN;
        session.set_now(at(100));
        session.stop();

        assert_eq!(session.doc.project.part(part).unwrap().volume(), 0.0, "the fader is back where the pass found it");
        assert_eq!(passes(&mut session).len(), 1, "the pass ends");
        assert!(
            session.doc.warnings.iter().any(|w| w.contains("could not write automation")),
            "the failed write is told: {:?}",
            session.doc.warnings
        );
    }

    #[test]
    fn a_control_let_go_before_any_turn_wrote_it_is_written_and_joined_back() {
        let (mut session, part) = touching();
        session.set_now(ScheduleTime::from_start(Duration::ZERO));
        session.automation_hold(part, Target::Volume, true);
        set(&mut session, part, json!({ "volume": -6.0 }));
        session.automation_hold(part, Target::Volume, false);
        session.write_automation();
        let lane = session.doc.project.part(part).unwrap().curve_for(&Target::Volume).map(|lane| lane.id);
        let points = lane.map(|lane| session.doc.lane_points(lane).unwrap().to_vec());
        assert_eq!(
            points,
            Some(vec![(0.0, 0.0), (0.0, -6.0), (RETURN, 0.0)]),
            "the value before, the move at the playhead, then back to the value before"
        );
    }

    #[test]
    fn a_stop_with_no_control_held_writes_nothing_and_makes_no_step() {
        let (mut session, part) = touching();
        session.checkpoint();
        let before = session.doc.undo.history.current();
        session.stop();
        session.checkpoint();
        assert!(session.doc.project.part(part).unwrap().curve_for(&Target::Volume).is_none(), "no lane");
        assert_eq!(session.doc.undo.history.current(), before, "no undo step");
    }

    #[test]
    fn a_command_in_the_turn_of_a_write_is_an_undo_step_of_its_own() {
        let (mut session, part) = touching();
        session.checkpoint();
        set(&mut session, part, json!({ "volume": -6.0 }));
        session.write_automation();
        session.checkpoint();
        set(&mut session, part, json!({ "volume": -3.0 }));
        session.doc.undo_label(Some("part.name Lead".into()));
        set(&mut session, part, json!({ "name": "Lead" }));
        session.write_automation();
        session.checkpoint();
        let name = |session: &Session| session.doc.project.part(part).unwrap().name.clone();
        let lanes = |session: &Session| session.doc.project.part(part).unwrap().curve_for(&Target::Volume).is_some();

        assert!(session.undo(), "the last writes are a step");
        assert_eq!(name(&session), "Lead", "the undo of the writes keeps the edit made in their turn");
        assert!(lanes(&session), "the first writes of the pass stay");
        assert!(session.undo(), "the edit is a step");
        assert_ne!(name(&session), "Lead", "the edit is undone on its own");
        assert!(lanes(&session), "and the first writes of the pass stay");
    }

    #[test]
    fn an_edit_that_no_command_made_joins_the_step_of_the_pass() {
        let (mut session, part) = touching();
        session.checkpoint();
        set(&mut session, part, json!({ "volume": -6.0 }));
        session.write_automation();
        session.checkpoint();
        set(&mut session, part, json!({ "name": "Lead" }));
        session.checkpoint();
        set(&mut session, part, json!({ "volume": -3.0 }));
        session.write_automation();
        session.checkpoint();
        let name = |session: &Session| session.doc.project.part(part).unwrap().name.clone();

        assert!(session.undo(), "the writes are a step");
        assert_ne!(name(&session), "Lead", "the edit went into the step of the writes, not a step between them");
    }
}
