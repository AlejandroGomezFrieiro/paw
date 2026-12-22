//! `paw.api`: undo, the history and checkpoints.

use std::path::Path;

use crate::clipfile::Clip as ClipFile;
use crate::history::StateId;
use crate::model::Project;
use crate::session::dry_run::DryRunWords;
use crate::session::{AdjustStart, Checkpoint, UndoDiff, UndoFileOpen, UndoTreeView};

use super::LuaResult;
use super::typed::Data;

/// The bytes of a file, or the error that names it.
fn read_file(path: &str) -> mlua::Result<Vec<u8>> {
    std::fs::read(path).map_err(|e| mlua::Error::runtime(format!("{path}: {e}")))
}

functions! {
    /// Undo the last step. False when there is nothing to undo.
    fn undo(_, sh) -> bool { Ok(sh.session.borrow_mut().undo()) }
    /// Redo the step that was undone last. False when there is nothing to
    /// redo.
    fn redo(_, sh) -> bool { Ok(sh.session.borrow_mut().redo()) }
    /// Close the open step now: the next edits make a step of their own.
    fn undo_checkpoint(_, sh) -> () {
        sh.session.borrow_mut().checkpoint();
        Ok(())
    }
    /// True if the edits of this turn will close as a step.
    /// `undo_discard` puts back what they changed, and no step closes
    /// (`edit.before`, paw/hooks.tl).
    fn undo_pending(_, sh) -> bool { Ok(sh.session.borrow().undo_pending()) }
    /// Put back what the edits of this turn changed: no step closes. True
    /// when there was an edit to put back. The report of the action leaves
    /// the command row, and the next message is the report.
    fn undo_discard(_, sh) -> bool {
        let put_back = sh.session.borrow_mut().undo_discard();
        if put_back {
            sh.messages.borrow_mut().step_put_back();
            sh.screen.kernel_live.set(true);
        }
        Ok(put_back)
    }
    /// Make the project as it is now the start of its undo history, and
    /// unchanged: a MIDI file opened as a project (paw/midifile.tl).
    fn undo_reset(_, sh) -> () {
        sh.session.borrow_mut().undo_reset();
        Ok(())
    }
    /// The undo tree: each state, and the current, first and saved ones.
    fn undo_tree(_, sh) -> UndoTreeView<'_> = Ok(sh.session.borrow().doc.undo_tree());
    /// How many steps the history keeps, and about how many bytes of what
    /// they changed: `paw.opt.undo_steps` and `undo_memory` set these.
    fn undo_limits(_, sh, steps: Option<usize>, bytes: Option<usize>) -> () {
        sh.session.borrow_mut().doc.undo_limits(steps, bytes).lua()
    }
    /// Read the undo file in the folder `dir` for the project that just
    /// opened. Gives `states`, the number of states that came back, or
    /// `stale` when the project's files changed after the undo file was written.
    fn undo_file_open(_, sh, dir: String) -> UndoFileOpen { sh.session.borrow_mut().undo_file_open(Path::new(&dir)).lua() }
    /// Write the undo file in the folder `dir` after a save, in about
    /// `bytes` bytes at most. The write runs on a thread of its own.
    fn undo_file_write(_, sh, dir: String, bytes: u64) -> () {
        sh.session.borrow_mut().undo_file_write(Path::new(&dir), bytes);
        Ok(())
    }
    /// Wait until the undo file that is being written is complete.
    fn undo_file_wait(_, sh) -> () {
        sh.session.borrow_mut().undo_file_wait();
        Ok(())
    }
    /// The id of the current state.
    fn undo_current(_, sh) -> StateId { Ok(sh.session.borrow().doc.undo_current()) }
    /// Make state `id` the current one. False when there is no such state.
    fn undo_goto(_, sh, id: StateId) -> bool { Ok(sh.session.borrow_mut().undo_goto(id)) }
    /// Go `n` states back in time (below 0) or forward. Returns the state
    /// reached, or nil when it stayed.
    fn undo_step(_, sh, n: i64) -> Option<StateId> { Ok(sh.session.borrow_mut().undo_step(n)) }
    /// Go to the state of `seconds` before (below 0) or after the current
    /// one. Returns the state reached, or nil when it stayed.
    fn undo_travel(_, sh, seconds: f64) -> Option<StateId> { Ok(sh.session.borrow_mut().undo_travel(seconds)) }
    /// Give state `id` (the current one by default) a name, or take its
    /// name away with nil. Returns the state.
    fn undo_name(_, sh, name: Option<String>, id: Option<StateId>) -> StateId {
        sh.session.borrow_mut().undo_name(id, name).lua()
    }
    /// Keep state `id` when the history lets old states go (`keep` true,
    /// the default), or let it go with them.
    fn undo_keep(_, sh, id: StateId, keep: Option<bool>) -> () {
        sh.session.borrow_mut().doc.undo_keep(id, keep.unwrap_or(true)).lua()
    }
    /// What differs from state `a` to state `b`. `b` is the current state
    /// by default, and `a` the parent of `b`: what the step of `b` changed.
    fn undo_diff(_, sh, a: Option<StateId>, b: Option<StateId>) -> UndoDiff { sh.session.borrow_mut().undo_diff(a, b).lua() }
    /// What changed from state `from` to state `to`, in words: one phrase
    /// for each part, device, lane or clip that came, went or changed, as
    /// "Bass moved down to row 3 of 5". With no states, what the open step
    /// changes, which the next step keeps: what changed since the last
    /// undo step, or with that step too when the edits join it (`undo_join`). With `to` only, what
    /// the step of `to` changed.
    fn step_words(_, sh, from: Option<StateId>, to: Option<StateId>) -> Vec<String> { sh.session.borrow_mut().step_words(from, to).lua() }
    /// A state's project as a project file holds it (the current state's
    /// by default): see extensions/projdiff.
    fn undo_project(_, sh, id: Option<StateId>) -> Project { sh.session.borrow_mut().undo_project(id).lua() }
    /// The text of a project file for a project given as data, as
    /// `undo_project` gives it.
    fn project_file_text(_, _, value: Data<super::project::ProjectValue>) -> String {
        crate::session::project_file_text(value.0.0).lua()
    }
    /// A MIDI 2.0 clip file (`.midi2`): `{ notes, controls, length,
    /// skipped }`, with times in beats; `skipped` says what the file held
    /// that a clip has no place for.
    fn midi2_read(_, _, path: String) -> ClipFile { crate::clipfile::decode(&read_file(&path)?).lua() }
    /// Write notes and controller moves (`{ notes, controls, length }`) as
    /// a MIDI 2.0 clip file, all or nothing.
    fn midi2_write(_, sh, path: String, clip: Data<ClipFile>) -> () {
        let bytes = crate::clipfile::encode(&clip.0.notes, &clip.0.controls, clip.0.length).lua()?;
        let own = sh.session.borrow().own_writes();
        own.write_file(Path::new(&path), &bytes, false).lua()
    }
    /// A MIDI 2.0 clip file as text, one note or controller move to a line,
    /// as `paw clip cat` prints it.
    fn midi2_text(_, _, path: String) -> String {
        Ok(crate::clipfile::text(&crate::clipfile::decode(&read_file(&path)?).lua()?))
    }
    /// Start a dry run. Each edit after it is put back by `dry_run_end`,
    /// and while the run is open, the engine and the undo history see none
    /// of them. A plan uses it to find what an apply would delete. A dry run
    /// is never inside another, and it is an error to start one then.
    fn dry_run_begin(_, sh) -> () { sh.session.borrow_mut().dry_run_begin().lua() }
    /// End the dry run: the project is put back as `dry_run_begin` found it,
    /// with no event, no undo label and no mark of a change. It gives what
    /// the edits changed, in words, and the lanes and clips that they
    /// deleted.
    fn dry_run_end(_, sh) -> DryRunWords { Ok(sh.session.borrow_mut().dry_run_end()) }
    /// Name the whole of the open step, over a name that it already has, also
    /// when its edits join the current state (`undo_join`). Only for a caller
    /// whose words tell all that the step changes, such as the pencil of the
    /// piano roll; use `undo_label` to name one action.
    fn undo_name_step(_, sh, text: String) -> () {
        sh.session.borrow_mut().doc.undo_name_step(text);
        Ok(())
    }
    /// Give a name to the open step. The first name wins. nil removes a name
    /// given while the step changed nothing.
    fn undo_label(_, sh, text: Option<String>) -> () {
        sh.session.borrow_mut().doc.undo_label(text);
        Ok(())
    }
    /// Describe the open step by the description of the key or the command
    /// that makes it. The first description wins. The name that the action
    /// gives with `undo_label`, else the words of the step, else the
    /// description names the step to the user.
    fn undo_describe(_, sh, text: String) -> () {
        sh.session.borrow_mut().doc.undo_describe(Some(text));
        Ok(())
    }
    /// The name of the step that made state `id` (the current state by
    /// default), as `u` and `Ctrl-r` say it: the name that its action
    /// gave, else the words of what it changed, else the description of
    /// its key or command, else its keys.
    fn step_title(_, sh, id: Option<StateId>) -> String { sh.session.borrow_mut().step_title(id).lua() }
    /// Put the project back as it was before the last step, so that a
    /// command runs again and its edits take the step's place:
    /// `paw.commands.adjust`. `before` is the state the command started
    /// from, and `label` the step's new name.
    fn undo_adjust(_, sh, before: Option<StateId>, label: Option<String>) -> AdjustStart {
        Ok(sh.session.borrow_mut().undo_adjust(before, label))
    }
    /// Put the step back as it was, when the command run again failed.
    fn undo_adjust_cancel(_, sh) -> () {
        sh.session.borrow_mut().doc.undo_adjust_cancel();
        Ok(())
    }
    /// The edits of this turn join undo state `id`, the current one, and do
    /// not make a step of their own. For example, a snippet changed its choice.
    fn undo_join(_, sh, id: StateId) -> bool { Ok(sh.session.borrow_mut().doc.undo_join(id)) }
    /// Open a group of undo steps and give its id: the edits of this turn
    /// and of each later turn that joins it (`undo_group_join`) are one
    /// undo step. A tool that edits as the cursor moves uses it. A step of
    /// a turn that is not the group's, an undo or a redo closes the group
    /// at once. One group is open at a time: while one is, this is an
    /// error, and the open group stays.
    fn undo_group_open(_, sh) -> u64 { sh.session.borrow_mut().doc.undo_group_open().lua() }
    /// The edits of this turn join the step of the group `id`, while it is
    /// open and its step is still the current state. A step of another
    /// edit, an undo or a redo closes the group, and then this gives false
    /// and the edits make a step of their own.
    fn undo_group_join(_, sh, id: u64) -> bool { Ok(sh.session.borrow_mut().doc.undo_group_join(id)) }
    /// Close the group `id`: the next edits make steps of their own.
    fn undo_group_close(_, sh, id: u64) -> () {
        sh.session.borrow_mut().doc.undo_group_close(id);
        Ok(())
    }
    /// The keys that made the open step, kept with it.
    fn undo_keys(_, sh, text: String) -> () {
        sh.session.borrow_mut().doc.undo_keys(text);
        Ok(())
    }
    /// The folder of the checkpoints of the project, or nil for a project
    /// with no file.
    fn checkpoint_dir(_, sh) -> Option<String> {
        Ok(sh.session.borrow().checkpoint_dir().map(|p| p.to_string_lossy().into_owned()))
    }
    /// Write state `id` (the current one by default) beside the project
    /// under `name`, and give the state that name.
    fn checkpoint_write(_, sh, name: String, id: Option<StateId>) -> Checkpoint {
        sh.session.borrow_mut().checkpoint_write(&name, id).lua()
    }
    /// The checkpoints kept beside the project, oldest first.
    fn checkpoint_list(_, sh) -> Vec<Checkpoint> { Ok(sh.session.borrow().checkpoint_list()) }
    /// Make a checkpoint the current state, as a new step. Returns the
    /// state.
    fn checkpoint_restore(_, sh, file: String) -> StateId {
        sh.session.borrow_mut().checkpoint_restore(&file).lua()
    }
    /// Delete a checkpoint file.
    fn checkpoint_delete(_, sh, file: String) -> () {
        sh.session.borrow_mut().checkpoint_delete(&file).lua()
    }
}
