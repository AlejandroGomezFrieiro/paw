//! The files that an instrument was read from: which of them changed since,
//! and which it plays without.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The time and the size of a file, or none when it is not there: a file
/// with another stamp is another file.
#[derive(Clone, Copy, Debug, PartialEq)]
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

    /// Whether the file on the disk is not the one that was read.
    pub fn is_changed(&self) -> bool {
        Stamp::of(&self.path) != self.stamp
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
