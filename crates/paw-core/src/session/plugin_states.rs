//! When the session reads the state of a plugin, and whether a state that
//! it reads differs from the kept state in a way that matters.
//!
//! A read waits for the plugin, so a save reads only the plugins that a
//! person or a script used since their state was kept. Some plugins give
//! other bytes at each read with nothing done (MODO BASS 2 changes 30
//! bytes of 13 KB). The bytes that two reads in a row give differently are
//! the noise of the plugin's state: a read that differs from the kept
//! state only there is the kept state, so a save writes no file and no
//! undo step is made for it.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use super::Session;
use crate::model::Id;

/// What the session knows of the state of one running plugin.
#[derive(Debug, Default)]
pub(crate) struct StateWatch {
    /// The plugin can hold a state that the project does not keep: it
    /// marked its state as changed, told an edit, showed its window, or
    /// took a call, since the session last read its state.
    pub(crate) touched: bool,
    /// For each byte of a state of this length: whether two reads in a row
    /// gave it differently.
    noise: Option<Vec<bool>>,
}

impl StateWatch {
    /// Learn the noise from two reads in a row of the same state.
    fn learn(&mut self, first: &[u8], second: &[u8]) {
        if first.len() != second.len() {
            return;
        }
        let noise = self.noise.get_or_insert_with(Vec::new);
        if noise.len() != first.len() {
            *noise = vec![false; first.len()];
        }
        for (at, (a, b)) in first.iter().zip(second).enumerate() {
            noise[at] |= a != b;
        }
    }

    /// Whether `read` differs from `kept` in a byte that is not noise.
    fn differs(&self, kept: &[u8], read: &[u8]) -> bool {
        if kept.len() != read.len() {
            return true;
        }
        let noise = self.noise.as_deref().filter(|n| n.len() == read.len());
        kept.iter().zip(read).enumerate().any(|(at, (a, b))| a != b && !noise.is_some_and(|n| n[at]))
    }
}

impl Session {
    /// Mark device `id` as used: its next state read is kept when it
    /// matters.
    pub(super) fn touch_state(&mut self, id: Id) {
        if let Some(live) = self.host.live.get_mut(&id) {
            live.watch.touched = true;
        }
    }

    /// Whether the session reads the state of device `id` for a save: it
    /// was used since its last read, or the project keeps no state for it.
    pub(super) fn state_owed(&self, id: Id) -> bool {
        let kept = self.doc.project.device(id).is_some_and(|d| d.state.is_some());
        !kept || self.host.live.get(&id).is_some_and(|live| live.watch.touched)
    }

    /// `read`, base64 encoded, when it differs from the state that the
    /// project keeps for device `id` in a way that matters; nothing when it
    /// is the kept state but for its noise. A read that differs is
    /// followed by a second read, which teaches the noise. The device is
    /// not used from here: `read` is its state.
    pub(super) fn state_that_matters(&mut self, id: Id, read: Vec<u8>) -> Option<String> {
        if let Some(live) = self.host.live.get_mut(&id) {
            live.watch.touched = false;
        }
        let kept = self.doc.project.device(id).and_then(|d| d.state.as_deref()).and_then(|s| BASE64.decode(s).ok());
        let Some(kept) = kept else {
            return Some(BASE64.encode(read));
        };
        if kept == read {
            return None;
        }
        let live = self.host.live.get_mut(&id)?;
        if let Some(Ok(Some(again))) = live.controller.as_mut().map(|c| c.save_state()) {
            live.watch.learn(&read, &again);
        }
        live.watch.differs(&kept, &read).then(|| BASE64.encode(read))
    }
}

#[cfg(test)]
mod tests {
    use super::StateWatch;
    use crate::session::fake_plugin::{Setup, setup_with};

    /// A session with the fake `knobs`, its first state kept.
    fn kept(noisy: bool) -> Setup {
        let mut s = setup_with("knobs");
        s.values.knobs.held().noisy = noisy;
        s.session.capture_states();
        s
    }

    #[test]
    fn a_save_reads_the_state_of_a_plugin_only_after_it_was_used() {
        let mut s = kept(false);
        let (reads, before) = (s.values.knobs.held().saves, s.state());
        s.values.knobs.held().secret = 7;
        s.session.capture_states();
        assert_eq!((s.values.knobs.held().saves, s.state()), (reads, before.clone()), "nobody used it: no read");
        s.session.touch_state(s.id);
        s.session.capture_states();
        assert_ne!(s.state(), before, "a call used it: the save keeps the new state");
    }

    #[test]
    fn a_noisy_plugin_marked_changed_with_nothing_changed_makes_no_step_and_keeps_its_state() {
        let mut s = kept(true);
        let (state, step) = (s.state(), s.session.doc.undo.history.current());
        s.values.knobs.held().dirty = true;
        s.play(1);
        s.session.capture_states();
        assert_eq!(s.session.doc.undo.history.current(), step, "no step");
        assert_eq!(s.state(), state, "the kept state, not the noise of a new read");
        s.values.knobs.held().secret = 7;
        s.values.knobs.held().dirty = true;
        s.play(1);
        assert_ne!(s.session.doc.undo.history.current(), step, "a change that is not noise is a step");
    }

    #[test]
    fn a_read_that_differs_only_where_two_reads_differed_is_the_kept_state() {
        let mut watch = StateWatch::default();
        let kept = b"model=jazz;stamp=0001";
        assert!(watch.differs(kept, b"model=jazz;stamp=0002"), "no noise is known yet");
        watch.learn(b"model=jazz;stamp=0002", b"model=jazz;stamp=0003");
        assert!(!watch.differs(kept, b"model=jazz;stamp=0002"), "the stamp is noise");
        assert!(watch.differs(kept, b"model=funk;stamp=0002"), "the model is not");
        assert!(watch.differs(kept, b"model=jazz;stamp=00002"), "a state of another length");
    }
}
