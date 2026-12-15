//! The bake scheduler: what the project wants made, made in the order the
//! user hears it, off the kernel thread.
//!
//! Each poll gives the keys the project wants now, each with a
//! [`Priority`]. A key is made once it has been wanted for a moment (the
//! settle), so a value dragged through many values bakes the last one
//! only. A key that is no longer wanted stops waiting, or, when it is
//! being made, is told to stop. Bakes run in two lanes ([`Lane`]), each of
//! a few at a time; a bake for what is about to play or what a window
//! shows takes the place of the oldest background bake when its lane is
//! full.
//!
//! The kernel never waits: a bake ends by a message that the next poll
//! takes in, and the keys whose state changed are in
//! [`finished`](Scheduler::finished) for the session to build again what
//! plays them.
//!
//! The [`Gate`] decides which waiting bakes may start. The session closes
//! it when a project opens: until the first edit, only a bake that an
//! action of the user waits for starts, and the others are held.
#![expect(clippy::allow_attributes, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::collections::{HashMap, VecDeque};
use std::hash::Hash;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};

use paw_engine::Bell;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use anyhow::Result;

use crate::jobs::Jobs;
use paw_engine::AudioData;

use super::store::Entry;
use crate::clock::ScheduleTime;
use crate::peaks::Summary;

/// How long a key must be wanted before it is made.
pub(crate) const SETTLE: Duration = Duration::from_millis(150);

/// Bakes made that nothing wants any more, kept anyway for undo.
const SPARE: usize = 8;

/// How soon a bake is wanted, least first: the owner's order. An export
/// waits for all of its parts whatever the order; the ear does not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum Priority {
    /// The rest of the project, so that it is ready before it plays.
    #[default]
    Background,
    /// A running render, freeze or export waits for it.
    Export,
    /// A view shows it.
    Visible,
    /// The next seconds after the playhead (or the cursor, stopped).
    Playing,
}

impl Priority {
    /// Why a bake of this priority is wanted, as `:bakes` says it.
    pub(crate) fn why(self) -> &'static str {
        match self {
            Self::Background => "background",
            Self::Export => "export",
            Self::Visible => "visible",
            Self::Playing => "playing",
        }
    }
}

/// Which waiting bakes may start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Gate {
    /// All of them.
    Open,
    /// Only those that an action of the user waits for: what the song
    /// plays now ([`Priority::Playing`]) and what a render waits for
    /// ([`Priority::Export`]). The others are held.
    Closed,
}

impl Gate {
    fn lets(self, priority: Priority) -> bool {
        match self {
            Self::Open => true,
            Self::Closed => matches!(priority, Priority::Playing | Priority::Export),
        }
    }
}

/// Where a bake runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lane {
    /// A function on a worker thread of paw's (`bake::native`).
    Native,
    /// A helper process, read on the kernel's I/O runtime (`bake::helper`).
    #[cfg_attr(not(feature = "native"), expect(dead_code, reason = "only the helper lane uses it, and a build without the feature native has none"))]
    Helper,
}

impl Lane {
    fn index(self) -> usize {
        self as usize
    }
}

/// What a bake made.
pub(crate) enum Made {
    /// Sound to play, mapped from its entry when it is large.
    Sound(Arc<AudioData>),
    /// A cache entry: a helper's files.
    Entry(Entry),
    /// A sound file decoded, at the rate it plays at, with its overview.
    Decoded(crate::sync::Decoded),
    /// A file written where the bake was told to, when no cache can keep
    /// it.
    File(std::path::PathBuf),
}

/// Makes one thing. Runs off the kernel thread; never touches the model.
pub(crate) trait Bake: Send + Sync + 'static {
    fn lane(&self) -> Lane;
    /// What it makes, for messages: "stretching drums.wav".
    fn what(&self) -> String;
    /// Whether its result is kept in the bake cache, so that it makes
    /// nothing: a closed gate lets it start, with no settle. Cheap: it runs
    /// on the kernel thread, once, when the bake is asked for.
    fn kept(&self) -> bool {
        false
    }
    /// Start the work where its lane runs, and return at once. Work off
    /// the kernel thread is a job of `jobs`. The work ends by
    /// [`Task::end`]; it looks at [`Task::cancelled`] as it goes.
    fn start(self: Arc<Self>, task: Task, jobs: &Jobs) -> Result<()>;
}

/// What a running bake and the scheduler share.
#[derive(Default)]
struct Shared {
    cancel: AtomicBool,
    woken: tokio::sync::Notify,
    /// How far it is, in millionths.
    progress: AtomicU32,
    /// Sound playable while it is made, from its start.
    partial: OnceLock<Arc<AudioData>>,
    /// The cache entry it makes or found, so that it is pinned.
    entry: OnceLock<String>,
    /// The helper's process, while it runs.
    pid: AtomicU32,
    /// The bake found its result kept in the cache, and made nothing.
    kept: AtomicBool,
    /// The overview of the sound it made, made on its thread.
    summary: OnceLock<Arc<Summary>>,
}

/// A running bake's side of the scheduler.
pub(crate) struct Task {
    shared: Arc<Shared>,
    serial: u64,
    ended: Sender<Ended>,
    /// Tells the main loop that the bake ended, or has sound to play.
    bell: Bell,
    /// What it makes ([`Bake::what`]), for the error of a task that is lost.
    what: String,
    /// [`Task::end`] ran: the drop has nothing to say.
    ended_by_work: bool,
}

struct Ended {
    serial: u64,
    result: Result<Made>,
}

impl Task {
    /// Set when nothing wants the bake any more: stop, and end with any error.
    pub(crate) fn stop_flag(&self) -> &AtomicBool {
        &self.shared.cancel
    }

    /// Sound that plays while it is made (a growing sink's): what plays the
    /// bake switches to it.
    pub(crate) fn partial(&self, data: Arc<AudioData>) {
        if self.shared.partial.set(data).is_ok() {
            self.bell.ring();
        }
    }

    /// The cache entry the bake makes or found (`EntryKey::id`).
    pub(crate) fn entry(&self, id: String) {
        let _ = self.shared.entry.set(id);
    }

    /// The bake found its result kept in the cache, and made nothing.
    pub(crate) fn kept(&self) {
        self.shared.kept.store(true, Ordering::Relaxed);
    }

    /// The overview of the sound the bake made, so that the kernel need
    /// not make it.
    pub(crate) fn summary(&self, summary: Summary) {
        let _ = self.shared.summary.set(Arc::new(summary));
    }

    pub(crate) fn cancelled(&self) -> bool {
        self.shared.cancel.load(Ordering::Relaxed)
    }

    /// The bake ended: what it made, or why not.
    pub(crate) fn end(mut self, result: Result<Made>) {
        self.ended_by_work = true;
        self.send(result);
    }

    fn send(&self, result: Result<Made>) {
        // A scheduler that is gone wants nothing.
        let _ = self.ended.send(Ended { serial: self.serial, result });
        self.bell.ring();
    }
}

/// A task that is dropped with no end (its work panicked, returned early,
/// or was dropped in a queue) ends its bake with an error: each wait on
/// the bake then ends, and the user reads what to do.
impl Drop for Task {
    fn drop(&mut self) {
        if self.ended_by_work {
            return;
        }
        let how = if std::thread::panicking() { "failed with an internal error" } else { "stopped before it finished" };
        let what = &self.what;
        self.send(Err(anyhow::anyhow!("{what} {how}: try again, and report it if it happens again")));
    }
}

/// What the helper lane tells of a running bake.
#[cfg_attr(not(feature = "native"), expect(dead_code, reason = "only the helper lane uses it, and a build without the feature native has none"))]
impl Task {
    /// Wait until the bake is cancelled (for a helper's task).
    pub(crate) async fn until_cancelled(&self) {
        while !self.cancelled() {
            self.shared.woken.notified().await;
        }
    }

    /// How far the bake is, from 0 to 1. A change rings the main loop,
    /// so that what shows the progress shows the new value.
    pub(crate) fn progress(&self, fraction: f64) {
        let millionths = (fraction.clamp(0.0, 1.0) * 1e6) as u32;
        if self.shared.progress.swap(millionths, Ordering::Relaxed) != millionths {
            self.bell.ring();
        }
    }

    /// The helper's process id, while it runs.
    pub(crate) fn pid(&self, pid: u32) {
        self.shared.pid.store(pid, Ordering::Relaxed);
    }
}

/// A bake made, with its waveform overview once one was asked for.
pub(crate) struct Ready {
    made: Made,
    summary: Option<Arc<Summary>>,
    /// Found kept in the cache, not made.
    kept: bool,
}

impl Ready {
    pub(crate) fn sound(&self) -> Option<&Arc<AudioData>> {
        match &self.made {
            Made::Sound(data) => Some(data),
            Made::Entry(_) | Made::Decoded(_) | Made::File(_) => None,
        }
    }

    #[allow(dead_code, reason = "the helper lane has no bake yet")]
    pub(crate) fn entry(&self) -> Option<&Entry> {
        match &self.made {
            Made::Entry(entry) => Some(entry),
            Made::Sound(_) | Made::Decoded(_) | Made::File(_) => None,
        }
    }

    /// The overview of the sound, when its bake made one.
    pub(crate) fn summary(&self) -> Option<Arc<Summary>> {
        self.summary.clone()
    }
}

/// The times are schedule times, as the session gives them to `ask` and
/// `poll`.
enum State {
    /// Wanted since then.
    Waiting(ScheduleTime),
    /// Being made; `told` once its partial sound was noted in `finished`.
    Running {
        shared: Arc<Shared>,
        serial: u64,
        /// Wanted since then; started then.
        since: ScheduleTime,
        started: ScheduleTime,
        told: bool,
    },
    Done(Ready),
    /// It could not be made, for this reason, which was told once.
    Failed(String),
}

struct Job {
    /// Kept while it waits or runs, to start it (again, when preempted).
    bake: Option<Arc<dyn Bake>>,
    /// Its result is kept in the cache ([`Bake::kept`]): it starts at once,
    /// whatever the gate.
    kept: bool,
    /// What it makes, as its bake says it ([`Bake::what`]).
    what: String,
    priority: Priority,
    state: State,
}

impl Job {
    /// How long it waits before it starts: a kept result does not wait.
    fn settle(&self, settle: Duration) -> Duration {
        if self.kept { Duration::ZERO } else { settle }
    }
}

/// Where a key's bake is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Status {
    /// Not asked for.
    Unknown,
    /// Wanted, not started yet.
    Waiting,
    /// Wanted, and the [`Gate`] does not let it start.
    Held,
    /// Being made.
    Running,
    Ready,
    Failed,
}

/// How much is being baked, for the status line and `bake.progress`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Busy {
    pub running: usize,
    /// Those that wait for their settle or for a place in their lane.
    pub waiting: usize,
    /// Those that the gate holds: they wait for no time.
    pub held: usize,
    /// Of the running ones together, 0 to 1.
    pub fraction: f64,
}

impl std::ops::Add for Busy {
    type Output = Self;

    /// The bakes of two schedulers together: the fraction of the running
    /// ones is the mean over all of them.
    fn add(self, other: Self) -> Self {
        let running = self.running + other.running;
        let sum = self.fraction * self.running as f64 + other.fraction * other.running as f64;
        Self {
            running,
            waiting: self.waiting + other.waiting,
            held: self.held + other.held,
            fraction: if running == 0 { 0.0 } else { sum / running as f64 },
        }
    }
}

/// One bake as the scheduler holds it, for a list of the bakes.
#[derive(Debug, PartialEq)]
pub(crate) struct Row<'a, K> {
    pub key: &'a K,
    pub what: &'a str,
    pub status: Status,
    /// The most that the project wanted it for, at the last poll.
    pub priority: Priority,
    /// From 0 to 1.
    pub progress: f64,
    /// Why it could not be made.
    pub error: Option<&'a str>,
    /// Its result was found kept in the cache: nothing was made.
    pub kept: bool,
}

pub(crate) struct Scheduler<K> {
    jobs: HashMap<K, Job>,
    /// Bakes made, oldest first, for dropping the oldest unwanted ones.
    made: VecDeque<K>,
    /// The cache entries of the keys, as their bakes told them.
    entries: HashMap<K, String>,
    /// Bakes at once, per lane.
    lanes: [usize; 2],
    serial: u64,
    ended: (Sender<Ended>, Receiver<Ended>),
    /// Ends that [`wait_for_an_end`](Self::wait_for_an_end) took from
    /// `ended`, for the next poll.
    received: Vec<Ended>,
    /// What each bake rings as it ends ([`set_workers`](Self::set_workers)).
    bell: Bell,
    /// Where the bakes run.
    workers: Jobs,
    gate: Gate,
    /// Why bakes failed, not yet told.
    pub failures: Vec<String>,
    /// Keys started (with sound to play), made or failed since the session
    /// last looked: what plays them is to be built again.
    pub finished: Vec<K>,
    /// Bakes started, ever: for tests and `:checkhealth`.
    pub started: usize,
}

/// One bake on a thread and two helpers at once. The session gives the
/// count of the machine (`Threads::bakes`).
impl<K> Default for Scheduler<K> {
    fn default() -> Self {
        Self::new(1, 2)
    }
}

impl<K> Scheduler<K> {
    /// At most `native` bakes on threads and `helpers` helper processes at once.
    pub(crate) fn new(native: usize, helpers: usize) -> Self {
        Self {
            jobs: HashMap::new(),
            made: VecDeque::new(),
            entries: HashMap::new(),
            lanes: [native.max(1), helpers.max(1)],
            serial: 0,
            ended: channel(),
            received: Vec::new(),
            bell: Bell::none(),
            workers: Jobs::default(),
            gate: Gate::Open,
            failures: Vec::new(),
            finished: Vec::new(),
            started: 0,
        }
    }
}

impl<K> Scheduler<K> {
    /// The bakes started from now run as jobs of `jobs`, and ring `bell`
    /// as they end, or as they have sound to play.
    pub(crate) fn set_workers(&mut self, bell: Bell, jobs: Jobs) {
        self.bell = bell;
        self.workers = jobs;
    }
}

impl<K: Clone + Eq + Hash> Scheduler<K> {
    /// Ask for `key` at `now`; when it is not known, it waits, to be made
    /// by the bake `make` gives (none: nothing to make it from).
    pub(crate) fn ask(&mut self, key: &K, now: ScheduleTime, make: impl FnOnce() -> Option<Arc<dyn Bake>>) {
        if self.jobs.contains_key(key) {
            return;
        }
        if let Some(bake) = make() {
            let job = Job {
                what: bake.what(),
                kept: bake.kept(),
                bake: Some(bake),
                priority: Priority::Background,
                state: State::Waiting(now),
            };
            self.jobs.insert(key.clone(), job);
        }
    }

    /// Whether `key` has been asked for (and not dropped since).
    pub(crate) fn known(&self, key: &K) -> bool {
        self.jobs.contains_key(key)
    }

    /// The sound of `key`: made, or as far as it is made.
    pub(crate) fn sound(&self, key: &K) -> Option<Arc<AudioData>> {
        match &self.jobs.get(key)?.state {
            State::Done(ready) => ready.sound().cloned(),
            State::Running { shared, .. } => shared.partial.get().cloned(),
            _ => None,
        }
    }

    /// Take what was made for `key` out of the scheduler: the key is then
    /// not known.
    pub(crate) fn take(&mut self, key: &K) -> Option<Made> {
        if !matches!(self.jobs.get(key)?.state, State::Done(_)) {
            return None;
        }
        self.made.retain(|k| k != key);
        let State::Done(ready) = self.jobs.remove(key)?.state else { unreachable!("checked above") };
        Some(ready.made)
    }

    /// What was made for `key`.
    pub(crate) fn ready(&mut self, key: &K) -> Option<&mut Ready> {
        match &mut self.jobs.get_mut(key)?.state {
            State::Done(ready) => Some(ready),
            _ => None,
        }
    }

    pub(crate) fn status(&self, key: &K) -> Status {
        self.jobs.get(key).map_or(Status::Unknown, |job| self.status_of(job))
    }

    /// Whether the gate lets `job` start: a kept result always may.
    fn may_start(&self, job: &Job) -> bool {
        job.kept || self.gate.lets(job.priority)
    }

    fn status_of(&self, job: &Job) -> Status {
        match job.state {
            State::Waiting(_) if self.may_start(job) => Status::Waiting,
            State::Waiting(_) => Status::Held,
            State::Running { .. } => Status::Running,
            State::Done(_) => Status::Ready,
            State::Failed(_) => Status::Failed,
        }
    }

    /// Each bake asked for and not dropped: what it makes, where it is, why
    /// it is wanted, how far it is, and why it failed. In no order.
    pub(crate) fn rows(&self) -> impl Iterator<Item = Row<'_, K>> {
        self.jobs.iter().map(|(key, job)| Row {
            key,
            what: &job.what,
            status: self.status_of(job),
            priority: job.priority,
            progress: self.progress(key),
            error: match &job.state {
                State::Failed(why) => Some(why.as_str()),
                _ => None,
            },
            kept: matches!(&job.state, State::Done(ready) if ready.kept),
        })
    }

    pub(crate) fn gate(&self) -> Gate {
        self.gate
    }

    /// Let the waiting bakes start, all or only some ([`Gate`]), from the
    /// next poll.
    pub(crate) fn set_gate(&mut self, gate: Gate) {
        self.gate = gate;
    }

    /// Forget the bakes that failed, so that what wants them asks again:
    /// they are in [`finished`](Self::finished). Gives how many.
    pub(crate) fn retry(&mut self) -> usize {
        let failed: Vec<K> = self
            .jobs
            .iter()
            .filter(|(_, job)| matches!(job.state, State::Failed(_)))
            .map(|(key, _)| key.clone())
            .collect();
        for key in &failed {
            self.jobs.remove(key);
        }
        let count = failed.len();
        self.finished.extend(failed);
        count
    }

    /// How much of `key` is made, from 0 to 1.
    pub(crate) fn progress(&self, key: &K) -> f64 {
        match self.jobs.get(key).map(|j| &j.state) {
            Some(State::Done(_)) => 1.0,
            Some(State::Running { shared, .. }) => fraction(shared),
            _ => 0.0,
        }
    }

    /// When the first bake that waits has waited `settle`, on the schedule
    /// clock: the next poll after it starts that bake. A held bake waits for
    /// no time.
    pub(crate) fn next_due(&self, settle: Duration) -> Option<ScheduleTime> {
        self.jobs
            .values()
            .filter_map(|job| match job.state {
                State::Waiting(since) if self.may_start(job) => Some(since + job.settle(settle)),
                _ => None,
            })
            .min()
    }

    /// Whether anything waits or is being made.
    pub(crate) fn busy(&self) -> bool {
        self.jobs
            .values()
            .any(|j| matches!(j.state, State::Waiting(_) | State::Running { .. }))
    }

    /// How much is being baked now.
    pub(crate) fn summary(&self) -> Busy {
        let mut busy = Busy::default();
        let mut sum = 0.0;
        for job in self.jobs.values() {
            match &job.state {
                State::Waiting(_) if self.may_start(job) => busy.waiting += 1,
                State::Waiting(_) => busy.held += 1,
                State::Running { shared, .. } if !shared.cancel.load(Ordering::Relaxed) => {
                    busy.running += 1;
                    sum += fraction(shared);
                }
                _ => {}
            }
        }
        busy.fraction = if busy.running == 0 { 0.0 } else { sum / busy.running as f64 };
        busy
    }

    /// Whether any of `keys` still waits, is held or is being made.
    pub(crate) fn making<'a>(&self, mut keys: impl Iterator<Item = &'a K>) -> bool
    where
        K: 'a,
    {
        keys.any(|k| matches!(self.status(k), Status::Waiting | Status::Held | Status::Running))
    }

    /// Whether a key that `matches` takes waits, is held or is being made.
    pub(crate) fn making_any(&self, matches: impl Fn(&K) -> bool) -> bool {
        self.jobs
            .iter()
            .any(|(key, job)| matches!(job.state, State::Waiting(_) | State::Running { .. }) && matches(key))
    }

    /// The cache entries of `keys` that are known, for pinning.
    pub(crate) fn entries<'a>(&'a self, keys: impl Iterator<Item = &'a K> + 'a) -> impl Iterator<Item = &'a String> + 'a {
        keys.filter_map(|k| self.entries.get(k))
    }

    /// Take in the bakes that ended, drop what `wants` lacks, start what has
    /// waited `settle` at `now`, the most wanted first, and drop spare
    /// bakes. Gives true when a bake ended or has sound to play: the news
    /// that a bake rings for.
    pub(crate) fn poll(&mut self, wants: &HashMap<K, Priority>, settle: Duration, now: ScheduleTime) -> bool {
        let ended = self.take_ended(wants);
        self.drop_unwanted(wants);
        let partial = self.tell_partials();
        self.start_due(settle, now);
        self.drop_spare(wants);
        ended || partial
    }

    /// Gives true when a bake ended.
    fn take_ended(&mut self, wants: &HashMap<K, Priority>) -> bool {
        let mut news = false;
        let ended: Vec<Ended> = self.received.drain(..).chain(self.ended.1.try_iter()).collect();
        for Ended { serial, result } in ended {
            news = true;
            let key = self.jobs.iter().find_map(|(key, job)| match &job.state {
                State::Running { serial: s, .. } if *s == serial => Some(key.clone()),
                // A bake preempted, or dropped: its end is no news.
                _ => None,
            });
            let Some(key) = key else { continue };
            let job = self.jobs.remove(&key).expect("found above");
            let State::Running { shared, .. } = job.state else { unreachable!() };
            if let Some(entry) = shared.entry.get() {
                self.entries.insert(key.clone(), entry.clone());
            }
            if shared.cancel.load(Ordering::Relaxed) {
                // Wanted again since it was told to stop: what plays it is
                // built again, which asks for it anew.
                if wants.contains_key(&key) {
                    self.finished.push(key);
                }
                continue;
            }
            let state = match result {
                Ok(made) => {
                    self.made.push_back(key.clone());
                    let summary = shared.summary.get().cloned();
                    State::Done(Ready { made, summary, kept: shared.kept.load(Ordering::Relaxed) })
                }
                Err(err) => {
                    let why = format!("{err:#}");
                    self.failures.push(format!("{}: {why}", job.what));
                    State::Failed(why)
                }
            };
            self.jobs.insert(key.clone(), Job { bake: None, kept: false, what: job.what, priority: job.priority, state });
            self.finished.push(key);
        }
        news
    }

    /// Block until a running bake ends, at most `limit` (None: no limit),
    /// for a caller on the kernel thread that must have the bakes now. The
    /// caller polls with no settle before each wait, so that each bake has
    /// the priority that it wants. The end waits for the next [`poll`](Self::poll). On the stepped adapter
    /// the queued jobs run first, and their ends are there at once. Gives
    /// false at the limit, or when no bake runs or can start: then no end
    /// comes.
    pub(crate) fn wait_for_an_end(&mut self, limit: Option<Duration>) -> bool {
        if self.workers.run_queued() > 0 || !self.received.is_empty() {
            return true;
        }
        let running = self.jobs.values().any(|job| matches!(job.state, State::Running { .. }));
        if !running {
            return self.jobs.values().any(|job| matches!(job.state, State::Waiting(_)) && self.may_start(job));
        }
        let ended = match limit {
            Some(limit) => self.ended.1.recv_timeout(limit).ok(),
            None => self.ended.1.recv().ok(),
        };
        ended.map(|ended| self.received.push(ended)).is_some()
    }

    /// Drop the waiting bakes nothing wants and tell the running ones to
    /// stop; the rest take their priority from `wants`.
    fn drop_unwanted(&mut self, wants: &HashMap<K, Priority>) {
        self.jobs.retain(|key, job| {
            let wanted = wants.get(key);
            if let Some(&priority) = wanted {
                job.priority = priority;
            }
            match &job.state {
                State::Waiting(_) => wanted.is_some(),
                State::Running { shared, .. } => {
                    if wanted.is_none() {
                        cancel(shared);
                    }
                    true
                }
                State::Done(_) | State::Failed(_) => true,
            }
        });
    }

    /// Note the running bakes whose sound plays from now. Gives true when
    /// one has.
    fn tell_partials(&mut self) -> bool {
        let mut news = false;
        for (key, job) in &mut self.jobs {
            if let State::Running { shared, told, .. } = &mut job.state
                && !*told
                && shared.partial.get().is_some()
            {
                *told = true;
                news = true;
                self.finished.push(key.clone());
            }
        }
        news
    }

    /// Start the bakes that have waited `settle`, the most wanted and then
    /// the oldest first, as many as their lanes allow. A bake for what is
    /// about to play or what a window shows takes the place of the oldest
    /// background bake.
    fn start_due(&mut self, settle: Duration, now: ScheduleTime) {
        let mut due: Vec<(Priority, ScheduleTime, K)> = self
            .jobs
            .iter()
            .filter_map(|(key, job)| match job.state {
                State::Waiting(since) if now - since >= job.settle(settle) && self.may_start(job) => {
                    Some((job.priority, since, key.clone()))
                }
                _ => None,
            })
            .collect();
        due.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        for (priority, _, key) in due {
            let Some(lane) = self.jobs[&key].bake.as_ref().map(|b| b.lane()) else {
                continue;
            };
            if self.running(lane) >= self.lanes[lane.index()]
                && !(priority >= Priority::Visible && self.preempt(lane))
            {
                continue;
            }
            self.start(&key, now);
        }
    }

    /// Bakes running in `lane`, not told to stop.
    fn running(&self, lane: Lane) -> usize {
        self.jobs
            .values()
            .filter(|j| match &j.state {
                State::Running { shared, .. } => {
                    !shared.cancel.load(Ordering::Relaxed)
                        && j.bake.as_ref().is_some_and(|b| b.lane() == lane)
                }
                _ => false,
            })
            .count()
    }

    /// Stop the oldest background bake of `lane` and put it back to wait.
    fn preempt(&mut self, lane: Lane) -> bool {
        let oldest = self
            .jobs
            .iter()
            .filter_map(|(key, job)| match &job.state {
                State::Running { shared, started, .. }
                    if job.priority == Priority::Background
                        && !shared.cancel.load(Ordering::Relaxed)
                        && job.bake.as_ref().is_some_and(|b| b.lane() == lane) =>
                {
                    Some((*started, key.clone()))
                }
                _ => None,
            })
            .min_by_key(|(started, _)| *started);
        let Some((_, key)) = oldest else {
            return false;
        };
        let job = self.jobs.get_mut(&key).expect("found above");
        let State::Running { shared, since, .. } = &job.state else { unreachable!() };
        cancel(shared);
        // It starts again from the start when its turn comes; what plays
        // it plays its preview again meanwhile.
        job.state = State::Waiting(*since);
        self.finished.push(key);
        true
    }

    fn start(&mut self, key: &K, now: ScheduleTime) {
        let job = self.jobs.get_mut(key).expect("a due key");
        let bake = job.bake.clone().expect("a waiting bake has its bake");
        self.serial += 1;
        let shared = Arc::new(Shared::default());
        let task = Task { shared: shared.clone(), serial: self.serial, ended: self.ended.0.clone(), bell: self.bell.clone(), what: job.what.clone(), ended_by_work: false };
        let State::Waiting(since) = job.state else { unreachable!("only a waiting bake starts") };
        match bake.start(task, &self.workers) {
            Ok(()) => {
                self.started += 1;
                job.state = State::Running { shared, serial: self.serial, since, started: now, told: false };
            }
            Err(err) => {
                let why = format!("{err:#}");
                self.failures.push(format!("{}: {why}", job.what));
                job.state = State::Failed(why);
                job.bake = None;
                self.finished.push(key.clone());
            }
        }
    }

    /// Bakes nothing wants any more, past a few kept for undo.
    fn drop_spare(&mut self, wants: &HashMap<K, Priority>) {
        let unwanted: Vec<K> = self.made.iter().filter(|k| !wants.contains_key(k)).cloned().collect();
        if unwanted.len() > SPARE {
            for key in &unwanted[..unwanted.len() - SPARE] {
                self.jobs.remove(key);
            }
            let jobs = &self.jobs;
            self.made.retain(|k| jobs.contains_key(k));
        }
    }

    /// True when nothing is made or being made.
    pub(crate) fn is_empty(&self) -> bool {
        self.jobs.is_empty() && self.made.is_empty()
    }

    /// Forget the bakes of keys that `keep` refuses; a running one is told
    /// to stop, and dropped once it has.
    pub(crate) fn retain(&mut self, keep: impl Fn(&K) -> bool) {
        self.jobs.retain(|key, job| match &job.state {
            State::Running { shared, .. } => {
                if !keep(key) {
                    cancel(shared);
                }
                true
            }
            _ => keep(key),
        });
        let jobs = &self.jobs;
        self.made.retain(|k| jobs.contains_key(k));
    }
}

fn cancel(shared: &Shared) {
    shared.cancel.store(true, Ordering::Relaxed);
    shared.woken.notify_one();
}

fn fraction(shared: &Shared) -> f64 {
    match shared.partial.get() {
        Some(made) => made.seconds() / made.whole_seconds().max(1e-9),
        None => f64::from(shared.progress.load(Ordering::Relaxed)) / 1e6,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::sync::Mutex;


    /// A bake that runs until the test ends: it keeps its task and never
    /// ends it, so no thread runs and nothing waits.
    #[derive(Default)]
    struct Hold(Mutex<Vec<Task>>);

    impl Bake for Hold {
        fn lane(&self) -> Lane {
            Lane::Native
        }
        fn what(&self) -> String {
            "holding".into()
        }
        fn start(self: Arc<Self>, task: Task, _: &Jobs) -> Result<()> {
            self.0.lock().unwrap().push(task);
            Ok(())
        }
    }

    fn hold() -> Option<Arc<dyn Bake>> {
        Some(Arc::new(Hold::default()))
    }

    #[test]
    fn a_bake_that_ends_rings_and_the_next_poll_has_news() {
        let waiter = crate::doorbell::Waiter::new().unwrap();
        let mut bakes: Scheduler<u32> = Scheduler::new(1, 1);
        bakes.set_workers(waiter.doorbell().bell(crate::doorbell::Woken::BAKES), Jobs::default());
        let held = Arc::new(Hold::default());
        let bake = held.clone();
        bakes.ask(&1, ScheduleTime::ZERO, move || Some(bake as Arc<dyn Bake>));
        let wants = HashMap::from([(1, Priority::Background)]);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        let task = held.0.lock().unwrap().pop().expect("the bake started");
        std::thread::spawn(move || task.end(Err(anyhow::anyhow!("it failed")))).join().unwrap();
        waiter.wait(None).unwrap();
        assert_eq!(waiter.doorbell().take(), crate::doorbell::Woken::BAKES);
        assert!(bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO), "the end is news");
        assert!(!bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO), "once");
    }

    #[test]
    fn a_wait_for_an_end_blocks_until_a_bake_on_another_thread_ends_and_the_next_poll_takes_it() {
        let mut bakes: Scheduler<u32> = Scheduler::new(1, 1);
        let held = Arc::new(Hold::default());
        let bake = held.clone();
        bakes.ask(&1, ScheduleTime::ZERO, move || Some(bake as Arc<dyn Bake>));
        let wants = HashMap::from([(1, Priority::Export)]);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        let task = held.0.lock().unwrap().pop().expect("the bake started");
        let ender = std::thread::spawn(move || task.end(Err(anyhow::anyhow!("it failed"))));
        assert!(bakes.wait_for_an_end(None), "the end came");
        ender.join().unwrap();
        assert!(bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO), "the end is news");
        assert_eq!(bakes.status(&1), Status::Failed);
    }

    #[test]
    fn a_wait_for_an_end_with_no_bake_that_runs_gives_whether_one_can_start() {
        let mut bakes: Scheduler<u32> = Scheduler::new(1, 1);
        assert!(!bakes.wait_for_an_end(None), "no bake: no end comes");
        bakes.ask(&1, ScheduleTime::ZERO, hold);
        assert!(bakes.wait_for_an_end(None), "a bake that waits starts at the next poll");
        bakes.set_gate(Gate::Closed);
        bakes.poll(&HashMap::from([(1, Priority::Background)]), Duration::ZERO, ScheduleTime::ZERO);
        assert_eq!(bakes.status(&1), Status::Held);
        assert!(!bakes.wait_for_an_end(None), "a held bake does not start: no end comes");
    }

    /// A bake whose work is a job that ends at once with a file.
    struct Quick;

    impl Bake for Quick {
        fn lane(&self) -> Lane {
            Lane::Native
        }
        fn what(&self) -> String {
            "quick".into()
        }
        fn start(self: Arc<Self>, task: Task, jobs: &Jobs) -> Result<()> {
            let _ = jobs.submit(crate::doorbell::Woken::BAKES, "test", move || task.end(Ok(Made::File("made.wav".into()))))?;
            Ok(())
        }
    }

    #[test]
    fn a_wait_for_an_end_on_the_stepped_adapter_runs_the_queued_bake() {
        let waiter = crate::doorbell::Waiter::new().unwrap();
        let mut bakes: Scheduler<u32> = Scheduler::new(1, 1);
        let jobs = Jobs::new(waiter.doorbell().clone(), crate::jobs::Mode::Stepped);
        bakes.set_workers(waiter.doorbell().bell(crate::doorbell::Woken::BAKES), jobs);
        bakes.ask(&1, ScheduleTime::ZERO, || Some(Arc::new(Quick) as Arc<dyn Bake>));
        let wants = HashMap::from([(1, Priority::Export)]);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        assert_eq!(bakes.status(&1), Status::Running, "its job waits in the queue");
        assert!(bakes.wait_for_an_end(None));
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        assert_eq!(bakes.status(&1), Status::Ready);
    }

    /// How a bake loses its task: it drops it, or its job panics.
    #[derive(Clone, Copy)]
    enum Loses {
        Drop,
        Panic,
    }

    struct Lost(Loses);

    impl Bake for Lost {
        fn lane(&self) -> Lane {
            Lane::Native
        }
        fn what(&self) -> String {
            "losing a task".into()
        }
        fn start(self: Arc<Self>, task: Task, jobs: &Jobs) -> Result<()> {
            match self.0 {
                Loses::Drop => drop(task),
                Loses::Panic => {
                    let _ = jobs.submit(crate::doorbell::Woken::BAKES, "test", move || {
                        let _task = task;
                        panic!("the work broke");
                    })?;
                }
            }
            Ok(())
        }
    }

    fn stepped(bakes: &mut Scheduler<u32>) {
        let waiter = crate::doorbell::Waiter::new().unwrap();
        let jobs = Jobs::new(waiter.doorbell().clone(), crate::jobs::Mode::Stepped);
        bakes.set_workers(waiter.doorbell().bell(crate::doorbell::Woken::BAKES), jobs);
    }

    #[test]
    fn a_task_that_is_lost_ends_its_bake_with_an_error_so_the_wait_ends_and_the_next_bake_runs() {
        for (loses, says) in [(Loses::Drop, "stopped before it finished"), (Loses::Panic, "failed with an internal error")] {
            let mut bakes: Scheduler<u32> = Scheduler::new(1, 1);
            stepped(&mut bakes);
            bakes.ask(&1, ScheduleTime::ZERO, move || Some(Arc::new(Lost(loses)) as Arc<dyn Bake>));
            let wants = HashMap::from([(1, Priority::Export)]);
            bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
            assert!(bakes.wait_for_an_end(Some(Duration::ZERO)), "the lost task ends the wait");
            bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
            assert_eq!(bakes.status(&1), Status::Failed);
            let why = bakes.rows().find_map(|row| row.error.map(str::to_owned)).expect("the bake has its error");
            assert!(why.starts_with("losing a task ") && why.contains(says) && why.contains("try again"), "{why}");
            bakes.ask(&2, ScheduleTime::ZERO, || Some(Arc::new(Quick) as Arc<dyn Bake>));
            let wants = HashMap::from([(1, Priority::Export), (2, Priority::Export)]);
            bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
            assert!(bakes.wait_for_an_end(None));
            bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
            assert_eq!(bakes.status(&2), Status::Ready, "the next bake works");
        }
    }

    #[test]
    fn a_task_that_ended_says_nothing_more_when_it_is_dropped() {
        let mut bakes: Scheduler<u32> = Scheduler::new(1, 1);
        let held = Arc::new(Hold::default());
        let bake = held.clone();
        bakes.ask(&1, ScheduleTime::ZERO, move || Some(bake as Arc<dyn Bake>));
        let wants = HashMap::from([(1, Priority::Export)]);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        let task = held.0.lock().unwrap().pop().expect("the bake started");
        task.end(Ok(Made::File("made.wav".into())));
        assert_eq!(bakes.ended.1.try_iter().count(), 1, "one end, not two");
    }

    #[test]
    fn playing_takes_the_place_of_the_oldest_background_bake() {
        let mut bakes: Scheduler<u32> = Scheduler::new(1, 1);
        bakes.ask(&1, ScheduleTime::ZERO, hold);
        bakes.poll(&HashMap::from([(1, Priority::Background)]), Duration::ZERO, ScheduleTime::ZERO);
        assert_eq!(bakes.status(&1), Status::Running);
        bakes.ask(&2, ScheduleTime::ZERO, hold);
        let wants = HashMap::from([(1, Priority::Background), (2, Priority::Playing)]);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        assert_eq!(bakes.status(&2), Status::Running, "the playing one runs");
        assert_eq!(bakes.status(&1), Status::Waiting, "the background one waits again");
        // An export does not preempt: it waits its turn.
        bakes.ask(&3, ScheduleTime::ZERO, hold);
        let mut wants = wants;
        wants.insert(3, Priority::Export);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        assert_eq!(bakes.status(&3), Status::Waiting);
    }

    #[test]
    fn a_visible_bake_starts_at_the_next_poll_before_twenty_background_bakes() {
        let mut bakes: Scheduler<u32> = Scheduler::new(2, 1);
        let mut wants = HashMap::new();
        for key in 0..19 {
            bakes.ask(&key, ScheduleTime::ZERO, hold);
            wants.insert(key, Priority::Background);
        }
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        bakes.ask(&19, ScheduleTime::ZERO, hold);
        wants.insert(19, Priority::Background);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        assert_eq!(bakes.status(&19), Status::Waiting, "the lane is full of background bakes");
        // A window scrolls to the clip of bake 19.
        wants.insert(19, Priority::Visible);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        assert_eq!(bakes.status(&19), Status::Running, "the visible one runs");
        let busy = bakes.summary();
        assert_eq!((busy.running, busy.waiting), (2, 18), "one background bake gave it its place");
    }

    /// A bake that cannot start.
    struct Refuse;

    impl Bake for Refuse {
        fn lane(&self) -> Lane {
            Lane::Native
        }
        fn what(&self) -> String {
            "refusing".into()
        }
        fn start(self: Arc<Self>, _: Task, _: &Jobs) -> Result<()> {
            Err(anyhow::anyhow!("no room on the disk"))
        }
    }

    #[test]
    fn a_closed_gate_holds_the_bakes_that_no_action_of_the_user_waits_for() {
        let mut bakes: Scheduler<u32> = Scheduler::new(4, 1);
        bakes.set_gate(Gate::Closed);
        let wants = HashMap::from([
            (1, Priority::Background),
            (2, Priority::Visible),
            (3, Priority::Playing),
            (4, Priority::Export),
        ]);
        for key in wants.keys() {
            bakes.ask(key, ScheduleTime::ZERO, hold);
        }
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        let status = |bakes: &Scheduler<u32>| (1..=4).map(|k| bakes.status(&k)).collect::<Vec<_>>();
        assert_eq!(status(&bakes), [Status::Held, Status::Held, Status::Running, Status::Running]);
        assert_eq!(bakes.next_due(SETTLE), None, "a held bake waits for no time");
        let busy = bakes.summary();
        assert_eq!((busy.running, busy.waiting, busy.held), (2, 0, 2));
        bakes.set_gate(Gate::Open);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        assert_eq!(status(&bakes), [Status::Running; 4], "an open gate lets them all start");
    }

    struct Kept;

    impl Bake for Kept {
        fn lane(&self) -> Lane {
            Lane::Native
        }
        fn what(&self) -> String {
            "finding".into()
        }
        fn kept(&self) -> bool {
            true
        }
        fn start(self: Arc<Self>, task: Task, _: &Jobs) -> Result<()> {
            task.kept();
            let sound = paw_engine::samples::Sink::memory().finish(48_000)?;
            task.end(Ok(Made::Sound(Arc::new(sound))));
            Ok(())
        }
    }

    #[test]
    fn a_kept_result_starts_through_a_closed_gate_with_no_settle_and_is_listed_as_kept() {
        let mut bakes: Scheduler<u32> = Scheduler::new(1, 1);
        bakes.set_gate(Gate::Closed);
        bakes.ask(&5, ScheduleTime::ZERO, || Some(Arc::new(Kept) as Arc<dyn Bake>));
        let wants = HashMap::from([(5, Priority::Background)]);
        bakes.poll(&wants, SETTLE, ScheduleTime::ZERO);
        bakes.poll(&wants, SETTLE, ScheduleTime::ZERO);
        let rows: Vec<Row<'_, u32>> = bakes.rows().collect();
        assert_eq!((rows[0].status, rows[0].kept), (Status::Ready, true));
    }

    #[test]
    fn a_bake_that_failed_is_listed_with_its_reason_until_a_retry_asks_for_it_again() {
        let mut bakes: Scheduler<u32> = Scheduler::new(1, 1);
        bakes.ask(&7, ScheduleTime::ZERO, || Some(Arc::new(Refuse) as Arc<dyn Bake>));
        let wants = HashMap::from([(7, Priority::Visible)]);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        let rows: Vec<Row<'_, u32>> = bakes.rows().collect();
        let failed = Row {
            key: &7,
            what: "refusing",
            status: Status::Failed,
            priority: Priority::Visible,
            progress: 0.0,
            error: Some("no room on the disk"),
            kept: false,
        };
        assert_eq!(rows, [failed]);
        bakes.finished.clear();
        assert_eq!(bakes.retry(), 1);
        assert_eq!(bakes.status(&7), Status::Unknown, "forgotten, so that it is asked for again");
        assert_eq!(bakes.finished, [7], "what plays it is built again");
    }

    #[test]
    fn a_value_dragged_through_many_bakes_the_last_only() {
        let at = |ms: u64| ScheduleTime::from_start(Duration::from_millis(ms));
        let mut bakes: Scheduler<u32> = Scheduler::new(4, 1);
        // A ratio dragged: a new key each 5 ms, each wanted alone.
        for ratio in 0..20 {
            let now = at(u64::from(ratio) * 5);
            bakes.ask(&ratio, now, hold);
            bakes.poll(&HashMap::from([(ratio, Priority::Playing)]), SETTLE, now);
        }
        assert_eq!(bakes.started, 0, "no bake before the last one waited the settle");
        assert_eq!(bakes.next_due(SETTLE), Some(at(95) + SETTLE), "the last one is due a settle after it was asked for");
        bakes.poll(&HashMap::from([(19, Priority::Playing)]), SETTLE, at(95) + SETTLE);
        assert_eq!(bakes.started, 1, "one bake");
        assert_eq!(bakes.status(&19), Status::Running);
    }
}
