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
use std::collections::HashMap;
use std::ffi::OsString;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};

mod own;
mod reads;
mod watch;
#[cfg(feature = "native")]
#[path = "files_watch/inotify.rs"]
mod watcher;
#[cfg(not(feature = "native"))]
#[path = "files_watch/none.rs"]
mod watcher;
pub(crate) use own::{OwnFile, OwnWrites};
pub(super) use watch::FileWatch;
use watch::Polled;

use super::folder::{self, PROJECT_FILE};
use crate::model::{Project, Part};

/// A hash of a file's bytes, or of its absence.
pub(super) fn hash_of(bytes: Option<&[u8]>) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match bytes {
        Some(b) => b.hash(&mut h),
        None => 0xdead_u32.hash(&mut h),
    }
    h.finish()
}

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

/// The same parts of `old` where `new` has them unchanged, so that the
/// engine keeps what it runs for them (a plugin keeps its state). The JSON
/// of a part does not have the wires from other parts into it, so the graph
/// is compared too.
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
        if was.graph == part.graph && same(&***was, &**part) {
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
    /// Watch the open project's files: called when it is opened.
    pub(super) fn watch_project_files(&mut self) {
        let root = self.project_folder();
        self.files_watch.watch(root, &self.doc.project);
    }

    /// Watch the open project's files again after paw wrote its folder:
    /// the changes from outside that wait for the user stay.
    pub(super) fn watch_saved_project_files(&mut self) {
        let root = self.project_folder();
        self.files_watch.watch_again(root, &self.doc.project);
    }

    /// The folder of the open project, when it is kept in a folder.
    fn project_folder(&self) -> Option<PathBuf> {
        self.opened
            .path
            .as_ref()
            .filter(|p| p.file_name().is_some_and(|n| n == PROJECT_FILE))
            .and_then(|p| p.parent())
            .map(Path::to_path_buf)
    }

    /// Look for changes made outside paw: called from `idle`. Gives true
    /// when the watch read a change: the news that wakes the loop.
    pub(super) fn poll_file_changes(&mut self) -> bool {
        let may_ask = !self.play.playing && !self.rec.is_recording() && self.rec.closing() == 0;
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
        self.files_watch.note_read_again(&paths);
        let changed = self.sounds.sources.check(paths.iter().map(PathBuf::as_path));
        self.tell_changed(changed);
    }

    /// A path in the media folder for a new file named from `name`, which
    /// stays paw's until a render to it starts or for a time (see
    /// [`FileWatch::reserve`]). `name` is a file's name, not a path.
    pub(crate) fn media_new_path(&mut self, name: &str) -> Result<PathBuf> {
        let dir = self.media_dir();
        self.files_watch.reserve(&dir, name, self.clock.now)
    }

    /// A render to `path` starts: it holds its own claim, so the path that
    /// `media_new_path` gave out for it is not kept any more.
    pub(super) fn render_takes(&mut self, path: &Path) {
        self.files_watch.release(path);
    }

    /// The notes of what paw writes into the project's folder, for a writer
    /// that the session does not own.
    pub(crate) fn own_writes(&self) -> OwnWrites {
        self.files_watch.own().clone()
    }

    /// The files changed outside paw that are not acted on yet: paths in
    /// the folder, or full paths outside it.
    pub(crate) fn changed_files(&self) -> Vec<PathBuf> {
        self.files_watch.changed_names()
    }

    /// Keep the project as paw has it, whatever changed on the disk: the
    /// next save writes it over those files, or over every file of the
    /// folder as it is now with `all`.
    pub(crate) fn keep_changed_files(&mut self, all: bool) {
        if let Some(dir) = self.project_folder() {
            let changed = self.files_watch.changed_names();
            self.opened.known.accept(&dir, |rel| all || changed.iter().any(|path| path == rel));
        }
        self.files_watch.keep_changed();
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
        let dir = crate::session::folder::dir_of(&file);
        let left_out = self.left_out_at(&dir, self.doc.undo.history.current());
        let broken = if left_out.misses_parts() { folder::BrokenPart::LeaveOut } else { folder::BrokenPart::Refuse };
        let read = folder::read_with(&super::project_files::DiskFiles, &self.places.home, &dir, &file, broken)?;
        if let Some(part) = read.left_out.list.iter().find(|part| left_out.list.iter().all(|known| known.folder != part.folder)) {
            bail!("{}", part.error);
        }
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
        self.opened.known.read_more(&dir, read.known);
        self.files_watch.forget_changes();
        self.checkpoint();
        let mut left_out = read.left_out;
        left_out.kept.give_links(&self.doc.project);
        self.opened.known.read_again(&dir, left_out, self.doc.undo.history.current());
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
    use std::time::Duration;

    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;

    use super::*;
    use crate::document::PartOpts;
    use crate::session::{ClipOpts, RenderOpts, Session};

    const LATER: Duration = Duration::from_secs(1);

    /// A session on the null backend with its data and cache folders under
    /// `home`.
    fn session(home: &Path) -> Session {
        let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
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
        session.project_save(Some(&folder), Default::default()).unwrap();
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
        session.engine.mirror.settings_mut().held_files.insert(part, file.clone());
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
        session.project_save(Some(&home.path().join("song")), Default::default()).unwrap();
        let moved = home.path().join("song/media/Mic-take1.wav");
        assert!(moved.is_file(), "the recording is in the folder");
        assert!(session.files_watch.own().is_own(&moved), "and is paw's");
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
        session.project_save(Some(&home.path().join("next")), Default::default()).unwrap();
        assert_eq!(session.files_watch.waiting(), 0, "the change of the last project is dropped");
        assert_eq!(settled(&mut session), Vec::<PathBuf>::new());
        assert!(!session.files_watch.own().is_own(&first.join(PROJECT_FILE)), "the notes of the last project are gone");
    }

    #[test]
    fn a_new_media_path_is_in_the_media_folder_and_ends_with_the_project() {
        let home = tempfile::tempdir().unwrap();
        let (mut session, _) = saved_with(home.path(), &home.path().join("elsewhere/drums.wav"));
        let first = session.media_new_path("bounce.wav").unwrap();
        assert_eq!(first, home.path().join("song/media/bounce.wav"));
        session.project_save(Some(&home.path().join("other")), Default::default()).unwrap();
        assert_eq!(session.media_new_path("bounce.wav").unwrap(), home.path().join("other/media/bounce.wav"), "a project in another folder keeps none");
    }

    #[test]
    fn a_checkpoint_written_and_deleted_is_not_reported() {
        let home = tempfile::tempdir().unwrap();
        let (mut session, _) = saved_with(home.path(), &home.path().join("elsewhere/drums.wav"));
        let written = session.checkpoint_write("verse", None).unwrap();
        let file = written.file;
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
