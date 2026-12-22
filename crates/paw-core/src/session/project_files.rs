//! Where the reader of a project folder ([`super::folder::read_from`]) gets
//! the bytes of the project's own files: the disk, or a map of files in
//! memory, the form that [`super::folder::layout`] gives.
//!
//! The map holds only the files that paw writes into a project folder
//! (`project.toml`, `meta.json`, `screen.json`, `media.json`, `master/`,
//! `parts/` and the sections in `ext/` and `templates/`). A file outside those (a sound file, a part folder or a chain
//! file outside the project) is read from the disk in both cases.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::hash::Hasher;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::folder;

/// The files a project folder is read from.
pub trait ProjectFiles: Sync {
    /// The bytes of the file at `path`, an absolute path.
    ///
    /// # Errors
    ///
    /// The I/O error of the read, `NotFound` for a file that is not there.
    fn read(&self, path: &Path) -> io::Result<Cow<'_, [u8]>>;

    /// Whether there is a file at `path`.
    fn exists(&self, path: &Path) -> bool;

    /// Every file under the folder `folder`, an absolute path, and in the
    /// folders in it, in order. Empty when the folder is not there.
    fn files_under(&self, folder: &Path) -> Vec<PathBuf>;
}

/// The files on the disk.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct DiskFiles;

impl ProjectFiles for DiskFiles {
    fn read(&self, path: &Path) -> io::Result<Cow<'_, [u8]>> {
        std::fs::read(path).map(Cow::Owned)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn files_under(&self, folder: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![folder.to_path_buf()];
        while let Some(dir) = stack.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                match entry.file_type() {
                    Ok(t) if t.is_dir() => stack.push(entry.path()),
                    Ok(t) if t.is_file() => out.push(entry.path()),
                    _ => {}
                }
            }
        }
        out.sort();
        out
    }
}

/// The files of the project folder `dir` in memory, by their path in it.
#[derive(Clone, Debug)]
pub(crate) struct MemoryFiles {
    dir: PathBuf,
    files: BTreeMap<PathBuf, Arc<[u8]>>,
}

/// Where a file that the reader asks for is.
enum Place<'a> {
    Memory(&'a [u8]),
    /// One of the project's own files that the map does not have.
    Missing,
    Disk,
}

impl MemoryFiles {
    /// The files `files` (by their path in the folder) of the folder `dir`.
    pub(crate) fn new(dir: &Path, files: BTreeMap<PathBuf, Arc<[u8]>>) -> Self {
        Self { dir: folder::tidy(dir), files }
    }

    fn place(&self, path: &Path) -> Place<'_> {
        let path = folder::tidy(path);
        let Ok(rel) = path.strip_prefix(&self.dir) else {
            return Place::Disk;
        };
        match self.files.get(rel) {
            Some(bytes) => Place::Memory(bytes),
            None if folder::is_managed(rel) => Place::Missing,
            None => Place::Disk,
        }
    }
}

impl ProjectFiles for MemoryFiles {
    fn read(&self, path: &Path) -> io::Result<Cow<'_, [u8]>> {
        match self.place(path) {
            Place::Memory(bytes) => Ok(Cow::Borrowed(bytes)),
            Place::Missing => Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("{}: not in the files in memory", path.display()),
            )),
            Place::Disk => DiskFiles.read(path),
        }
    }

    fn exists(&self, path: &Path) -> bool {
        match self.place(path) {
            Place::Memory(_) => true,
            Place::Missing => false,
            Place::Disk => path.exists(),
        }
    }

    fn files_under(&self, folder: &Path) -> Vec<PathBuf> {
        let folder = folder::tidy(folder);
        let Ok(rel) = folder.strip_prefix(&self.dir) else {
            return DiskFiles.files_under(&folder);
        };
        if !folder::is_managed(rel) {
            return DiskFiles.files_under(&folder);
        }
        self.files.keys().filter(|path| path.starts_with(rel) && *path != rel).map(|path| self.dir.join(path)).collect()
    }
}

/// What a file held: a hash of its bytes, fast enough to take of each file
/// that a save looks at. It lives as long as the process, and no file
/// keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Contents(u64);

impl Contents {
    pub(crate) fn of(bytes: &[u8]) -> Self {
        let mut hasher = rustc_hash::FxHasher::default();
        hasher.write(bytes);
        Self(hasher.finish())
    }
}

/// Files of a project folder by their path in it, each with what it held
/// when paw last read or wrote it.
pub type KnownFiles = BTreeMap<PathBuf, Contents>;

/// The files of `fs` that a read reads, kept as it reads them.
pub(crate) struct Recorded<'a> {
    fs: &'a dyn ProjectFiles,
    read: std::sync::Mutex<KnownFiles>,
}

impl<'a> Recorded<'a> {
    pub(crate) fn new(fs: &'a dyn ProjectFiles) -> Self {
        Self { fs, read: std::sync::Mutex::default() }
    }

    /// The files read so far in the folder `dir`, by their path in it.
    pub(crate) fn read_in(&self, dir: &Path) -> KnownFiles {
        let read = self.read.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        read.iter().filter_map(|(path, held)| Some((path.strip_prefix(dir).ok()?.to_path_buf(), *held))).collect()
    }
}

impl ProjectFiles for Recorded<'_> {
    fn read(&self, path: &Path) -> io::Result<Cow<'_, [u8]>> {
        let bytes = self.fs.read(path)?;
        self.read.lock().unwrap_or_else(std::sync::PoisonError::into_inner).insert(folder::tidy(path), Contents::of(&bytes));
        Ok(bytes)
    }

    fn exists(&self, path: &Path) -> bool {
        self.fs.exists(path)
    }

    fn files_under(&self, folder: &Path) -> Vec<PathBuf> {
        self.fs.files_under(folder)
    }
}
