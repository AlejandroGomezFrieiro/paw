//! Hashing in the background: files whose hash this machine does not know
//! are hashed (and their header read) in jobs of the session, so that
//! nothing that plays waits for a hash. Only what needs the hash waits:
//! a save that names a file for the first time, and (later) a bake.

use std::path::PathBuf;

use super::hash;
use super::index::Stamp;
use super::table::Probe;
use crate::doorbell::Woken;
use crate::jobs::{Handle, Jobs};
use crate::model::SourceHash;

/// A file to learn about.
pub(super) struct Job {
    pub path: PathBuf,
    /// Its hash, when the index knows it already: only the header is read.
    pub known: Option<(Stamp, SourceHash)>,
}

/// What was learned of a file.
pub(super) struct Learned {
    pub path: PathBuf,
    /// The file as it was hashed, or why it could not be.
    pub result: std::io::Result<(Stamp, SourceHash, Probe)>,
}

/// Hashes the files it is given, in order, as jobs of the session: one
/// job at a time, which learns each file given while the job before it
/// ran.
#[derive(Default)]
pub(super) struct Worker {
    jobs: Jobs,
    waiting: Vec<Job>,
    running: Option<Batch>,
    /// Files whose job could not start or ended in a panic: each is
    /// answered with an error by the next [`take`](Self::take).
    failed: Vec<Learned>,
}

/// The job that learns some files, and the files.
struct Batch {
    handle: Handle<Vec<Learned>>,
    paths: Vec<PathBuf>,
}

impl Worker {
    pub(super) fn new(jobs: Jobs) -> Self {
        Self { jobs, waiting: Vec::new(), running: None, failed: Vec::new() }
    }

    pub(super) fn send(&mut self, job: Job) {
        self.waiting.push(job);
        self.start_next();
    }

    /// What was learned since the last call, without waiting.
    pub(super) fn take(&mut self) -> Vec<Learned> {
        let value = self.running.as_ref().and_then(|batch| batch.handle.take());
        self.answer(value)
    }

    /// What the running job learns, waiting for it.
    #[cfg(test)]
    pub(crate) fn wait(&mut self) -> Vec<Learned> {
        let value = self.running.as_ref().and_then(|batch| batch.handle.wait());
        self.answer(value)
    }

    fn answer(&mut self, value: Option<std::thread::Result<Vec<Learned>>>) -> Vec<Learned> {
        if let Some(value) = value
            && let Some(batch) = self.running.take()
        {
            match value {
                Ok(learned) => self.failed.extend(learned),
                Err(_) => self.fail(batch.paths, "the hash of the file failed"),
            }
        }
        self.start_next();
        std::mem::take(&mut self.failed)
    }

    fn fail(&mut self, paths: Vec<PathBuf>, why: &str) {
        self.failed.extend(paths.into_iter().map(|path| Learned { path, result: Err(std::io::Error::other(why.to_owned())) }));
    }

    fn start_next(&mut self) {
        if self.running.is_some() || self.waiting.is_empty() {
            return;
        }
        let batch = std::mem::take(&mut self.waiting);
        let paths: Vec<PathBuf> = batch.iter().map(|job| job.path.clone()).collect();
        let learn_all = move || batch.into_iter().map(|job| Learned { result: learn(&job), path: job.path }).collect();
        match self.jobs.submit(Woken::HASHES, "paw-hash", learn_all) {
            Ok(handle) => self.running = Some(Batch { handle, paths }),
            Err(_) => self.fail(paths, "no thread to hash the file"),
        }
    }
}

fn learn(job: &Job) -> std::io::Result<(Stamp, SourceHash, Probe)> {
    let changed = || std::io::Error::other("the file changed while it was read");
    let stamp = Stamp::read(&job.path).ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))?;
    let hash = match job.known {
        Some((known, hash)) if known == stamp => hash,
        _ => hash::source(&job.path)?,
    };
    let probe = Probe::of_file(&job.path);
    if Stamp::read(&job.path) != Some(stamp) {
        return Err(changed());
    }
    Ok((stamp, hash, probe))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doorbell::Waiter;
    use crate::jobs::Mode;

    fn paths(learned: &[Learned]) -> Vec<&str> {
        learned.iter().map(|l| l.path.file_name().unwrap().to_str().unwrap()).collect()
    }

    #[test]
    fn files_given_while_a_job_runs_are_learned_by_the_next_job_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let waiter = Waiter::new().unwrap();
        let jobs = Jobs::new(waiter.doorbell().clone(), Mode::Stepped);
        let mut worker = Worker::new(jobs.clone());
        for name in ["a.wav", "b.wav", "c.wav"] {
            worker.send(Job { path: dir.path().join(name), known: None });
        }
        assert!(worker.take().is_empty(), "nothing is learned before the job runs");
        jobs.run_queued();
        assert_eq!(paths(&worker.take()), ["a.wav"]);
        jobs.run_queued();
        assert_eq!(paths(&worker.take()), ["b.wav", "c.wav"], "one job for the files that waited");
        assert!(!jobs.has_queued(), "no job is left");
    }
}
