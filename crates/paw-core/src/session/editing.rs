//! Editing the project: flushing to the engine, undo steps. The edits
//! themselves are [`Document::edit`](super::Document::edit)'s.

use super::*;

impl Session {
    /// Send pending edits to the engine and queue their change events.
    /// Step 4a of a turn, also `paw.api.flush`: write the automation being
    /// held, push the edits to the engine, read files ahead of the
    /// playhead, and take what the hashing of the media learned.
    pub(crate) fn push_edits(&mut self) {
        self.write_automation();
        self.flush();
        self.read_ahead();
        self.poll_media();
    }

    pub(crate) fn flush(&mut self) {
        if self.dry_running() {
            return;
        }
        self.engine.handle.collect_garbage();
        self.collect_take();
        if !self.doc.dirty {
            return;
        }
        self.doc.dirty = false;
        // Whatever was added, it has a name before anyone hears it.
        self.doc.project.name_notes(self.engine.mirror.project());
        let before = self.doc.events.len();
        self.bring_engine(None);
        self.doc.revisions.note(&self.doc.events[before..]);
        self.meter_watches_prune();
        self.remember_for_panic();
        self.note_deferred();
        // Whoever answers edits with edits of their own (in the same undo
        // step) leaves alone a state that was put back: it holds the answer.
        let restored = std::mem::take(&mut self.doc.undo.restoring);
        for event in &mut self.doc.events[before..] {
            event.restored |= restored;
            event.user = self.doc.user;
        }
    }

    /// Close the current undo step, if anything changed since the last one
    /// ([`Document::checkpoint`](super::Document::checkpoint)).
    pub(crate) fn checkpoint(&mut self) {
        // A trial's edits are one step, made when it ends.
        if self.audition.in_trial() || self.dry_running() {
            return;
        }
        // A state that a plugin holds now belongs to the step that loaded it.
        self.read_back_states();
        self.join_write_pass();
        if self.doc.checkpoint(self.clock.now, crate::clock::unix_seconds()) {
            self.trim_audio_now_and_then();
        }
        self.correct_lengths();
    }

    /// Make every clip that refers to a file outside the project the
    /// project's own ([`Document::clip_collect`]), each whose file is there.
    pub(crate) fn clip_collect(&mut self) -> usize {
        self.doc.clip_collect(Path::is_file)
    }

    pub(crate) fn undo(&mut self) -> bool {
        self.read_back_states();
        self.move_in_history(History::undo).is_some()
    }

    pub(crate) fn redo(&mut self) -> bool {
        self.read_back_states();
        self.move_in_history(History::redo).is_some()
    }

    /// Undo `count` steps, or redo them with `redo`, as the commands
    /// `undo` and `redo` do: the name of each step that moved, from the
    /// first, by [`step_title`]. It stops where the tree ends.
    pub(crate) fn undo_steps(&mut self, redo: bool, count: u32) -> Vec<String> {
        let mut moved = Vec::new();
        for _ in 0..count {
            let project = self.doc.project.clone();
            if !(if redo { self.redo() } else { self.undo() }) {
                break;
            }
            let history = &self.doc.undo.history;
            let here = history.current();
            let step = if redo { Some(here) } else { history.get(here).and_then(|state| state.redo) };
            let Some(state) = step.and_then(|step| history.get(step)) else { break };
            let (before, after) = if redo { (&project, &self.doc.project) } else { (&self.doc.project, &project) };
            moved.push(step_title(state, || Some(super::step_words::StepWords::of(before, after))));
        }
        moved
    }

    /// The name of the step that made state `id` (the current state when
    /// `None`), by [`step_title`].
    pub(crate) fn step_title(&mut self, id: Option<crate::history::StateId>) -> Result<String> {
        let id = id.unwrap_or(self.doc.undo.history.current());
        let parent = self.doc.undo.history.get(id).with_context(|| format!("no state {id} in the undo tree"))?.parent;
        let after = self.undo_project(Some(id))?;
        let before = parent.map(|parent| self.undo_project(Some(parent))).transpose()?;
        let state = self.doc.undo.history.get(id).with_context(|| format!("no state {id} in the undo tree"))?;
        Ok(step_title(state, || before.map(|before| super::step_words::StepWords::of(&before, &after))))
    }

    /// The words of the open step: what the project now holds that the
    /// last checkpoint did not. `None` when nothing changed.
    pub(crate) fn open_step_words(&self) -> Option<String> {
        super::step_words::StepWords::of(&self.doc.undo.checkpoint, &self.doc.project).text()
    }

    /// The project that the step of the edits now open started from: what the
    /// last checkpoint left, or, when those edits join the current state, what
    /// came before that state.
    fn open_step_base(&mut self) -> Result<Project> {
        let history = &self.doc.undo.history;
        let joined = self.doc.undo.join.filter(|id| *id == history.current());
        match joined.and_then(|id| history.get(id)).and_then(|state| state.parent) {
            Some(parent) => self.undo_project(Some(parent)),
            None => Ok(self.doc.undo.checkpoint.clone()),
        }
    }

    /// The words of the change from state `from` to state `to` of the undo
    /// tree: `to` is the current state and `from` its parent by default.
    pub(crate) fn step_words(&mut self, from: Option<crate::history::StateId>, to: Option<crate::history::StateId>) -> Result<Vec<String>> {
        let projects = if from.is_none() && to.is_none() {
            (self.open_step_base()?, self.doc.project.clone())
        } else {
            let to_id = to.unwrap_or(self.doc.undo.history.current());
            let from_id = match from {
                Some(id) => id,
                None => self.doc.undo.history.get(to_id).and_then(|state| state.parent).unwrap_or(to_id),
            };
            (self.undo_project(Some(from_id))?, self.undo_project(Some(to_id))?)
        };
        Ok(super::step_words::StepWords::of(&projects.0, &projects.1).phrases().to_vec())
    }
}

/// The name of the step that made `state`, as `u` and `Ctrl-r` say it: the
/// name that its action gave, else `words`, the words of what it changed,
/// else the description of its key or command, else its keys. Words that
/// give only a count of changed notes come after the description.
fn step_title(state: &crate::history::State<Project>, words: impl FnOnce() -> Option<super::step_words::StepWords>) -> String {
    if let Some(label) = &state.label {
        return label.clone();
    }
    let words = words();
    let exact = words.as_ref().filter(|words| !words.vague()).and_then(super::step_words::StepWords::text);
    exact
        .or_else(|| state.described.clone())
        .or_else(|| words.and_then(|words| words.text()))
        .or_else(|| state.keys.clone())
        .unwrap_or_else(|| "a change".to_owned())
}
