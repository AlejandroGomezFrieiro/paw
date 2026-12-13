//! A safety copy written when the program panics.
//!
//! The session keeps the latest state of the project here (cheap: parts
//! are shared, not copied) whenever it changes. A panic hook calls
//! [`write_copy`], which writes it where `:recover` looks, so a bug in the
//! program loses no more than a crash of a plugin does.

use std::path::PathBuf;
use std::sync::Mutex;

use super::project::{RecoveryNote, safety_copy};
use super::{Session, Transport};
use crate::model::Project;

struct Latest {
    project: Project,
    transport: Transport,
    path: Option<PathBuf>,
    modified: bool,
    /// The directory `:recover` looks in (`runtime/lua/paw/autosave.tl`).
    recovery: PathBuf,
}

static LATEST: Mutex<Option<Latest>> = Mutex::new(None);

impl Session {
    /// Keep the project as it is now for [`write_copy`].
    pub(super) fn remember_for_panic(&self) {
        // Never wait: a panic hook may hold the lock on this very thread.
        if let Ok(mut latest) = LATEST.try_lock() {
            *latest = Some(Latest {
                project: self.doc.project.clone(),
                transport: self.transport.clone(),
                path: self.opened.path.clone(),
                modified: self.doc.undo.touched || !self.doc.undo.history.at_saved(),
                recovery: self.places.dirs.paw_state().join("recovery"),
            });
        }
    }
}

/// Write the last known state of the project as a safety copy, if it has
/// changes that are not saved. Returns the file written. `why` is kept in it.
pub fn write_copy(why: &str) -> Option<PathBuf> {
    let latest = LATEST.try_lock().ok()?;
    let latest = latest.as_ref().filter(|l| l.modified)?;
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
    let bytes = safety_copy::bytes(&note, &latest.project, &latest.transport, &serde_json::Value::Null).ok()?;
    let dir = &latest.recovery;
    std::fs::create_dir_all(dir).ok()?;
    let path = dir.join(format!("panic-{}-{time}.json", safety_copy::session_token()));
    crate::safe::write_file(&path, &bytes, false).ok()?;
    Some(path)
}
