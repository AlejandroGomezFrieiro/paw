//! The look for changed files of an instrument, on a thread of its own: a
//! library is thousands of files, and a disk on a network answers late. The
//! main thread only starts a look and takes what it found.

use crate::audio::Store;
use crate::engine::Program;
use crate::error::FormatError;
use crate::files::{Seen, on_threads};
use crate::formats;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::thread::JoinHandle;

/// What a look found: files that changed, and the instrument read again.
pub struct Found {
    /// How many files changed, and the first.
    pub changed: usize,
    pub first: PathBuf,
    /// The instrument with its samples, or why the changed file is not
    /// read, with the files as they are now.
    pub outcome: Result<(Program, Store), (FormatError, Vec<Seen>)>,
}

/// A look that runs, or that ended and was not taken yet.
pub struct Look {
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<Option<Found>>>,
}

impl Look {
    /// Looks at `files` of the instrument `path`, and reads it again when
    /// one of them changed. `store` has the samples of the last read.
    pub fn start(path: PathBuf, files: Arc<Vec<Seen>>, store: Arc<Store>) -> std::io::Result<Look> {
        let stop = Arc::new(AtomicBool::new(false));
        let thread = std::thread::Builder::new().name("paw-sampler-look".into()).spawn({
            let stop = stop.clone();
            move || look(&path, &files, store, &stop)
        })?;
        Ok(Look { stop, thread: Some(thread) })
    }

    pub fn has_ended(&self) -> bool {
        self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Lets the look end soon: nobody takes what it finds.
    pub fn abandon(&self) {
        self.stop.store(true, Relaxed);
    }

    /// What an ended look found, or none when no file changed.
    pub fn take(mut self) -> Option<Found> {
        self.thread.take()?.join().ok()?
    }
}

/// The library of the plugin can go after the plugin: no thread outlives it.
impl Drop for Look {
    fn drop(&mut self) {
        self.abandon();
        if let Some(thread) = self.thread.take() {
            _ = thread.join();
        }
    }
}

fn look(path: &Path, files: &[Seen], store: Arc<Store>, stop: &AtomicBool) -> Option<Found> {
    let mut looked = on_threads(files.len(), stop, |i| Seen::now(&files[i].path));
    if looked.len() < files.len() {
        return None;
    }
    looked.sort_unstable_by_key(|(i, _)| *i);
    let now: Vec<Seen> = looked.into_iter().map(|(_, seen)| seen).collect();
    let mut changed = files.iter().zip(&now).filter(|(before, now)| before != now).map(|(before, _)| &before.path);
    let first = changed.next()?.clone();
    let changed = 1 + changed.count();
    let outcome = match formats::read(path) {
        Ok(instrument) => {
            let mut store = Arc::unwrap_or_clone(store);
            let program = Program::read(instrument, &mut store, stop);
            Ok((program, store))
        }
        Err(e) => Err((e, now)),
    };
    Some(Found { changed, first, outcome })
}
