//! The safety copies of the session, written in the background: the turn
//! captures the project, and a job encodes it and writes it
//! (`session/safety_copies/writer.rs`). The file format and the
//! generations are `session/project/safety_copy.rs`.

use std::path::Path;
use std::time::Duration;

use super::Session;
use super::project::RecoveryNote;
use crate::clock::Agenda;
use crate::events::{KernelEvent as E, SafetyCopyFailed};

mod writer;
pub(super) use writer::SafetyCopies;
use writer::{Capture, Failure};
#[cfg(test)]
use writer::Stage;

/// What `paw.api.project_backup_queue` did: whether the copy is queued,
/// and the cost of its capture on the turn, in milliseconds.
#[derive(Debug, Default, serde::Serialize, schemars::JsonSchema)]
pub(crate) struct BackupQueued {
    /// False when a copy of another session has the name: nothing is
    /// queued, and nothing is written over.
    pub queued: bool,
    /// The time that the plugins took to give their states.
    pub plugins_ms: f64,
    /// The time of the whole capture, the plugins included.
    pub capture_ms: f64,
}

impl Session {
    /// Capture the project now, with the states of its plugins
    /// ([`capture_changed_states`](Self::capture_changed_states)) and the
    /// takes that are open, and write it in a job as the newest safety
    /// copy `file`. The two copies before it stay as its older
    /// generations. A capture that comes while a copy is written waits,
    /// and a later one takes its place.
    pub(crate) fn project_backup_queue(&mut self, file: &Path, note: RecoveryNote) -> BackupQueued {
        if self.safety_copies.in_the_way(file) {
            return BackupQueued::default();
        }
        #[expect(clippy::disallowed_methods, reason = "a measure of the cost of the capture on the turn, for paw.api.project_backup_queue")]
        let started = std::time::Instant::now();
        self.capture_changed_states();
        let plugins = started.elapsed();
        let capture = Capture {
            file: file.to_path_buf(),
            note,
            project: self.doc.project.clone(),
            transport: self.transport.clone(),
            takes: self.open_takes(),
        };
        let whole = started.elapsed();
        self.safety_copies.queue(capture, &self.clock.jobs);
        self.rec.note_copied();
        self.remember_for_panic();
        BackupQueued { queued: true, plugins_ms: millis(plugins), capture_ms: millis(whole) }
    }

    /// Remove each safety copy that this session wrote. A copy in flight is
    /// not written, and the one that waits goes.
    pub(crate) fn project_backup_forget(&mut self) {
        self.safety_copies.forget();
        self.rec.forget_copied();
    }

    /// True after a copy failed, until a copy is written.
    pub(crate) fn project_backup_failing(&self) -> bool {
        self.safety_copies.failing()
    }

    /// Wait until the safety copies in flight are written: before the
    /// program ends.
    pub(crate) fn project_backup_wait(&mut self) {
        let failure = self.safety_copies.wait(&self.clock.jobs);
        self.tell_failure(failure);
    }

    /// Take in the copies that ended. Gives true when one did.
    pub(super) fn poll_safety_copies(&mut self) -> bool {
        let (ended, failure) = self.safety_copies.poll(&self.clock.jobs);
        self.tell_failure(failure);
        ended
    }

    pub(super) fn safety_copies_agenda(&self) -> Agenda {
        Agenda { in_flight: u32::try_from(self.safety_copies.in_flight()).unwrap_or(u32::MAX), ..Agenda::default() }
    }

    fn tell_failure(&mut self, failure: Option<Failure>) {
        if let Some(Failure { file, error }) = failure {
            self.doc.emit(E::SafetyCopyFailed(SafetyCopyFailed { file, error }));
        }
    }

    #[cfg(test)]
    pub(super) fn set_safety_copy_stage(&mut self, stage: std::sync::Arc<dyn Stage>) {
        self.safety_copies = SafetyCopies::with_stage(stage);
    }
}

fn millis(time: Duration) -> f64 {
    time.as_secs_f64() * 1000.0
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Mutex};

    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;

    use super::*;
    use crate::doorbell::{Waiter, Woken};
    use crate::session::project::Generations;

    /// A disk whose writes wait until the test lets each one go.
    struct Gated(Mutex<Receiver<()>>);

    impl Stage for Gated {
        fn stage(&self, path: &Path, bytes: &[u8]) -> anyhow::Result<PathBuf> {
            self.0.lock().unwrap().recv()?;
            crate::safe::stage(path, bytes)
        }
    }

    fn renamed(session: &mut Session, name: &str) {
        session
            .doc
            .edit(|p| {
                p.name = name.into();
                Ok(())
            })
            .unwrap();
    }

    fn copy(session: &mut Session, file: &Path) -> BackupQueued {
        session.project_backup_queue(file, RecoveryNote::default())
    }

    /// Let one write go, and take in its end when its bell rings.
    fn release(session: &mut Session, gate: &Sender<()>, waiter: &Waiter) {
        gate.send(()).unwrap();
        while !waiter.doorbell().take().contains(Woken::SAFETY_COPIES) {
            waiter.wait(None).unwrap();
        }
        assert!(session.poll_safety_copies(), "a copy ended");
    }

    #[test]
    fn a_blocked_writer_makes_no_edit_or_capture_wait() {
        let waiter = Waiter::new().unwrap();
        let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
        session.set_doorbell(waiter.doorbell().clone(), crate::jobs::Mode::Threads);
        let (gate, open) = channel();
        session.set_safety_copy_stage(Arc::new(Gated(Mutex::new(open))));
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song-0000-1-ff.json");

        renamed(&mut session, "first");
        assert!(copy(&mut session, &file).queued, "the first copy is in flight, and blocked");
        for name in ["second", "third"] {
            renamed(&mut session, name);
            assert!(copy(&mut session, &file).queued, "{name}: a capture while the writer is blocked");
        }
        assert_eq!(session.safety_copies_agenda().in_flight, 2, "one in flight and one that waits");
        release(&mut session, &gate, &waiter);
        release(&mut session, &gate, &waiter);

        let names: Vec<serde_json::Value> = Generations::of(&file)
            .files()
            .iter()
            .filter(|f| f.exists())
            .map(|f| serde_json::from_slice::<serde_json::Value>(&std::fs::read(f).unwrap()).unwrap()["project"]["name"].clone())
            .collect();
        assert_eq!(names, ["third", "first"], "the second capture gave its place to the third");
        assert_eq!(session.safety_copies_agenda().in_flight, 0);
    }
}
