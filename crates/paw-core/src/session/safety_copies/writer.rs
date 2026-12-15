//! The writer of the safety copies of a session: a capture of the project
//! goes to a job, which encodes it and publishes it as the newest of its
//! [`Generations`].
//!
//! The queue holds one copy in flight and one that waits. A capture that
//! comes while a copy waits takes its place: it is the later state of the
//! same session, and holds what the one before it held (a take that began
//! is in the capture until it is a clip of the project).
//!
//! [`SafetyCopies::forget`] removes the copies of the session. A copy in
//! flight at that time is never published: the job checks the count of
//! forgets under the lock that the forget holds while it removes files.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use anyhow::Result;
use serde_json::Value;

use crate::doorbell::Woken;
use crate::jobs::{Handle, Jobs, Waited};
use crate::model::Project;
use crate::session::Transport;
use crate::session::project::{Generations, RecoveryNote, safety_copy_bytes};

/// Where a job writes the bytes of a copy before they take the name of the
/// copy: the disk, or a fake of a test.
pub(crate) trait Stage: Send + Sync {
    /// Write `bytes` beside `path` so that one rename makes them `path`, and
    /// give the file that holds them. A failure leaves no file.
    fn stage(&self, path: &Path, bytes: &[u8]) -> Result<PathBuf>;
}

/// The disk: [`crate::safe::stage`].
pub(crate) struct Disk;

impl Stage for Disk {
    fn stage(&self, path: &Path, bytes: &[u8]) -> Result<PathBuf> {
        crate::safe::stage(path, bytes)
    }
}

/// The project as a copy keeps it, taken on the turn that asked for it.
pub(crate) struct Capture {
    /// The newest generation of the copy.
    pub file: PathBuf,
    pub note: RecoveryNote,
    pub project: Project,
    pub transport: Transport,
    /// The take that was recorded at the capture, or null.
    pub take: Value,
}

/// How a job ended.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// The copy is the newest of its generations.
    Published,
    /// A forget came while the job ran: nothing was published.
    Forgotten,
    /// The copy could not be written. The copies before it are as they were.
    Failed(Failure),
    /// The job still ran when the wait of the exit ended. The copy may be
    /// missing, and its job goes on alone.
    Unfinished(Failure),
}

/// How long the exit waits for a copy in flight.
pub(crate) const EXIT_WAIT: Duration = Duration::from_secs(10);

/// A failed copy, to tell the user once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Failure {
    pub file: PathBuf,
    pub error: String,
}

/// The copy in flight.
enum InFlight {
    /// A job writes the copy `file`.
    Job { file: PathBuf, handle: Handle<Outcome> },
    /// No job could start: the failure waits for the next poll.
    NotStarted(Failure),
}

impl InFlight {
    /// The end of the copy, when it ended.
    fn take(&self) -> Option<Outcome> {
        match self {
            Self::Job { file, handle } => handle.take().map(|ended| outcome_of(file, ended)),
            Self::NotStarted(failure) => Some(Outcome::Failed(failure.clone())),
        }
    }

    /// Wait for the end of the copy, at most `bound`.
    fn wait(self, bound: Duration) -> Outcome {
        match self {
            Self::Job { file, handle } => match handle.wait_for(bound) {
                Waited::Ended(ended) => ended.map_or(Outcome::Forgotten, |ended| outcome_of(&file, ended)),
                Waited::Late => Outcome::Unfinished(Failure {
                    error: format!("it did not end in {} s, so the copy may be missing", bound.as_secs_f64()),
                    file,
                }),
            },
            Self::NotStarted(failure) => Outcome::Failed(failure),
        }
    }
}

/// The outcome of the job that wrote `file`, also when its work panicked.
fn outcome_of(file: &Path, ended: std::thread::Result<Outcome>) -> Outcome {
    ended.unwrap_or_else(|_| Outcome::Failed(Failure { file: file.to_path_buf(), error: "its writer stopped".into() }))
}

/// The safety copies of the session.
pub(crate) struct SafetyCopies {
    stage: Arc<dyn Stage>,
    /// The longest [`SafetyCopies::wait`] waits for one copy.
    exit_wait: Duration,
    /// The count of forgets. A job holds the lock while it publishes.
    forgets: Arc<Mutex<u64>>,
    in_flight: Option<InFlight>,
    /// The capture that waits for the end of the copy in flight.
    waiting: Option<Box<Capture>>,
    /// The newest generation of each copy that this session wrote.
    own: BTreeSet<PathBuf>,
    /// The newest generation of the copy that was queued last.
    latest: Option<PathBuf>,
    /// Whether the last copy failed: the user was told, and is told again
    /// only after a copy that succeeds.
    failing: bool,
}

impl Default for SafetyCopies {
    fn default() -> Self {
        Self::with_stage(Arc::new(Disk))
    }
}

impl SafetyCopies {
    pub(crate) fn with_stage(stage: Arc<dyn Stage>) -> Self {
        Self {
            stage,
            exit_wait: EXIT_WAIT,
            forgets: Arc::default(),
            in_flight: None,
            waiting: None,
            own: BTreeSet::new(),
            latest: None,
            failing: false,
        }
    }

    #[cfg(test)]
    pub(crate) fn with_exit_wait(mut self, exit_wait: Duration) -> Self {
        self.exit_wait = exit_wait;
        self
    }

    /// The newest generation of the copy that this session queued last.
    pub(crate) fn latest(&self) -> Option<&Path> {
        self.latest.as_deref()
    }

    /// Whether a file of the generations of `file` is on the disk and this
    /// session did not write it: a copy of another session that has the
    /// same name.
    pub(crate) fn in_the_way(&self, file: &Path) -> bool {
        !self.own.contains(file) && Generations::of(file).files().iter().any(|f| f.exists())
    }

    /// Write `capture` in a job: now, or after the copy in flight.
    pub(crate) fn queue(&mut self, capture: Capture, jobs: &Jobs) {
        self.own.insert(capture.file.clone());
        self.latest = Some(capture.file.clone());
        if self.in_flight.is_some() {
            self.waiting = Some(Box::new(capture));
        } else {
            self.start(capture, jobs);
        }
    }

    fn start(&mut self, capture: Capture, jobs: &Jobs) {
        let (stage, forgets) = (self.stage.clone(), self.forgets.clone());
        let asked = *lock(&forgets);
        let file = capture.file.clone();
        let job = move || write(&capture, stage.as_ref(), &forgets, asked);
        self.in_flight = Some(match jobs.submit(Woken::SAFETY_COPIES, "paw-safety-copy", job) {
            Ok(handle) => InFlight::Job { file, handle },
            Err(err) => InFlight::NotStarted(Failure { file, error: format!("no thread to write it: {err}") }),
        });
    }

    /// Take in the end of the copy in flight, and start the one that waits.
    /// Gives true when a copy ended, and the failure to tell, if any.
    pub(crate) fn poll(&mut self, jobs: &Jobs) -> (bool, Option<Failure>) {
        let Some(outcome) = self.in_flight.as_ref().and_then(InFlight::take) else { return (false, None) };
        self.in_flight = None;
        (true, self.finish(outcome, jobs))
    }

    /// Wait until the copy in flight and the one that waits are written,
    /// at most the exit wait for each copy. A copy that is still in flight
    /// then is left to its job, the one that waits is not started, and the
    /// failure names the file. `jobs` starts the copy that waits:
    /// [`Drop`] gives a `Jobs::default()` on purpose, because the jobs of
    /// the session are gone then.
    pub(crate) fn wait(&mut self, jobs: &Jobs) -> Option<Failure> {
        let mut failure = None;
        while let Some(in_flight) = self.in_flight.take() {
            let told = self.finish(in_flight.wait(self.exit_wait), jobs);
            failure = failure.or(told);
        }
        failure
    }

    /// The end of the copy in flight: what to tell, then the start of the
    /// one that waits.
    fn finish(&mut self, outcome: Outcome, jobs: &Jobs) -> Option<Failure> {
        let told = match outcome {
            Outcome::Published => {
                self.failing = false;
                None
            }
            Outcome::Forgotten => None,
            Outcome::Failed(failure) => (!std::mem::replace(&mut self.failing, true)).then_some(failure),
            Outcome::Unfinished(failure) => {
                self.waiting = None;
                self.failing = true;
                Some(failure)
            }
        };
        if let Some(capture) = self.waiting.take() {
            self.start(*capture, jobs);
        }
        told
    }

    /// True after a copy failed, until a copy is written.
    pub(crate) fn failing(&self) -> bool {
        self.failing
    }

    /// The copies in flight and the copy that waits.
    pub(crate) fn in_flight(&self) -> usize {
        usize::from(self.in_flight.is_some()) + usize::from(self.waiting.is_some())
    }

    /// Remove each copy that this session wrote, with its generations. The
    /// copy that waits goes, and the one in flight is not published.
    pub(crate) fn forget(&mut self) {
        self.waiting = None;
        let mut forgets = lock(&self.forgets);
        *forgets += 1;
        for file in std::mem::take(&mut self.own) {
            Generations::of(&file).remove();
        }
    }
}

impl Drop for SafetyCopies {
    /// Write the copies in flight before the session goes. The copy that
    /// waits starts on a `Jobs::default()` on purpose: the jobs of the
    /// session are gone at this point.
    fn drop(&mut self) {
        let _ = self.wait(&Jobs::default());
    }
}

/// The work of a job: encode `capture`, write it beside its file, and
/// publish it unless a forget came after the capture (`asked` is the count
/// of forgets then).
fn write(capture: &Capture, stage: &dyn Stage, forgets: &Mutex<u64>, asked: u64) -> Outcome {
    let failed = |error: anyhow::Error| Outcome::Failed(Failure { file: capture.file.clone(), error: format!("{error:#}") });
    let bytes = match safety_copy_bytes(&capture.note, &capture.project, &capture.transport, &capture.take) {
        Ok(bytes) => bytes,
        Err(error) => return failed(error),
    };
    let generations = Generations::of(&capture.file);
    if let Some(dir) = capture.file.parent()
        && let Err(error) = std::fs::create_dir_all(dir)
    {
        return failed(anyhow::Error::new(error).context(format!("creating {}", dir.display())));
    }
    let staged = match stage.stage(&capture.file, &bytes) {
        Ok(staged) => staged,
        Err(error) => return failed(error),
    };
    let guard = lock(forgets);
    if *guard != asked {
        let _ = std::fs::remove_file(&staged);
        return Outcome::Forgotten;
    }
    let published = generations.publish(&staged);
    drop(guard);
    match published {
        Ok(()) => {
            generations.sync();
            Outcome::Published
        }
        Err(error) => {
            let _ = std::fs::remove_file(&staged);
            failed(anyhow::Error::new(error).context(format!("writing {}", capture.file.display())))
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doorbell::Waiter;
    use crate::jobs::Mode;

    /// A disk that is full.
    struct Full;

    impl Stage for Full {
        fn stage(&self, path: &Path, _: &[u8]) -> Result<PathBuf> {
            anyhow::bail!("writing {}: No space left on device", path.display())
        }
    }

    /// A disk that is full while `full` holds true.
    #[derive(Default)]
    struct Filling(Mutex<bool>);

    impl Stage for Filling {
        fn stage(&self, path: &Path, bytes: &[u8]) -> Result<PathBuf> {
            if *lock(&self.0) { Full.stage(path, bytes) } else { Disk.stage(path, bytes) }
        }
    }

    struct Folder {
        dir: tempfile::TempDir,
        waiter: Waiter,
        jobs: Jobs,
    }

    impl Folder {
        fn new() -> Self {
            let waiter = Waiter::new().unwrap();
            let jobs = Jobs::new(waiter.doorbell().clone(), Mode::Stepped);
            Self { dir: tempfile::tempdir().unwrap(), waiter, jobs }
        }

        fn file(&self) -> PathBuf {
            self.dir.path().join("song-0000-1-ff.json")
        }

        /// A capture of the project whose name is `name`.
        fn capture(&self, name: &str) -> Capture {
            let mut project = Project::default();
            project.name = name.into();
            let note = RecoveryNote { name: Some(name.into()), ..RecoveryNote::default() };
            Capture { file: self.file(), note, project, transport: Transport::default(), take: Value::Null }
        }

        /// The name in the note of each generation on the disk, newest first.
        fn generations(&self) -> Vec<String> {
            Generations::of(&self.file())
                .files()
                .iter()
                .filter_map(|f| crate::session::recovery_note(f).ok().flatten())
                .map(|note| note.name.unwrap_or_default())
                .collect()
        }

        /// Run the jobs that wait, and take in their ends.
        fn run(&self, copies: &mut SafetyCopies) -> Option<Failure> {
            self.jobs.run_queued();
            let _ = self.waiter.doorbell().take();
            copies.poll(&self.jobs).1
        }
    }

    #[test]
    fn a_session_keeps_its_three_newest_copies() {
        let folder = Folder::new();
        let mut copies = SafetyCopies::default();
        for name in ["one", "two", "three", "four"] {
            copies.queue(folder.capture(name), &folder.jobs);
            assert_eq!(folder.run(&mut copies), None, "{name} is written");
        }
        assert_eq!(folder.generations(), ["four", "three", "two"]);
        let left = std::fs::read_dir(folder.dir.path()).unwrap().count();
        assert_eq!(left, 3, "no temporary file stays");
    }

    #[test]
    fn a_full_disk_is_told_once_until_a_copy_is_written_again() {
        let folder = Folder::new();
        let disk = Arc::new(Filling::default());
        let mut copies = SafetyCopies::with_stage(disk.clone());
        copies.queue(folder.capture("good"), &folder.jobs);
        assert_eq!(folder.run(&mut copies), None);
        *lock(&disk.0) = true;
        let mut told = Vec::new();
        for name in ["lost", "lost again"] {
            copies.queue(folder.capture(name), &folder.jobs);
            told.push(folder.run(&mut copies).map(|f| f.error));
        }
        let error = format!("writing {}: No space left on device", folder.file().display());
        assert_eq!(told, [Some(error.clone()), None], "the second failure is not told again");
        assert_eq!(folder.generations(), ["good"], "the copy before the failures stays");
        *lock(&disk.0) = false;
        copies.queue(folder.capture("written"), &folder.jobs);
        assert_eq!(folder.run(&mut copies), None);
        *lock(&disk.0) = true;
        copies.queue(folder.capture("lost once more"), &folder.jobs);
        assert_eq!(folder.run(&mut copies).map(|f| f.error), Some(error), "a failure after a copy is told");
    }

    #[test]
    fn a_forget_publishes_no_copy_that_was_captured_before_it() {
        let folder = Folder::new();
        let mut copies = SafetyCopies::default();
        copies.queue(folder.capture("before the save"), &folder.jobs);
        copies.queue(folder.capture("waits"), &folder.jobs);
        assert_eq!(copies.in_flight(), 2);
        copies.forget();
        assert_eq!(folder.run(&mut copies), None);
        assert_eq!(copies.in_flight(), 0, "the copy that waited does not start");
        assert_eq!(std::fs::read_dir(folder.dir.path()).unwrap().count(), 0, "nothing is written after the forget");
    }

    #[test]
    fn a_forget_removes_only_the_generations_that_the_session_wrote() {
        let folder = Folder::new();
        let other = folder.dir.path().join("song-0000-2-ee.json");
        std::fs::write(&other, "another session").unwrap();
        let mut copies = SafetyCopies::default();
        for name in ["one", "two", "three"] {
            copies.queue(folder.capture(name), &folder.jobs);
            folder.run(&mut copies);
        }
        copies.forget();
        let left: Vec<_> = std::fs::read_dir(folder.dir.path()).unwrap().flatten().map(|e| e.path()).collect();
        assert_eq!(left, [other]);
    }

    #[test]
    fn a_copy_of_another_session_with_the_same_name_is_in_the_way() {
        let folder = Folder::new();
        let mut copies = SafetyCopies::with_stage(Arc::new(Full));
        assert!(!copies.in_the_way(&folder.file()), "no file has the name");
        std::fs::write(Generations::of(&folder.file()).files()[2].clone(), "another session").unwrap();
        assert!(copies.in_the_way(&folder.file()), "an older generation that this session did not write");
        copies.queue(folder.capture("mine"), &folder.jobs);
        assert!(!copies.in_the_way(&folder.file()), "a copy of this session");
    }

    #[test]
    fn a_wait_writes_every_copy_that_was_queued() {
        let folder = Folder::new();
        let mut copies = SafetyCopies::default();
        copies.queue(folder.capture("in flight"), &folder.jobs);
        copies.queue(folder.capture("waits"), &folder.jobs);
        assert_eq!(copies.wait(&folder.jobs), None);
        assert_eq!(folder.generations(), ["waits", "in flight"]);
        assert_eq!(copies.in_flight(), 0);
    }

    /// A disk whose write never ends until the test drops its sender.
    struct Hung(Mutex<std::sync::mpsc::Receiver<()>>);

    impl Stage for Hung {
        fn stage(&self, _: &Path, _: &[u8]) -> Result<PathBuf> {
            lock(&self.0).recv()?;
            anyhow::bail!("released")
        }
    }

    #[test]
    fn an_exit_does_not_wait_for_a_writer_that_never_ends_and_names_its_copy() {
        let waiter = Waiter::new().unwrap();
        let jobs = Jobs::new(waiter.doorbell().clone(), Mode::Threads);
        let folder = Folder::new();
        let (held, never) = std::sync::mpsc::channel();
        let mut copies = SafetyCopies::with_stage(Arc::new(Hung(Mutex::new(never)))).with_exit_wait(Duration::ZERO);
        copies.queue(folder.capture("in flight"), &jobs);
        copies.queue(folder.capture("waits"), &jobs);

        let failure = copies.wait(&jobs).expect("the exit tells the copy that may be missing");

        assert_eq!(failure.file, folder.file());
        assert_eq!(failure.error, "it did not end in 0 s, so the copy may be missing");
        assert_eq!(copies.in_flight(), 0, "the copy that waited does not start behind the hung one");
        assert!(copies.failing());
        drop(held);
    }
}
