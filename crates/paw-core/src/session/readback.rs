//! The state of a plugin after a request that changes it: a property set
//! to a file (an LV2 model), or one of its own presets. Many plugins take
//! the request on in a later block, and some then load in a thread of
//! their own. So the session does not wait for the plugin in a loop: the
//! load keeps the state that the plugin holds at once, and a later turn
//! reads the state again after the plugin ran blocks, and keeps it.
//!
//! The session looks on each frame tick while a state is owed, and before
//! each checkpoint, undo and redo. The new state goes into each step of the
//! undo tree that holds the load (the device's `loaded` count), also a step
//! that closed before. An undo before the plugin showed the new state
//! leaves the request aside, and a redo to its step asks the plugin again.
//!
//! On the stepped backend the blocks come only as the clock moves, so a
//! test waits for `paw.api.pending().plugins_owe` to fall to 0.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

mod requests;
pub(super) use requests::{Readbacks, Request, works};
use requests::Blocks;

use super::Session;
use crate::model::{DeviceInst, DeviceRewrite, Id};

impl Session {
    /// The blocks of one second of the engine.
    fn second_of_blocks(&self) -> u64 {
        let info = &self.engine.stream.info;
        u64::from(info.sample_rate.div_ceil(info.buffer_size.max(1)))
    }

    /// Wait for the state of device `id` after `request`, which it takes on
    /// later: `before` is what it held before the request.
    pub(super) fn read_back_later(&mut self, id: Id, before: Option<Vec<u8>>, request: Request) {
        let Some(loaded) = self.doc.project.device(id).map(|d| d.loaded) else {
            return;
        };
        let blocks = Blocks { now: self.engine.handle.shared.processed(), second: self.second_of_blocks() };
        self.readbacks.wait(id, before, request, loaded, blocks);
    }

    /// An id for a new load of device `id` that no other load of this
    /// session has, also on another branch of the undo tree and in a step
    /// that an undo file of an earlier session gave: a read back finds the
    /// steps of its load by it.
    pub(super) fn next_load_id(&mut self, id: Id) -> u32 {
        let steps = self.doc.undo.history.states().map(|step| &step.snapshot);
        let held = [&self.doc.project, &self.doc.undo.checkpoint, self.engine.mirror.project()]
            .into_iter()
            .chain(steps)
            .filter_map(|project| project.device(id).map(|d| d.loaded))
            .max()
            .unwrap_or(0);
        self.readbacks.next_load_id(held)
    }

    /// Stop each read back of device `id`: a new load replaces it.
    pub(super) fn forget_read_back(&mut self, id: Id) {
        self.readbacks.forget(id);
    }

    /// Look at each read back once: keep each new state that a plugin
    /// holds now in the step that loaded it. Ask again for each request
    /// whose step the undo tree came back to.
    pub(super) fn read_back_states(&mut self) {
        let project = &self.doc.project;
        let loaded = |id: Id| project.device(id).map(|d| d.loaded);
        let mirror = self.engine.mirror.project();
        let synced = |id: Id| mirror.device(id).map(|d| d.loaded);
        let second = self.second_of_blocks();
        let shared = &self.engine.handle.shared;
        let blocks = || Blocks { now: shared.processed(), second };
        self.readbacks.ask_again(loaded, synced, &mut self.host.live, blocks);
        if self.readbacks.len() == 0 {
            return;
        }
        let blocks = self.engine.handle.shared.processed();
        let project = &self.doc.project;
        let found = self.readbacks.look(blocks, |id| project.device(id).map(|d| d.loaded), &mut self.host.live);
        for found in found {
            let old = found.before.as_ref().map(|b| BASE64.encode(b));
            self.keep_loaded_state(found.id, found.loaded, old.as_deref(), &BASE64.encode(found.state));
        }
    }

    /// The plugins that owe the session their state after a request.
    pub(crate) fn plugins_owe(&self) -> usize {
        self.readbacks.len()
    }

    /// The live plugins that work on something that they show in a later
    /// block: a thread of their own works now
    /// ([`Controller::threads_working`](paw_engine::device::Controller::threads_working)),
    /// or an attachment says that its plugin works (an ARA analysis,
    /// [`BUSY`](paw_engine::device::BUSY)).
    pub(crate) fn plugins_busy(&mut self) -> usize {
        self.readbacks.busy(&mut self.host.live)
    }

    /// The live plugins with a thread of their own at work, for a caller
    /// that cannot make calls to the plugins.
    pub(crate) fn plugin_threads_busy(&self) -> usize {
        self.host.live
            .values()
            .filter(|live| live.stopped.is_none())
            .filter_map(|live| live.controller.as_ref())
            .filter(|controller| controller.threads_working() == Some(true))
            .count()
    }

    /// Put the state that device `id` holds after a load into each copy of
    /// the project whose device has the load's `loaded` id and still holds
    /// `old`, the state that the load kept: the project, the engine's copy,
    /// and each step of the undo tree since the load. No step is made and
    /// nothing is loaded into the plugin again.
    fn keep_loaded_state(&mut self, id: Id, loaded: u32, old: Option<&str>, state: &str) {
        let mut rewrite = DeviceRewrite::new(id, |device: &DeviceInst| {
            (device.loaded == loaded && device.state.as_deref() == old).then(|| DeviceInst {
                state: Some(state.to_string()),
                ..device.clone()
            })
        });
        rewrite.apply(&mut self.doc.project);
        rewrite.apply(&mut self.doc.undo.checkpoint);
        self.engine.mirror.rewrite(|project| rewrite.apply(project));
        self.doc.undo.history.change_snapshots(|project| rewrite.apply(project));
        self.doc.emit_no_edit(crate::events::KernelEvent::DeviceChanged(crate::events::Item::on(id, None)));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::*;
    use super::requests::MOST_SECONDS;
    use crate::session::PresetLoad;
    use crate::document::PartOpts;
    use crate::session::fake_plugin::{Values, held, session_with, setup};

    /// The load keeps the state of before and owes the new one; the turn
    /// after the plugin's next block keeps the new one in the load's undo
    /// step, with no step of its own.
    #[test]
    fn a_call_that_a_plugin_takes_on_in_its_next_block_is_kept_after_that_block() {
        let mut s = setup();
        s.load(7);
        assert_eq!(s.state(), held(0), "no block ran: the state of before");
        assert_eq!(s.session.plugins_owe(), 1, "the plugin owes its new state");

        s.play(1);
        assert_eq!(s.state(), held(7), "after a block, the new state");
        assert_eq!(s.session.plugins_owe(), 0);
        assert!(s.session.undo() && s.session.redo(), "one step back and forward");
        assert_eq!(s.state(), held(7), "the load's step holds the new state");
    }

    /// An undo before the plugin showed the new state, then a redo: the
    /// redo asks the plugin again, and its step gets the new state.
    #[test]
    fn a_redo_of_a_load_that_was_not_read_back_asks_the_plugin_again() {
        let mut s = setup();
        s.load(7);
        assert!(s.session.undo(), "undo at once, before a block");
        s.play(1);
        assert_eq!(s.values.held.load(Ordering::Relaxed), 0, "the undo gave the plugin the state of before");
        assert_eq!(s.session.plugins_owe(), 0, "the step of the load is left");

        assert!(s.session.redo());
        s.play(1);
        s.play(1);
        assert_eq!(s.values.held.load(Ordering::Relaxed), 7, "the redo asked the plugin again");
        assert_eq!(s.state(), held(7), "and its step holds the new state");
        assert!(s.session.undo() && s.session.redo());
        s.play(1);
        assert_eq!(s.state(), held(7), "for good");
    }

    /// A second edit closes its step before the plugin showed the new
    /// state: the step of the load gets the new state too.
    #[test]
    fn a_step_closed_before_the_read_back_gets_the_new_state() {
        let mut s = setup();
        s.load(7);
        s.session.doc.part_add(PartOpts::default()).unwrap();
        s.session.checkpoint();
        s.play(1);
        assert_eq!(s.state(), held(7));

        assert!(s.session.undo(), "undo of the second edit");
        s.play(1);
        assert_eq!(s.state(), held(7), "the step of the load holds the new state");
        assert_eq!(s.values.held.load(Ordering::Relaxed), 7, "and the plugin keeps it");
    }

    /// An undo before the read back, then a load that changes the state at
    /// once: the request set aside is not sent to the plugin again.
    #[test]
    fn a_load_after_an_undo_ends_the_request_set_aside() {
        let mut s = setup();
        s.load(7);
        assert!(s.session.undo(), "undo before a block");
        let state = Some(BASE64.encode([5]));
        s.session.device_load(s.id, PresetLoad { state, ..Default::default() }).unwrap();
        s.session.checkpoint();
        s.play(1);
        s.play(1);
        assert_eq!(s.values.held.load(Ordering::Relaxed), 5, "the plugin holds the second load");
        assert_eq!(s.state(), held(5), "and so does its step");
    }

    /// A load on another branch of the undo tree: its read back does not
    /// write into the step of the first load.
    #[test]
    fn a_read_back_keeps_to_the_steps_of_its_own_load() {
        let mut s = setup();
        s.load(7);
        s.play(1);
        let first = s.session.doc.project.device(s.id).map(|d| d.loaded);
        assert!(s.session.undo());
        s.load(9);
        s.play(1);
        assert_eq!(s.state(), held(9), "the second load");
        let steps: Vec<Option<String>> = s
            .session
            .doc
            .undo
            .history
            .states()
            .filter_map(|step| step.snapshot.device(s.id))
            .filter(|d| Some(d.loaded) == first)
            .map(|d| d.state.clone())
            .collect();
        assert_eq!(steps, vec![held(7)], "the step of the first load keeps its own state");
    }

    /// A project that opens again with the undo file of an earlier session:
    /// a new load does not take the id of a step that the file brought.
    #[test]
    fn a_new_load_does_not_take_an_id_that_an_undo_file_of_an_earlier_session_holds() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("song");
        let undo_dir = home.path().join("undo");
        std::fs::create_dir_all(folder.join("media")).unwrap();
        let mut first = setup();
        first.load(7);
        first.play(1);
        first.load(9);
        first.play(1);
        first.session.project_save(Some(&folder), Default::default()).unwrap();
        first.session.undo_file_write(&undo_dir, u64::MAX);
        first.session.undo_file_wait();
        let id = first.id;

        let mut session = session_with(&Values::default());
        session.project_load(&folder).unwrap();
        assert_eq!(session.undo_file_open(&undo_dir).unwrap().states, Some(first.session.doc.undo.history.state_count()));
        assert!(session.undo(), "back to the first load, which reads its step from the file");
        session.device_load(id, PresetLoad { state: held(5), ..Default::default() }).unwrap();
        session.checkpoint();
        let new = session.doc.project.device(id).unwrap().loaded;
        let others = session.doc.undo.history.states().filter_map(|step| step.snapshot.device(id)).filter(|d| d.loaded == new).count();
        assert_eq!(others, 1, "only the step of the new load has its id");
    }

    /// A call that changes nothing stops the wait after a second of blocks.
    #[test]
    fn a_call_that_changes_nothing_is_not_waited_for_after_a_second() {
        let mut s = setup();
        s.load(0);
        let second = s.second();
        s.play(second - 1);
        assert_eq!(s.session.plugins_owe(), 1, "less than a second: the wait goes on");
        s.play(1);
        assert_eq!(s.session.plugins_owe(), 0, "a second: the wait ends");
    }

    /// A thread of the plugin that works at each look holds the wait open,
    /// but not for longer than the larger limit.
    #[test]
    fn a_plugin_thread_that_never_rests_does_not_hold_the_wait_for_ever() {
        let mut s = setup();
        s.values.busy.store(true, Ordering::Relaxed);
        s.load(0);
        let second = s.second();
        s.play(2 * second);
        assert_eq!(s.session.plugins_owe(), 1, "a working thread: the wait goes on");
        s.play(MOST_SECONDS * second);
        assert_eq!(s.session.plugins_owe(), 0, "the larger limit ends it");
    }
}
