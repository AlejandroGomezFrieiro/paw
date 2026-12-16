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
        if std::mem::take(&mut self.doc.undo.restoring) {
            for event in &mut self.doc.events[before..] {
                event.restored = true;
            }
        }
    }

    /// Close the current undo step, if anything changed since the last one
    /// ([`Document::checkpoint`](super::Document::checkpoint)).
    pub(crate) fn checkpoint(&mut self) {
        // A trial's edits are one step, made when it ends.
        if self.audition.in_trial() {
            return;
        }
        // A state that a plugin holds now belongs to the step that loaded it.
        self.read_back_states();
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
    /// first. It stops where the tree ends.
    pub(crate) fn undo_steps(&mut self, redo: bool, count: u32) -> Vec<String> {
        let mut moved = Vec::new();
        for _ in 0..count {
            let before = if redo { None } else { self.doc.step_name() };
            if !(if redo { self.redo() } else { self.undo() }) {
                break;
            }
            let name = if redo { self.doc.step_name() } else { before };
            moved.push(name.unwrap_or_else(|| "a change".to_owned()));
        }
        moved
    }
}

/// Make the engine build again each clip of `synced`, the project as the
/// engine last saw it, that `touched` takes, on the timeline or off it
/// (`session/cues.rs`): the engine builds a clip again
/// when its copy differs from the one that it last saw, so those clips are
/// made to differ. Built again on the loop and sent as any edit is, the
/// clip's new regions take the place of its old ones (the preview's, say)
/// at a block boundary. The next flush sends them.
pub(super) fn build_again(synced: &mut Project, touched: impl Fn(&Arc<Clip>) -> bool) {
    for part in std::iter::once(&mut synced.master).chain(synced.parts.iter_mut()) {
        if part.clips.iter().any(&touched) {
            for clip in Arc::make_mut(part).clips.iter_mut() {
                if touched(clip) {
                    *clip = Arc::new((**clip).clone());
                }
            }
        }
        if part.cues.iter().any(&touched) {
            for clip in Arc::make_mut(part).cues.iter_mut() {
                if touched(clip) {
                    *clip = Arc::new((**clip).clone());
                }
            }
        }
    }
}
