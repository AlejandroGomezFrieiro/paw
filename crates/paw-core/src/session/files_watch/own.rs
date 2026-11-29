//! The writes of paw itself into the folders that it watches.
//!
//! Each writer of paw into the project's folder goes through [`OwnWrites`]:
//! a save notes the bytes it wrote, and a writer that makes a file over a
//! time (a take, a rendered file, a copy, an upload) holds an [`OwnFile`]
//! for its path. While an `OwnFile` lives, a change of its path is paw's;
//! when it drops, the file as it is then is paw's. A change of such a path
//! is never asked about.

use std::collections::HashMap;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use super::hash_of;

/// What paw left at a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mark {
    /// The hash of the bytes that paw wrote, or of no file.
    Bytes(u64),
    /// The size, the time of the last change and the inode of a file that
    /// paw wrote without its bytes at hand, or `None` when it is gone. A
    /// take is large: its bytes are not read again to know it.
    Stat(Option<(u64, SystemTime, u64)>),
}

impl Mark {
    fn of_file(path: &Path) -> Self {
        let stat = std::fs::metadata(path)
            .ok()
            .and_then(|meta| Some((meta.len(), meta.modified().ok()?, meta.ino())));
        Self::Stat(stat)
    }

    /// Whether `path` holds now what paw left there.
    fn is_on_disk(self, path: &Path) -> bool {
        match self {
            Self::Bytes(hash) => hash_of(std::fs::read(path).ok().as_deref()) == hash,
            Self::Stat(_) => Self::of_file(path) == self,
        }
    }
}

#[derive(Default)]
struct Notes {
    /// What paw last left at each path.
    left: HashMap<PathBuf, Mark>,
    /// The paths that paw writes now, with the count of their writers.
    writing: HashMap<PathBuf, usize>,
}

/// The notes of what paw writes into the watched folders. A clone shares
/// the notes, so a writer on another thread can keep one.
#[derive(Clone, Default)]
pub(crate) struct OwnWrites(Arc<Mutex<Notes>>);

impl OwnWrites {
    fn notes(&self) -> MutexGuard<'_, Notes> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Note the bytes that paw wrote to a path, or `None` when paw moved or
    /// removed the file there.
    pub(crate) fn wrote(&self, path: PathBuf, bytes: Option<&[u8]>) {
        self.notes().left.insert(path, Mark::Bytes(hash_of(bytes)));
    }

    /// Claim `path` for a write that takes a time. Drop the claim after
    /// the last write, rename or removal of the file.
    pub(crate) fn begin(&self, path: PathBuf) -> OwnFile {
        *self.notes().writing.entry(path.clone()).or_default() += 1;
        OwnFile { notes: self.clone(), path }
    }

    /// Claim a new file `dir/stem.wav`, or `dir/stem-2.wav` and so on when
    /// that name is taken.
    pub(crate) fn new_wav(&self, dir: &Path, stem: &str) -> OwnFile {
        let mut path = dir.join(format!("{stem}.wav"));
        let mut n = 2;
        while path.exists() {
            path = dir.join(format!("{stem}-{n}.wav"));
            n += 1;
        }
        self.begin(path)
    }

    /// Whether the change of `path` is paw's own: paw writes it now, or it
    /// holds what paw left there. A note that the disk does not agree with
    /// is forgotten, so the next change of the path counts.
    pub(crate) fn is_own(&self, path: &Path) -> bool {
        let mut notes = self.notes();
        if notes.writing.contains_key(path) {
            return true;
        }
        match notes.left.get(path) {
            Some(mark) if mark.is_on_disk(path) => true,
            Some(_) => {
                notes.left.remove(path);
                false
            }
            None => false,
        }
    }
}

/// A claim on a file that paw writes over a time. Changes of its path are
/// paw's while the claim lives, and the file as it is when the claim drops.
#[must_use = "the claim ends when it is dropped"]
pub(crate) struct OwnFile {
    notes: OwnWrites,
    path: PathBuf,
}

impl OwnFile {
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for OwnFile {
    fn drop(&mut self) {
        let mark = Mark::of_file(&self.path);
        let mut notes = self.notes.notes();
        if let Some(count) = notes.writing.get_mut(&self.path) {
            *count -= 1;
            if *count == 0 {
                notes.writing.remove(&self.path);
            }
        }
        notes.left.insert(self.path.clone(), mark);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_after_the_end_of_the_claim_is_not_paws() {
        let dir = tempfile::tempdir().unwrap();
        let own = OwnWrites::default();
        let path = own.new_wav(dir.path(), "Mic-take1").path().to_path_buf();
        std::fs::write(&path, b"another program wrote this").unwrap();
        assert!(!own.is_own(&path), "a change after paw let go of the file");
        assert!(!own.is_own(&path), "the note is forgotten");
    }

    #[test]
    fn a_file_paw_removes_in_its_claim_is_paws_while_it_is_not_there() {
        let dir = tempfile::tempdir().unwrap();
        let own = OwnWrites::default();
        let file = own.new_wav(dir.path(), "Mic-take1");
        let path = file.path().to_path_buf();
        std::fs::write(&path, b"RIFF").unwrap();
        std::fs::remove_file(&path).unwrap();
        drop(file);
        assert!(own.is_own(&path), "the removal is paw's");
        std::fs::write(&path, b"RIFF").unwrap();
        assert!(!own.is_own(&path), "a new file there is not");
    }

    #[test]
    fn two_claims_on_one_path_end_with_the_last() {
        let dir = tempfile::tempdir().unwrap();
        let own = OwnWrites::default();
        let path = dir.path().join("song-glued.wav");
        let first = own.begin(path.clone());
        let second = own.begin(path.clone());
        drop(first);
        std::fs::write(&path, b"RIFF").unwrap();
        assert!(own.is_own(&path), "the second claim still holds");
        drop(second);
        assert!(own.is_own(&path));
    }

    #[test]
    fn a_new_wav_takes_the_next_free_name() {
        let dir = tempfile::tempdir().unwrap();
        let own = OwnWrites::default();
        std::fs::write(dir.path().join("Mic-take1.wav"), b"RIFF").unwrap();
        let file = own.new_wav(dir.path(), "Mic-take1");
        assert_eq!(file.path(), dir.path().join("Mic-take1-2.wav"));
    }
}
