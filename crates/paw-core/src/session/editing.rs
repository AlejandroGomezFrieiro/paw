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
    /// first. A step that no command labeled is named by its words, else by
    /// its keys. It stops where the tree ends.
    pub(crate) fn undo_steps(&mut self, redo: bool, count: u32) -> Vec<String> {
        let mut moved = Vec::new();
        for _ in 0..count {
            let names = |doc: &Document| (doc.step_label(), doc.step_name());
            let before = names(&self.doc);
            let project = self.doc.project.clone();
            if !(if redo { self.redo() } else { self.undo() }) {
                break;
            }
            let (label, keys) = if redo { names(&self.doc) } else { before };
            let words = || {
                let (from, to) = if redo { (&project, &self.doc.project) } else { (&self.doc.project, &project) };
                super::step_words::StepWords::of(from, to).text()
            };
            moved.push(label.or_else(words).or(keys).unwrap_or_else(|| "a change".to_owned()));
        }
        moved
    }

    /// The words of the open step: what the project now holds that the
    /// last checkpoint did not. `None` when nothing changed.
    pub(crate) fn open_step_words(&self) -> Option<String> {
        super::step_words::StepWords::of(&self.doc.undo.checkpoint, &self.doc.project).text()
    }

    /// The words of the change from state `from` to state `to` of the undo
    /// tree: `to` is the current state and `from` its parent by default.
    pub(crate) fn step_words(&mut self, from: Option<crate::history::StateId>, to: Option<crate::history::StateId>) -> Result<Vec<String>> {
        let projects = if from.is_none() && to.is_none() {
            (self.doc.undo.checkpoint.clone(), self.doc.project.clone())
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
