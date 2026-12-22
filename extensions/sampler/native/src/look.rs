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
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::task::Poll;

/// What a look found: files that changed, and the instrument read again.
pub struct Found {
    /// How many files changed, and the first.
    pub changed: usize,
    pub first: PathBuf,
    /// The instrument with its samples, or why the changed file is not
    /// read, with the files as they are now.
    pub outcome: Result<(Program, Store), (FormatError, Vec<Seen>)>,
}

/// A look that runs, or that ended and was not taken yet. A look that is
/// dropped ends by itself, soon: nobody waits for it, because one call to a
/// disk can take many seconds. It uses only what it owns, and the library
/// of the plugin stays in memory for its code (`build.rs`).
pub struct Look {
    stop: Arc<AtomicBool>,
    found: Receiver<Option<Found>>,
}

impl Look {
    /// Looks at `files` of the instrument `path`, and reads it again when
    /// one of them changed. `store` has the samples of the last read.
    pub fn start(path: PathBuf, files: Arc<Vec<Seen>>, store: Arc<Store>) -> std::io::Result<Look> {
        let stop = Arc::new(AtomicBool::new(false));
        let (tell, found) = channel();
        std::thread::Builder::new().name("paw-sampler-look".into()).spawn({
            let stop = stop.clone();
            move || {
                _ = tell.send(look(&path, &files, store, &stop));
            }
        })?;
        Ok(Look { stop, found })
    }

    /// What the look found, once: none when no file changed. Never waits.
    pub fn poll(&self) -> Poll<Option<Found>> {
        match self.found.try_recv() {
            Ok(found) => Poll::Ready(found),
            Err(TryRecvError::Empty) => Poll::Pending,
            Err(TryRecvError::Disconnected) => Poll::Ready(None),
        }
    }
}

impl Drop for Look {
    fn drop(&mut self) {
        self.stop.store(true, Relaxed);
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
