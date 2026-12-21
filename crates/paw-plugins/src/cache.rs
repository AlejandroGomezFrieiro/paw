//! The plugin cache: what each plugin file held the last time it was read.
//!
//! Only the program writes the cache: the start scan, the adds of folders
//! and the register step of a rescan. A helper of a plugin never reads it.
//! A second program on the machine and a thread of the program can still
//! write at the same time, so each read and each write takes an advisory
//! lock on a file beside the cache, and each process writes through a
//! temporary name of its own. A write reads the file again under the lock
//! and puts in it only what this cache changed since it read it, so it
//! keeps what the other wrote.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::Found;
use crate::libs::ChangedOnDisk;

#[derive(Clone, PartialEq, Serialize, Deserialize)]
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
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Lv2Cache {
    /// Every bundle with the latest modification time of it and its files.
    pub bundles: Vec<(PathBuf, u64)>,
    pub plugins: Vec<Found>,
    /// Plugins left out because they need host features this host lacks.
    pub skipped: usize,
}

/// The file that a process looks into now, and the process, by its id and
/// its start time. A load of the cache takes the file as one that ended
/// its process only when that process is gone. The start time tells a
/// process from a later one with the same id, and from one with that id in
/// another namespace of processes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ScanMark {
    pub(crate) pid: u32,
    pub(crate) start: u64,
    pub(crate) path: PathBuf,
}

impl ScanMark {
    /// The mark of this process for `path`.
    fn here(path: PathBuf) -> Self {
        let pid = std::process::id();
        Self { pid, start: start_of(pid).unwrap_or(0), path }
    }

    /// Whether the mark is of this process.
    fn ours(&self) -> bool {
        self.pid == std::process::id() && self.start == start_of(self.pid).unwrap_or(0)
    }

    /// Whether the process of the mark is gone.
    fn process_gone(&self) -> bool {
        match start_of(self.pid) {
            Some(start) => start != self.start,
            None => pid_gone(self.pid),
        }
    }
}

/// The start time of the process `pid`, in clock ticks after the boot:
/// field 22 of `/proc/<pid>/stat`, counted after the name in parentheses.
fn start_of(pid: u32) -> Option<u64> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    stat[stat.rfind(')')? + 1..].split_whitespace().nth(19)?.parse().ok()
}

/// Whether no process `pid` runs.
fn pid_gone(pid: u32) -> bool {
    let Some(pid) = i32::try_from(pid).ok().and_then(rustix::process::Pid::from_raw) else {
        return true;
    };
    rustix::process::test_kill_process(pid) == Err(rustix::io::Errno::SRCH)
}

/// What the file of the cache holds.
#[derive(Default, Serialize, Deserialize)]
struct Stored {
    #[serde(default)]
    files: HashMap<PathBuf, CachedFile>,
    #[serde(default)]
    lv2: Option<Lv2Cache>,
    /// The files that processes look into now, one mark for each process.
    #[serde(default)]
    marks: Vec<ScanMark>,
}

impl Stored {
    /// The cache in `file`, or an empty one.
    fn read(file: &Path) -> Self {
        std::fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
    }

    /// Write it to `file` through a temporary file of this process.
    fn write(&self, file: &Path) {
        let Ok(text) = serde_json::to_vec_pretty(self) else { return };
        let tmp = temporary(file, std::process::id());
        if std::fs::write(&tmp, text).is_ok() {
            let _ = std::fs::rename(&tmp, file);
        }
    }

    /// Take the marks of processes that are gone as files that ended them:
    /// each is counted as failed, and not looked into again unasked.
    /// Returns whether one was.
    fn settle_marks(&mut self) -> bool {
        let (gone, running): (Vec<ScanMark>, Vec<ScanMark>) =
            std::mem::take(&mut self.marks).into_iter().partition(ScanMark::process_gone);
        self.marks = running;
        for mark in &gone {
            if !self.files.contains_key(&mark.path) {
                let (modified, size) = stamp(&mark.path);
                let plugins = Err(ENDED_WHILE_SCANNING.into());
                self.files.insert(mark.path.clone(), CachedFile { modified, size, plugins, folder: None });
            }
        }
        !gone.is_empty()
    }
}

/// The temporary name through which the process `pid` writes `file`.
fn temporary(file: &Path, pid: u32) -> PathBuf {
    let mut tmp = file.as_os_str().to_owned();
    tmp.push(format!(".{pid}.tmp"));
    PathBuf::from(tmp)
}

/// Remove the temporary files of `file` that processes left that are gone.
fn remove_left_temporaries(file: &Path) {
    let (Some(dir), Some(name)) = (file.parent(), file.file_name().and_then(|n| n.to_str())) else { return };
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let left = entry.file_name();
        let pid = left
            .to_str()
            .and_then(|n| n.strip_prefix(name))
            .and_then(|n| n.strip_prefix('.'))
            .and_then(|n| n.strip_suffix(".tmp"))
            .and_then(|n| n.parse::<u32>().ok());
        if pid.is_some_and(pid_gone) {
            let _ = std::fs::remove_file(entry.path());
        }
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

#[derive(Default)]
pub(crate) struct Cache {
    pub(crate) files: HashMap<PathBuf, CachedFile>,
    pub lv2: Option<Lv2Cache>,
    /// The files and the LV2 plugins as the file of the cache had them at
    /// the last read or write: a write puts in the file only what differs.
    base: Stored,
    changed: bool,
    /// The files that the scan found, by the real path.
    seen: Vec<PathBuf>,
    /// The folders that the scan read: a save drops only the files of
    /// these folders that the scan did not find.
    searched: Vec<PathBuf>,
    /// Where the cache is kept, to write it as soon as something is learnt.
    pub(crate) file: Option<PathBuf>,
    /// The file that this process looks into right now, written before it
    /// does: if the process is ended meanwhile, the next load knows which
    /// file it was.
    scanning: Option<ScanMark>,
    /// Files passed over because they failed before, by name.
    pub(crate) skipped: Vec<String>,
    /// Told each file or folder that the scan looks into because this
    /// cache does not know it, before it does: a scan that loads plugins
    /// can take long.
    pub(crate) progress: Option<ScanProgress>,
    /// What a thread found in files that this cache does not know, by
    /// the real path of each: [`Cache::plugins`] takes the answer and
    /// does not look into the file again.
    pub(crate) answers: HashMap<PathBuf, Result<Vec<Found>, String>>,
}

/// What the scan tells each file or folder it looks into.
type ScanProgress = Box<dyn FnMut(&Path)>;

/// Why a file is passed over that was being looked into when its process ended.
const ENDED_WHILE_SCANNING: &str = "the program ended while this was looked into";

impl Cache {
    /// The cache in `file`, read under the lock. A mark of a process that
    /// is gone (killed, or the machine went down) names the file that ended
    /// it (see [`Stored::settle_marks`]). A mark of a process that runs is
    /// that process's own. The temporary files of processes that are gone
    /// are removed.
    pub(crate) fn load(file: Option<&Path>) -> Self {
        let Some(file) = file else { return Self::default() };
        let lock = CacheLock::take(file);
        let mut stored = Stored::read(file);
        if stored.settle_marks() {
            stored.write(file);
        }
        remove_left_temporaries(file);
        drop(lock);
        let mut cache = Self { file: Some(file.to_path_buf()), ..Self::default() };
        cache.adopt(stored);
        cache
    }

    /// Take the files and the LV2 plugins of `stored` as this cache's, and
    /// as the base of the next write.
    fn adopt(&mut self, stored: Stored) {
        self.files.clone_from(&stored.files);
        self.lv2.clone_from(&stored.lv2);
        self.base = Stored { marks: Vec::new(), ..stored };
    }

    /// Write out, under the lock, what this cache changed since the file
    /// was read: the file is read again first, so what another program or
    /// thread wrote since stays. Then this cache has that too.
    pub(crate) fn write(&mut self) {
        let Some(file) = self.file.clone() else { return };
        let _lock = CacheLock::take(&file);
        let mut stored = Stored::read(&file);
        #[cfg(test)]
        tests::between_read_and_write(&file);
        stored.settle_marks();
        for (path, entry) in &self.files {
            if self.base.files.get(path) != Some(entry) {
                stored.files.insert(path.clone(), entry.clone());
            }
        }
        for path in self.base.files.keys() {
            if !self.files.contains_key(path) {
                stored.files.remove(path);
            }
        }
        if self.lv2 != self.base.lv2 {
            stored.lv2.clone_from(&self.lv2);
        }
        stored.marks.retain(|mark| !mark.ours());
        stored.marks.extend(self.scanning.clone());
        stored.write(&file);
        self.adopt(stored);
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
    /// long, and the next file can crash the process. A refusal that is
    /// true only of this process ([`ChangedOnDisk`]) is not kept: the next
    /// process looks into the file.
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
                let scanned = scan();
                self.scanning = None;
                if let Err(err) = &scanned
                    && err.is::<ChangedOnDisk>()
                {
                    self.write();
                    return Err(format!("{err:#}"));
                }
                scanned.map_err(|err| format!("{err:#}"))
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

    /// What a test does in a write, between the read and the write of the
    /// file.
    type Between = Option<Box<dyn Fn(&Path)>>;

    thread_local! {
        static BETWEEN: std::cell::RefCell<Between> = std::cell::RefCell::new(None);
    }

    pub(super) fn between_read_and_write(file: &Path) {
        BETWEEN.with(|between| {
            if let Some(between) = &*between.borrow() {
                between(file);
            }
        });
    }

    /// A cache in `file` whose mark says that the process `pid`, started
    /// at `start`, looks into `path`.
    fn marked(file: &Path, pid: u32, start: u64, path: &Path) {
        let stored = Stored { marks: vec![ScanMark { pid, start, path: path.to_path_buf() }], ..Stored::default() };
        stored.write(file);
    }

    #[test]
    fn a_mark_counts_as_a_crash_only_when_its_process_is_gone() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("plugins.json");
        let plugin = root.path().join("sampler.clap");
        let here = ScanMark::here(plugin.clone());
        let gone = u32::try_from(i32::MAX).unwrap();
        let rows = [
            ("this process", here.pid, here.start, false),
            ("a process that is gone", gone, here.start, true),
            ("an earlier process with this id", here.pid, here.start + 1, true),
        ];
        for (whose, pid, start, crashed) in rows {
            marked(&file, pid, start, &plugin);
            let cache = Cache::load(Some(&file));
            let failed = cache.files.get(&plugin).is_some_and(|known| known.plugins.is_err());
            assert_eq!(failed, crashed, "a mark of {whose}");
            let _ = std::fs::remove_file(&file);
        }
    }

    #[test]
    fn a_write_keeps_what_another_cache_wrote_since_its_load() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("plugins.json");
        let (mut one, mut two) = (Cache::load(Some(&file)), Cache::load(Some(&file)));
        let _ = one.plugins(&root.path().join("one.clap"), None, || Ok(vec![found("one")]));
        let _ = two.plugins(&root.path().join("two.clap"), None, || Ok(vec![found("two")]));
        let mut kept: Vec<PathBuf> = Cache::load(Some(&file)).files.into_keys().collect();
        kept.sort();
        assert_eq!(kept, [root.path().join("one.clap"), root.path().join("two.clap")]);
    }

    #[test]
    fn a_write_holds_the_lock_from_its_read_to_its_write() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("plugins.json");
        let held = std::rc::Rc::new(std::cell::Cell::new(None));
        let seen = held.clone();
        BETWEEN.with(|between| {
            *between.borrow_mut() = Some(Box::new(move |file: &Path| {
                let mut name = file.as_os_str().to_owned();
                name.push(".lock");
                let lock = std::fs::File::open(name).unwrap();
                let free = rustix::fs::flock(&lock, rustix::fs::FlockOperation::NonBlockingLockExclusive).is_ok();
                seen.set(Some(!free));
            }));
        });
        Cache::load(Some(&file)).write();
        BETWEEN.with(|between| between.borrow_mut().take());
        assert_eq!(held.get(), Some(true), "another write waits until this one has written");
    }

    #[test]
    fn a_load_removes_the_temporary_files_of_processes_that_are_gone() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("plugins.json");
        let gone = u32::try_from(i32::MAX).unwrap();
        for pid in [gone, std::process::id()] {
            std::fs::write(temporary(&file, pid), b"{").unwrap();
        }
        let _ = Cache::load(Some(&file));
        let left = [gone, std::process::id()].map(|pid| temporary(&file, pid).exists());
        assert_eq!(left, [false, true]);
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
