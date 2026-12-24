//! When the session reads the state of a plugin, and whether a state that
//! it reads differs from the kept state in more than its noise.
//!
//! A read waits for the plugin, so a save reads only the plugins that were
//! used since their state was kept. Some plugins give other bytes at each
//! read with nothing done (MODO BASS 2 changes 30 bytes of 13 KB). A byte
//! is noise only when it differed in two pairs of reads in a row, each
//! taken while the plugin was idle: its window closed, no gesture, no
//! change told, no mark, no events, no sound, and the song stopped, since
//! the read before. A read that differs from the kept state only there is
//! the kept state, so a save writes no file and no undo step is made for
//! it. A lost state costs more than a false "unsaved": when paw is not
//! sure, it reads and keeps the state.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use paw_engine::device::Change;

use super::Session;
use crate::model::Id;

/// The idle pairs of reads in which a byte must differ to be noise.
const NOISE_PAIRS: u8 = 2;

/// What the session knows of the state of one running plugin.
#[derive(Debug, Default)]
pub(crate) struct StateWatch {
    /// The plugin can hold a state that the project does not keep: it was
    /// used since the session last read its state.
    pub(crate) touched: bool,
    /// Since the session last read its state, the plugin was idle: its
    /// window closed, no gesture, no change told, no mark, no events, no
    /// sound, and the song stopped. False until the first read.
    pub(crate) idle: bool,
    /// What the plugin told while the session read its state twice: the
    /// next look at the devices takes it.
    pub(crate) early: Vec<Change>,
    /// The plugin marked its state as changed while the session read it
    /// twice.
    pub(crate) early_dirty: bool,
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
        self.used_now(id);
        let kept = self.doc.project.device(id).is_some_and(|d| d.state.is_some());
        !kept || self.host.live.get(&id).is_some_and(|live| live.watch.touched)
    }

    /// The project holds the state of each plugin as it is now.
    pub(super) fn states_kept(&mut self) {
        self.host.states_at = Some(self.doc.changes());
    }

    /// Read the states of the plugins for a safety copy, if the project
    /// changed since they were read last. A plugin that tells of a change
    /// changes the project, so a copy that is due only for what a take
    /// recorded asks no plugin.
    pub(super) fn capture_changed_states(&mut self) {
        self.flush();
        if self.host.states_at != Some(self.doc.changes()) {
            self.capture_states();
        }
    }

    /// Whether device `id` is used now, or was since the last look: the
    /// song plays, its window is open, a gesture is held, it took events or
    /// put out sound, or it told a change or a mark. What it told waits for
    /// the next look at the devices. A use marks it as used.
    fn used_now(&mut self, id: Id) -> bool {
        let active = self.engine.was_active(id);
        let playing = self.play.playing;
        let Some(live) = self.host.live.get_mut(&id) else {
            return false;
        };
        let mut used = active || playing;
        if let Some(controller) = live.controller.as_mut() {
            controller.idle();
            let changes = controller.take_changes();
            let dirty = controller.take_dirty();
            used |= controller.editor_open() || controller.gesture_held() || dirty || !changes.is_empty();
            live.watch.early.extend(changes);
            live.watch.early_dirty |= dirty;
        }
        if used {
            live.watch.touched = true;
            live.watch.idle = false;
        }
        used
    }

    /// The state of device `id` read again, when it was not used since the
    /// last look; nothing when it was used, or gives no state.
    fn idle_read(&mut self, id: Id) -> Option<Vec<u8>> {
        let controller = self.host.live.get_mut(&id)?.controller.as_mut()?;
        let read = controller.save_state().ok().flatten()?;
        (!self.used_now(id)).then_some(read)
    }

    /// `read`, base64 encoded, when it differs from the state that the
    /// project keeps for device `id` in more than its noise; nothing when
    /// it is the kept state but for its noise. A read that differs is
    /// followed by more reads, which teach the noise when the plugin stays
    /// idle: the pair is `read` and the next read when the plugin was idle
    /// before `read`, else the two next reads. A plugin in use now stays
    /// owed: the next save reads it again.
    pub(super) fn state_that_matters(&mut self, id: Id, read: Vec<u8>) -> Option<String> {
        let in_use = self.used_now(id);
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
        if !in_use && let Some(next) = self.idle_read(id) {
            let pair = if idle { Some((read.clone(), next)) } else { self.idle_read(id).map(|again| (next, again)) };
            if let Some((first, second)) = pair {
                self.host.live.get_mut(&id)?.watch.learn(&first, &second);
            }
        }
        let live = self.host.live.get(&id)?;
        live.watch.differs(&kept, &read).then(|| BASE64.encode(read))
    }
}

#[cfg(test)]
mod tests {
    use super::StateWatch;
    use crate::model::{Control, ControlKind};
    use crate::session::{ClipOpts, RecoveryNote};
    use crate::session::fake_plugin::{Setup, Then, setup_with};
    use paw_engine::device::Change;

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

    /// Whether the session learned a byte of noise of the plugin.
    fn learned(s: &Setup) -> bool {
        s.session.host.live.get(&s.id).is_some_and(|live| live.watch.differed.iter().any(|&n| n > 0))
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
    fn a_safety_copy_asks_no_plugin_until_the_project_changed() {
        let mut s = kept(false);
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("copy.json");
        s.session.play();
        let reads = |s: &mut Setup| {
            let before = s.values.knobs.held().saves;
            assert!(s.session.project_backup_queue(&copy, RecoveryNote::default()).queued);
            s.values.knobs.held().saves - before
        };
        s.play(1);
        assert_eq!((reads(&mut s), reads(&mut s)), (0, 0), "the song plays, and nothing changed");
        s.values.knobs.held().secret = 7;
        s.session.doc.edit(|p| { p.name = "changed".into(); Ok(()) }).unwrap();
        assert!(reads(&mut s) > 0, "a change of the project");
        assert_eq!(reads(&mut s), 0, "the states of the last copy");
    }

    #[test]
    fn a_noisy_plugin_with_its_window_closed_makes_no_step_once_two_idle_pairs_of_reads_showed_its_noise() {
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
        assert!(!learned(&s));
        s.values.knobs.held().held = false;
        let state = s.state();
        marked(&mut s);
        assert_ne!(s.state(), state, "the first idle pair shows no noise yet: the state is kept");
    }

    #[test]
    fn marks_while_the_window_is_open_teach_no_noise() {
        let mut s = kept(true);
        s.values.knobs.held().open = true;
        for _ in 0..3 {
            let state = s.state();
            marked(&mut s);
            assert_ne!(s.state(), state, "no noise is known: the state is kept");
        }
        assert!(!learned(&s));
    }

    #[test]
    fn a_note_a_gesture_or_a_told_change_between_two_reads_teaches_no_noise() {
        type Use = (&'static str, fn(&Setup) -> Then);
        let uses: [Use; 3] = [
            ("a note", |s| {
                let shared = s.session.engine.handle.shared.clone();
                let slot = s.session.engine.mirror.map().device_slots().get(&s.id).copied().unwrap();
                Box::new(move |_| shared.note_active(slot))
            }),
            ("a gesture", |_| Box::new(|held| held.held = true)),
            ("a told change", |_| {
                Box::new(|held| held.news.push(Change { index: 0, value: 0.7, edit: true, gesture: false, before: Some(0.5) }))
            }),
        ];
        for (use_, then) in uses {
            let mut s = kept(true);
            let at = s.values.knobs.held().saves + 2;
            let then = then(&s);
            s.values.knobs.held().then = Some((at, then));
            marked(&mut s);
            assert!(s.values.knobs.held().then.is_none(), "{use_} came between two reads");
            assert!(!learned(&s), "{use_} between the reads of a pair");
        }
    }

    #[test]
    fn what_a_plugin_takes_or_plays_while_the_song_is_stopped_makes_the_save_read_it() {
        type Act = (&'static str, fn(&mut Setup));
        let acts: [Act; 2] = [
            ("a live note", |s| s.session.live_note(s.part, 60, 0.8, Default::default()).unwrap()),
            ("its own sound, as an effect on a live input makes", |s| s.values.knobs.held().hum = true),
        ];
        for (act, then) in acts {
            let mut s = kept(false);
            s.play(1);
            s.session.capture_states();
            let reads = s.values.knobs.held().saves;
            s.play(1);
            s.session.capture_states();
            assert_eq!(s.values.knobs.held().saves, reads, "a block with nothing in it is no use");
            then(&mut s);
            s.play(1);
            s.session.capture_states();
            assert_eq!(s.values.knobs.held().saves, reads + 1, "after {act}, the save read its state");
        }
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
