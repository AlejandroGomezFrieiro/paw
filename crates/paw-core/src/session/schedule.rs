//! The session on the schedule clock: the time of the turn that runs,
//! which its debounce delays and the watch of the devices wait on, the
//! blocks of the stepped audio backend, which keep step with it, the work
//! that waits for that clock (`paw.api.pending`), the bells of its
//! workers, and the jobs that run its background work.

use super::Session;
use crate::clock::ScheduleTime;
use crate::doorbell::{Doorbell, Woken};
use crate::jobs::{self, Jobs};

/// Work of the session that waits for the schedule clock: a test reads
/// it (`paw.api.pending`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Waiting {
    /// Bakes that wait for their settle.
    pub bakes: usize,
    /// Files changed outside paw that wait for their settle.
    pub files: usize,
}

/// The session on the schedule clock: the time of the turn, the time the
/// engine started, and what wakes the kernel's loop.
#[derive(Default)]
pub(super) struct Clock {
    /// The schedule time of the turn that runs (`Session::set_now`).
    pub now: ScheduleTime,
    /// The schedule time when the engine started: the blocks of the
    /// stepped audio backend count from it. Set at each start of the engine.
    since: ScheduleTime,
    /// Gives the workers of the session their bells
    /// ([`set_doorbell`](Session::set_doorbell)).
    pub bell: Doorbell,
    /// Where the work of the session off the kernel thread runs: on
    /// threads, or stepped with the manual clock.
    pub jobs: Jobs,
}

impl Session {
    /// The schedule time of the turn that runs. The kernel sets it at the
    /// start of each turn, before any work of the turn: each "when" of the
    /// session reads it, and the session reads no clock.
    pub(crate) fn set_now(&mut self, now: ScheduleTime) {
        self.clock.now = now;
    }

    /// Run the blocks of the stepped audio backend up to the time of the
    /// turn: the audio and the clock are one time. Gives the blocks run.
    /// An engine on another backend runs on its own.
    pub(super) fn run_stepped_audio(&mut self) -> u64 {
        let at = self.clock.now - self.clock.since;
        self.engine.stream.run_to(at)
    }

    /// Whether the engine plays on the stepped audio backend: its blocks
    /// keep step with the schedule clock.
    pub(crate) fn is_audio_stepped(&self) -> bool {
        self.engine.stream.is_stepped()
    }

    /// The time on the schedule clock at which `blocks` more blocks of the
    /// stepped audio backend have ended, or None when the engine runs on
    /// its own.
    pub(crate) fn stepped_end_of(&self, blocks: u64) -> Option<ScheduleTime> {
        self.engine.stream.end_of(blocks).map(|end| self.clock.since + end)
    }

    /// The engine restarted: its blocks count from the time of the turn.
    pub(super) fn steps_restart(&mut self) {
        self.clock.since = self.clock.now;
    }

    /// Give the workers of the session their bells, and the jobs that
    /// run in `mode`: what they ring wakes the kernel's loop. The kernel
    /// calls it once, at the start.
    pub(crate) fn set_doorbell(&mut self, doorbell: Doorbell, mode: jobs::Mode) {
        let jobs = Jobs::new(doorbell.clone(), mode);
        self.sounds.audio.renders.set_workers(doorbell.bell(Woken::BAKES), jobs.clone());
        self.sounds.audio.decodes.set_workers(doorbell.bell(Woken::BAKES), jobs.clone());
        self.freezes.set_workers(doorbell.bell(Woken::BAKES), jobs.clone());
        self.sounds.sources.set_workers(doorbell.bell(Woken::HASHES), jobs.clone());
        self.files_watch.set_doorbell(doorbell.clone());
        self.clock.bell = doorbell;
        self.clock.jobs = jobs;
    }

    /// Where the work of the session off the kernel thread runs.
    pub(crate) fn jobs(&self) -> &Jobs {
        &self.clock.jobs
    }

    /// The work that waits for the schedule clock.
    pub(crate) fn waiting(&self) -> Waiting {
        Waiting { bakes: self.sounds.audio.renders.summary().waiting, files: self.files_watch.waiting() }
    }
}
