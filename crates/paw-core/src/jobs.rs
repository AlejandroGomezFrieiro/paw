//! The background work of the session: one way to start work off the
//! kernel thread, and to know when it ended.
//!
//! A part of the session submits a job ([`Jobs::submit`]): work that runs
//! to its end with no help from the kernel thread, and gives a value. The
//! module keeps the value in the [`Handle`] of the job, then rings the
//! bell of the job's kind, also when the work panics. No part rings by
//! hand for the end of a job.
//!
//! Two adapters run the jobs:
//!
//! - [`Mode::Threads`] (the wall clock): each job starts at once on a
//!   thread of its own, at a lower priority than the kernel and the
//!   window ([`lower_priority`]). A job beside the kernel keeps its
//!   priority.
//! - [`Mode::Stepped`] (the manual clock): a job waits in a queue. The
//!   kernel thread runs the queue at the start of each turn
//!   ([`Jobs::run_queued`]), in the order that the jobs came, each to its
//!   end, before the turn
//!   takes the bells. So a test that steps the clock or settles sees the
//!   end of each job in the next turn, in each run. A wait for one job
//!   ([`Handle::wait`]) runs it at once when it did not start.
//!
//! A job that waits for the kernel thread while it runs (a render that
//! asks for the state of a plugin) cannot wait in the queue: it starts at
//! once on a thread of its own with both adapters ([`Jobs::beside`]). On
//! the stepped adapter its owner waits for its end in the next turn.
//!
//! Each job counts in [`Jobs::ringing`] from its submit until its ring.
//! The check of missed wakes uses it: the result of a job that a turn
//! finds before its ring is not a missed wake, because the ring comes.

use std::collections::VecDeque;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};

use crate::doorbell::{Doorbell, Woken};

/// How the jobs run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Each job starts at once on a thread of its own.
    #[default]
    Threads,
    /// Each job waits in a queue until the next turn runs it.
    Stepped,
}

/// The work of one job, with what it does at its end.
type Work = Box<dyn FnOnce() + Send>;

/// A job in the queue of the stepped adapter. The queue and the handle of
/// the job share it: the first to take the work runs it.
struct Queued {
    work: Mutex<Option<Work>>,
}

impl Queued {
    fn take(&self) -> Option<Work> {
        lock(&self.work).take()
    }
}

#[derive(Default)]
struct Inner {
    mode: Mode,
    doorbell: Doorbell,
    queue: Mutex<VecDeque<Arc<Queued>>>,
    /// For each bit of [`Woken`]: the jobs of that kind that did not ring
    /// yet.
    ringing: [AtomicU32; 32],
}

/// The jobs of a session. Cheap to clone: the clones share the queue and
/// the counts. The default runs each job on a thread and rings nothing:
/// a session with no loop.
#[derive(Clone, Default)]
pub(crate) struct Jobs(Arc<Inner>);

impl Jobs {
    pub(crate) fn new(doorbell: Doorbell, mode: Mode) -> Self {
        Self(Arc::new(Inner { mode, doorbell, ..Inner::default() }))
    }

    pub(crate) fn mode(&self) -> Mode {
        self.0.mode
    }

    /// Run `work` off the kernel thread, as the adapter does. Its value
    /// is in the handle before the bell of `kind` rings. `kind` is one
    /// bit of [`Woken`]. `name` names the thread of the job.
    pub(crate) fn submit<T: Send + 'static>(
        &self,
        kind: Woken,
        name: &'static str,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> std::io::Result<Handle<T>> {
        match self.0.mode {
            Mode::Threads => self.beside(kind, name, move || {
                lower_priority();
                work()
            }),
            Mode::Stepped => {
                let (slot, work) = self.wrap(kind, work);
                let queued = Arc::new(Queued { work: Mutex::new(Some(work)) });
                lock(&self.0.queue).push_back(queued.clone());
                Ok(Handle { slot, queued: Some(queued) })
            }
        }
    }

    /// Run `work` on a thread of its own at once, with both adapters: for
    /// work that waits for the kernel thread while it runs. Its value is
    /// in the handle before the bell of `kind` rings.
    pub(crate) fn beside<T: Send + 'static>(
        &self,
        kind: Woken,
        name: &'static str,
        work: impl FnOnce() -> T + Send + 'static,
    ) -> std::io::Result<Handle<T>> {
        let (slot, work) = self.wrap(kind, work);
        if let Err(err) = std::thread::Builder::new().name(name.into()).spawn(work) {
            self.0.ringing[bit_of(kind)].fetch_sub(1, Ordering::AcqRel);
            return Err(err);
        }
        Ok(Handle { slot, queued: None })
    }

    /// Run the jobs that wait in the queue of the stepped adapter, in the
    /// order that they came, each to its end. A job that one of them
    /// submits waits for the next call. Gives the count of jobs run.
    pub(crate) fn run_queued(&self) -> usize {
        let count = lock(&self.0.queue).len();
        let mut ran = 0;
        for _ in 0..count {
            let Some(queued) = lock(&self.0.queue).pop_front() else { break };
            if run_here(&queued) {
                ran += 1;
            }
        }
        ran
    }

    /// Whether jobs wait in the queue: the next turn has work to do.
    pub(crate) fn has_queued(&self) -> bool {
        !lock(&self.0.queue).is_empty()
    }

    /// The kinds that have a job that did not ring yet.
    pub(crate) fn ringing(&self) -> Woken {
        let mut kinds = Woken::empty();
        for (bit, count) in self.0.ringing.iter().enumerate() {
            if count.load(Ordering::Acquire) > 0 {
                kinds |= Woken::from_bits_retain(1 << bit);
            }
        }
        kinds
    }

    /// The work of a job and what ends it: the value in the slot, then
    /// the ring, then the count of jobs that did not ring goes down.
    fn wrap<T: Send + 'static>(&self, kind: Woken, work: impl FnOnce() -> T + Send + 'static) -> (Arc<Slot<T>>, Work) {
        let bit = bit_of(kind);
        self.0.ringing[bit].fetch_add(1, Ordering::AcqRel);
        let slot = Arc::new(Slot::default());
        let (inner, filled) = (self.0.clone(), slot.clone());
        let bell = self.0.doorbell.bell(kind);
        let work: Work = Box::new(move || {
            filled.fill(catch_unwind(AssertUnwindSafe(work)));
            bell.ring();
            inner.ringing[bit].fetch_sub(1, Ordering::AcqRel);
        });
        (slot, work)
    }
}

/// Run the work of `job` to its end on the calling thread. Gives false
/// when another took the work first. The work catches its own panic. On
/// the thread of Lua the work is not Lua: its time does not count against
/// the callback that waits for it.
fn run_here(job: &Queued) -> bool {
    let Some(work) = job.take() else { return false };
    let _outside = crate::watchdog::outside();
    work();
    true
}

/// Nice 10 for the calling thread: background work gives way to the
/// kernel and the window. On Linux the nice value is per thread.
pub(crate) fn lower_priority() {
    let _ = rustix::process::setpriority_process(None, 10);
}

/// The index of the one bit of `kind`.
fn bit_of(kind: Woken) -> usize {
    debug_assert_eq!(kind.bits().count_ones(), 1, "a job has one kind");
    kind.bits().trailing_zeros() as usize
}

/// Where a job is, as its handle sees it.
enum State<T> {
    Running,
    /// The job ended. The value is gone once its owner took it.
    Ended(Option<std::thread::Result<T>>),
}

/// The value of a job. The end of a job and the check of a waiter both
/// hold the lock of `state`, so a waiter that saw the job run sleeps
/// before the end can notify it.
struct Slot<T> {
    state: Mutex<State<T>>,
    ended: Condvar,
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self { state: Mutex::new(State::Running), ended: Condvar::new() }
    }
}

impl<T> Slot<T> {
    fn fill(&self, value: std::thread::Result<T>) {
        self.fill_then(value, || {});
    }

    /// Put the value, run `ended` while the lock is still held, and then
    /// wake the waiters.
    fn fill_then(&self, value: std::thread::Result<T>, ended: impl FnOnce()) {
        let mut state = lock(&self.state);
        *state = State::Ended(Some(value));
        ended();
        drop(state);
        self.ended.notify_all();
    }
}

/// What a part of the session keeps of a job that it submitted.
#[must_use = "a handle is how the owner of a job knows that it ended"]
pub(crate) struct Handle<T> {
    slot: Arc<Slot<T>>,
    /// The job while it waits in the queue of the stepped adapter.
    queued: Option<Arc<Queued>>,
}

impl<T> Handle<T> {
    /// Whether the job ended: its value is there to take.
    pub(crate) fn is_done(&self) -> bool {
        matches!(*lock(&self.slot.state), State::Ended(_))
    }

    /// The value of the job, once, when it ended. An `Err` is the payload
    /// of a panic of its work.
    pub(crate) fn take(&self) -> Option<std::thread::Result<T>> {
        match &mut *lock(&self.slot.state) {
            State::Running => None,
            State::Ended(value) => value.take(),
        }
    }

    /// A wait for the end of the job that leaves its value in the handle:
    /// for a part of the session that waits for the end while the owner of
    /// the handle takes the value.
    pub(crate) fn end_wait(&self) -> impl Fn() + 'static
    where
        T: 'static,
    {
        let slot = self.slot.clone();
        move || {
            let mut state = lock(&slot.state);
            while matches!(*state, State::Running) {
                state = slot.ended.wait(state).unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    /// Wait for the end of the job and give its value. A job that waits
    /// in the queue of the stepped adapter runs now. None when the value
    /// was taken before.
    pub(crate) fn wait(&self) -> Option<std::thread::Result<T>> {
        if let Some(queued) = &self.queued {
            run_here(queued);
        }
        let mut state = lock(&self.slot.state);
        loop {
            match &mut *state {
                State::Running => state = self.slot.ended.wait(state).unwrap_or_else(PoisonError::into_inner),
                State::Ended(value) => return value.take(),
            }
        }
    }

    /// Like [`Handle::wait`], but gives up after `bound`. A bound of zero
    /// only looks. A job that waits in the stepped queue runs here, with
    /// no bound: only the tests use that adapter.
    pub(crate) fn wait_for(&self, bound: std::time::Duration) -> Waited<T> {
        if let Some(queued) = &self.queued {
            run_here(queued);
        }
        let state = lock(&self.slot.state);
        let (mut state, _) = self
            .slot
            .ended
            .wait_timeout_while(state, bound, |state| matches!(state, State::Running))
            .unwrap_or_else(PoisonError::into_inner);
        match &mut *state {
            State::Running => Waited::Late,
            State::Ended(value) => Waited::Ended(value.take()),
        }
    }
}

/// How a bounded wait for a job ended.
pub(crate) enum Waited<T> {
    /// The job ended: its value, or None when it was taken before.
    Ended(Option<std::thread::Result<T>>),
    /// The job still ran when the bound passed.
    Late,
}

/// A lock of the jobs: no work runs while it is held, so a panic cannot
/// leave its value half changed.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doorbell::Waiter;

    fn jobs(waiter: &Waiter, mode: Mode) -> Jobs {
        Jobs::new(waiter.doorbell().clone(), mode)
    }

    #[test]
    fn a_job_on_a_thread_has_its_value_before_its_ring_and_gives_it_once() {
        let waiter = Waiter::new().unwrap();
        let jobs = jobs(&waiter, Mode::Threads);
        let handle = jobs.submit(Woken::BAKES, "test", || 7).unwrap();
        waiter.wait(None).unwrap();
        assert_eq!(waiter.doorbell().take(), Woken::BAKES);
        assert_eq!(handle.take().map(Result::unwrap), Some(7), "the value is there at the ring");
        assert_eq!(handle.wait().map(Result::unwrap), None, "and is taken once");
    }

    #[test]
    fn a_stepped_job_waits_for_the_run_of_the_queue_and_jobs_run_in_the_order_they_came() {
        let waiter = Waiter::new().unwrap();
        let jobs = jobs(&waiter, Mode::Stepped);
        let order = Arc::new(Mutex::new(Vec::new()));
        let handles: Vec<_> = (0..3)
            .map(|n| {
                let order = order.clone();
                jobs.submit(Woken::HASHES, "test", move || order.lock().unwrap().push(n)).unwrap()
            })
            .collect();
        assert!(handles.iter().all(|h| !h.is_done()), "nothing runs before the queue runs");
        assert_eq!(jobs.ringing(), Woken::HASHES, "the jobs did not ring yet");
        assert!(jobs.has_queued());
        assert_eq!(jobs.run_queued(), 3);
        assert_eq!(*order.lock().unwrap(), [0, 1, 2]);
        assert!(handles.iter().all(Handle::is_done));
        assert_eq!(jobs.ringing(), Woken::empty(), "each job rang");
        assert_eq!(waiter.doorbell().take(), Woken::HASHES);
    }

    #[test]
    fn a_job_that_a_stepped_job_submits_runs_in_the_next_run_of_the_queue() {
        let waiter = Waiter::new().unwrap();
        let jobs = jobs(&waiter, Mode::Stepped);
        let (inner, later) = (jobs.clone(), Arc::new(Mutex::new(None)));
        let keep = later.clone();
        let first = jobs
            .submit(Woken::BAKES, "test", move || {
                *keep.lock().unwrap() = Some(inner.submit(Woken::BAKES, "test", || "second").unwrap());
            })
            .unwrap();
        assert_eq!(jobs.run_queued(), 1);
        assert!(first.is_done());
        let second = later.lock().unwrap().take().unwrap();
        assert!(!second.is_done(), "it waits for the next run");
        assert_eq!(jobs.run_queued(), 1);
        assert_eq!(second.take().map(Result::unwrap), Some("second"));
    }

    #[test]
    fn a_wait_for_a_stepped_job_runs_it_and_the_queue_does_not_run_it_again() {
        let waiter = Waiter::new().unwrap();
        let jobs = jobs(&waiter, Mode::Stepped);
        let handle = jobs.submit(Woken::BAKES, "test", || 3).unwrap();
        assert_eq!(handle.wait().map(Result::unwrap), Some(3));
        assert_eq!(jobs.run_queued(), 0, "the work ran once");
        assert!(!jobs.has_queued());
    }

    #[test]
    fn a_job_beside_starts_at_once_with_the_stepped_adapter() {
        let waiter = Waiter::new().unwrap();
        let jobs = jobs(&waiter, Mode::Stepped);
        let handle = jobs.beside(Woken::RENDER, "test", || 5).unwrap();
        assert!(!jobs.has_queued(), "it does not wait in the queue");
        waiter.wait(None).unwrap();
        assert_eq!(handle.take().map(Result::unwrap), Some(5));
    }

    #[test]
    fn the_end_of_a_job_is_written_under_the_lock_that_a_waiter_checks() {
        let slot: Slot<u8> = Slot::default();
        slot.fill_then(Ok(1), || {
            assert!(slot.state.try_lock().is_err(), "a waiter cannot check between the value and the notify");
        });
        assert!(matches!(*lock(&slot.state), State::Ended(Some(Ok(1)))));
    }

    #[test]
    fn a_stepped_bake_whose_work_panics_ends_its_job_and_rings() {
        let waiter = Waiter::new().unwrap();
        let jobs = jobs(&waiter, Mode::Stepped);
        let mut bakes: crate::bake::scheduler::Scheduler<u32> = crate::bake::scheduler::Scheduler::new(1, 1);
        bakes.set_workers(waiter.doorbell().bell(Woken::BAKES), jobs.clone());
        let started = Arc::new(Mutex::new(None));
        let bake: Arc<dyn crate::bake::scheduler::Bake> = Arc::new(Panics(started.clone()));
        bakes.ask(&1, crate::clock::ScheduleTime::ZERO, move || Some(bake));
        let wants = std::collections::HashMap::from([(1, crate::bake::scheduler::Priority::Background)]);
        bakes.poll(&wants, std::time::Duration::ZERO, crate::clock::ScheduleTime::ZERO);
        let handle = started.lock().unwrap().take().expect("the bake submitted its job");
        assert_eq!(jobs.run_queued(), 1);
        assert!(matches!(handle.take(), Some(Err(_))), "the job ends with the panic");
        assert_eq!(jobs.ringing(), Woken::empty());
        assert_eq!(waiter.doorbell().take(), Woken::BAKES);
    }

    /// A bake whose work panics; it keeps the handle of its job.
    struct Panics(Arc<Mutex<Option<Handle<()>>>>);

    impl crate::bake::scheduler::Bake for Panics {
        fn lane(&self) -> crate::bake::scheduler::Lane {
            crate::bake::scheduler::Lane::Native
        }
        fn what(&self) -> String {
            "panicking".into()
        }
        fn start(self: Arc<Self>, task: crate::bake::scheduler::Task, jobs: &Jobs) -> anyhow::Result<()> {
            let handle = jobs.submit(Woken::BAKES, "test", move || {
                let _task = task;
                panic!("the bake failed")
            })?;
            *self.0.lock().unwrap() = Some(handle);
            Ok(())
        }
    }
}
