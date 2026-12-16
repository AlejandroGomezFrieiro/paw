//! The writes of paw itself into the folders that it watches.
//!
//! Each write, rename, copy and removal of a file by paw-core goes through
//! this module (or `fs_api::Files`, which uses it): [`OwnWrites::write_file`],
//! [`OwnWrites::write`], [`OwnWrites::rename`], [`OwnWrites::copy`],
//! [`OwnWrites::remove`], [`OwnWrites::hard_link`],
//! [`OwnWrites::remove_dir`], and the writers of an [`OwnFile`] claim
//! ([`OwnFile::create`], [`OwnFile::open_rw`], [`OwnFile::wav`],
//! [`OwnFile::spawn_take`], [`OwnFile::recover_take`]) for a writer that makes a file over a time (a
//! take, a rendered file, an upload). A writer that makes a new file gets its name
//! from [`OwnWrites::free_path`] (or [`OwnWrites::new_file`]), which skips
//! the names on the disk and the names that other writers claim now. While
//! an `OwnFile` lives, a change of its path is paw's; when it drops, the
//! file as it is then is paw's. A change of such a path is never asked
//! about. `tools/rustlint.sh` refuses a write elsewhere in paw-core, but for
//! the writers outside the project folder that
//! `tools/ast-grep/writes/allowed.txt` names.

use std::collections::{BTreeSet, HashMap};
use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

use super::hash_of;
use paw_types::names::{self, Scheme};

/// `path` from the root, as the watch names the paths it sees.
fn absolute(path: PathBuf) -> PathBuf {
    std::path::absolute(&path).unwrap_or(path)
}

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

/// The paths that the watch looks at: the project's folder and the files
/// outside it that the project reads.
struct Scope {
    root: Option<PathBuf>,
    outside: BTreeSet<PathBuf>,
}

impl Scope {
    fn holds(&self, path: &Path) -> bool {
        self.root.as_ref().is_some_and(|root| path.starts_with(root)) || self.outside.contains(path)
    }
}

#[derive(Default)]
struct Notes {
    /// What paw last left at each path that the watch looks at.
    left: HashMap<PathBuf, Mark>,
    /// The paths that paw writes now, with the count of their writers.
    writing: HashMap<PathBuf, usize>,
    /// What the watch looks at; `None` before a watch, when every path is
    /// noted.
    scope: Option<Scope>,
}

impl Notes {
    fn note(&mut self, path: PathBuf, mark: Mark) {
        if self.scope.as_ref().is_none_or(|scope| scope.holds(&path)) {
            self.left.insert(path, mark);
        }
    }

    fn free_path(&self, dir: &Path, name: &str) -> PathBuf {
        let (stem, ext) = names::split_ext(name);
        let taken = |n: &str| {
            let path = dir.join(n);
            path.symlink_metadata().is_ok() || self.writing.contains_key(&path)
        };
        dir.join(names::free(taken, stem, ext, Scheme::Dash))
    }

    fn claim(&mut self, path: &Path) {
        *self.writing.entry(path.to_path_buf()).or_default() += 1;
    }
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
        self.notes().note(absolute(path), Mark::Bytes(hash_of(bytes)));
    }

    /// Claim `path` for a write that takes a time. Drop the claim after
    /// the last write, rename or removal of the file.
    pub(crate) fn begin(&self, path: PathBuf) -> OwnFile {
        let path = absolute(path);
        self.notes().claim(&path);
        OwnFile { notes: self.clone(), path }
    }

    /// `dir/name`, or `dir/stem-2.ext` and so on when that name is taken:
    /// by a file or a link on the disk, or by a claim of another writer.
    pub(crate) fn free_path(&self, dir: &Path, name: &str) -> PathBuf {
        self.notes().free_path(dir, name)
    }

    /// Claim a new file in `dir` with a free name from `name`, as
    /// [`Self::free_path`] gives it.
    pub(crate) fn new_file(&self, dir: &Path, name: &str) -> OwnFile {
        let mut notes = self.notes();
        let path = absolute(notes.free_path(dir, name));
        notes.claim(&path);
        drop(notes);
        OwnFile { notes: self.clone(), path }
    }

    /// Write `bytes` to `path` as [`crate::safe::write_file`] does, with a
    /// claim on the path and on the files it writes beside it, and note
    /// the bytes.
    pub(crate) fn write_file(&self, path: &Path, bytes: &[u8], keep_backup: bool) -> anyhow::Result<()> {
        let claims: Vec<OwnFile> = std::iter::once(path.to_path_buf())
            .chain(crate::safe::side_files(path))
            .map(|p| self.begin(p))
            .collect();
        crate::safe::write_file(path, bytes, keep_backup)?;
        drop(claims);
        self.wrote(path.to_path_buf(), Some(bytes));
        Ok(())
    }

    /// Write `bytes` to `path` in place, with a claim on it, and note them.
    pub(crate) fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let claim = self.begin(path.to_path_buf());
        std::fs::write(path, bytes)?;
        drop(claim);
        self.wrote(path.to_path_buf(), Some(bytes));
        Ok(())
    }

    /// Rename `from` to `to`, with a claim on both.
    pub(crate) fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let _claims = (self.begin(from.to_path_buf()), self.begin(to.to_path_buf()));
        std::fs::rename(from, to)
    }

    /// Copy the file `from` to `to`, with a claim on `to`.
    pub(crate) fn copy(&self, from: &Path, to: &Path) -> io::Result<u64> {
        let _claim = self.begin(to.to_path_buf());
        std::fs::copy(from, to)
    }

    /// Remove the file `path`, with a claim on it.
    pub(crate) fn remove(&self, path: &Path) -> io::Result<()> {
        let _claim = self.begin(path.to_path_buf());
        std::fs::remove_file(path)
    }

    /// Make `to` a second name of the file `from`, with a claim on `to`.
    pub(crate) fn hard_link(&self, from: &Path, to: &Path) -> io::Result<()> {
        let _claim = self.begin(to.to_path_buf());
        std::fs::hard_link(from, to)
    }

    /// Remove the empty folder `dir`, with a claim on it.
    pub(crate) fn remove_dir(&self, dir: &Path) -> io::Result<()> {
        let _claim = self.begin(dir.to_path_buf());
        std::fs::remove_dir(dir)
    }

    /// Claim a new sound file `dir/stem.wav`, or `dir/stem-2.wav` and so on.
    pub(crate) fn new_wav(&self, dir: &Path, stem: &str) -> OwnFile {
        self.new_file(dir, &format!("{stem}.wav"))
    }

    /// Note from now on only what paw leaves in the folder `root` and at
    /// the paths of `outside`: what the watch looks at. The notes of other
    /// paths (a project that is not open any more) are forgotten.
    pub(crate) fn watch(&self, root: Option<PathBuf>, outside: BTreeSet<PathBuf>) {
        let mut notes = self.notes();
        let scope = Scope { root, outside };
        notes.left.retain(|path, _| scope.holds(path));
        notes.scope = Some(scope);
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

    /// Write `bytes` to the file of this claim, in place.
    pub(crate) fn write(&self, bytes: &[u8]) -> io::Result<()> {
        std::fs::write(&self.path, bytes)
    }

    /// Make the file, empty, for the writes of this claim.
    pub(crate) fn create(&self) -> io::Result<File> {
        File::create(&self.path)
    }

    /// Open the file of this claim to add to its end, made when it is not
    /// there.
    pub(crate) fn append(&self) -> io::Result<File> {
        OpenOptions::new().create(true).append(true).open(&self.path)
    }

    /// Open the file of this claim to read and change it in place.
    pub(crate) fn open_rw(&self) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).open(&self.path)
    }

    /// A WAV writer of the file of this claim.
    pub(crate) fn wav(
        &self,
        rate: u32,
        format: paw_engine::wav::WavFormat,
        channels: u16,
    ) -> anyhow::Result<paw_engine::wav::Writer> {
        paw_engine::wav::Writer::with_channels(&self.path, rate, format, channels)
    }

    /// Start the thread that writes a take of `channels` from `input` into
    /// the file of this claim, with the faults that a test asks for.
    pub(crate) fn spawn_take(
        &self,
        rate: u32,
        channels: u16,
        input: paw_engine::record::WriterInput,
        shared: Arc<paw_engine::record::TakeShared>,
        faults: paw_engine::record::WriterFaults,
    ) -> anyhow::Result<std::thread::JoinHandle<paw_engine::record::Written>> {
        paw_engine::record::spawn_writer(&self.path, rate, channels, input, shared, faults)
    }

    /// Make this claim's file a copy of each whole frame of the take file
    /// `from`, which stays as it is ([`paw_engine::record::recover`]).
    /// Gives the frames of the copy.
    pub(crate) fn recover_take(&self, from: &Path) -> anyhow::Result<u64> {
        paw_engine::record::recover(from, &self.path)
    }

    /// Put the file of the claim `from` at this claim's path.
    pub(crate) fn rename_from(&self, from: &OwnFile) -> io::Result<()> {
        std::fs::rename(&from.path, &self.path)
    }

    /// Remove the file of this claim; nothing there is no error.
    pub(crate) fn remove(&self) -> io::Result<()> {
        match std::fs::remove_file(&self.path) {
            Err(err) if err.kind() != io::ErrorKind::NotFound => Err(err),
            _ => Ok(()),
        }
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
        notes.note(self.path.clone(), mark);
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

    #[test]
    fn a_new_wav_skips_the_names_that_other_writers_claim() {
        let dir = tempfile::tempdir().unwrap();
        let own = OwnWrites::default();
        let first = own.new_wav(dir.path(), "Mic-take1");
        let second = own.new_wav(dir.path(), "Mic-take1");
        assert_eq!(first.path(), dir.path().join("Mic-take1.wav"));
        assert_eq!(second.path(), dir.path().join("Mic-take1-2.wav"));
    }
}
