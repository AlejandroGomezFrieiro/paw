//! When the session reads the state of a plugin, and whether a state that
//! it reads differs from the kept state in more than its noise.
//!
//! A read waits for the plugin, so a save reads only the plugins that were
//! used since their state was kept. Some plugins give other bytes at each
//! read with nothing done (MODO BASS 2 changes 30 bytes of 13 KB). A byte
//! is noise only when it differed in two pairs of reads in a row, each
//! taken while the plugin was idle: a read that differs from the kept
//! state only there is the kept state, so a save writes no file and no
//! undo step is made for it. A lost state costs more than a false
//! "unsaved": when paw is not sure, it reads and keeps the state.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use super::Session;
use crate::model::Id;

/// The idle pairs of reads in which a byte must differ to be noise.
const NOISE_PAIRS: u8 = 2;

/// What the session knows of the state of one running plugin.
#[derive(Debug, Default)]
pub(crate) struct StateWatch {
    /// The plugin can hold a state that the project does not keep: it
    /// marked its state as changed, told a change of a parameter, showed
    /// its window, took a call or events, or the song played, since the
    /// session last read its state.
    pub(crate) touched: bool,
    /// Since the session last read its state, the plugin was idle: no
    /// gesture, no change of a parameter, no events, and the song stopped.
    /// False until the first read.
    pub(crate) idle: bool,
    /// For each byte of a state of one length: in how many idle pairs of
    /// reads it differed.
    differed: Vec<u8>,
}

impl StateWatch {
    /// Learn from one idle pair of reads in a row. A pair of two lengths,
    /// or of another length than the pairs before, forgets what was
    /// learned.
    fn learn(&mut self, first: &[u8], second: &[u8]) {
        if first.len() != second.len() || self.differed.len() != first.len() {
            self.differed = vec![0; first.len()];
        }
        if first.len() != second.len() {
            return;
        }
        for (count, (a, b)) in self.differed.iter_mut().zip(first.iter().zip(second)) {
            if a != b {
                *count = count.saturating_add(1);
            }
        }
    }

    /// Whether `read` differs from `kept` in a byte that is not noise.
    fn differs(&self, kept: &[u8], read: &[u8]) -> bool {
        if kept.len() != read.len() {
            return true;
        }
        let noise = |at: usize| self.differed.len() == read.len() && self.differed[at] >= NOISE_PAIRS;
        kept.iter().zip(read).enumerate().any(|(at, (a, b))| a != b && !noise(at))
    }
}

impl Session {
    /// Mark device `id` as used: its next state read is kept when it
    /// differs from the kept state.
    pub(super) fn touch_state(&mut self, id: Id) {
        if let Some(live) = self.host.live.get_mut(&id) {
            live.watch.touched = true;
            live.watch.idle = false;
        }
    }

    /// Whether the session reads the state of device `id` for a save: it
    /// was used since its last read, or the project keeps no state for it.
    pub(super) fn state_owed(&mut self, id: Id) -> bool {
        self.note_use(id);
        let kept = self.doc.project.device(id).is_some_and(|d| d.state.is_some());
        !kept || self.host.live.get(&id).is_some_and(|live| live.watch.touched)
    }

    /// Whether device `id` is used now: the song plays, a gesture is held,
    /// or it took events since the last look. A use marks it as used.
    fn note_use(&mut self, id: Id) -> bool {
        let events = self
            .engine.mirror
            .map()
            .device_slots()
            .get(&id)
            .is_some_and(|&slot| self.engine.handle.shared.took_events(slot));
        let playing = self.play.playing;
        let Some(live) = self.host.live.get_mut(&id) else {
            return false;
        };
        let held = live.controller.as_ref().is_some_and(|c| c.gesture_held());
        let in_use = events || held || playing;
        if in_use {
            live.watch.touched = true;
            live.watch.idle = false;
        }
        in_use
    }

    /// `read`, base64 encoded, when it differs from the state that the
    /// project keeps for device `id` in more than its noise; nothing when
    /// it is the kept state but for its noise. When the plugin was idle, a
    /// read that differs is followed by a second read, which teaches the
    /// noise. A plugin in use now stays owed: the next save reads it
    /// again.
    pub(super) fn state_that_matters(&mut self, id: Id, read: Vec<u8>) -> Option<String> {
        let in_use = self.note_use(id);
        let live = self.host.live.get_mut(&id)?;
        let idle = live.watch.idle;
        live.watch.touched = in_use;
        live.watch.idle = !in_use;
        if live.watch.differed.len() != read.len() {
            live.watch.differed.clear();
        }
        let kept = self.doc.project.device(id).and_then(|d| d.state.as_deref()).and_then(|s| BASE64.decode(s).ok());
        let Some(kept) = kept else {
            return Some(BASE64.encode(read));
        };
        if kept == read {
            return None;
        }
        let live = self.host.live.get_mut(&id)?;
        if idle && let Some(Ok(Some(again))) = live.controller.as_mut().map(|c| c.save_state()) {
            live.watch.learn(&read, &again);
        }
        live.watch.differs(&kept, &read).then(|| BASE64.encode(read))
    }
}

#[cfg(test)]
mod tests {
    use super::StateWatch;
    use crate::model::{Control, ControlKind};
    use crate::session::ClipOpts;
    use crate::session::fake_plugin::{Setup, setup_with};

    /// A session with the fake `knobs`, its first state kept.
    fn kept(noisy: bool) -> Setup {
        let mut s = setup_with("knobs");
        s.values.knobs.held().noisy = noisy;
        s.session.capture_states();
        s
    }

    /// The plugin marks its state as changed with nothing changed, as a
    /// click in the window of MODO BASS 2 does, and the session looks.
    fn marked(s: &mut Setup) {
        s.values.knobs.held().dirty = true;
        s.play(1);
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
    fn a_noisy_plugin_marked_changed_makes_no_step_once_two_idle_pairs_of_reads_showed_its_noise() {
        let mut s = kept(true);
        let step = s.session.doc.undo.history.current();
        marked(&mut s);
        assert_ne!(s.session.doc.undo.history.current(), step, "no noise is known yet: a step");
        marked(&mut s);
        let (state, step) = (s.state(), s.session.doc.undo.history.current());
        marked(&mut s);
        assert_eq!(s.session.doc.undo.history.current(), step, "the second idle pair: no step");
        assert_eq!(s.state(), state, "the kept state, not the noise of a new read");
        s.values.knobs.held().secret = 7;
        marked(&mut s);
        assert_ne!(s.state(), state, "a change that is not noise is kept");
    }

    #[test]
    fn a_read_while_a_gesture_is_held_teaches_no_noise() {
        let mut s = kept(true);
        s.values.knobs.held().held = true;
        marked(&mut s);
        marked(&mut s);
        s.values.knobs.held().held = false;
        marked(&mut s);
        let state = s.state();
        marked(&mut s);
        assert_ne!(s.state(), state, "the first idle pair shows no noise yet: the state is kept");
    }

    #[test]
    fn a_knob_turned_after_the_noise_is_known_is_kept_and_saved() {
        let mut s = kept(true);
        for _ in 0..3 {
            marked(&mut s);
        }
        let state = s.state();
        s.values.knobs.turn(0, 0.9, false);
        s.play(1);
        s.session.capture_states();
        assert_ne!(s.state(), state, "the turned knob is in the kept state");
    }

    #[test]
    fn a_program_change_from_a_clip_makes_the_save_read_the_plugin() {
        let mut s = kept(false);
        let program = Control { start: 0.0, what: ControlKind::Program { program: 5, bank: None }, value: 0.0, key: None };
        let clip = ClipOpts { start: 0.0, length: Some(4.0), controls: vec![program], ..ClipOpts::default() };
        s.session.clip_add(s.part, clip).unwrap();
        s.session.flush();
        let reads = s.values.knobs.held().saves;
        s.session.play();
        s.play(4);
        s.session.stop();
        s.play(1);
        s.session.capture_states();
        assert_eq!(s.values.knobs.held().saves, reads + 1, "the save read its state");
    }

    #[test]
    fn a_read_that_differs_only_where_two_idle_pairs_differed_is_the_kept_state() {
        let mut watch = StateWatch::default();
        let kept = b"model=jazz;stamp=0001";
        watch.learn(b"model=jazz;stamp=0002", b"model=jazz;stamp=0003");
        assert!(watch.differs(kept, b"model=jazz;stamp=0002"), "one pair is not enough");
        watch.learn(b"model=jazz;stamp=0004", b"model=jazz;stamp=0005");
        assert!(!watch.differs(kept, b"model=jazz;stamp=0002"), "the stamp is noise");
        assert!(watch.differs(kept, b"model=funk;stamp=0002"), "the model is not");
        watch.learn(b"model=jazz;stamp=00004", b"model=jazz;stamp=00005");
        assert!(watch.differs(b"model=jazz;stamp=00001", b"model=jazz;stamp=00002"), "a new length forgets the noise");
    }
}
