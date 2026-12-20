//! The plugin cache: what each plugin file held the last time it was read.
//!
//! Only the program writes the cache: the start scan, the adds of folders
//! and the register step of a rescan. A helper of a plugin never reads it.
//! A second program on the machine and a thread of the program can still
//! write at the same time, so each read and each write takes an advisory
//! lock on a file beside the cache, and each process writes through a
//! temporary name of its own.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Found;

#[derive(Serialize, Deserialize)]
pub(crate) struct CachedFile {
    pub(crate) modified: u64,
    pub(crate) size: u64,
    /// The plugins in the file, or why it could not be read.
    pub(crate) plugins: Result<Vec<Found>, String>,
    /// The folder of the scan that found the file. A save drops the file
    /// only after a scan of that folder that did not find it. `None` in a
    /// cache from before it was kept: any save drops such a file that its
    /// scan did not find.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) folder: Option<PathBuf>,
}

/// The LV2 plugins found last time, and what the bundles they came from
/// looked like then. LV2 is not scanned per file: lilv reads every bundle's
/// metadata at once, which with large collections takes over a second.
#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Lv2Cache {
    /// Every bundle with the latest modification time of it and its files.
    pub bundles: Vec<(PathBuf, u64)>,
    pub plugins: Vec<Found>,
    /// Plugins left out because they need host features this host lacks.
    pub skipped: usize,
}

/// The file that a process looks into now, and the process. A load of the
/// cache takes the file as one that ended its process only when that
/// process is gone.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ScanMark {
    pub(crate) pid: u32,
    pub(crate) path: PathBuf,
}

impl ScanMark {
    /// The mark of this process for `path`.
    fn here(path: PathBuf) -> Self {
        Self { pid: std::process::id(), path }
    }

    /// Whether the process of the mark is gone.
    fn process_gone(&self) -> bool {
        let Some(pid) = i32::try_from(self.pid).ok().and_then(rustix::process::Pid::from_raw) else {
            return true;
        };
        rustix::process::test_kill_process(pid) == Err(rustix::io::Errno::SRCH)
    }
}

/// An advisory lock (`flock`) on the file `<cache>.lock`: one process or
/// thread at a time reads or writes the cache. Dropping it lets the lock go.
struct CacheLock(#[expect(dead_code, reason = "held for its drop, which lets the lock go")] std::fs::File);

impl CacheLock {
    /// Wait for the lock of the cache `file`. `None` when the lock file
    /// cannot be made: then the read or the write goes on without it.
    fn take(file: &Path) -> Option<Self> {
        if let Some(dir) = file.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let mut name = file.as_os_str().to_owned();
        name.push(".lock");
        let lock = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(name).ok()?;
        rustix::fs::flock(&lock, rustix::fs::FlockOperation::LockExclusive).ok()?;
        Some(Self(lock))
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct Cache {
    pub(crate) files: HashMap<PathBuf, CachedFile>,
    #[serde(default)]
    pub lv2: Option<Lv2Cache>,
    #[serde(skip)]
    changed: bool,
    /// The files that the scan found, by the real path.
    #[serde(skip)]
    seen: Vec<PathBuf>,
    /// The folders that the scan read: a save drops only the files of
    /// these folders that the scan did not find.
    #[serde(skip)]
    searched: Vec<PathBuf>,
    /// Where the cache is kept, to write it as soon as something is learnt.
    #[serde(skip)]
    pub(crate) file: Option<PathBuf>,
    /// The file that a process looks into right now, written before it
    /// does: if that process is ended meanwhile, the next load knows which
    /// file it was.
    #[serde(default)]
    scanning: Option<ScanMark>,
    /// Files passed over because they failed before, by name.
    #[serde(skip)]
    pub(crate) skipped: Vec<String>,
    /// Told each file or folder that the scan looks into because this
    /// cache does not know it, before it does: a scan that loads plugins
    /// can take long.
    #[serde(skip)]
    pub(crate) progress: Option<ScanProgress>,
    /// What a thread found in files that this cache does not know, by
    /// the real path of each: [`Cache::plugins`] takes the answer and
    /// does not look into the file again.
    #[serde(skip)]
    pub(crate) answers: HashMap<PathBuf, Result<Vec<Found>, String>>,
}

/// What the scan tells each file or folder it looks into.
type ScanProgress = Box<dyn FnMut(&Path)>;

/// Why a file is passed over that was being looked into when its process ended.
const ENDED_WHILE_SCANNING: &str = "the program ended while this was looked into";

impl Cache {
    /// The cache in `file`, read under the lock. A mark of a process that
    /// is gone (killed, or the machine went down) names the file that ended
    /// it: that file is counted as failed, and not looked into again
    /// unasked. A mark of a process that runs is that process's own.
    pub(crate) fn load(file: Option<&Path>) -> Self {
        let lock = file.and_then(CacheLock::take);
        let mut cache: Self = file
            .and_then(|f| std::fs::read(f).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        drop(lock);
        cache.file = file.map(Path::to_path_buf);
        if let Some(mark) = cache.scanning.take()
            && mark.process_gone()
            && !cache.files.contains_key(&mark.path)
        {
            let (modified, size) = stamp(&mark.path);
            cache.files.insert(
                mark.path,
                CachedFile {
                    modified,
                    size,
                    plugins: Err(ENDED_WHILE_SCANNING.into()),
                    folder: None,
                },
            );
            cache.changed = true;
            cache.write();
        }
        cache
    }

    /// Write the cache out as it is now: whole, through a temporary file
    /// of this process, under the lock.
    pub(crate) fn write(&self) {
        let Some(file) = &self.file else { return };
        let Ok(text) = serde_json::to_vec_pretty(self) else { return };
        let _lock = CacheLock::take(file);
        let mut tmp = file.as_os_str().to_owned();
        tmp.push(format!(".{}.tmp", std::process::id()));
        let tmp = PathBuf::from(tmp);
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, file);
        }
    }

    /// Forget the files that are no longer installed, and write the cache
    /// when it changed. A file is no longer installed when the scan read
    /// its folder and did not find it. A folder that an extension adds is
    /// not in the start scan, so its files stay.
    pub(crate) fn save(&mut self, file: Option<&Path>) {
        let before = self.files.len();
        let seen = std::mem::take(&mut self.seen);
        let searched = std::mem::take(&mut self.searched);
        self.files.retain(|path, known| {
            let read = known.folder.as_ref().is_none_or(|folder| searched.contains(folder));
            !read || seen.contains(path)
        });
        if file.is_none() || (!self.changed && before == self.files.len()) {
            return;
        }
        self.write();
    }

    /// Note that the scan reads the files of `folders`.
    pub(crate) fn search(&mut self, folders: &[PathBuf]) {
        self.searched.extend_from_slice(folders);
    }

    /// Tell the progress of the scan that it looks into `path` now.
    pub(crate) fn looking_into(&mut self, path: &Path) {
        if let Some(progress) = &mut self.progress {
            progress(path);
        }
    }

    /// Note that the cache must be written out.
    pub(crate) fn mark_changed(&mut self) {
        self.changed = true;
    }

    /// Whether the cache knows the file `real` as it is now.
    pub(crate) fn knows(&self, real: &Path) -> bool {
        let (modified, size) = stamp(real);
        self.files.get(real).is_some_and(|known| (known.modified, known.size) == (modified, size))
    }

    /// The plugins in `path`, found under `folder`, calling `scan` only if
    /// the file is new or has changed since it was last scanned. The cache
    /// keys a file by its real path, because plugin folders often hold
    /// links. It writes what it learnt at once: a look into a file can take
    /// long, and the next file can crash the process.
    pub(crate) fn plugins(
        &mut self,
        path: &Path,
        folder: Option<&Path>,
        scan: impl FnOnce() -> anyhow::Result<Vec<Found>>,
    ) -> Result<Vec<Found>, String> {
        let real = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let (modified, size) = stamp(&real);
        self.seen.push(real.clone());
        if let Some(known) = self.files.get(&real)
            && (known.modified, known.size) == (modified, size)
        {
            if known.plugins.is_err() {
                let name = real.file_name().unwrap_or_default().to_string_lossy();
                self.skipped.push(name.into_owned());
            }
            return known.plugins.clone();
        }
        let plugins = match self.answers.remove(&real) {
            Some(answer) => answer,
            None => {
                self.looking_into(&real);
                self.scanning = Some(ScanMark::here(real.clone()));
                self.write();
                let plugins = scan().map_err(|err| format!("{err:#}"));
                self.scanning = None;
                plugins
            }
        };
        self.changed = true;
        self.files.insert(
            real,
            CachedFile {
                modified,
                size,
                plugins: plugins.clone(),
                folder: folder.map(Path::to_path_buf),
            },
        );
        self.write();
        plugins
    }
}

/// A file's modification time (seconds since the epoch) and size, as the
/// list of plugins keeps them, or zeros.
pub(crate) fn stamp(path: &Path) -> (u64, u64) {
    let stamp = paw_engine::helper::FileStamp::of(path).unwrap_or_default();
    (stamp.modified.as_secs(), stamp.len)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(id: &str) -> Found {
        Found {
            id: id.into(),
            name: id.into(),
            vendor: String::new(),
            instrument: false,
            version: String::new(),
            features: Vec::new(),
        }
    }

    /// A cache in `file` whose mark says that `pid` looks into `path`.
    fn marked(file: &Path, pid: u32, path: &Path) {
        let cache = Cache {
            file: Some(file.to_path_buf()),
            scanning: Some(ScanMark { pid, path: path.to_path_buf() }),
            ..Cache::default()
        };
        cache.write();
    }

    #[test]
    fn a_mark_counts_as_a_crash_only_when_its_process_is_gone() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("plugins.json");
        let plugin = root.path().join("sampler.clap");
        let gone = u32::try_from(i32::MAX).unwrap();
        for (pid, crashed) in [(std::process::id(), false), (gone, true)] {
            marked(&file, pid, &plugin);
            let cache = Cache::load(Some(&file));
            let failed = cache.files.get(&plugin).is_some_and(|known| known.plugins.is_err());
            assert_eq!(failed, crashed, "a mark of the process {pid}");
            let _ = std::fs::remove_file(&file);
        }
    }

    #[test]
    fn a_save_keeps_the_files_of_a_folder_that_its_scan_did_not_read() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("plugins.json");
        let (usual, added) = (root.path().join("usual"), root.path().join("added"));
        let mut cache = Cache::load(Some(&file));
        for folder in [&usual, &added] {
            let plugin = folder.join("p.clap");
            let _ = cache.plugins(&plugin, Some(folder), || Ok(vec![found("p")]));
        }
        cache.save(Some(&file));
        let mut start = Cache::load(Some(&file));
        start.search(std::slice::from_ref(&usual));
        start.save(Some(&file));
        let kept: Vec<PathBuf> = Cache::load(Some(&file)).files.into_keys().collect();
        assert_eq!(kept, [added.join("p.clap")], "the start scan read only the usual folder");
    }
}
