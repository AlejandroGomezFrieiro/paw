//! A change in the window of a plugin is an undo step (ADR 0215).
//!
//! The plugin tells each value that it changed, with whether a person held
//! the control (a gesture), and whether it marked its state as changed. The
//! session keeps one open editor step:
//!
//! - A gesture step keeps the override of each parameter that moved. It
//!   closes at the scan after the last gesture of the device ends.
//! - A step of free values (a plugin that sends no gesture) keeps the
//!   override of each parameter that moved. It closes at a boundary.
//! - A state step keeps a new state of the plugin and a new load id. A mark
//!   of the state, or more than one parameter outside a gesture in one scan
//!   (a patch that the plugin loaded), makes one.
//!
//! A boundary is another step, a move in the undo tree, a save, a gesture
//! after free values, the close of the window and the removal of the
//! device. An open step takes each later scan of its device into itself
//! (`undo.join`) while it is the current state.
//!
//! Before each move in the undo tree, the session takes the news of the
//! plugins, closes the open step, and reads the state of each plugin whose
//! window is or was open since its last read. A state that differs goes
//! into the current step with a new load id, as bookkeeping: a change that
//! a plugin does not tell is never lost.

use std::collections::{BTreeMap, BTreeSet};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use super::{Session, statelanes};
use crate::history::StateId;
use crate::model::{DeviceInst, DeviceRewrite, Id, Target};

/// A value that a person set in the window of a plugin.
pub(super) struct WindowMove {
    pub device: Id,
    pub key: String,
    pub before: Option<f64>,
    pub value: f64,
    pub gesture: bool,
}

/// What one look at the plugins found for the editor steps.
#[derive(Default)]
pub(super) struct WindowNews {
    pub moves: Vec<WindowMove>,
    /// The plugins that marked their state as changed.
    pub dirty: BTreeSet<Id>,
    /// The plugins in which a person holds a control now.
    pub held: BTreeSet<Id>,
    /// The plugins whose window is open now.
    pub open: BTreeSet<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StepKind {
    Gesture,
    Free,
    State,
}

/// The editor step that later scans of its device can join.
struct OpenStep {
    device: Id,
    kind: StepKind,
    state: StateId,
    /// Each parameter that the step moved: its value before the step, and
    /// its last value.
    moved: BTreeMap<String, (Option<f64>, f64)>,
}

/// The open editor step, and the plugins whose state the session reads
/// before the next move in the undo tree.
#[derive(Default)]
pub(super) struct EditorSteps {
    open: Option<OpenStep>,
    /// The plugins whose window was open since the session last read
    /// their state.
    watched: BTreeSet<Id>,
    /// The plugins whose first state the session read.
    stated: BTreeSet<Id>,
    /// The parameters that a gesture in a plugin's window holds, for
    /// automation in touch mode: the device, its part and the key.
    holding: BTreeSet<(Id, Id, String)>,
    /// The plugins whose window was open at the last look.
    shown: BTreeSet<Id>,
}

impl Session {
    /// Make or join the editor steps of what one look at the plugins found.
    pub(super) fn take_window_news(&mut self, news: WindowNews) {
        self.editor.watched.extend(news.open.iter().copied());
        let closed: BTreeSet<Id> = self.editor.shown.difference(&news.open).copied().collect();
        self.editor.shown.clone_from(&news.open);
        self.keep_first_states(&news.open);
        if self.editor.open.as_ref().is_some_and(|open| closed.contains(&open.device) || !self.can_join(open.device)) {
            self.editor.open = None;
        }
        self.hold_automation(&news);
        let mut by_device: BTreeMap<Id, Vec<WindowMove>> = BTreeMap::new();
        let mut untaken = Vec::new();
        for found in news.moves {
            if self.takes_steps(found.device, &found.key) {
                by_device.entry(found.device).or_default().push(found);
            } else {
                untaken.push(found);
            }
        }
        self.drop_overrides(&untaken);
        for id in &news.dirty {
            by_device.entry(*id).or_default();
        }
        for (id, moves) in by_device {
            let free: BTreeSet<&str> = moves.iter().filter(|m| !m.gesture).map(|m| m.key.as_str()).collect();
            let kind = if news.dirty.contains(&id) || free.len() > 1 {
                StepKind::State
            } else if moves.iter().any(|m| m.gesture) || news.held.contains(&id) && self.joins(id, StepKind::Gesture) {
                StepKind::Gesture
            } else {
                StepKind::Free
            };
            self.editor_step(id, kind, &moves);
            if kind == StepKind::Gesture && !news.held.contains(&id) {
                self.editor.open = None;
            }
        }
        if self.editor.open.as_ref().is_some_and(|open| open.kind == StepKind::Gesture && !news.held.contains(&open.device)) {
            self.editor.open = None;
        }
    }

    /// Hold each parameter that a gesture moves for automation in touch
    /// mode, and let go of each whose gesture ended.
    fn hold_automation(&mut self, news: &WindowNews) {
        for found in news.moves.iter().filter(|m| m.gesture && news.held.contains(&m.device)) {
            if let Some((part, _)) = self.doc.project.find_device(found.device) {
                let target = Target::Param { device: found.device, param: found.key.clone() };
                self.automation_hold(part, target, true);
                self.editor.holding.insert((found.device, part, found.key.clone()));
            }
        }
        let ended: Vec<(Id, Id, String)> =
            self.editor.holding.iter().filter(|(device, _, _)| !news.held.contains(device)).cloned().collect();
        for (device, part, key) in ended {
            self.automation_hold(part, Target::Param { device, param: key.clone() }, false);
            self.editor.holding.remove(&(device, part, key));
        }
    }

    /// Whether an open step of device `id` can take more: it is the
    /// current state, and the state can take more.
    fn can_join(&self, id: Id) -> bool {
        let Some(open) = &self.editor.open else {
            return false;
        };
        let history = &self.doc.undo.history;
        open.device == id && open.state == history.current() && history.can_extend()
    }

    /// Whether the open step is of device `id` and of `kind`.
    fn joins(&self, id: Id, kind: StepKind) -> bool {
        self.editor.open.as_ref().is_some_and(|open| open.device == id && open.kind == kind)
    }

    /// Whether a move of parameter `key` of device `id` in its window makes
    /// a step. A parameter that a lane drives makes none: the lane is the
    /// truth. Nor does a parameter of a part that writes automation as the
    /// song plays: the step of the pass holds what the lane got.
    fn takes_steps(&self, id: Id, key: &str) -> bool {
        let Some((part, _)) = self.doc.project.find_device(id) else {
            return false;
        };
        let target = Target::Param { device: id, param: key.to_string() };
        let laned = self.doc.project.part(part).is_some_and(|p| p.curve_for(&target).is_some());
        let writes = self.play.playing && self.auto_mode(part).writes();
        !laned && !writes
    }

    /// Stop overriding each value of `moves`, with no step: the plugin's
    /// own state carries it from here.
    fn drop_overrides(&mut self, moves: &[WindowMove]) {
        if moves.is_empty() {
            return;
        }
        for snapshot in [&mut self.doc.project, &mut self.doc.undo.checkpoint] {
            for found in moves {
                if snapshot.device(found.device).is_some_and(|d| d.params.contains_key(&found.key))
                    && let Some(device) = snapshot.device_mut(found.device)
                {
                    device.params.remove(&found.key);
                }
            }
        }
        self.engine.mirror.already_has(&self.doc.project);
    }

    /// Make the step of `moves` on device `id`, or join the open step.
    fn editor_step(&mut self, id: Id, kind: StepKind, moves: &[WindowMove]) {
        let join = self.joins(id, kind);
        self.keep_first_states(&BTreeSet::from([id]));
        if !join {
            self.editor.open = None;
            if self.doc.undo.touched {
                self.checkpoint();
            }
        }
        let edited = match kind {
            StepKind::State => self.edit_whole_state(id),
            StepKind::Gesture | StepKind::Free => self.edit_overrides(id, moves),
        };
        if !edited {
            return;
        }
        self.engine.mirror.already_has(&self.doc.project);
        let mut moved = self.editor.open.take().filter(|_| join).map(|open| open.moved).unwrap_or_default();
        for found in moves {
            moved.entry(found.key.clone()).and_modify(|(_, last)| *last = found.value).or_insert((found.before, found.value));
        }
        let label = self.editor_label(id, kind, &moved);
        let history = &mut self.doc.undo.history;
        history.clear_labels();
        if join {
            self.doc.undo.join = Some(history.current());
        } else {
            history.label(Some(label.clone()));
        }
        self.checkpoint();
        let state = self.doc.undo.history.current();
        self.doc.undo.history.set_label(state, Some(label));
        self.editor.open = Some(OpenStep { device: id, kind, state, moved });
    }

    /// Set the override of each parameter of `moves`, as one edit. Before
    /// the first override of a parameter on the load, the value before
    /// goes into the steps of the load.
    fn edit_overrides(&mut self, id: Id, moves: &[WindowMove]) -> bool {
        for found in moves {
            if let Some(before) = found.before {
                self.keep_param_base(id, &found.key, before);
            }
        }
        self.doc
            .edit(|p| {
                let device = p.device_in(id)?;
                for found in moves {
                    device.params.insert(found.key.clone(), found.value);
                }
                Ok(())
            })
            .is_ok()
    }

    /// Keep the whole state that the plugin holds now, with a new load id,
    /// as one edit, when it differs from the kept state in a way that
    /// matters. The state holds the values of the plugin's own
    /// parameters, so their overrides go; those of the host stay.
    fn edit_whole_state(&mut self, id: Id) -> bool {
        let Some(state) = self.plugin_state_bytes(id, false).and_then(|read| self.state_that_matters(id, read)) else {
            return false;
        };
        let loaded = self.next_load_id(id);
        let host_keys: BTreeSet<String> = self
            .host
            .live
            .get(&id)
            .map(|live| {
                (0..live.params.len())
                    .filter(|at| crate::sync::is_host(&live.params, *at))
                    .map(|at| live.params[at].key.clone())
                    .collect()
            })
            .unwrap_or_default();
        self.doc
            .edit(|p| {
                let device = p.device_in(id)?;
                device.state = Some(state);
                device.loaded = loaded;
                device.params.retain(|key, _| host_keys.contains(key));
                Ok(())
            })
            .is_ok()
    }

    /// The state that the plugin of device `id` holds now, base64 encoded.
    /// None for a device that is no running plugin, that follows its state,
    /// that a state lane drives, or that keeps no state. A plugin that
    /// fails to give it is told of, unless `quiet`: its stop is told on its
    /// own.
    fn plugin_state(&mut self, id: Id, quiet: bool) -> Option<String> {
        self.plugin_state_bytes(id, quiet).map(|bytes| BASE64.encode(bytes))
    }

    /// The state of [`plugin_state`](Self::plugin_state), as the plugin
    /// gives it.
    fn plugin_state_bytes(&mut self, id: Id, quiet: bool) -> Option<Vec<u8>> {
        if statelanes::driven(&self.doc.project).contains(&id) {
            return None;
        }
        let live = self.host.live.get_mut(&id).filter(|live| live.stopped.is_none())?;
        let controller = live.controller.as_mut().filter(|c| !c.follows_state())?;
        match controller.save_state() {
            Ok(bytes) => bytes,
            Err(_) if quiet => None,
            Err(err) => {
                self.doc.warnings.push(format!("could not save plugin state: {err:#}"));
                None
            }
        }
    }

    /// The label of an editor step: the parameter, the device and the
    /// values as the plugin writes them.
    fn editor_label(&mut self, id: Id, kind: StepKind, moved: &BTreeMap<String, (Option<f64>, f64)>) -> String {
        let device = self.device_label(id);
        if kind == StepKind::State {
            return format!("a change in the window of {device}");
        }
        let names: Vec<String> = moved.keys().map(|key| self.param_name(id, key)).collect();
        match (names.as_slice(), moved.values().next()) {
            ([name], Some((before, after))) => {
                let after = self.param_text(id, moved.keys().next().map_or("", String::as_str), *after).unwrap_or_default();
                match before {
                    Some(before) => {
                        let key = moved.keys().next().map_or("", String::as_str).to_string();
                        let before = self.param_text(id, &key, *before).unwrap_or_default();
                        format!("{name} on {device}: {before} -> {after}")
                    }
                    None => format!("{name} on {device}: {after}"),
                }
            }
            ([first, second], _) => format!("{first} and {second} on {device}"),
            (more, _) => format!("{} parameters on {device}", more.len()),
        }
    }

    /// The shown name of parameter `key` of device `id`.
    fn param_name(&self, id: Id, key: &str) -> String {
        self.host
            .live
            .get(&id)
            .and_then(|live| live.params.iter().find(|p| p.key == key))
            .map_or_else(|| key.to_string(), |p| p.name.clone())
    }

    /// The name of device `id` in a label, with its part when another
    /// device of the project has the same name.
    fn device_label(&self, id: Id) -> String {
        let Some(device) = self.doc.project.device(id) else {
            return String::new();
        };
        let name = self.device_shown_name(device).to_string();
        let same = self
            .doc
            .project
            .all_parts()
            .flat_map(|part| part.devices().iter())
            .filter(|other| self.device_shown_name(other) == name)
            .count();
        let part = self.doc.project.find_device(id).and_then(|(part, _)| self.doc.project.part(part)).map(|p| p.name.clone());
        match part {
            Some(part) if same > 1 => format!("{name} ({part})"),
            _ => name,
        }
    }

    /// Before a move in the undo tree, a save or a checkpoint file: take
    /// the news of the plugins, close the open editor step, and keep the
    /// state of each plugin whose window is or was open in the current
    /// step, with a new load id when it changed.
    pub(super) fn close_editor_steps(&mut self) {
        let watched = self.editor.watched.clone();
        self.keep_first_states(&watched);
        let mut scan = self.scan_devices();
        self.emit_device_scan(&mut scan);
        self.apply_device_scan(scan);
        self.editor.open = None;
        let watched = std::mem::take(&mut self.editor.watched);
        for id in watched {
            self.keep_window_state(id);
            if self.host.live.get(&id).and_then(|live| live.controller.as_ref()).is_some_and(|c| c.editor_open()) {
                self.editor.watched.insert(id);
            }
        }
    }

    /// Put the state that the plugin of device `id` holds now into the
    /// project and the open step, with a new load id, when it differs from
    /// the state that the project keeps in a way that matters. No step is
    /// made.
    fn keep_window_state(&mut self, id: Id) {
        if self.doc.project.device(id).is_none() {
            return;
        }
        let Some(state) = self.plugin_state_bytes(id, true).and_then(|read| self.state_that_matters(id, read)) else {
            return;
        };
        let loaded = self.next_load_id(id);
        let mut rewrite = DeviceRewrite::new(id, |device: &DeviceInst| {
            Some(DeviceInst { state: Some(state.clone()), loaded, ..device.clone() })
        });
        rewrite.apply(&mut self.doc.project);
        rewrite.apply(&mut self.doc.undo.checkpoint);
        self.engine.mirror.rewrite(|project| rewrite.apply(project));
    }

    /// Read the first state of each plugin of `only` that the project keeps
    /// no state for (one just added), into each copy of the project with
    /// its load: an undo of a later state step loads it, and a redo of the
    /// add makes the plugin with it. Only plugins whose window is or was
    /// open, or the plugin of a step: a read waits for its plugin, and a
    /// project of many plugins would wait for each.
    fn keep_first_states(&mut self, only: &BTreeSet<Id>) {
        let new: Vec<Id> = only
            .iter()
            .filter(|id| !self.editor.stated.contains(id) && self.host.live.contains_key(id))
            .copied()
            .collect();
        for id in new {
            self.editor.stated.insert(id);
            let Some(loaded) = self.doc.project.device(id).filter(|d| d.state.is_none()).map(|d| d.loaded) else {
                continue;
            };
            let Some(state) = self.plugin_state(id, true) else {
                continue;
            };
            let mut rewrite = DeviceRewrite::new(id, |device: &DeviceInst| {
                (device.state.is_none() && device.loaded == loaded).then(|| DeviceInst { state: Some(state.clone()), ..device.clone() })
            });
            rewrite.apply(&mut self.doc.project);
            rewrite.apply(&mut self.doc.undo.checkpoint);
            self.engine.mirror.rewrite(|project| rewrite.apply(project));
            self.doc.undo.history.change_snapshots(|project| rewrite.apply(project));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::session::fake_plugin::{Setup, setup_with};

    /// A session with the fake `knobs` whose window is open.
    fn open() -> Setup {
        let mut s = setup_with("knobs");
        s.values.knobs.held().open = true;
        s.play(1);
        s
    }

    /// A person moves the cutoff in the window, and the session looks.
    fn turn(s: &mut Setup, value: f64, gesture: bool) {
        s.values.knobs.turn(0, value, gesture);
        s.play(1);
    }

    fn label(s: &Setup) -> String {
        s.session.doc.step_name().unwrap_or_default()
    }

    #[test]
    fn after_an_undo_and_a_redo_of_the_add_the_first_toggle_opens_the_window() {
        let mut s = setup_with("knobs");
        assert!(s.session.undo(), "the add is undone");
        assert!(s.session.redo(), "and done again");
        s.play(1);

        let opened = s.session.device_editor(s.id, None).unwrap();

        assert!(opened, "the toggle says that the window is open");
        assert!(s.values.knobs.held().open, "the plugin has the window open");
    }

    #[test]
    fn a_gesture_in_the_window_is_one_step_that_undo_takes_back() {
        let mut s = open();
        let first = s.session.doc.undo.history.current();
        s.values.knobs.held().held = true;
        turn(&mut s, 0.25, true);
        turn(&mut s, 0.125, true);
        s.values.knobs.held().held = false;
        s.play(1);
        let step = s.session.doc.undo.history.current();
        assert_eq!(s.session.doc.undo.history.get(step).and_then(|state| state.parent), Some(first), "one step");
        assert_eq!(label(&s), "Cutoff on Knobs: 0.500 -> 0.125");

        assert!(s.session.undo());
        s.play(1);
        assert_eq!(s.knob(0), "0.50", "the value before the gesture");
        assert!(s.session.redo());
        s.play(1);
        assert_eq!(s.knob(0), "0.12", "the value at the end of the gesture");
    }

    #[test]
    fn values_with_no_gesture_join_one_step_until_a_boundary() {
        let mut s = open();
        let first = s.session.doc.undo.history.current();
        turn(&mut s, 0.25, false);
        turn(&mut s, 0.375, false);
        let step = s.session.doc.undo.history.current();
        assert_eq!(s.session.doc.undo.history.get(step).and_then(|state| state.parent), Some(first), "one step");

        s.values.knobs.held().open = false;
        s.play(1);
        s.values.knobs.held().open = true;
        turn(&mut s, 0.75, false);
        let next = s.session.doc.undo.history.current();
        assert_eq!(s.session.doc.undo.history.get(next).and_then(|state| state.parent), Some(step), "the close of the window ends the step");
    }

    #[test]
    fn a_mark_of_the_state_is_a_step_with_the_whole_state() {
        let mut s = open();
        {
            let mut held = s.values.knobs.held();
            held.secret = 7;
            held.dirty = true;
        }
        s.play(1);
        assert_eq!(label(&s), "a change in the window of Knobs");
        assert!(s.session.undo());
        s.play(1);
        assert_eq!(s.values.knobs.held().secret, 0, "the state before the change");
        assert!(s.session.redo());
        s.play(1);
        assert_eq!(s.values.knobs.held().secret, 7, "the state of the step");
    }

    #[test]
    fn a_mark_with_the_state_as_it_was_makes_no_step() {
        let mut s = open();
        let step = s.session.doc.undo.history.current();
        s.values.knobs.held().dirty = true;
        s.play(1);
        assert_eq!(s.session.doc.undo.history.current(), step);
    }

    #[test]
    fn a_change_that_the_plugin_does_not_tell_is_kept_before_an_undo() {
        let mut s = open();
        s.session.device_set_param(s.id, "resonance", 0.25).unwrap();
        s.session.checkpoint();
        s.values.knobs.held().secret = 9;
        assert!(s.session.undo());
        s.play(1);
        assert_eq!(s.values.knobs.held().secret, 0, "the state of the step before");
        assert!(s.session.redo());
        s.play(1);
        assert_eq!(s.values.knobs.held().secret, 9, "the state that the window left");
    }

    #[test]
    fn an_undo_and_a_redo_read_no_state_of_a_plugin_whose_window_never_opened() {
        let mut s = setup_with("knobs");
        s.session.device_set_param(s.id, "resonance", 0.25).unwrap();
        s.session.checkpoint();
        s.play(1);
        s.values.knobs.held().saves = 0;
        assert!(s.session.undo() && s.session.redo());
        s.play(1);
        assert_eq!(s.values.knobs.held().saves, 0, "no read of its state");
    }

    #[test]
    fn the_label_names_the_part_only_when_two_devices_share_a_name() {
        let mut s = open();
        let other = s.session.doc.part_add(Default::default()).unwrap();
        s.session.device_add(other, "knobs", Default::default()).unwrap();
        s.session.flush();
        s.session.checkpoint();
        s.values.knobs.held().open = true;
        turn(&mut s, 0.25, false);
        assert!(label(&s).starts_with("Cutoff on Knobs ("), "{}", label(&s));
    }
}
