//! The undo tree as the session uses it: moving between states and naming
//! them. What differs between two states is in `diff.rs`, and the
//! checkpoints written beside the project are in `checkpoint.rs`.
//!
//! The tree itself is [`crate::history`]. Every move here is an ordinary
//! replacement of the project by another snapshot; [`Session::flush`] then
//! sends the engine the difference, as it does after any edit, so moving
//! while the transport plays changes only what differs.

use std::collections::HashMap;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::Serialize;

use crate::document::Adjusting;
use super::Session;
use super::diff::{Diff, diff, same};
use crate::history::{History, StateId};
use crate::model::{Id, Project, Part};

/// Whether the last step can be made again with other parameters.
#[derive(Serialize, Clone, Copy, PartialEq, Eq, Debug, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum AdjustStatus {
    /// The project is now as it was before the step: run the command again.
    Ready,
    /// The current state is not the newest one (after `undo`).
    Old,
    /// The current step is not the one of the command to adjust.
    Other,
    /// The step was saved, named or kept, and cannot change.
    Kept,
}

/// What differs from one state of the undo tree to another
/// (`Session::undo_diff`): `items` are lines that say what changed,
/// `project` the fields of the project that did.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct UndoDiff {
    #[serde(flatten)]
    diff: Diff,
    from: StateId,
    to: StateId,
}

/// What [`Session::undo_adjust`] found: `label` names the current step.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "UndoAdjust")]
pub(crate) struct AdjustStart {
    pub status: AdjustStatus,
    pub label: Option<String>,
}

impl Session {
    /// Close the open step, then move in the tree and take up the state
    /// moved to. None, and nothing changes, when there is nowhere to go.
    pub(super) fn move_in_history(
        &mut self,
        go: impl FnOnce(&mut History<Project>) -> Option<StateId>,
    ) -> Option<StateId> {
        // A trial under way is called off: what is undone is what was there.
        self.trial_end(false);
        self.close_editor_steps();
        // Edits made before the move report themselves as edits.
        self.flush();
        self.checkpoint();
        let (from, id) = self.doc.history_move(go)?;
        // A state still in the undo file is read now; one that cannot be
        // read is not gone to.
        if !self.undo_file_states(&[id]) {
            self.doc.undo.history.goto(from);
            return None;
        }
        if id != from {
            self.doc.take_current_state();
            self.files_there.forget();
        }
        Some(id)
    }




    /// Start the undo tree again from the project as it is now
    /// ([`Document::undo_reset`](super::Document::undo_reset)).
    pub(crate) fn undo_reset(&mut self) {
        self.doc.undo_reset(crate::clock::unix_seconds());
    }

    /// Go to any state in the tree. False when there is no such state.
    pub(crate) fn undo_goto(&mut self, id: StateId) -> bool {
        self.move_in_history(|h| h.goto(id)).is_some()
    }

    /// `n` states later in the order they were made, earlier when negative.
    pub(crate) fn undo_step(&mut self, n: i64) -> Option<StateId> {
        self.move_in_history(|h| h.step(n))
    }

    /// To the state that was current `seconds` later, earlier when negative.
    pub(crate) fn undo_travel(&mut self, seconds: f64) -> Option<StateId> {
        self.move_in_history(|h| h.travel(seconds))
    }

    /// Name a state, or the current one (closing the open step first so the
    /// name covers what is on screen). An empty or absent name removes it.
    pub(crate) fn undo_name(&mut self, id: Option<StateId>, name: Option<String>) -> Result<StateId> {
        let id = match id {
            Some(id) => id,
            None => {
                self.checkpoint();
                self.doc.undo.history.current()
            }
        };
        if !self.doc.undo.history.set_name(id, name) {
            bail!("no state {id} in the undo tree");
        }
        Ok(id)
    }




    /// Whether the open step holds edits that the end of this turn will
    /// close as a step of their own: not during a trial, whose edits are
    /// one step made when it ends.
    pub(crate) fn undo_pending(&self) -> bool {
        self.doc.undo.touched && !self.audition.in_trial()
    }

    /// Put back the project as the open step found it, leaving the history
    /// as it was: an edit refused before it became a step (`edit.before`).
    /// False when there is nothing to put back, or a trial is under way.
    pub(crate) fn undo_discard(&mut self) -> bool {
        if !self.undo_pending() {
            return false;
        }
        self.doc.undo_discard();
        true
    }

    /// Put the project back as it was before the last step, so that a
    /// command can run again and its new edits take the place of the step
    /// (`paw.commands.adjust`). `before` is the state (None: no command to adjust) the command started
    /// from: the step is the current one only if that is its parent and
    /// nothing hangs on it. `label` is the step's new name. The caller runs
    /// the command at once, and calls [`Document::undo_adjust_cancel`] if it
    /// fails.
    pub(crate) fn undo_adjust(&mut self, before: Option<StateId>, label: Option<String>) -> AdjustStart {
        self.checkpoint();
        let h = &self.doc.undo.history;
        let current = h.current();
        let state = h.get(current).expect("the current state is in the tree");
        let status = if !state.children.is_empty() {
            AdjustStatus::Old
        } else if before.is_none() || state.parent != before {
            AdjustStatus::Other
        } else if !h.can_extend() || self.audition.in_trial() {
            AdjustStatus::Kept
        } else {
            AdjustStatus::Ready
        };
        let old_label = state.label.clone();
        let parent = state.parent;
        let status = if status == AdjustStatus::Ready && !self.undo_file_states(&parent.into_iter().collect::<Vec<_>>()) {
            AdjustStatus::Kept
        } else {
            status
        };
        let h = &self.doc.undo.history;
        if status == AdjustStatus::Ready {
            let parent = parent.expect("a step has a parent");
            let parent = h.get(parent).expect("a parent is in the tree").snapshot.clone();
            let project = std::mem::replace(&mut self.doc.project, parent.clone());
            self.doc.undo.adjusting = Some(Adjusting { project, label: old_label.clone() });
            self.doc.undo.checkpoint = parent;
            self.doc.undo.history.set_label(current, label);
            self.doc.undo.touched = true;
            self.doc.undo.join = Some(current);
            self.doc.dirty = true;
            self.doc.undo.restoring = true;
            self.doc.undo.edits += 1;
        }
        AdjustStart { status, label: old_label }
    }



    /// What differs from state `a` to state `b`. `b` defaults to the current
    /// state and `a` to `b`'s parent, which is what `b`'s step changed.
    pub(crate) fn undo_diff(&mut self, a: Option<StateId>, b: Option<StateId>) -> Result<UndoDiff> {
        self.doc.undo.history.set_current_snapshot(self.doc.undo.checkpoint.clone());
        let b = b.unwrap_or(self.doc.undo.history.current());
        let to = self
            .doc.undo.history
            .get(b)
            .with_context(|| format!("no state {b} in the undo tree"))?;
        let a = a.or(to.parent).unwrap_or(b);
        for id in [a, b] {
            self.undo_file_state(id)?;
        }
        let to = self.doc.undo.history.get(b).expect("state b was found a moment ago");
        let from = self
            .doc.undo.history
            .get(a)
            .with_context(|| format!("no state {a} in the undo tree"))?;
        Ok(UndoDiff { diff: diff(&from.snapshot, &to.snapshot), from: a, to: b })
    }

    /// The project as it was in state `id` (the current one by default), as
    /// a project file holds it, for comparing it with another version.
    pub(crate) fn undo_project(&mut self, id: Option<StateId>) -> Result<Project> {
        self.doc.undo.history.set_current_snapshot(self.doc.undo.checkpoint.clone());
        let id = id.unwrap_or(self.doc.undo.history.current());
        self.undo_file_state(id)?;
        let state = self
            .doc.undo.history
            .get(id)
            .with_context(|| format!("no state {id} in the undo tree"))?;
        Ok(state.snapshot.clone())
    }
}

/// Reuse `old`'s parts, devices, clips and lanes wherever `new` has the same
/// ones, so that the engine is only sent what really differs. The wires into
/// a part are in its graph and not in its record.
pub(super) fn share_with(new: &mut Project, old: &Project) {
    let parts: HashMap<Id, &Arc<Part>> = old.all_parts().map(|t| (t.id(), t)).collect();
    let share_part = |part: &mut Arc<Part>| {
        let Some(prev) = parts.get(&part.id()) else {
            return;
        };
        {
            let t = Arc::make_mut(part);
            fn share<'a, T: Serialize + Clone + 'a>(
                list: impl IntoIterator<Item = &'a mut Arc<T>>,
                prev: impl IntoIterator<Item = &'a Arc<T>> + Clone,
                id: impl Fn(&T) -> Id,
            ) {
                for item in list {
                    if let Some(p) = prev.clone().into_iter().find(|p| id(p) == id(item))
                        && same(p.as_ref(), item.as_ref())
                    {
                        *item = p.clone();
                    }
                }
            }
            share(t.devices_in_place_mut(), prev.devices(), |d| d.id);
            share(&mut t.clips, &prev.clips, |c| c.id);
            share(t.curve_lanes_mut(), prev.curve_lanes(), |l| l.id);
        }
        if part.graph == prev.graph && same(part.as_ref(), prev.as_ref()) {
            *part = (*prev).clone();
        }
    };
    share_part(&mut new.master);
    for part in &mut new.parts {
        share_part(part);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::{Document, PartChange, PartOpts};

    #[test]
    fn sharing_reuses_what_is_unchanged() {
        let mut a = Project::default();
        let mut t = Part::new(1);
        t.name = "A".into();
        a.parts.push(Arc::new(t));
        let mut u = Part::new(2);
        u.name = "B".into();
        a.parts.push(Arc::new(u));
        let text = serde_json::to_string(&a).unwrap();
        let mut b: Project = serde_json::from_str(&text).unwrap();
        Arc::make_mut(&mut b.parts[1]).set_volume(-3.0);
        share_with(&mut b, &a);
        assert!(Arc::ptr_eq(&a.parts[0], &b.parts[0]));
        assert!(!Arc::ptr_eq(&a.parts[1], &b.parts[1]));
        assert!(Arc::ptr_eq(&a.master, &b.master));
    }

    #[test]
    fn sharing_keeps_the_wires_into_a_part() {
        let mut doc = Document::default();
        let [a, b] = ["A", "B"].map(|name| doc.part_add(PartOpts { name: Some(name.into()), ..PartOpts::default() }).unwrap());
        let mut before: Project = serde_json::from_value(serde_json::to_value(&doc.project).unwrap()).unwrap();
        doc.part_set(a, PartChange::Output(Some(b))).unwrap();
        share_with(&mut before, &doc.project);
        assert_eq!(before.output(a), None);
    }
}
