//! A safety copy written when the program panics.
//!
//! The session keeps the latest state of the project here (cheap: parts
//! are shared, not copied) whenever it changes. A panic hook calls
//! [`write_copy`], which writes it where `:recover` looks, so a bug in the
//! program loses no more than a crash of a plugin does.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use super::project::{Generations, RecoveryNote, safety_copy};
use super::{Session, TakeRecord, Transport};
use crate::model::Project;

struct Latest {
    project: Project,
    transport: Transport,
    path: Option<PathBuf>,
    /// What the open takes recorded.
    takes: Vec<TakeRecord>,
    modified: bool,
    /// The directory `:recover` looks in (`runtime/lua/paw/autosave.tl`).
    recovery: PathBuf,
    /// The newest generation of the copy that the session writes. The
    /// panic copy becomes its newest, and the copies before it turn.
    copy: Option<PathBuf>,
}

static LATEST: Mutex<Option<Latest>> = Mutex::new(None);

impl Session {
    /// Keep the project as it is now for [`write_copy`].
    pub(super) fn remember_for_panic(&mut self) {
        let takes = self.open_takes();
        // Never wait: a panic hook may hold the lock on this very thread.
        if let Ok(mut latest) = LATEST.try_lock() {
            *latest = Some(Latest {
                project: self.doc.project.clone(),
                transport: self.transport.clone(),
                path: self.opened.path.clone(),
                takes,
                modified: self.doc.undo.touched || !self.doc.undo.history.at_saved(),
                recovery: self.places.dirs.paw_state().join("recovery"),
                copy: self.safety_copies.latest().map(Path::to_path_buf),
            });
        }
    }

    /// Keep what the open takes recorded for [`write_copy`], with the
    /// project as it was kept last.
    pub(super) fn remember_takes(&mut self) {
        let takes = self.open_takes();
        if let Ok(mut latest) = LATEST.try_lock()
            && let Some(latest) = latest.as_mut()
        {
            latest.takes = takes;
        }
    }
}

/// Write the last known state of the project as a safety copy, if it has
/// changes that are not saved or a take is open. Returns the file written. `why` is kept in it.
pub fn write_copy(why: &str) -> Option<PathBuf> {
    let latest = LATEST.try_lock().ok()?;
    let latest = latest.as_ref().filter(|l| l.modified || !l.takes.is_empty())?;
    let pid = std::process::id();
    let time = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let note = RecoveryNote {
        path: latest.path.clone(),
        name: Some(latest.project.name.clone()),
        time,
        pid: Some(pid),
        session: Some(safety_copy::session_token().to_owned()),
        started: safety_copy::process_started(pid),
        why: Some(why.to_owned()),
    };
    let bytes = safety_copy::bytes(&note, &latest.project, &latest.transport, &latest.takes).ok()?;
    let path = latest
        .copy
        .clone()
        .unwrap_or_else(|| latest.recovery.join(format!("panic-{}.json", safety_copy::session_token())));
    std::fs::create_dir_all(path.parent()?).ok()?;
    let staged = crate::safe::stage(&path, &bytes).ok()?;
    let generations = Generations::of(&path);
    if generations.publish(&staged).is_err() {
        let _ = std::fs::remove_file(&staged);
        return None;
    }
    generations.sync();
    Some(path)
}

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;

    use super::*;
    use crate::session::Session;

    fn renamed(session: &mut Session, name: &str) {
        session
            .doc
            .edit(|p| {
                p.name = name.into();
                Ok(())
            })
            .unwrap();
    }

    fn name_in(file: &Path) -> String {
        let text = std::fs::read_to_string(file).unwrap();
        serde_json::from_str::<serde_json::Value>(&text).unwrap()["project"]["name"].as_str().unwrap().to_owned()
    }

    #[test]
    fn a_panic_copy_turns_the_generations_of_the_session_copy() {
        let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("song-0000-1-ff.json");
        renamed(&mut session, "first");
        session.project_backup_queue(&file, RecoveryNote::default());
        session.project_backup_wait();
        renamed(&mut session, "unwritten");
        session.flush();

        let written = write_copy("a bug").expect("the project has changes");

        let generations = Generations::of(&file);
        assert_eq!(written, file, "the panic copy is the newest of the session's copy");
        let names: Vec<_> = generations.files().iter().filter(|f| f.exists()).map(|f| name_in(f)).collect();
        assert_eq!(names, ["unwritten", "first"], "the copy of the session is one generation older");
        let note = safety_copy::read_note(&file).unwrap().unwrap();
        assert_eq!(note.why.as_deref(), Some("a bug"));
    }
}
