//! The files that an instrument was read from: which of them changed since,
//! and which it plays without.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::time::SystemTime;

/// Threads that read files at once.
const THREADS: usize = 8;

/// What `work` gives for each index below `count`, on several threads at
/// once, in no order. Once `stop` is true, no further index is begun.
pub fn on_threads<T: Send>(count: usize, stop: &AtomicBool, work: impl Fn(usize) -> T + Sync) -> Vec<(usize, T)> {
    let next = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get()).clamp(1, THREADS);
    std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads.min(count))
            .map(|_| {
                scope.spawn(|| {
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Relaxed);
                        if i >= count || stop.load(Relaxed) {
                            break done;
                        }
                        done.push((i, work(i)));
                    }
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap_or_default()).collect()
    })
}

/// The time and the size of a file, or none when it is not there: a file
/// with another stamp is another file.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Stamp(Option<(SystemTime, u64)>);

impl Stamp {
    pub fn of(path: &Path) -> Stamp {
        Stamp(std::fs::metadata(path).ok().and_then(|m| Some((m.modified().ok()?, m.len()))))
    }
}

/// A file that was read, or looked for, with its stamp from before the
/// read: a change while it was read is a change since.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub path: PathBuf,
    stamp: Stamp,
}

impl Seen {
    pub fn now(path: &Path) -> Seen {
        Seen { path: path.to_path_buf(), stamp: Stamp::of(path) }
    }

    pub fn with(path: &Path, stamp: Stamp) -> Seen {
        Seen { path: path.to_path_buf(), stamp }
    }
}

/// A file that the instrument names and that could not be read: it plays
/// without it.
#[derive(Clone, Debug, PartialEq)]
pub struct Missing {
    pub path: PathBuf,
    /// The path and why, as the user reads them.
    pub text: String,
}
