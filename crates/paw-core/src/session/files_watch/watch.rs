//! The watch of the folders of the open project: what is watched, the
//! changes that wait for the settle, and the files that paw keeps for a
//! time. It knows no session: the glue in `session/files_watch.rs` gives
//! it the project, the time and the folder.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};

use super::own::{OwnFile, OwnWrites};
use super::reads::{Access, ReadFiles};
use super::watcher::Watcher;
use super::{Change, ChangeKind};
use crate::clock::ScheduleTime;
use crate::doorbell::Doorbell;
use crate::model::Project;
use crate::session::folder::{self, CHAIN_FILE, MEDIA_DIR, PROJECT_FILE, UNUSED_DIR};

/// Changes that come closer together than this are one burst.
const SETTLE: Duration = Duration::from_millis(300);

/// How long a path that `media_new_path` gave out stays paw's when no
/// render takes it: a render can wait in the queue behind another.
const RESERVED: Duration = Duration::from_secs(600);

/// How often a folder of files that the project reads, which was removed,
/// is looked for again: nothing in it tells when it comes back.
const LOOK_AGAIN: Duration = Duration::from_millis(500);

/// The most paths that [`FileWatch::reserve`] keeps at once: a new
/// one lets go of the oldest.
const RESERVED_MAX: usize = 64;

/// What a test runs between the watch of a new folder and its listing.
#[cfg(test)]
type BeforeListing = Box<dyn FnMut(&Path)>;

pub(in crate::session) struct FileWatch {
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
    own: OwnWrites,
    pending: BTreeSet<PathBuf>,
    /// When the last of `pending` changed, on the schedule clock.
    last: ScheduleTime,
    /// Files changed outside paw while paw may not ask: reported later.
    held: BTreeSet<PathBuf>,
    /// Files changed outside paw that are not acted on yet.
    changed: BTreeSet<PathBuf>,
    /// Files that paw only reads, read again after a change outside paw,
    /// until the media table learns their new bytes: they are not told of
    /// twice.
    read_again: HashSet<PathBuf>,
    /// When the folders of `read_dirs` that were removed were last looked
    /// for.
    looked: ScheduleTime,
    /// New files that [`Self::reserve`] gave out, until a
    /// render takes them or [`RESERVED`] after.
    reserved: Vec<(OwnFile, ScheduleTime)>,
    /// Runs in [`Self::follow_new_folder`] between the watch of a folder
    /// and its listing: a test makes a folder there.
    #[cfg(test)]
    before_listing: Option<BeforeListing>,
    /// Wakes the loop when the descriptor can be read.
    doorbell: Doorbell,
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
    pub(in crate::session) fn next_due(&self) -> Option<ScheduleTime> {
        (!self.pending.is_empty()).then(|| self.last + SETTLE)
    }

    /// How many changed files wait for the settle.
    pub(in crate::session) fn waiting(&self) -> usize {
        self.pending.len()
    }

    /// Ring `doorbell` when the watch has events to read.
    pub(in crate::session) fn set_doorbell(&mut self, doorbell: Doorbell) {
        self.doorbell = doorbell;
    }

    /// The notes of what paw writes into the watched folders.
    pub(in crate::session) fn own(&self) -> &OwnWrites {
        &self.own
    }

    /// Watch the project kept in the folder `root`, or nothing when it is
    /// None, and the files outside it that `project` reads. Each change
    /// that waits is dropped, and the paths kept for new files too when
    /// the folder is another one.
    pub(super) fn watch(&mut self, root: Option<PathBuf>, project: &Project) {
        self.changed.clear();
        self.watch_again(root, project);
    }

    /// [`Self::watch`], but the files changed outside paw that are not
    /// acted on yet stay: called after paw wrote the folder itself.
    pub(super) fn watch_again(&mut self, root: Option<PathBuf>, project: &Project) {
        let mut dirs = BTreeSet::new();
        if let Some(root) = &root {
            folders(root, &mut dirs);
        }
        if self.root != root {
            self.pending.clear();
            self.reserved.clear();
        }
        self.root = root;
        self.held.clear();
        self.read_again.clear();
        self.set_dirs(dirs);
        self.read = ReadFiles::default();
        self.read_dirs.clear();
        if self.root.is_none() {
            self.own.watch(None, BTreeSet::new());
            return;
        }
        self.read.follow(project);
        self.watch_reads();
    }

    /// A path in `dir` for a new file named from `name`, which stays paw's
    /// until [`Self::release`] or for [`RESERVED`] after `now`. `name` is a
    /// file's name, not a path. The [`RESERVED_MAX`]-th path lets go of the
    /// oldest.
    pub(super) fn reserve(&mut self, dir: &Path, name: &str, now: ScheduleTime) -> Result<PathBuf> {
        let plain = !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\']);
        if !plain {
            bail!("a new media file needs a file name, not \"{name}\": no folder, no `/` or `\\`, not `.` or `..`");
        }
        std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
        let file = self.own.new_file(dir, name);
        let path = file.path().to_path_buf();
        if self.reserved.len() >= RESERVED_MAX {
            drop(self.reserved.remove(0));
        }
        self.reserved.push((file, now));
        Ok(path)
    }

    /// Let go of the path that [`Self::reserve`] gave out for `path`: a
    /// writer with its own claim took it.
    pub(super) fn release(&mut self, path: &Path) {
        self.reserved.retain(|(file, _)| file.path() != path);
    }

    /// The files changed outside paw that are not acted on yet, by their
    /// names for the user.
    pub(super) fn changed_names(&self) -> Vec<PathBuf> {
        self.changed.iter().map(|p| self.name_of(p)).collect()
    }

    /// Forget the files changed outside paw that are not acted on yet: what
    /// paw has stays.
    pub(super) fn keep_changed(&mut self) {
        self.changed.clear();
    }

    /// Forget each change that waits to be asked about: the folder was read
    /// again.
    pub(super) fn forget_changes(&mut self) {
        self.held.clear();
        self.changed.clear();
    }

    /// Note `paths`, read again after a change outside paw, so that the
    /// media table's news of their new bytes is not told a second time.
    pub(super) fn note_read_again(&mut self, paths: &[PathBuf]) {
        self.read_again.extend(paths.iter().cloned());
    }

    /// Whether `path` was read again after a change outside paw; the note
    /// is used up.
    pub(in crate::session) fn take_read_again(&mut self, path: &Path) -> bool {
        self.read_again.remove(path)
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
    pub(super) fn name_of(&self, path: &Path) -> PathBuf {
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
    pub(super) fn follow_reads(&mut self, project: &Project) {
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
    pub(super) read: bool,
    /// Files that paw writes, changed outside paw: the user chooses the
    /// version that stays.
    pub(super) asked: Vec<PathBuf>,
    /// Files that paw only reads, changed outside paw: read again.
    pub(super) read_again: Vec<PathBuf>,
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

#[cfg(test)]
mod tests {
    use super::*;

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
    fn a_new_path_needs_a_plain_name_and_stays_paws_for_a_time() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let media = dir.path().join("media");
        for bad in ["", ".", "..", "../up.wav", "drums/kick.wav", "drums\\kick.wav", "/abs.wav"] {
            let err = watch.reserve(&media, bad, ScheduleTime::ZERO).map(|_| ()).unwrap_err().to_string();
            assert!(err.contains("needs a file name"), "{bad:?}: {err}");
        }
        let first = watch.reserve(&media, "bounce.wav", ScheduleTime::ZERO).unwrap();
        assert_eq!(first, media.join("bounce.wav"));
        assert_ne!(watch.reserve(&media, "bounce.wav", ScheduleTime::ZERO).unwrap(), first, "a path given out is kept");
        let later = ScheduleTime::ZERO + RESERVED + LATER;
        reported(&mut watch, later, true);
        assert_eq!(watch.reserve(&media, "bounce.wav", later).unwrap(), first, "and let go when no writer took it");
    }

    #[test]
    fn a_released_path_is_given_out_again() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let media = dir.path().join("media");
        let first = watch.reserve(&media, "bounce.wav", ScheduleTime::ZERO).unwrap();
        watch.release(&first);
        assert_eq!(watch.reserve(&media, "bounce.wav", ScheduleTime::ZERO).unwrap(), first);
    }

    #[test]
    fn the_paths_kept_for_new_files_are_bounded_and_end_with_the_folder() {
        let dir = tempfile::tempdir().unwrap();
        let mut watch = watch(dir.path());
        let media = dir.path().join("media");
        let first = watch.reserve(&media, "bounce.wav", ScheduleTime::ZERO).unwrap();
        for _ in 0..RESERVED_MAX {
            watch.reserve(&media, "bounce.wav", ScheduleTime::ZERO).unwrap();
        }
        assert_eq!(watch.reserve(&media, "bounce.wav", ScheduleTime::ZERO).unwrap(), first, "the oldest is let go");
        let other = tempfile::tempdir().unwrap();
        watch.watch(Some(other.path().to_path_buf()), &Project::default());
        assert_eq!(watch.reserve(&media, "bounce.wav", ScheduleTime::ZERO).unwrap(), first, "a project in another folder keeps none");
    }

    /// What a row of [`no_write_of_paw_and_no_file_it_does_not_follow_is_reported`]
    /// does in the folder `root`: it gives each path that a poll reported.
    type Act = fn(&mut FileWatch, &Path) -> Vec<PathBuf>;

    /// A take that paw writes over a time into `media`, with a poll at each
    /// step and one after the settle.
    fn take_over_a_time(watch: &mut FileWatch, media: &Path) -> Vec<PathBuf> {
        let take = watch.own.new_wav(media, "Mic-take1");
        std::fs::write(take.path(), b"RIFF half").unwrap();
        let mut seen = reported(watch, ScheduleTime::ZERO, true);
        seen.extend(reported(watch, ScheduleTime::ZERO + LATER, true));
        std::fs::write(take.path(), b"RIFF half and the rest").unwrap();
        drop(take);
        seen.extend(reported(watch, ScheduleTime::ZERO + LATER, true));
        seen.extend(reported(watch, ScheduleTime::ZERO + LATER + LATER, true));
        seen
    }

    /// Each row writes in the watched folder what paw writes itself, or
    /// what paw does not follow: a poll at each step and after the settle
    /// reports nothing.
    #[test]
    fn no_write_of_paw_and_no_file_it_does_not_follow_is_reported() {
        let cases: [(&str, bool, Act); 5] = [
            ("a take that paw writes over a time", true, |watch, root| take_over_a_time(watch, &root.join("media"))),
            ("a take into a new media folder", false, |watch, root| {
                std::fs::create_dir(root.join("media")).unwrap();
                take_over_a_time(watch, &root.join("media"))
            }),
            ("a new hidden folder", false, |watch, root| {
                let hidden = root.join(".git");
                std::fs::create_dir(&hidden).unwrap();
                std::fs::write(hidden.join("index.json"), b"{}").unwrap();
                let mut seen = reported(watch, ScheduleTime::ZERO, true);
                std::fs::write(hidden.join("other.json"), b"{}").unwrap();
                seen.extend(reported(watch, ScheduleTime::ZERO + LATER, true));
                seen.extend(reported(watch, ScheduleTime::ZERO + LATER + LATER, true));
                seen
            }),
            ("a new unused folder", true, |watch, root| {
                let unused = root.join("unused");
                std::fs::create_dir(&unused).unwrap();
                std::fs::write(unused.join("Mic-take1.wav"), b"RIFF").unwrap();
                let mut seen = reported(watch, ScheduleTime::ZERO, true);
                assert!(!watch.by_dir.contains_key(&unused), "the unused folder is not watched");
                seen.extend(reported(watch, ScheduleTime::ZERO + LATER, true));
                seen
            }),
            ("a file that paw makes again", true, |watch, root| {
                let derived = root.join("media").join("video-3f9a.flac");
                std::fs::write(&derived, b"fLaC").unwrap();
                [ScheduleTime::ZERO, ScheduleTime::ZERO + LATER]
                    .into_iter()
                    .flat_map(|now| {
                        let polled = watch.poll(now, true, |path| path == derived);
                        polled.asked.into_iter().chain(polled.read_again).collect::<Vec<_>>()
                    })
                    .collect()
            }),
        ];
        for (what, with_media, act) in cases {
            let dir = tempfile::tempdir().unwrap();
            let mut watch = if with_media { watch(dir.path()) } else { watch_without_media(dir.path()) };
            assert_eq!(act(&mut watch, dir.path()), Vec::<PathBuf>::new(), "{what}");
        }
    }
}
