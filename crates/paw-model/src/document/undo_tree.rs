//! The undo tree as the model holds it: its states, limits, names and
//! labels, and the step being made. A move in the tree, which may read the
//! undo file and tells the engine, is the session's, in `session/undo.rs`;
//! so is the undo file, which a thread writes.

use std::sync::Arc;
use std::time::Duration;

use anyhow::{Result, bail};
use paw_types::schedule::ScheduleTime;
use serde::Serialize;

use super::Document;
use crate::history::{History, StateId};
use crate::model::{Part, Project};

/// How many steps the undo history keeps until told otherwise
/// (`paw.opt.undo_steps`).
const UNDO_LIMIT: usize = 1000;
/// And at most about this many bytes of what its steps changed
/// (`paw.opt.undo_memory`): a step that changes one note of a big clip keeps
/// a copy of the run of notes it changed (`model::Notes`).
const UNDO_BYTES: usize = 1 << 30;

/// An undo tree for a project, from `project` on at the wall time `wall`
/// (seconds since 1970), keeping at most `limit` steps and about `bytes`
/// bytes.
pub fn new_history(project: Project, wall: f64, (limit, bytes): (usize, usize)) -> History<Project> {
    History::new(project, wall, limit).weigh_with(Project::weight_over, bytes)
}

/// The edits of the open undo step: how many, how many of them moved a
/// control, and which control if they all moved the same one.
#[derive(Clone, Default)]
pub struct Sweep {
    pub edits: u32,
    pub moves: u32,
    pub key: Option<String>,
    pub mixed: bool,
}

/// Moves of one control closer together than this, in schedule time, are
/// one undo step.
pub(crate) const SWEEP_GAP: Duration = Duration::from_millis(1000);

/// The undo tree and the step being made: what the project was at the last
/// step, how the open step's edits are joined, and whether a flush reports a
/// state put back.
pub struct Undo {
    /// The project at the last undo step.
    pub checkpoint: Project,
    /// Every undo step, as a tree: see [`crate::history`].
    pub history: History<Project>,
    /// Edits were made since the last undo step: the open step has
    /// something in it.
    pub touched: bool,
    /// The parts from folders outside the project that the open step
    /// imported, as the folders have them.
    pub imported: Vec<Arc<Part>>,
    /// What the open undo step is made of, to tell a control being moved
    /// (a fader dragged, a knob turned on a controller) from other edits:
    /// its moves become one undo step, not one each.
    pub sweep: Sweep,
    /// The control the last undo step moved, when it did nothing else, and
    /// the schedule time of that step.
    pub last_sweep: Option<(String, ScheduleTime, StateId)>,
    /// The next flush reports a state put back (undo, redo, a file opened)
    /// rather than an edit: its events carry `restored = true`.
    pub restoring: bool,
    /// The undo state the edits of this turn join instead of making a step
    /// of their own, set by `undo_join`.
    pub join: Option<StateId>,
    /// Counts every change to the project, undo and redo included.
    pub edits: u64,
    /// While a command is run again in place of its step (the session's
    /// `undo_adjust`): the step as it was, to put back when the
    /// command fails.
    pub adjusting: Option<Adjusting>,
    /// The open group of undo steps, if any: see `undo_group_open`.
    pub group: Option<UndoGroup>,
    /// The id of the last group opened.
    pub groups: u64,
}

/// A group of turns that make one undo step: a tool that changes the
/// project as the cursor moves (a solo that follows the cursor) opens
/// one, and each turn that belongs to it joins it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UndoGroup {
    pub id: u64,
    /// The step of the group, once a turn of it made one.
    pub step: Option<StateId>,
    /// The open turn belongs to the group: its step, if it makes one, is
    /// the group's.
    pub this_turn: bool,
}

/// A step that a command is being run again for.
pub struct Adjusting {
    pub project: Project,
    pub label: Option<String>,
}

impl Undo {
    /// No steps yet: the tree starts at `project`, at the wall time `wall`.
    pub(crate) fn new(project: &Project, wall: f64) -> Self {
        Self {
            checkpoint: project.clone(),
            history: new_history(project.clone(), wall, (UNDO_LIMIT, UNDO_BYTES)),
            touched: false,
            imported: Vec::new(),
            sweep: Sweep::default(),
            last_sweep: None,
            restoring: false,
            join: None,
            edits: 0,
            adjusting: None,
            group: None,
            groups: 0,
        }
    }
}

/// One state of the undo tree, as `paw.api.undo_tree` gives it.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "UndoState")]
pub(crate) struct UndoStateView<'a> {
    id: StateId,
    parent: Option<StateId>,
    children: &'a [StateId],
    /// The child that redo goes to.
    redo: Option<StateId>,
    time: f64,
    /// The label of the step, else the description of its key or command.
    label: Option<&'a str>,
    keys: Option<&'a str>,
    name: Option<&'a str>,
    keep: bool,
    current: bool,
    saved: bool,
}

/// The undo tree, as `paw.api.undo_tree` gives it.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "UndoTree")]
pub struct UndoTreeView<'a> {
    current: StateId,
    root: StateId,
    saved: Option<StateId>,
    limit: usize,
    /// The edits of this turn will close as a step.
    pending: bool,
    states: Vec<UndoStateView<'a>>,
    bytes: usize,
    byte_limit: usize,
}

impl Document {
    /// What made the current state, as the undo tree names it: the label
    /// of its step, else its description, else the keys typed for it.
    pub fn step_name(&self) -> Option<String> {
        let history = &self.undo.history;
        let state = history.get(history.current())?;
        state.label.clone().or_else(|| state.described.clone()).or_else(|| state.keys.clone())
    }

    /// The whole tree, as plain data.
    pub fn undo_tree(&self) -> UndoTreeView<'_> {
        let h = &self.undo.history;
        let states = h
            .states()
            .map(|s| UndoStateView {
                id: s.id,
                parent: s.parent,
                children: &s.children,
                redo: s.redo,
                time: s.time,
                label: s.label.as_deref().or(s.described.as_deref()),
                keys: s.keys.as_deref(),
                name: s.name.as_deref(),
                keep: s.keep,
                current: s.id == h.current(),
                saved: h.saved() == Some(s.id),
            })
            .collect();
        UndoTreeView {
            current: h.current(),
            root: h.root(),
            saved: h.saved(),
            limit: h.limit(),
            pending: self.undo.touched,
            states,
            bytes: h.bytes(),
            byte_limit: h.byte_limit(),
        }
    }

    /// Keep at most `steps` states and about `bytes` bytes of what they
    /// changed, letting the oldest go at once if there are more. Either
    /// left out stays as it is; out of the ranges `paw.opt.undo_steps` and
    /// `undo_memory` take, neither changes.
    pub fn undo_limits(&mut self, steps: Option<usize>, bytes: Option<usize>) -> Result<()> {
        if let Some(steps) = steps
            && !(10..=1_000_000).contains(&steps)
        {
            bail!("the undo history keeps 10 to 1000000 steps, not {steps}");
        }
        if let Some(bytes) = bytes
            && !(16 << 20..=1u64 << 40).contains(&(bytes as u64))
        {
            bail!("the undo history keeps 16 MB to 1 TB, not {bytes} bytes");
        }
        let h = &mut self.undo.history;
        h.set_limits(steps.unwrap_or(h.limit()), bytes.unwrap_or(h.byte_limit()));
        Ok(())
    }

    /// The current state's id.
    pub fn undo_current(&self) -> StateId {
        self.undo.history.current()
    }

    /// Keep a state from being pruned, or let it be again.
    pub fn undo_keep(&mut self, id: StateId, keep: bool) -> Result<()> {
        if !self.undo.history.set_keep(id, keep) {
            bail!("no state {id} in the undo tree");
        }
        Ok(())
    }

    /// The command making the open step: see [`History::label`].
    pub fn undo_label(&mut self, text: Option<String>) {
        self.undo.history.label(text);
    }

    /// Name the whole of the open step, over a name that it has, also the
    /// state that its edits join: for a caller whose words tell all of it.
    pub fn undo_name_step(&mut self, text: String) {
        let history = &mut self.undo.history;
        match self.undo.join.filter(|id| *id == history.current()) {
            Some(id) => {
                history.set_label(id, Some(text));
            }
            None => history.rename_open(text),
        }
    }

    /// The description of the key or the command that makes the open step,
    /// if it has one: see [`History::describe`].
    pub fn undo_describe(&mut self, text: Option<String>) {
        if let Some(text) = text {
            self.undo.history.describe(text);
        }
    }

    /// Make the edits of the open step part of state `id` instead of a step
    /// of their own, if `id` is still the current state and nothing hangs on
    /// it. Returns whether they will be.
    pub fn undo_join(&mut self, id: StateId) -> bool {
        let joins = id == self.undo.history.current() && self.undo.history.can_extend();
        self.undo.join = joins.then_some(id);
        joins
    }

    /// Open a group of undo steps and give its id. The edits of this turn,
    /// and of each later turn that joins the group (`undo_group_join`), are
    /// one undo step. A step of a turn that is not the group's, an undo or
    /// a redo closes the group at once. One group is open at a time: while
    /// one is, this fails and the open group stays as it is.
    pub fn undo_group_open(&mut self) -> Result<u64> {
        if let Some(open) = self.undo.group {
            bail!("undo group {} is open: one group is open at a time, close it first", open.id);
        }
        self.undo.groups += 1;
        self.undo.group = Some(UndoGroup { id: self.undo.groups, step: None, this_turn: true });
        Ok(self.undo.groups)
    }

    /// Make the edits of this turn part of the step of the group `id`. It
    /// joins while the group is open and its step is still the current
    /// state. Returns whether the edits join.
    pub fn undo_group_join(&mut self, id: u64) -> bool {
        let Some(group) = self.undo.group.as_mut().filter(|g| g.id == id) else { return false };
        let joins = match group.step {
            None => true,
            Some(step) => step == self.undo.history.current() && self.undo.history.can_extend(),
        };
        if !joins {
            self.undo.group = None;
            return false;
        }
        group.this_turn = true;
        self.undo.join = group.step;
        true
    }

    /// Close the group `id`: the next edits make steps of their own.
    pub fn undo_group_close(&mut self, id: u64) {
        if self.undo.group.is_some_and(|g| g.id == id) {
            self.undo.group = None;
        }
    }

    /// The command that the session's `undo_adjust` ran again failed: put the
    /// step back as it was.
    pub fn undo_adjust_cancel(&mut self) {
        let Some(step) = self.undo.adjusting.take() else { return };
        let current = self.undo.history.current();
        self.undo.history.set_label(current, step.label);
        self.reopen_step(step.project);
    }

    /// Start the undo tree again from the project as it is, at the wall
    /// time `wall` (seconds since 1970).
    pub fn undo_reset(&mut self, wall: f64) {
        self.undo.checkpoint = self.project.clone();
        self.undo.history.reset(self.project.clone(), wall);
        self.undo.touched = false;
    }

    /// The keys typed for the open step.
    pub fn undo_keys(&mut self, text: String) {
        self.undo.history.keys(text);
    }

    /// Put back the project as the open step found it, leaving the history
    /// as it was. The session's `undo_discard` says when.
    pub fn undo_discard(&mut self) {
        self.reopen_step(self.undo.checkpoint.clone());
    }

    /// Take up `project` as the project of the last step, with an empty open
    /// step. The next flush reports it as a state put back.
    fn reopen_step(&mut self, project: Project) {
        self.moved = Default::default();
        self.project = project.clone();
        self.undo.checkpoint = project;
        self.undo.touched = false;
        self.undo.join = None;
        self.undo.sweep = Default::default();
        self.undo.history.clear_labels();
        self.dirty = true;
        self.undo.restoring = true;
        self.undo.edits += 1;
    }
}
