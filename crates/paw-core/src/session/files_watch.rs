//! Changes made outside paw to the files of the open project.
//!
//! paw watches the folders of a project kept in a folder, and the folders of
//! the files outside it that the project reads (clip files it refers to,
//! sound files), with inotify. Each file that the project reads counts,
//! wherever it is, and the watch follows that set as clips change. Editors
//! and `git checkout` save by writing a file beside another and renaming
//! it, so it is the folders that are watched, not the files. A change paw
//! made itself (a save, a take, a rendered file) is noted in [`OwnWrites`]
//! and is not reported.
//!
//! Changes that come together, as a checkout's do, are acted on once, when
//! no more have come for a moment. A file that paw only reads (a sound
//! file) is read again, and paw says so. A file that paw writes is reported
//! by the `files.changed` event, which the Lua runtime acts on
//! (`paw.opt.on_external_change`). While the song plays or a take is
//! written, a change is held until the transport stops.
//!
//! The watch itself is `watcher`: inotify with the feature `native`, and
//! no watch in a build without it.

use crate::events::{FilesChanged, KernelEvent as E};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::ffi::OsString;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};

mod own;
mod reads;
#[cfg(feature = "native")]
#[path = "files_watch/inotify.rs"]
mod watcher;
#[cfg(not(feature = "native"))]
#[path = "files_watch/none.rs"]
mod watcher;
pub(crate) use own::{OwnFile, OwnWrites};
use reads::{Access, ReadFiles};
use watcher::Watcher;

use super::folder::{self, CHAIN_FILE, MEDIA_DIR, PROJECT_FILE, UNUSED_DIR};
use crate::clock::ScheduleTime;
use crate::doorbell::Doorbell;
use crate::model::{Project, Part};

/// Changes that come closer together than this are one burst.
const SETTLE: Duration = Duration::from_millis(300);

/// How long a path that `media_new_path` gave out stays paw's when no
/// render takes it: a render can wait in the queue behind another.
const RESERVED: Duration = Duration::from_secs(600);

/// How often a folder of files that the project reads, which was removed,
/// is looked for again: nothing in it tells when it comes back.
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// The most paths that [`Session::media_new_path`] keeps at once: a new
/// one lets go of the oldest.
const RESERVED_MAX: usize = 64;

/// A hash of a file's bytes, or of its absence.
pub(super) fn hash_of(bytes: Option<&[u8]>) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match bytes {
        Some(b) => b.hash(&mut h),
        None => 0xdead_u32.hash(&mut h),
    }
    h.finish()
}

/// What a test runs between the watch of a new folder and its listing.
#[cfg(test)]
type BeforeListing = Box<dyn FnMut(&Path)>;

/// What the watch of folders told of one event.
struct Change {
    /// The watch of the folder where it happened.
    wd: i32,
    /// The name in that folder, empty for an event of the folder itself.
    name: OsString,
    kind: ChangeKind,
}

#[cfg_attr(not(feature = "native"), expect(dead_code, reason = "a build without the feature native watches no folder"))]
#[derive(Clone, Copy, PartialEq, Eq)]
enum ChangeKind {
    /// The watch ended, because its folder was removed.
    Ended,
    /// A folder was made or moved into the folder.
    FolderArrived,
    /// A folder was moved out of the folder.
    FolderLeft,
    /// Another change of a folder in the folder.
    OtherFolder,
    /// A file in the folder changed, or the watch lost events.
    File,
}

pub(super) struct FileWatch {
    watcher: Option<Watcher>,
    dirs: HashMap<i32, PathBuf>,
    by_dir: HashMap<PathBuf, i32>,
    /// The project's folder: every file in it but those of `unused/` counts.
    root: Option<PathBuf>,
    /// The files that the project reads, in the folder or outside it.
    read: ReadFiles,
    /// The folders watched for the files of `read` that no folder of the
    /// project holds.
    read_dirs: BTreeSet<PathBuf>,
    /// What paw itself writes into the watched folders.
    pub own: OwnWrites,
    pending: BTreeSet<PathBuf>,
    /// When the last of `pending` changed, on the schedule clock.
    last: ScheduleTime,
    /// Files changed outside paw while paw may not ask: reported later.
    held: BTreeSet<PathBuf>,
    /// Files changed outside paw that are not acted on yet.
    pub changed: BTreeSet<PathBuf>,
    /// Files that paw only reads, read again after a change outside paw,
    /// until the media table learns their new bytes: they are not told of
    /// twice.
    pub(super) read_again: HashSet<PathBuf>,
    /// When the folders of `read_dirs` that were removed were last looked
    /// for.
    looked: ScheduleTime,
    /// New files that [`super::Session::media_new_path`] gave out, until a
    /// render takes them or [`RESERVED`] after.
    reserved: Vec<(OwnFile, ScheduleTime)>,
    /// Runs in [`Self::follow_new_folder`] between the watch of a folder
    /// and its listing: a test makes a folder there.
    #[cfg(test)]
    before_listing: Option<BeforeListing>,
    /// Wakes the loop when the descriptor can be read.
    pub doorbell: Doorbell,
}

impl Default for FileWatch {
    fn default() -> Self {
        Self {
            watcher: None,
            dirs: HashMap::new(),
            by_dir: HashMap::new(),
            root: None,
            read: ReadFiles::default(),
            read_dirs: BTreeSet::new(),
            own: OwnWrites::default(),
            pending: BTreeSet::new(),
            last: ScheduleTime::ZERO,
            held: BTreeSet::new(),
            changed: BTreeSet::new(),
            read_again: HashSet::new(),
            looked: ScheduleTime::ZERO,
            reserved: Vec::new(),
            #[cfg(test)]
            before_listing: None,
            doorbell: Doorbell::default(),
        }
    }
}

impl FileWatch {
    /// When the changes seen so far have settled and are acted on, on the
    /// schedule clock; None when no change waits.
    pub(super) fn next_due(&self) -> Option<ScheduleTime> {
        (!self.pending.is_empty()).then(|| self.last + SETTLE)
    }

    /// How many changed files wait for the settle.
    pub(super) fn waiting(&self) -> usize {
        self.pending.len()
    }

    /// Watch these folders and no others.
    fn set_dirs(&mut self, dirs: BTreeSet<PathBuf>) {
        if self.watcher.is_none() && !dirs.is_empty() {
            self.watcher = Watcher::open(&self.doorbell);
        }
        if self.watcher.is_none() {
            return;
        }
        let gone: Vec<PathBuf> = self
            .by_dir
            .keys()
            .filter(|d| !dirs.contains(*d))
            .cloned()
            .collect();
        for dir in gone {
            self.remove_watch(&dir);
        }
        for dir in dirs {
            self.add_watch(dir);
        }
    }

    /// Watch one more folder, when it is not watched yet.
    fn add_watch(&mut self, dir: PathBuf) {
        let Some(watcher) = &self.watcher else {
            return;
        };
        if self.by_dir.contains_key(&dir) {
            return;
        }
        if let Some(wd) = watcher.add(&dir) {
            self.dirs.insert(wd, dir.clone());
            self.by_dir.insert(dir, wd);
        }
    }

    /// The name of `path` for the user: its path in the project's folder,
    /// or the full path outside it.
    fn name_of(&self, path: &Path) -> PathBuf {
        self.root
            .as_ref()
            .and_then(|root| path.strip_prefix(root).ok())
            .map_or_else(|| path.to_path_buf(), Path::to_path_buf)
    }

    /// Whether a folder made under the project's folder is watched, as
    /// [`folders`] chooses: not hidden, and not in `unused`.
    fn is_project_folder(&self, dir: &Path) -> bool {
        let Some(rel) = self.root.as_ref().and_then(|root| dir.strip_prefix(root).ok()) else {
            return false;
        };
        !rel.starts_with(UNUSED_DIR)
            && !rel.as_os_str().is_empty()
            && rel.components().all(|part| !part.as_os_str().as_encoded_bytes().starts_with(b"."))
    }

    /// Watch a new folder of the project and the folders in it. The watch
    /// is added before the folder is read, so that what arrives after the
    /// read has its event; what arrived before the watch is in the read, and
    /// each file there counts as a change.
    fn follow_new_folder(&mut self, dir: &Path, now: ScheduleTime) {
        self.add_watch(dir.to_path_buf());
        #[cfg(test)]
        if let Some(hook) = &mut self.before_listing {
            hook(dir);
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() && self.is_project_folder(&path) {
                self.follow_new_folder(&path, now);
            } else if kind.is_file() && self.counts(&path) {
                self.pending.insert(path);
                self.last = now;
            }
        }
    }

    /// Stop the watches of `dir` and of the folders under it: the folder
    /// was moved away. Its new place, when it is in the project, is
    /// followed as a new folder.
    fn drop_watches_under(&mut self, dir: &Path) {
        let gone: Vec<PathBuf> = self.by_dir.keys().filter(|d| d.starts_with(dir)).cloned().collect();
        for dir in gone {
            self.remove_watch(&dir);
        }
    }

    /// Stop the watch of the folder `dir`.
    fn remove_watch(&mut self, dir: &Path) {
        if let Some(wd) = self.by_dir.remove(dir) {
            self.dirs.remove(&wd);
            if let Some(watcher) = &self.watcher {
                watcher.remove(wd);
            }
        }
    }

    /// Follow the files that `project` reads: watch the folder of each one
    /// that no folder of the project holds, and stop the watches of the
    /// folders that hold none of them any more. A project in one file is
    /// not watched.
    fn follow_reads(&mut self, project: &Project) {
        if self.root.is_some() && self.read.follow(project) {
            self.watch_reads();
        }
    }

    /// Watch the folders of the files of `read` that no folder of the
    /// project holds, and no others, and note paw's own writes to them.
    fn watch_reads(&mut self) {
        let Some(root) = self.root.clone() else {
            return;
        };
        let dirs: BTreeSet<PathBuf> = self
            .read
            .iter()
            .filter_map(|file| file.parent())
            .filter(|dir| *dir != root && !self.is_project_folder(dir))
            .map(Path::to_path_buf)
            .collect();
        let gone: Vec<PathBuf> = self.read_dirs.difference(&dirs).cloned().collect();
        for dir in gone {
            self.remove_watch(&dir);
        }
        for dir in &dirs {
            self.add_watch(dir.clone());
        }
        self.read_dirs = dirs;
        let outside = self.read.iter().filter(|file| !file.starts_with(&root)).cloned().collect();
        self.own.watch(Some(root), outside);
    }

    /// Watch again each folder of `read_dirs` that lost its watch, because
    /// it was removed, once it is there again: looked for every
    /// [`LOOK_AGAIN`]. What it holds then counts as changed, as in
    /// [`Self::follow_new_folder`].
    fn watch_returned_read_dirs(&mut self, now: ScheduleTime) {
        if now < self.looked + LOOK_AGAIN {
            return;
        }
        self.looked = now;
        let lost: Vec<PathBuf> = self.read_dirs.iter().filter(|dir| !self.by_dir.contains_key(*dir)).cloned().collect();
        for dir in lost {
            self.add_watch(dir.clone());
            if !self.by_dir.contains_key(&dir) {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            for path in entries.flatten().map(|entry| entry.path()) {
                if self.counts(&path) {
                    self.pending.insert(path);
                    self.last = now;
                }
            }
        }
    }

    /// Forget the watch `wd`: the kernel ended it, because its folder was
    /// removed. A folder made again at that path gets a new watch.
    fn forget_watch(&mut self, wd: i32) {
        if let Some(dir) = self.dirs.remove(&wd)
            && self.by_dir.get(&dir) == Some(&wd)
        {
            self.by_dir.remove(&dir);
        }
    }

    /// Whether a change of `path` concerns the project: a file that it
    /// reads, or a file in its folder that paw writes or a sound file in
    /// `media`.
    fn counts(&self, path: &Path) -> bool {
        if self.read.access(path).is_some() {
            return true;
        }
        let Some(root) = &self.root else {
            return false;
        };
        let Ok(rel) = path.strip_prefix(root) else {
            return false;
        };
        // The files paw writes and the sound files: not an editor's swap
        // file or backup beside them.
        let name = rel
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        !rel.starts_with(UNUSED_DIR) && !name.starts_with('.') && (is_written_kind(rel) || rel.starts_with(MEDIA_DIR))
    }

    /// Whether paw only reads the file at `path`: a file of the project's
    /// clips that paw does not write, or a file in `media` that no clip
    /// uses and that is not of a kind that paw writes.
    fn is_only_read(&self, path: &Path) -> bool {
        match self.read.access(path) {
            Some(access) => access == Access::Read,
            None => !is_written_kind(path),
        }
    }

    /// Read what happened by `now`, and the files changed outside paw
    /// once a burst of changes has settled and `may_ask` is true. The
    /// changes that settle while `may_ask` is false are held until it is
    /// true again. A change of a path that `remade` takes is not reported:
    /// paw makes that file again.
    pub(super) fn poll(&mut self, now: ScheduleTime, may_ask: bool, remade: impl Fn(&Path) -> bool) -> Polled {
        let read = self.read_events(now);
        self.watch_returned_read_dirs(now);
        self.reserved.retain(|(_, at)| now < *at + RESERVED);
        self.settle(now, remade);
        let mut polled = Polled { read, ..Polled::default() };
        if !may_ask {
            return polled;
        }
        for path in std::mem::take(&mut self.held) {
            if self.is_only_read(&path) {
                polled.read_again.push(path);
            } else if self.changed.insert(path.clone()) {
                polled.asked.push(path);
            }
        }
        polled
    }

    /// Take in the events of the watch: gives true when it had some.
    fn read_events(&mut self, now: ScheduleTime) -> bool {
        let Some(watcher) = self.watcher.as_ref() else {
            return false;
        };
        let changes = watcher.read();
        let read = !changes.is_empty();
        let mut new_folders = Vec::new();
        let mut moved_away = Vec::new();
        let mut ended = Vec::new();
        for Change { wd, name, kind } in changes {
            if kind == ChangeKind::Ended {
                ended.push(wd);
                continue;
            }
            // An overflow (watch -1) and a watch we dropped match no folder.
            let Some(dir) = self.dirs.get(&wd) else {
                continue;
            };
            let path = dir.join(name);
            match kind {
                ChangeKind::FolderArrived if self.is_project_folder(&path) => new_folders.push(path),
                ChangeKind::FolderLeft => moved_away.push(path),
                ChangeKind::File if self.counts(&path) => {
                    self.pending.insert(path);
                    self.last = now;
                }
                ChangeKind::FolderArrived | ChangeKind::File | ChangeKind::OtherFolder | ChangeKind::Ended => {}
            }
        }
        for wd in ended {
            self.forget_watch(wd);
        }
        for folder in moved_away {
            self.drop_watches_under(&folder);
        }
        for folder in new_folders {
            self.follow_new_folder(&folder, now);
        }
        read
    }

    /// Once a burst of changes has settled by `now`, hold each change that
    /// is not paw's own.
    fn settle(&mut self, now: ScheduleTime, remade: impl Fn(&Path) -> bool) {
        if self.next_due().is_none_or(|due| now < due) {
            return;
        }
        for path in std::mem::take(&mut self.pending) {
            if !self.own.is_own(&path) && !remade(&path) {
                self.held.insert(path);
            }
        }
    }
}

/// What a poll of the watch found.
#[derive(Default)]
pub(super) struct Polled {
    /// The descriptor had something: the news that wakes the loop.
    read: bool,
    /// Files that paw writes, changed outside paw: the user chooses the
    /// version that stays.
    asked: Vec<PathBuf>,
    /// Files that paw only reads, changed outside paw: read again.
    read_again: Vec<PathBuf>,
}

/// Whether `path` is of a kind of file that paw writes into a project:
/// the project file, the files of parts and clips, the part graph of each
/// part (`devices.chain`), and plugin states.
fn is_written_kind(path: &Path) -> bool {
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    matches!(ext.as_str(), "json" | "toml" | folder::CLIP_EXT | folder::STATE_EXT) || path.file_name().is_some_and(|n| n == CHAIN_FILE)
}

/// Every folder under `root`, but `unused` and hidden ones.
fn folders(root: &Path, out: &mut BTreeSet<PathBuf>) {
    out.insert(root.to_path_buf());
    let Ok(entries) = std::fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || (name == UNUSED_DIR && root.join(PROJECT_FILE).exists()) {
            continue;
        }
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            folders(&entry.path(), out);
        }
    }
}

/// The same parts of `old` where `new` has them unchanged, so that the
/// engine keeps what it runs for them (a plugin keeps its state).
fn keep_same(old: &Project, new: &mut Project) {
    let same = |a: &dyn erased::Json, b: &dyn erased::Json| a.json() == b.json();
    let old_parts: HashMap<u64, &Arc<Part>> = old.all_parts().map(|t| (t.id(), t)).collect();
    for part in new
        .parts
        .iter_mut()
        .chain(std::iter::once(&mut new.master))
    {
        let Some(was) = old_parts.get(&part.id()) else {
            continue;
        };
        if same(&***was, &**part) {
            *part = Arc::clone(was);
            continue;
        }
        let t = Arc::make_mut(part);
        for d in t.devices_in_place_mut() {
            if let Some(o) = was.devices().iter().find(|o| o.id == d.id)
                && same(&**o, &**d)
            {
                *d = Arc::clone(o);
            }
        }
        for c in &mut t.clips {
            if let Some(o) = was.clips.iter().find(|o| o.id == c.id)
                && same(&**o, &**c)
            {
                *c = Arc::clone(o);
            }
        }
        for l in t.curve_lanes_mut() {
            if let Some(o) = was.curve_lanes().find(|o| o.id == l.id)
                && same(&**o, &**l)
            {
                *l = Arc::clone(o);
            }
        }
    }
}

mod erased {
    pub(super) trait Json {
        fn json(&self) -> serde_json::Value;
    }
    impl<T: serde::Serialize> Json for T {
        fn json(&self) -> serde_json::Value {
            serde_json::to_value(self).unwrap_or_default()
        }
    }
}

impl super::Session {
    /// Watch the open project's files: called when it is opened or saved.
    pub(super) fn watch_project_files(&mut self) {
        let root = self
            .opened.path
            .as_ref()
            .filter(|p| p.file_name().is_some_and(|n| n == PROJECT_FILE))
            .and_then(|p| p.parent())
            .map(Path::to_path_buf);
        let mut dirs = BTreeSet::new();
        if let Some(root) = &root {
            folders(root, &mut dirs);
        }
        let watch = &mut self.files_watch;
        if watch.root != root {
            watch.pending.clear();
            watch.reserved.clear();
        }
        watch.root = root;
        watch.held.clear();
        watch.changed.clear();
        watch.read_again.clear();
        watch.set_dirs(dirs);
        watch.read = ReadFiles::default();
        watch.read_dirs.clear();
        if watch.root.is_none() {
            watch.own.watch(None, BTreeSet::new());
            return;
        }
        watch.read.follow(&self.doc.project);
        watch.watch_reads();
    }

    /// Look for changes made outside paw: called from `idle`. Gives true
    /// when the watch read a change: the news that wakes the loop.
    pub(super) fn poll_file_changes(&mut self) -> bool {
        let may_ask = !self.play.playing && self.rec.take.is_none() && self.rec.closing.is_empty();
        let project = &self.doc.project;
        self.files_watch.follow_reads(project);
        let derived = std::cell::OnceCell::new();
        let remade = |path: &Path| derived.get_or_init(|| super::media::derived_files(project)).contains(path);
        let Polled { read, asked, read_again } = self.files_watch.poll(self.clock.now, may_ask, remade);
        if !asked.is_empty() || !read_again.is_empty() {
            self.files_there.forget();
        }
        if !read_again.is_empty() {
            self.read_files_again(read_again);
        }
        if !asked.is_empty() {
            let paths = asked.iter().map(|p| self.files_watch.name_of(p)).collect();
            self.doc.emit(E::FilesChanged(FilesChanged { paths }));
        }
        read
    }

    /// Read again the files that paw only reads, changed outside paw, and
    /// say so: the clips that play them play the new files, and the media
    /// table learns their new bytes.
    fn read_files_again(&mut self, paths: Vec<PathBuf>) {
        let names: Vec<String> = paths.iter().map(|p| self.files_watch.name_of(p).display().to_string()).collect();
        self.doc.warnings.push(format!("{} changed outside paw: read again", super::media::listed(names.into_iter())));
        self.doc.emit(E::changed());
        self.play_new_files(&paths);
        self.files_watch.read_again.extend(paths.iter().cloned());
        let changed = self.sounds.sources.check(paths.iter().map(PathBuf::as_path));
        self.tell_changed(changed);
    }

    /// A path in the media folder for a new file named from `name`, which
    /// stays paw's until a render to it starts or for [`RESERVED`]. `name`
    /// is a file's name, not a path.
    pub(crate) fn media_new_path(&mut self, name: &str) -> Result<PathBuf> {
        let plain = !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\']);
        if !plain {
            bail!("a new media file needs a file name, not \"{name}\": no folder, no `/` or `\\`, not `.` or `..`");
        }
        let dir = self.media_dir();
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        let file = self.files_watch.own.new_file(&dir, name);
        let path = file.path().to_path_buf();
        let reserved = &mut self.files_watch.reserved;
        if reserved.len() >= RESERVED_MAX {
            drop(reserved.remove(0));
        }
        reserved.push((file, self.clock.now));
        Ok(path)
    }

    /// A render to `path` starts: it holds its own claim, so the path that
    /// `media_new_path` gave out for it is not kept any more.
    pub(super) fn render_takes(&mut self, path: &Path) {
        self.files_watch.reserved.retain(|(file, _)| file.path() != path);
    }

    /// The notes of what paw writes into the project's folder, for a writer
    /// that the session does not own.
    pub(crate) fn own_writes(&self) -> OwnWrites {
        self.files_watch.own.clone()
    }

    /// The files changed outside paw that are not acted on yet: paths in
    /// the folder, or full paths outside it.
    pub(crate) fn changed_files(&self) -> Vec<PathBuf> {
        self.files_watch.changed.iter().map(|p| self.files_watch.name_of(p)).collect()
    }

    /// Keep the project as paw has it, whatever changed on the disk: the
    /// next save writes it over those files.
    pub(crate) fn keep_changed_files(&mut self) {
        self.files_watch.changed.clear();
    }

    /// Read the project's folder again, as one undo step: what changed on
    /// the disk replaces what paw has. The parts that did not change stay
    /// as they are, so their plugins keep running.
    pub(crate) fn project_reload(&mut self) -> Result<()> {
        let Some(file) = self
            .opened.path
            .clone()
            .filter(|p| p.file_name().is_some_and(|n| n == PROJECT_FILE))
        else {
            bail!("only a project kept in a folder is read again");
        };
        let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let read = folder::read(&self.places.home, &dir)?;
        let project = self
            .in_place(read.project)
            .with_context(|| format!("{} cannot be loaded", dir.display()))?;
        if let Ok(transport) = serde_json::from_value::<super::Transport>(read.transport) {
            let keep = self.transport.clone();
            self.transport = super::Transport {
                recording: keep.recording,
                count_in: keep.count_in,
                pre_roll: keep.pre_roll,
                pre_roll_seconds: keep.pre_roll_seconds,
                click_level: keep.click_level,
                click_accent: keep.click_accent,
                click_output: keep.click_output,
                ..transport
            };
            self.send_transport();
        }
        self.doc.edit(|p| {
            *p = project;
            Ok(())
        })?;
        self.files_watch.held.clear();
        self.files_watch.changed.clear();
        self.checkpoint();
        // What is on the disk now is what paw has: saved.
        self.doc.undo.history.mark_saved(false);
        Ok(())
    }

    /// Make `project`, which came from outside the open project (its
    /// folder, or a whole project as Lua gives it), ready to take its
    /// place in one edit: checked, its media found from the project's
    /// path, and each part that did not change shared with the open
    /// project, so that the engine keeps what it runs for that part.
    pub(super) fn in_place(&mut self, mut project: Project) -> Result<Project> {
        project.validate()?;
        if let Some(file) = self.opened.path.clone() {
            self.find_media(&mut project, &file);
        }
        project.refresh_tempo();
        keep_same(&self.doc.project, &mut project);
        self.doc.next_id = self.doc.next_id.max(project.max_id() + 1);
        Ok(project)
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::{BackendChoice, BackendOptions};

    use super::*;
    use crate::session::document::PartOpts;
    use crate::session::{ClipOpts, RenderOpts, Session};

    const LATER: Duration = Duration::from_secs(1);

    /// A watch of the folder `root` and of its `media` folder.
    fn watch(root: &Path) -> FileWatch {
        std::fs::create_dir_all(root.join("media")).unwrap();
        let mut watch = FileWatch { root: Some(root.to_path_buf()), ..FileWatch::default() };
        watch.set_dirs(BTreeSet::from([root.to_path_buf(), root.join("media")]));
        watch
    }

    fn reported(watch: &mut FileWatch, now: ScheduleTime, may_ask: bool) -> Vec<PathBuf> {
        let polled = watch.poll(now, may_ask, |_| false);
        polled.asked.into_iter().chain(polled.read_again).collect()
    }

    #[test]
    fn a_change_from_outside_while_paw_may_not_ask_is_reported_once_when_it_may() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let file = dir.path().join("project.toml");
        std::fs::write(&file, "name = 'changed'").unwrap();
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO, false), Vec::<PathBuf>::new());
        let settled = ScheduleTime::ZERO + LATER;
        assert_eq!(reported(&mut watch, settled, false), Vec::<PathBuf>::new(), "held while a take records");
        assert_eq!(reported(&mut watch, settled, true), vec![file], "reported when the transport stops");
        assert_eq!(reported(&mut watch, settled + LATER, true), Vec::<PathBuf>::new(), "once");
    }

    #[test]
    fn a_file_that_paw_writes_over_a_time_is_not_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let take = watch.own.new_wav(&dir.path().join("media"), "Mic-take1");
        std::fs::write(take.path(), b"RIFF half").unwrap();
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO, true), Vec::<PathBuf>::new());
        let settled = ScheduleTime::ZERO + LATER;
        assert_eq!(reported(&mut watch, settled, true), Vec::<PathBuf>::new(), "a settle in the take");
        std::fs::write(take.path(), b"RIFF half and the rest").unwrap();
        drop(take);
        assert_eq!(reported(&mut watch, settled, true), Vec::<PathBuf>::new());
        assert_eq!(reported(&mut watch, settled + LATER, true), Vec::<PathBuf>::new(), "the end of the take");
    }

    /// A watch of the folder `root` alone, before it has a `media` folder.
    fn watch_without_media(root: &Path) -> FileWatch {
        let mut watch = FileWatch { root: Some(root.to_path_buf()), ..FileWatch::default() };
        watch.set_dirs(BTreeSet::from([root.to_path_buf()]));
        watch
    }

    #[test]
    fn a_file_from_outside_in_a_new_media_folder_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch_without_media(dir.path());
        let media = dir.path().join("media");
        std::fs::create_dir(&media).unwrap();
        let early = media.join("early.wav");
        std::fs::write(&early, b"RIFF before the watch").unwrap();
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO, true), Vec::<PathBuf>::new());
        let late = media.join("late.wav");
        std::fs::write(&late, b"RIFF after the watch").unwrap();
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO + LATER, true), Vec::<PathBuf>::new());
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO + LATER + LATER, true), vec![early, late], "after the settle");
    }

    #[test]
    fn a_take_into_a_new_media_folder_is_not_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch_without_media(dir.path());
        let media = dir.path().join("media");
        std::fs::create_dir(&media).unwrap();
        let take = watch.own.new_wav(&media, "Mic-take1");
        std::fs::write(take.path(), b"RIFF half").unwrap();
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO, true), Vec::<PathBuf>::new());
        std::fs::write(take.path(), b"RIFF half and the rest").unwrap();
        drop(take);
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO + LATER, true), Vec::<PathBuf>::new());
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO + LATER + LATER, true), Vec::<PathBuf>::new(), "after the settle");
    }

    #[test]
    fn a_new_hidden_folder_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch_without_media(dir.path());
        let hidden = dir.path().join(".git");
        std::fs::create_dir(&hidden).unwrap();
        std::fs::write(hidden.join("index.json"), b"{}").unwrap();
        reported(&mut watch, ScheduleTime::ZERO, true);
        std::fs::write(hidden.join("other.json"), b"{}").unwrap();
        reported(&mut watch, ScheduleTime::ZERO + LATER, true);
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO + LATER + LATER, true), Vec::<PathBuf>::new());
    }

    #[test]
    fn a_change_of_a_file_that_paw_makes_again_is_not_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let derived = dir.path().join("media").join("video-3f9a.flac");
        std::fs::write(&derived, b"fLaC").unwrap();
        watch.poll(ScheduleTime::ZERO, true, |path| path == derived);
        let polled = watch.poll(ScheduleTime::ZERO + LATER, true, |path| path == derived);
        assert!(polled.asked.is_empty() && polled.read_again.is_empty());
    }

    #[test]
    fn a_file_from_outside_in_a_media_folder_made_again_is_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let media = dir.path().join("media");
        let mut now = ScheduleTime::ZERO;
        for round in ["in one read", "in two reads"] {
            std::fs::remove_dir(&media).unwrap();
            if round == "in two reads" {
                reported(&mut watch, now, true);
            }
            std::fs::create_dir(&media).unwrap();
            reported(&mut watch, now, true);
            let file = media.join(format!("{}.wav", round.replace(' ', "-")));
            std::fs::write(&file, b"RIFF").unwrap();
            reported(&mut watch, now, true);
            now = now + LATER;
            assert_eq!(reported(&mut watch, now, true), vec![file.clone()], "{round}");
            std::fs::remove_file(&file).unwrap();
            reported(&mut watch, now, true);
            now = now + LATER;
            reported(&mut watch, now, true);
            watch.changed.clear();
        }
    }

    #[test]
    fn a_folder_renamed_in_the_project_is_watched_at_its_new_name() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let (old, new) = (dir.path().join("media/drums"), dir.path().join("media/loops"));
        std::fs::create_dir(&old).unwrap();
        reported(&mut watch, ScheduleTime::ZERO, true);
        std::fs::rename(&old, &new).unwrap();
        reported(&mut watch, ScheduleTime::ZERO, true);
        assert!(!watch.by_dir.contains_key(&old), "the old name is not watched");
        let file = new.join("kick.wav");
        std::fs::write(&file, b"RIFF").unwrap();
        reported(&mut watch, ScheduleTime::ZERO, true);
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO + LATER, true), vec![file]);
    }

    #[test]
    fn the_files_in_the_folders_of_a_new_folder_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let deep = dir.path().join("media/a/b");
        std::fs::create_dir_all(&deep).unwrap();
        std::fs::write(deep.join("early.wav"), b"RIFF").unwrap();
        reported(&mut watch, ScheduleTime::ZERO, true);
        assert!(watch.by_dir.contains_key(&deep), "the folder in the new folder is watched");
        let late = deep.join("late.wav");
        std::fs::write(&late, b"RIFF").unwrap();
        reported(&mut watch, ScheduleTime::ZERO, true);
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO + LATER, true), vec![deep.join("early.wav"), late]);
    }

    #[test]
    fn a_folder_made_between_the_watch_of_a_new_folder_and_its_listing_is_followed() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch_without_media(dir.path());
        let media = dir.path().join("media");
        let (late, file) = (media.join("late"), media.join("late/kick.wav"));
        let made = file.clone();
        watch.before_listing = Some(Box::new(move |folder: &Path| {
            if folder.ends_with("media") && !made.exists() {
                std::fs::create_dir(made.parent().unwrap()).unwrap();
                std::fs::write(&made, b"RIFF").unwrap();
            }
        }));
        std::fs::create_dir(&media).unwrap();
        reported(&mut watch, ScheduleTime::ZERO, true);
        assert!(watch.by_dir.contains_key(&late), "the folder made in the gap is watched");
        let after = late.join("snare.wav");
        std::fs::write(&after, b"RIFF").unwrap();
        reported(&mut watch, ScheduleTime::ZERO, true);
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO + LATER, true), vec![file, after]);
    }

    #[test]
    fn a_new_unused_folder_is_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let unused = dir.path().join("unused");
        std::fs::create_dir(&unused).unwrap();
        std::fs::write(unused.join("Mic-take1.wav"), b"RIFF").unwrap();
        reported(&mut watch, ScheduleTime::ZERO, true);
        assert!(!watch.by_dir.contains_key(&unused));
        assert_eq!(reported(&mut watch, ScheduleTime::ZERO + LATER, true), Vec::<PathBuf>::new());
    }

    /// A session on the null backend with its data and cache folders under
    /// `home`.
    fn session(home: &Path) -> Session {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        let mut session = Session::new(&backend, Registry::with_builtins()).unwrap();
        session.places.dirs.data = Some(home.join("data"));
        session.places.dirs.cache = Some(home.join("cache"));
        session
    }

    fn tone(path: &Path) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        let mut w = paw_engine::wav::Writer::create(path, 48_000, paw_engine::wav::WavFormat::Int16).unwrap();
        for i in 0..4800 {
            let s = 0.5 * (i as f32 * 0.05).sin();
            w.write(s).unwrap();
            w.write(s).unwrap();
        }
        w.finish().unwrap();
    }

    /// The changes from outside paw that the session sees once the watch
    /// settles: the files it asks about, then those it read again.
    fn settled(session: &mut Session) -> Vec<PathBuf> {
        let now = session.clock.now;
        session.poll_file_changes();
        session.set_now(now + LATER);
        session.poll_file_changes();
        let read_again: Vec<PathBuf> = session
            .doc
            .warnings
            .drain(..)
            .filter_map(|w| w.strip_suffix(" changed outside paw: read again").map(PathBuf::from))
            .collect();
        session.changed_files().into_iter().chain(read_again).collect()
    }

    /// A session with an audio clip of `file`, saved as the folder
    /// `home/song` with its `media` folder there and watched.
    fn saved_with(home: &Path, file: &Path) -> (Session, PathBuf) {
        let mut session = session(home);
        tone(file);
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        session.clip_add(part, ClipOpts { file: Some(file.to_path_buf()), ..ClipOpts::default() }).unwrap();
        let folder = home.join("song");
        std::fs::create_dir_all(folder.join("media")).unwrap();
        session.project_save(Some(&folder)).unwrap();
        assert_eq!(settled(&mut session), Vec::<PathBuf>::new(), "the save is paw's");
        (session, folder)
    }

    #[test]
    fn a_sound_file_of_a_clip_outside_media_is_read_again_and_a_file_that_paw_writes_is_asked_about() {
        let home = tempfile::tempdir().unwrap();
        let kick = home.path().join("song/stems/kick.wav");
        let (mut session, folder) = saved_with(home.path(), &kick);
        std::fs::write(&kick, b"RIFF edited in another program").unwrap();
        std::fs::write(folder.join(PROJECT_FILE), "name = 'changed outside'").unwrap();
        assert_eq!(settled(&mut session), [PROJECT_FILE, "stems/kick.wav"].map(PathBuf::from));
    }

    #[test]
    fn a_folder_outside_the_project_that_is_removed_and_made_again_is_watched_again() {
        let home = tempfile::tempdir().unwrap();
        let kick = home.path().join("elsewhere/kick.wav");
        let (mut session, _) = saved_with(home.path(), &kick);
        std::fs::remove_dir_all(kick.parent().unwrap()).unwrap();
        settled(&mut session);
        tone(&kick);
        settled(&mut session);
        std::fs::write(&kick, b"RIFF edited in another program").unwrap();
        assert_eq!(settled(&mut session), vec![kick]);
    }

    #[test]
    fn a_part_held_from_a_file_plays_the_file_read_again() {
        let home = tempfile::tempdir().unwrap();
        let mut session = session(home.path());
        let file = home.path().join("held.wav");
        tone(&file);
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        session.engine.mirror.map.held_files.insert(part, file.clone());
        session.doc.dirty = true;
        session.flush();
        let seconds = |session: &Session| session.sounds.audio.playing(&file, 48_000).map(|data| data.whole_seconds());
        let before = seconds(&session);
        assert!(before.is_some(), "the held part plays the file");
        let mut longer = paw_engine::wav::Writer::create(&file, 48_000, paw_engine::wav::WavFormat::Int16).unwrap();
        for _ in 0..9600 {
            longer.write(0.25).unwrap();
            longer.write(0.25).unwrap();
        }
        longer.finish().unwrap();
        session.read_files_again(vec![file.clone()]);
        session.flush();
        let after = seconds(&session);
        assert!(after.is_some() && after != before, "the part is built again from the new file: {before:?}, then {after:?}");
    }

    #[test]
    fn a_change_that_a_query_learns_is_told_by_the_next_poll_of_the_hashes() {
        let home = tempfile::tempdir().unwrap();
        let kick = home.path().join("song/stems/kick.wav");
        let (mut session, _) = saved_with(home.path(), &kick);
        session.sounds.audio.load(&kick).unwrap();
        std::fs::write(&kick, b"RIFF edited in another program").unwrap();
        session.sounds.sources.check([kick.as_path()]);
        session.sounds.sources.finish_later();
        session.doc.warnings.clear();
        session.project_files().unwrap();
        assert_eq!(session.doc.warnings, Vec::<String>::new(), "the query tells nothing");
        assert!(session.sounds.audio.on_disk(&kick).is_some(), "and forgets nothing");
        assert!(session.poll_hashes(), "the hashes have news");
        let said = session.doc.warnings.join(" | ");
        assert!(said.contains("kick.wav changed since the project was saved"), "{said}");
        assert!(session.sounds.audio.on_disk(&kick).is_none(), "the clips play the new file");
    }

    #[test]
    fn the_watch_follows_a_relink_and_its_undo_without_a_save() {
        let home = tempfile::tempdir().unwrap();
        let kick = home.path().join("song/stems/kick.wav");
        let (mut session, _) = saved_with(home.path(), &kick);
        let elsewhere = home.path().join("elsewhere/kick.wav");
        std::fs::create_dir_all(elsewhere.parent().unwrap()).unwrap();
        std::fs::copy(&kick, &elsewhere).unwrap();
        session.media_relink(&kick, &elsewhere, false).unwrap();
        assert_eq!(settled(&mut session), Vec::<PathBuf>::new(), "the relink changes no file");
        std::fs::write(&elsewhere, b"RIFF edited in another program").unwrap();
        std::fs::write(&kick, b"RIFF edited, but no clip plays it now").unwrap();
        assert_eq!(settled(&mut session), vec![elsewhere.clone()], "the file the clip plays now");
        assert!(session.undo(), "the relink is undone");
        std::fs::write(&elsewhere, b"RIFF edited again, but no clip plays it now").unwrap();
        std::fs::write(&kick, b"RIFF edited again").unwrap();
        assert_eq!(settled(&mut session), vec![PathBuf::from("stems/kick.wav")], "the file of the undo");
    }

    #[test]
    fn the_recordings_that_a_save_moves_into_the_folder_are_paws() {
        let home = tempfile::tempdir().unwrap();
        let mut session = session(home.path());
        let recording = home.path().join("data/paw/recordings/Mic-take1.wav");
        tone(&recording);
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        session.clip_add(part, ClipOpts { file: Some(recording), ..ClipOpts::default() }).unwrap();
        session.project_save(Some(&home.path().join("song"))).unwrap();
        let moved = home.path().join("song/media/Mic-take1.wav");
        assert!(moved.is_file(), "the recording is in the folder");
        assert!(session.files_watch.own.is_own(&moved), "and is paw's");
    }

    #[test]
    fn the_copies_that_media_collect_makes_are_not_reported() {
        let home = tempfile::tempdir().unwrap();
        let (mut session, folder) = saved_with(home.path(), &home.path().join("elsewhere/drums.wav"));
        session.media_collect().unwrap();
        assert!(folder.join("media/drums.wav").is_file(), "the copy is in the folder");
        assert_eq!(settled(&mut session), Vec::<PathBuf>::new());
    }

    #[test]
    fn nothing_of_the_last_project_is_reported_for_the_next() {
        let home = tempfile::tempdir().unwrap();
        let (mut session, first) = saved_with(home.path(), &home.path().join("elsewhere/drums.wav"));
        std::fs::write(first.join(PROJECT_FILE), "name = 'changed outside'").unwrap();
        session.poll_file_changes();
        assert_eq!(session.files_watch.waiting(), 1, "a change waits for the settle");
        session.project_save(Some(&home.path().join("next"))).unwrap();
        assert_eq!(session.files_watch.waiting(), 0, "the change of the last project is dropped");
        assert_eq!(settled(&mut session), Vec::<PathBuf>::new());
        assert!(!session.files_watch.own.is_own(&first.join(PROJECT_FILE)), "the notes of the last project are gone");
    }

    #[test]
    fn a_new_media_path_needs_a_plain_name_and_stays_paws_for_a_time() {
        let home = tempfile::tempdir().unwrap();
        let mut session = session(home.path());
        for bad in ["", ".", "..", "../up.wav", "drums/kick.wav", "drums\\kick.wav", "/abs.wav"] {
            let err = session.media_new_path(bad).map(|_| ()).unwrap_err().to_string();
            assert!(err.contains("needs a file name"), "{bad:?}: {err}");
        }
        let first = session.media_new_path("bounce.wav").unwrap();
        assert_eq!(first.file_name().unwrap(), "bounce.wav");
        assert_ne!(session.media_new_path("bounce.wav").unwrap(), first, "a path given out is kept");
        session.set_now(session.clock.now + RESERVED + LATER);
        session.poll_file_changes();
        assert_eq!(session.media_new_path("bounce.wav").unwrap(), first, "and let go when no render took it");
    }

    #[test]
    fn the_paths_kept_for_new_media_files_are_bounded_and_end_with_the_project() {
        let home = tempfile::tempdir().unwrap();
        let (mut session, _) = saved_with(home.path(), &home.path().join("elsewhere/drums.wav"));
        let first = session.media_new_path("bounce.wav").unwrap();
        for _ in 0..RESERVED_MAX {
            session.media_new_path("bounce.wav").unwrap();
        }
        assert_eq!(session.files_watch.reserved.len(), RESERVED_MAX);
        assert_eq!(session.media_new_path("bounce.wav").unwrap(), first, "the oldest is let go");
        session.project_save(Some(&home.path().join("other"))).unwrap();
        assert!(session.files_watch.reserved.is_empty(), "a project in another folder keeps none");
    }

    #[test]
    fn a_checkpoint_written_and_deleted_is_not_reported() {
        let home = tempfile::tempdir().unwrap();
        let (mut session, _) = saved_with(home.path(), &home.path().join("elsewhere/drums.wav"));
        let written = session.checkpoint_write("verse", None).unwrap();
        let file = PathBuf::from(written["file"].as_str().unwrap());
        assert!(file.is_file(), "the checkpoint is in the folder");
        assert_eq!(settled(&mut session), Vec::<PathBuf>::new(), "written");
        session.checkpoint_delete(&file.file_name().unwrap().to_string_lossy()).unwrap();
        assert_eq!(settled(&mut session), Vec::<PathBuf>::new(), "deleted");
    }

    #[test]
    fn a_file_rendered_into_the_folder_is_not_reported() {
        let home = tempfile::tempdir().unwrap();
        let (mut session, folder) = saved_with(home.path(), &home.path().join("elsewhere/drums.wav"));
        let bounce = folder.join("media/bounce.wav");
        session.render(&bounce, &RenderOpts { end: Some(1.0), ..RenderOpts::default() }).unwrap();
        assert!(bounce.is_file(), "the render is in the folder");
        assert_eq!(settled(&mut session), Vec::<PathBuf>::new());
    }
}
