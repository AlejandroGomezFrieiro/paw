//! The project kept as a folder: open, recover and save it, list its
//! files, and save some of them. The files are in `session/folder.rs`.

use super::*;
use crate::history::StateId;
use crate::session::folder::{self, BrokenPart, ChangedOutside, CommitScope, Committed, Layout, LeftOut, LeftOutParts, PROJECT_FILE, SaveFolder};
use crate::media::MediaTable;
use crate::model::PartLane;
use crate::session::opened::Known;
use crate::session::project_files::{DiskFiles, MemoryFiles};

/// A file of a project kept in a folder, as `paw.api.project_files` lists
/// it: what it holds, and whether it differs from the file on the disk.
#[derive(Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "ProjectFile")]
pub(crate) struct ProjectFileView {
    /// Its path in the folder.
    pub path: PathBuf,
    pub modified: bool,
    pub what: &'static str,
    /// The part whose folder holds it.
    pub part: Option<u64>,
    /// The clip that it holds.
    pub clip: Option<u64>,
}

/// A file of the open project that changed outside paw, as
/// `paw.api.project_changes` lists it.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct ChangedFile {
    /// Its path in the folder, or its full path outside it.
    pub path: PathBuf,
    pub save: ChangedFate,
}

/// What a save of all the project does with a file that changed outside
/// paw, once paw's version is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ChangedFate {
    /// The project has the file: the save writes over it.
    Write,
    /// The project does not use the file any more: the save moves it to
    /// `unused/`.
    Unused,
    /// The session does not know the file, for example a file of a part
    /// that the open left out: the save does nothing with it.
    Leave,
}

/// How a project folder opens.
#[derive(Clone, Copy)]
enum Opening {
    /// As it was saved.
    Saved,
    /// From the `.bak` of its damaged `project.toml`, as changed since it
    /// was saved, so that `:w` puts its project file right.
    FromBak,
}

impl Session {
    /// The project's folder and its files as a save would write them now,
    /// or `None` for a project that is not kept in a folder.
    fn folder_layout(&mut self) -> Result<Option<(PathBuf, Layout)>> {
        let Some(file) = self.opened.path.clone() else {
            return Ok(None);
        };
        if file.file_name().is_none_or(|n| n != PROJECT_FILE) {
            return Ok(None);
        }
        let dir = crate::session::folder::dir_of(&file);
        self.capture_states();
        let project = self.file_project(&file);
        let transport = serde_json::to_value(&self.transport)?;
        let left_out = self.left_out_at(&dir, self.doc.undo.history.current());
        let mut layout = folder::layout(&project, &transport, self.opened.screen.as_ref(), &SaveFolder::on_disk(&dir, &self.places.home).with_left_out(&left_out))?;
        self.add_media_file(&mut layout, &dir, &left_out);
        Ok(Some((dir, layout)))
    }

    /// Put `media.json` into the files of the folder `dir`, when the project
    /// uses any file. While a part is left out, the file keeps the record of
    /// each file that it has: the part can use it.
    fn add_media_file(&mut self, layout: &mut Layout, dir: &Path, left_out: &LeftOutParts) {
        let mut media = self.media_for_folder(dir);
        if left_out.misses_parts()
            && let Ok(bytes) = std::fs::read(dir.join(folder::MEDIA_FILE))
            && let Ok(before) = MediaTable::from_json(&bytes)
        {
            media.add_missing(before);
        }
        if !media.is_empty() {
            layout.files.insert(folder::MEDIA_FILE.into(), media.to_json());
        }
    }

    /// The files of a project kept in a folder, each with what it holds and
    /// whether it differs from the file on the disk. Empty for a project in
    /// one file or none.
    pub(crate) fn project_files(&mut self) -> Result<Vec<ProjectFileView>> {
        let Some((dir, layout)) = self.folder_layout()? else {
            return Ok(Vec::new());
        };
        let owner: HashMap<&Path, u64> = layout.part_folders.iter().map(|(part, folder)| (folder.as_path(), *part)).collect();
        let clip_of: HashMap<&Path, u64> = layout.clip_files.iter().map(|(id, p)| (p.as_path(), *id)).collect();
        let mut out = Vec::new();
        for (rel, bytes) in &layout.files {
            let modified = std::fs::read(dir.join(rel)).map_or(true, |old| &old != bytes);
            let part = rel.ancestors().find_map(|a| owner.get(a).copied());
            out.push(ProjectFileView {
                path: rel.clone(),
                modified,
                what: folder::what_of(rel),
                part,
                clip: clip_of.get(rel.as_path()).copied(),
            });
        }
        Ok(out)
    }

    /// The files that changed outside paw and are not acted on yet, each
    /// with what the next save does with it when paw's version is kept.
    pub(crate) fn changed_files_with_fates(&mut self) -> Result<Vec<ChangedFile>> {
        let changed = self.changed_files();
        if changed.is_empty() {
            return Ok(Vec::new());
        }
        let Some((dir, layout)) = self.folder_layout()? else {
            return Ok(changed.into_iter().map(|path| ChangedFile { path, save: ChangedFate::Leave }).collect());
        };
        let left_out = self.left_out_at(&dir, self.doc.undo.history.current());
        let known = self.opened.known.of(&dir, &self.doc.project, &left_out, &layout);
        let fate = |path: &PathBuf| {
            if layout.files.contains_key(path) {
                ChangedFate::Write
            } else if known.contains_key(path) {
                ChangedFate::Unused
            } else {
                ChangedFate::Leave
            }
        };
        Ok(changed.into_iter().map(|path| ChangedFile { save: fate(&path), path }).collect())
    }

    /// Save some of the files of a project kept in a folder, by their path
    /// in it. The project counts as saved when no file differs any more.
    /// Returns the paths written.
    pub(crate) fn project_save_files(&mut self, paths: &[PathBuf], outside: ChangedOutside) -> Result<Vec<PathBuf>> {
        let Some(file) = self
            .opened.path
            .clone()
            .filter(|f| f.file_name().is_some_and(|n| n == PROJECT_FILE))
        else {
            bail!("the project is not kept in a folder: `:w` saves all of it");
        };
        let only = match self.folder_layout()? {
            Some((dir, layout)) => folder::files_to_save(&dir, &layout, paths),
            None => paths.iter().cloned().collect(),
        };
        let (_, done) = self.project_save_folder(&file, Some(&only), outside)?;
        if let Some((dir, layout)) = self.folder_layout()?
            && folder::is_on_disk(&dir, &layout)
        {
            self.doc.undo.history.mark_saved(false);
        }
        Ok(done.written)
    }

    /// The files that the open did not read, because no file of the
    /// project names them, but for the lane folders that
    /// [`lane_adopt`](Self::lane_adopt) read into a part that holds them
    /// now.
    pub(crate) fn project_orphans(&self) -> Vec<folder::Orphan> {
        self.opened.known.orphans(&self.doc.project).cloned().collect()
    }

    /// Read the lane folder `path` that [`project_orphans`](Self::project_orphans)
    /// lists for the part `part` into the part, as one edit: its lane, its
    /// takes and their clips, with new ids. A save that writes the lane
    /// knows the files of the folder from then on. After an undo of the
    /// edit, the folder is an orphan again.
    pub(crate) fn lane_adopt(&mut self, part: Id, path: &Path) -> Result<()> {
        let Some((dir, _)) = self.folder_layout()? else {
            bail!("the project is not kept in a folder");
        };
        let rel = match path.strip_prefix(&dir) {
            Ok(rel) => rel.to_path_buf(),
            Err(_) if path.is_relative() => path.to_path_buf(),
            Err(_) => bail!("{} is not in the folder of the project", path.display()),
        };
        let name = self.doc.project.part(part).with_context(|| format!("no part {part}"))?.name.clone();
        if !self.project_orphans().iter().any(|orphan| orphan.path == rel && orphan.part == Some(part)) {
            bail!("{} is not a lane folder of {name} that the project does not name: `:copen` lists them", rel.display());
        }
        let (Some(part_folder), Some(lane)) = (rel.parent().and_then(Path::parent), rel.file_name().and_then(|name| name.to_str())) else {
            bail!("{} is not a lane folder", rel.display());
        };
        let mut used = self.used_ids();
        let read = folder::read_lane_folder(&DiskFiles, &self.places.home, &dir, part_folder, lane, &mut used)?;
        let lanes: Vec<Id> = read
            .lanes
            .iter()
            .filter_map(|lane| match lane {
                PartLane::Clips(clips) => Some(clips.id.get()),
                PartLane::Curve(_) => None,
            })
            .collect();
        self.doc.edit(|project| {
            let target = project.part_mut(part).with_context(|| format!("no part {part}"))?;
            target.lanes.extend(read.lanes);
            for clip in read.clips {
                target.clips.push(clip);
            }
            target.check_lanes()
        })?;
        self.doc.next_id = self.doc.next_id.max(used.last().map_or(0, |last| last + 1));
        self.opened.known.adopted(&dir, &rel, read.read, part, lanes);
        self.doc.warnings.extend(read.problems);
        Ok(())
    }

    /// Open the project kept in a folder: `song`, or `song/project.toml`.
    pub(in crate::session) fn project_load_folder(&mut self, path: &Path) -> Result<()> {
        let file = std::path::absolute(folder::project_file(path))?;
        self.open_folder(file.clone(), &file, Opening::Saved)
    }

    /// Open the project folder of `file` (its `project.toml`) from the
    /// project file `head`: `file` itself, or the `.bak` of a damaged one.
    fn open_folder(&mut self, file: PathBuf, head: &Path, opening: Opening) -> Result<()> {
        let dir = folder::dir_of(&file);
        let broken = if self.opened.open_opts.without_broken { BrokenPart::LeaveOut } else { BrokenPart::Refuse };
        let read = folder::read_with(&DiskFiles, &self.places.home, &dir, head, broken)?;
        let mut project = read.project;
        project
            .validate()
            .with_context(|| format!("{} cannot be opened", head.display()))?;
        let transport: Transport = if read.transport.is_null() {
            Transport::default()
        } else {
            serde_json::from_value(read.transport).context("project.toml: transport")?
        };
        let moved = self.find_media(&mut project, &file);
        self.replace_project(project, transport, Some(file));
        self.opened.known = Known::read(&dir, read.known, read.orphans);
        self.leave_out(&dir, read.left_out);
        self.opened.screen = read.screen;
        self.doc.warnings.extend(read.problems);
        match opening {
            Opening::Saved => self.doc.undo.touched |= moved,
            Opening::FromBak => {
                self.doc.undo.touched = true;
                self.doc.undo.edits += 1;
                self.count_as_opening();
            }
        }
        Ok(())
    }

    /// Keep `left_out` for the saves to the folder `dir`, and say each one.
    /// New things take ids far above those of the project and of the files
    /// of these parts: a file that is cut short does not show each id that
    /// it had.
    pub(in crate::session) fn leave_out(&mut self, dir: &Path, mut left_out: LeftOutParts) {
        const UNSEEN_IDS: u64 = 1_000_000;
        if let Some(last) = left_out.list.iter().map(|part| part.last_id).max() {
            self.doc.next_id = self.doc.next_id.max(last) + UNSEEN_IDS;
        }
        self.doc.warnings.extend(left_out.list.iter().map(LeftOut::warning));
        left_out.kept.give_links(&self.doc.project);
        self.opened.known.leave_out(dir, left_out, self.doc.undo.history.current());
    }

    /// The parts of the folder `dir` that the project does not have in the
    /// undo state `state`, because they could not be read: those of the last
    /// read before it. The history can forget the state of a read, and then
    /// the last such read counts.
    pub(in crate::session) fn left_out_at(&self, dir: &Path, state: StateId) -> Arc<LeftOutParts> {
        let history = &self.doc.undo.history;
        let reads = self.opened.known.left_out(dir);
        if reads.is_empty() {
            return Arc::default();
        }
        let of_state = |state: StateId| reads.iter().rev().find(|(read, _)| *read == state);
        std::iter::successors(Some(state), |state| history.get(*state).and_then(|state| state.parent))
            .find_map(of_state)
            .or_else(|| reads.iter().rev().find(|(read, _)| history.get(*read).is_none()))
            .or_else(|| reads.first())
            .map(|(_, left_out)| Arc::clone(left_out))
            .unwrap_or_default()
    }

    /// The parts of the open project that are left out now, because their
    /// files cannot be read. A save keeps their files.
    pub(crate) fn project_left_out(&self) -> Vec<LeftOut> {
        self.left_out_now().list.clone()
    }

    /// The words for each route of the files that the open project is
    /// without because it makes a loop. A save keeps the route in the files.
    pub(crate) fn project_routes_left_out(&self) -> Vec<String> {
        self.left_out_now().routes(&self.doc.project)
    }

    fn left_out_now(&self) -> Arc<LeftOutParts> {
        let dir = self.opened.path.as_deref().filter(|file| file.file_name().is_some_and(|name| name == PROJECT_FILE)).map(folder::dir_of);
        dir.map(|dir| self.left_out_at(&dir, self.doc.undo.history.current())).unwrap_or_default()
    }

    /// Leave out the parts of the project folder at `file` that cannot be
    /// read and that the project, which came from a safety copy, does not
    /// have: a save then keeps their files. A part of the copy with the
    /// name of a broken one and an id from its time puts it right.
    pub(in crate::session) fn leave_out_unrecovered(&mut self, file: &Path) {
        if file.file_name().is_none_or(|name| name != PROJECT_FILE) {
            return;
        }
        let left_out = self.unreadable_parts(file).without_parts_of(&self.doc.project);
        self.leave_out(&folder::dir_of(file), left_out);
    }

    /// The parts of the song in the project folder `path` that cannot be
    /// read, when the rest of the project opens without them. Empty when
    /// each part reads, and when something else stops the open.
    pub(crate) fn project_broken_parts(&self, path: &Path) -> Vec<LeftOut> {
        self.unreadable_parts(path).list
    }

    fn unreadable_parts(&self, path: &Path) -> LeftOutParts {
        let Ok(file) = std::path::absolute(folder::project_file(path)) else { return LeftOutParts::default() };
        folder::read_with(&DiskFiles, &self.places.home, &folder::dir_of(&file), &file, BrokenPart::LeaveOut)
            .ok()
            .and_then(|read| read.project.validate().is_ok().then_some(read.left_out))
            .unwrap_or_default()
    }

    /// Read the project kept in a folder (`song`, or `song/project.toml`)
    /// without opening it, to compare it with the project that is open.
    /// `files` gives the folder's own files by their path in it, for a
    /// version that is not on the disk (a revision of git). Without
    /// `files`, the reader takes them from the disk. The other files (the
    /// media, and the part folders outside the project) always come from
    /// the disk.
    pub(crate) fn project_read(
        &self,
        path: &Path,
        files: Option<BTreeMap<PathBuf, Arc<[u8]>>>,
    ) -> Result<Project> {
        let file = std::path::absolute(folder::project_file(path))?;
        let dir = crate::session::folder::dir_of(&file);
        let read = match files {
            Some(files) => folder::read_from(&MemoryFiles::new(&dir, files), &self.places.home, &dir)?,
            None => folder::read(&self.places.home, &dir)?,
        };
        Ok(read.project)
    }

    /// Open a project folder whose `project.toml` is damaged from its
    /// `project.toml.bak` (`bak`) and the rest of its files, as changed
    /// since it was saved (the project file is damaged), so that `:w` puts
    /// its project file right.
    pub(in crate::session) fn project_recover_folder(&mut self, bak: &Path) -> Result<RecoveryNote> {
        let bak = std::path::absolute(bak)?;
        let file = folder::dir_of(&bak).join(PROJECT_FILE);
        self.open_folder(file, &bak, Opening::FromBak)?;
        Ok(RecoveryNote::default())
    }

    /// Save the project as a folder, at `path` (the folder or its
    /// `project.toml`). With `only`, only those of its files (by their path
    /// in the folder), and the project does not count as saved. The save
    /// holds the edits up to the call and none after. A project that has
    /// no name takes the name of its folder, which is not an edit to undo.
    /// The writes are not changes made outside paw, and the undo file keeps
    /// the files as the state saved. A file that changed outside paw since
    /// the session last read or wrote it is written over only as `outside`
    /// says: else the save fails, and no file is written.
    pub(crate) fn project_save_folder(
        &mut self,
        path: &Path,
        only: Option<&BTreeSet<PathBuf>>,
        outside: ChangedOutside,
    ) -> Result<(PathBuf, Committed)> {
        let file = std::path::absolute(folder::project_file(path))?;
        let dir = crate::session::folder::dir_of(&file);
        if only.is_none() {
            self.adopt_recordings(&file)?;
        }
        self.capture_states();
        self.checkpoint();
        let named = (self.doc.project.name == Project::default().name)
            .then(|| dir.file_name().map(|s| s.to_string_lossy().into_owned()))
            .flatten()
            .filter(|name| !name.is_empty());
        let mut project = self.file_project(&file);
        if let Some(name) = &named {
            project.name = name.clone();
        }
        let transport = serde_json::to_value(&self.transport)?;
        let left_out = self.left_out_at(&dir, self.doc.undo.history.current());
        let mut layout = folder::layout(&project, &transport, self.opened.screen.as_ref(), &SaveFolder::on_disk(&dir, &self.places.home).with_left_out(&left_out))?;
        self.add_media_file(&mut layout, &dir, &left_out);
        let known = self.opened.known.of(&dir, &self.doc.project, &left_out, &layout);
        let scope = CommitScope { only, known: Some(&known), outside };
        let done = folder::commit(&dir, &layout, scope, self.files_watch.own())?;
        let kept = layout.files.iter().filter(|(rel, _)| only.is_none_or(|only| only.contains(*rel)));
        let gone = done.unused.iter().chain(done.moved.iter().map(|(from, _)| from));
        self.opened.known.saved(&dir, &self.doc.project, kept, gone);
        self.files_there.forget();
        for rel in &done.written {
            let bytes = layout.files.get(rel).map(Vec::as_slice);
            self.files_watch.own().wrote(dir.join(rel), bytes);
        }
        for (from, to) in &done.moved {
            self.files_watch.own().wrote(dir.join(from), None);
            let bytes = layout.files.get(to).map(Vec::as_slice);
            self.files_watch.own().wrote(dir.join(to), bytes);
        }
        for rel in &done.unused {
            self.files_watch.own().wrote(dir.join(rel), None);
        }
        let renamed = self.opened.path.as_ref() != Some(&file);
        self.opened.path = Some(file.clone());
        if let Some(name) = named {
            self.doc.project.name = name.clone();
            self.doc.undo.checkpoint.name = name;
            self.doc.undo.history.set_current_snapshot(self.doc.undo.checkpoint.clone());
            self.doc.dirty = true;
        }
        if only.is_none() {
            self.doc.undo.history.mark_saved(false);
        }
        self.remember_for_panic();
        if renamed || !done.written.is_empty() || !done.moved.is_empty() {
            self.watch_saved_project_files();
        }
        if only.is_none() {
            self.undo_file.saved_files = Some((self.doc.undo.history.current(), layout.files));
        }
        let saved = Saved {
            path: file.clone(),
            written: Some(done.written.clone()),
            unused: Some(done.unused.clone()),
            moved: Some(done.moved.clone()),
            over: Some(done.over.clone()),
        };
        self.doc.emit(E::ProjectSaved(saved));
        Ok((file, done))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Lane, LaneBase, Send, SendParam, Target};
    use crate::session::loading::OpenOpts;
    use crate::session::{ClipOpts, DeviceOpts, NestOpts, PartOpts, WireEnd};
    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;

    fn null_session() -> Session {
        Session::for_test(BackendChoice::Null, Registry::with_builtins())
    }

    fn add(session: &mut Session, name: &str) -> Id {
        session.doc.part_add(PartOpts { name: Some(name.into()), ..PartOpts::default() }).unwrap()
    }

    /// A saved song of the parts Bass, Cellos and Drums, where the output
    /// of Bass is Cellos, with the file `broken` of the folder of Cellos
    /// cut short: the session that saved it, the folder and the bytes that
    /// the file had.
    fn song_with_broken(dir: &Path, broken: &str) -> (PathBuf, Vec<u8>) {
        let song = dir.join("song");
        let mut session = null_session();
        let ids: Vec<Id> = ["Bass", "Cellos", "Drums"].iter().map(|name| add(&mut session, name)).collect();
        let end = |id: Id| serde_json::from_value::<WireEnd>(serde_json::json!({ "node": id })).unwrap();
        session.doc.wire_add(&end(ids[0]), &end(ids[1])).unwrap();
        session.project_save(Some(&song), Default::default()).unwrap();
        let file = song.join("parts/Cellos").join(broken);
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, &whole[..whole.len() / 2]).unwrap();
        (song, whole)
    }

    fn open_without(song: &Path) -> Session {
        let mut session = null_session();
        session.set_open_opts(OpenOpts { without_broken: true, ..OpenOpts::default() });
        session.project_load(song).unwrap();
        session
    }

    fn names(session: &Session) -> Vec<&str> {
        session.doc.project.parts.iter().map(|part| part.name.as_str()).collect()
    }

    /// A save after an open without a broken part leaves each file of the
    /// part as it is, and the part comes back in its place, with its
    /// routes, when its file is put right. A new part of the same name
    /// takes another folder, and no new thing takes an id of the part.
    #[test]
    fn a_broken_part_is_left_out_and_comes_back_when_its_file_is_put_right() {
        for broken in ["part.json", "devices.chain"] {
            let dir = tempfile::tempdir().unwrap();
            let (song, whole) = song_with_broken(dir.path(), broken);
            let folder = song.join("parts/Cellos");
            let before = files_under(&folder);
            assert!(null_session().project_load(&song).is_err(), "{broken}: a plain open refuses it");

            let mut session = open_without(&song);
            assert_eq!(names(&session), ["Bass", "Drums"], "{broken}");
            add(&mut session, "Cellos");
            session.project_save(None, Default::default()).unwrap();
            assert_eq!(files_under(&folder), before, "{broken}: the save leaves its files");

            std::fs::write(folder.join(broken), &whole).unwrap();
            let mut again = null_session();
            again.project_load(&song).unwrap();
            assert_eq!(names(&again), ["Bass", "Cellos", "Drums", "Cellos"], "{broken}");
            let parts = &again.doc.project.parts;
            assert_eq!(again.doc.project.output(parts[0].id()), Some(parts[1].id()), "{broken}: Bass plays into it again");
        }
    }

    /// A part whose file is put right comes back with a read of the
    /// changed files, and the next save keeps it in its folder. Before
    /// that, a read of the other files goes on without it, and another part
    /// that breaks stops it.
    #[test]
    fn a_part_put_right_comes_back_with_a_reload_and_stays_in_its_folder() {
        let dir = tempfile::tempdir().unwrap();
        let (song, whole) = song_with_broken(dir.path(), "part.json");
        let mut session = open_without(&song);
        session.project_reload().unwrap();
        assert_eq!(names(&session), ["Bass", "Drums"]);

        let drums = song.join("parts/Drums/part.json");
        let good = std::fs::read(&drums).unwrap();
        std::fs::write(&drums, "{").unwrap();
        assert!(session.project_reload().unwrap_err().to_string().contains("parts/Drums"));
        std::fs::write(&drums, good).unwrap();

        std::fs::write(song.join("parts/Cellos/part.json"), whole).unwrap();
        session.project_reload().unwrap();
        assert_eq!(names(&session), ["Bass", "Cellos", "Drums"]);
        session.project_save(None, Default::default()).unwrap();
        assert!(!song.join("parts/Cellos-2").exists());
        let mut again = null_session();
        again.project_load(&song).unwrap();
        assert_eq!(names(&again), ["Bass", "Cellos", "Drums"]);

        assert!(session.undo(), "the read is one step");
        assert_eq!(names(&session), ["Bass", "Drums"]);
        session.project_save(None, Default::default()).unwrap();
        again.project_load(&song).unwrap();
        assert_eq!(names(&again), ["Bass", "Cellos", "Drums"], "an undo of the read does not remove the part");

        assert!(session.redo());
        let cellos = session.doc.project.song_parts().find(|part| part.name == "Cellos").unwrap().id();
        session.doc.part_remove(cellos).unwrap();
        session.checkpoint();
        session.project_save(None, Default::default()).unwrap();
        again.project_load(&song).unwrap();
        assert_eq!(names(&again), ["Bass", "Drums"], "a delete does");
    }

    /// A safety copy of a session without a broken part does not take the
    /// part from the project: a save of it keeps the folder of the part.
    /// A copy from before the part broke puts it right.
    #[test]
    fn a_recovered_copy_keeps_the_part_that_was_left_out_or_puts_it_right() {
        for from_before in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let (song, whole) = song_with_broken(dir.path(), "part.json");
            let file = song.join("parts/Cellos/part.json");
            let cut = std::fs::read(&file).unwrap();
            let copy = dir.path().join("copy.json");
            if from_before {
                std::fs::write(&file, &whole).unwrap();
                let mut before = null_session();
                before.project_load(&song).unwrap();
                before.project_backup(&copy, &RecoveryNote::default()).unwrap();
                std::fs::write(&file, &cut).unwrap();
            } else {
                open_without(&song).project_backup(&copy, &RecoveryNote::default()).unwrap();
            }
            let mut session = null_session();
            session.project_recover(&copy, Some(&song.join(PROJECT_FILE))).unwrap();
            session.project_save(None, ChangedOutside::WriteOver).unwrap();
            if !from_before {
                assert_eq!(std::fs::read(&file).unwrap(), cut, "the save leaves the broken file");
                std::fs::write(&file, &whole).unwrap();
            }
            let mut again = null_session();
            again.project_load(&song).unwrap();
            assert_eq!(names(&again), ["Bass", "Cellos", "Drums"], "from before: {from_before}");
        }
    }

    /// The undo file of a song with a part left out gives back its states,
    /// but not once it is put right, because they do not have the part.
    #[test]
    fn a_state_of_the_undo_file_opens_with_a_part_left_out() {
        let dir = tempfile::tempdir().unwrap();
        let (song, whole) = song_with_broken(dir.path(), "part.json");
        let undo = dir.path().join("undo");
        let mut session = open_without(&song);
        add(&mut session, "Horns");
        session.checkpoint();
        session.project_save(None, Default::default()).unwrap();
        session.undo_file_write(&undo, u64::MAX);
        session.undo_file_wait();
        drop(session);

        let mut again = open_without(&song);
        again.undo_file_open(&undo).unwrap();
        assert!(again.undo(), "the step before is there");
        assert_eq!(names(&again), ["Bass", "Drums"]);

        std::fs::write(song.join("parts/Cellos/part.json"), whole).unwrap();
        let mut right = null_session();
        right.project_load(&song).unwrap();
        right.undo_file_open(&undo).unwrap();
        assert!(!right.undo(), "the state does not have the part");
        assert!(names(&right).contains(&"Cellos"), "{:?}", names(&right));
    }

    /// What stops the open is a broken part only when the rest opens.
    #[test]
    fn the_broken_parts_of_a_song_are_named_when_the_rest_of_it_opens() {
        let dir = tempfile::tempdir().unwrap();
        let (song, _) = song_with_broken(dir.path(), "part.json");
        let session = null_session();
        let broken = session.project_broken_parts(&song);
        assert_eq!(broken.iter().map(|part| (part.name.as_str(), part.folder.as_path())).collect::<Vec<_>>(), [("Cellos", Path::new("parts/Cellos"))]);
        assert!(broken[0].error.contains("parts/Cellos/part.json"), "{}", broken[0].error);

        std::fs::write(song.join("project.toml"), "name = ").unwrap();
        assert_eq!(session.project_broken_parts(&song), []);
    }

    /// The parts of [`linked_song`].
    #[derive(Clone, Copy)]
    struct Parts {
        bass: Id,
        strings: Id,
        cellos: Id,
        drums: Id,
        hall: Id,
    }

    /// A linked clip named `name` on the part `id`, from the beat `start`.
    fn add_link(session: &mut Session, id: Id, name: &str, start: f64) -> Id {
        let clip = session.clip_add(id, ClipOpts { name: Some(name.into()), start, length: Some(4.0), ..ClipOpts::default() }).unwrap();
        session.doc.clip_link(clip).unwrap();
        clip
    }

    /// A saved song where the parts name each other in each way that a file
    /// has: Cellos and Violas in the group Strings, sends in both
    /// directions with a lane on one of them, a side-chain, an output pair,
    /// and linked notes and a subproject that only Cellos uses.
    fn linked_song(dir: &Path) -> (PathBuf, Parts) {
        let song = dir.join("song");
        let mut session = null_session();
        let [bass, strings, cellos, violas, drums, hall] = ["Bass", "Strings", "Cellos", "Violas", "Drums", "Hall"].map(|name| add(&mut session, name));
        let gate = session.device_add(hall, "gate", DeviceOpts::default()).unwrap();
        let synth = session.device_add(drums, "synth", DeviceOpts::default()).unwrap();
        let lane = session.doc.new_id();
        session
            .doc
            .edit(|p| {
                for child in [cellos, violas] {
                    p.part_mut(child).unwrap().parent = Some(strings);
                    p.set_output(child, Some(strings));
                }
                let send = |target, level, pre| Send { target, level, pre };
                p.set_sends(bass, &[send(hall, -3.0, false), send(cellos, -9.0, true), send(strings, -12.0, false), send(drums, 0.0, false)]);
                p.set_sends(cellos, &[send(violas, -6.0, false), send(hall, -20.0, false)]);
                p.device_mut(gate).unwrap().sidechain = Some(cellos);
                p.device_mut(synth).unwrap().outputs.insert(2, cellos);
                for (at, points) in [(1, vec![(0.0, -30.0), (4.0, 0.0)]), (3, vec![(0.0, -6.0), (2.0, 0.0)])] {
                    let node = p.part(bass).unwrap().send_nodes().nth(at).unwrap().0;
                    let id = lane + at as Id * 1000;
                    p.part_mut(bass).unwrap().add_lane(Lane { points, ..Lane::new(id, LaneBase::Curve) }, &Target::Send { node, param: SendParam::Level });
                }
                Ok(())
            })
            .unwrap();
        session.clip_add(drums, ClipOpts { start: 16.0, length: Some(4.0), ..ClipOpts::default() }).unwrap();
        add_link(&mut session, cellos, "riff", 0.0);
        let nest = session.doc.nest_add(NestOpts { name: Some("Coda".into()), length: Some(4.0), ..NestOpts::default() }).unwrap();
        session.clip_add(cellos, ClipOpts { nest: Some(nest), start: 8.0, ..ClipOpts::default() }).unwrap();
        session.project_save(Some(&song), Default::default()).unwrap();
        (song, Parts { bass, strings, cellos, drums, hall })
    }

    /// The files of the song but for those that went to `unused/` and the
    /// backup of `project.toml`.
    fn song_files(song: &Path) -> BTreeMap<PathBuf, String> {
        files_under(song)
            .into_iter()
            .map(|(file, bytes)| (file.strip_prefix(song).unwrap().to_path_buf(), String::from_utf8_lossy(&bytes).into_owned()))
            .filter(|(file, _)| !file.starts_with("unused") && file != Path::new("project.toml.bak"))
            .collect()
    }

    fn open(song: &Path) -> Session {
        let mut session = null_session();
        session.project_load(song).unwrap();
        session
    }

    fn save(session: &mut Session) {
        session.checkpoint();
        session.project_save(None, Default::default()).unwrap();
    }

    fn rename(session: &mut Session, id: Id, name: &str) {
        session.doc.edit(|p| { p.part_mut(id).unwrap().name = name.into(); Ok(()) }).unwrap();
    }

    /// The part `name` that is not the part `id`.
    fn other(session: &Session, name: &str, id: Id) -> Id {
        session.doc.project.song_parts().find(|part| part.name == name && part.id() != id).unwrap().id()
    }

    /// Without a part, or a group, or both, the user changes the song and
    /// saves it. Then the files are put right, and the user takes the
    /// change back: each file of the song is as it was at the start.
    #[test]
    fn a_song_saved_without_parts_has_each_link_to_them_when_they_are_back() {
        type Edit = fn(&mut Session, Parts);
        let edits: [(&str, Edit, Edit); 7] = [
            ("nothing", |_, _| {}, |_, _| {}),
            ("a volume", |s, p| {
                s.doc.edit(|project| { project.part_mut(p.drums).unwrap().set_volume(-7.0); Ok(()) }).unwrap();
            }, |s, p| {
                s.doc.edit(|project| { project.part_mut(p.drums).unwrap().set_volume(0.0); Ok(()) }).unwrap();
            }),
            ("another name", |s, p| rename(s, p.bass, "Low"), |s, p| rename(s, p.bass, "Bass")),
            ("a new part with the name of the part", |s, _| { add(s, "Cellos"); }, |s, p| {
                let new = other(s, "Cellos", p.cellos);
                s.doc.part_remove(new).unwrap();
            }),
            ("a new part with the name of a part that is there", |s, _| { add(s, "Bass"); }, |s, p| {
                let new = other(s, "Bass", p.bass);
                s.doc.part_remove(new).unwrap();
            }),
            ("another send before the kept one", |s, p| {
                s.doc.edit(|project| {
                    let mut sends = project.sends(p.bass);
                    sends.push(Send { target: p.hall, level: -1.0, pre: false });
                    project.set_sends(p.bass, &sends);
                    Ok(())
                }).unwrap();
            }, |s, p| {
                s.doc.edit(|project| {
                    let mut sends = project.sends(p.bass);
                    sends.pop();
                    project.set_sends(p.bass, &sends);
                    Ok(())
                }).unwrap();
            }),
            ("a link with the name of the link of the part", |s, p| { add_link(s, p.drums, "riff", 0.0); }, |s, p| {
                let linked: Vec<Id> = s.doc.project.part(p.drums).unwrap().clips.iter().filter(|clip| clip.link.is_some()).map(|clip| clip.id).collect();
                linked.into_iter().for_each(|clip| s.doc.clip_remove(clip).unwrap());
            }),
        ];
        for broken in [&["Cellos"][..], &["Strings"], &["Bass"], &["Bass", "Cellos"], &["Strings", "Cellos"]] {
            for file in ["part.json", "devices.chain"] {
                for (what, edit, back) in &edits {
                    let what = format!("{what}, without {broken:?} ({file})");
                    if broken.contains(&"Bass") && (what.contains("name") || what.contains("send")) {
                        continue;
                    }
                    let dir = tempfile::tempdir().unwrap();
                    let (song, parts) = linked_song(dir.path());
                    let before = song_files(&song);
                    let files: Vec<PathBuf> = broken.iter().map(|name| song.join("parts").join(name).join(file)).collect();
                    let whole: Vec<Vec<u8>> = files.iter().map(|file| std::fs::read(file).unwrap()).collect();
                    files.iter().zip(&whole).for_each(|(file, whole)| std::fs::write(file, &whole[..whole.len() / 2]).unwrap());

                    let mut session = open_without(&song);
                    assert_eq!(session.doc.warnings.len(), broken.len(), "{what}: {:?}", session.doc.warnings);
                    edit(&mut session, parts);
                    save(&mut session);
                    let mut session = open_without(&song);
                    save(&mut session);
                    files.iter().zip(&whole).for_each(|(file, whole)| std::fs::write(file, whole).unwrap());

                    let mut again = open(&song);
                    assert_eq!(again.doc.warnings, Vec::<String>::new(), "{what}");
                    back(&mut again, parts);
                    save(&mut again);
                    for (file, text) in &before {
                        assert_eq!(song_files(&song).get(file), Some(text), "{what}: {}", file.display());
                    }
                    assert_eq!(song_files(&song).keys().collect::<Vec<_>>(), before.keys().collect::<Vec<_>>(), "{what}");
                }
            }
        }
    }

    /// Bass sends to Cellos and Cellos to Violas, and both files of one end
    /// are broken. The user deletes a part at the other end of a kept link:
    /// the link goes with it, and the rest comes back with no problem.
    #[test]
    fn a_kept_link_goes_with_the_part_at_its_other_end() {
        for deleted in ["Bass", "Violas", "Strings", "Hall", "Drums"] {
            let dir = tempfile::tempdir().unwrap();
            let (song, parts) = linked_song(dir.path());
            let file = song.join("parts/Cellos/part.json");
            let whole = std::fs::read(&file).unwrap();
            std::fs::write(&file, "{").unwrap();
            let mut session = open_without(&song);
            let id = other(&session, deleted, 0);
            session.doc.part_remove(id).unwrap();
            save(&mut session);

            std::fs::write(&file, &whole).unwrap();
            let again = open(&song);
            assert_eq!(again.doc.warnings, Vec::<String>::new(), "{deleted}");
            let project = &again.doc.project;
            let to_cellos = project.sends(parts.bass).iter().filter(|send| send.target == parts.cellos).count();
            assert_eq!(to_cellos, usize::from(deleted != "Bass"), "{deleted}: the send of Bass");
            let targets: Vec<&str> = project.sends(parts.cellos).iter().map(|send| project.part(send.target).unwrap().name.as_str()).collect();
            let left: Vec<&str> = ["Violas", "Hall"].into_iter().filter(|name| *name != deleted).collect();
            assert_eq!(targets, left, "{deleted}: the sends of Cellos");
            let group = project.part(parts.cellos).unwrap().parent;
            assert_eq!(group, (deleted != "Strings").then_some(parts.strings), "{deleted}: the group of Cellos");
        }
    }

    /// The user renames a part that Cellos names, and Cellos comes back.
    /// Then a save of one window writes some files: the next open finds each
    /// link.
    #[test]
    fn a_save_of_some_files_keeps_the_links_of_a_part_that_is_back() {
        for only in ["project.toml", "parts/Cellos/devices.chain", "parts/Drums/devices.chain"] {
            let dir = tempfile::tempdir().unwrap();
            let (song, parts) = linked_song(dir.path());
            let file = song.join("parts/Cellos/part.json");
            let whole = std::fs::read(&file).unwrap();
            std::fs::write(&file, "{").unwrap();
            let mut session = open_without(&song);
            rename(&mut session, parts.bass, "Low");
            save(&mut session);
            std::fs::write(&file, &whole).unwrap();
            open(&song).project_save_files(&[only.into()], ChangedOutside::Refuse).unwrap();
            let again = open(&song);
            assert_eq!(again.doc.warnings, Vec::<String>::new(), "{only}");
            let targets: Vec<Id> = again.doc.project.sends(parts.bass).iter().map(|send| send.target).collect();
            assert_eq!(targets, [parts.hall, parts.cellos, parts.strings, parts.drums], "{only}");
        }
    }

    fn send(session: &mut Session, from: Id, to: Id, level: f64) {
        session.doc.edit(|p| {
            let mut sends = p.sends(from);
            sends.push(Send { target: to, level, pre: false });
            p.set_sends(from, &sends);
            Ok(())
        }).unwrap();
    }

    /// The targets and the levels of the sends of `id`.
    fn sends(session: &Session, id: Id) -> Vec<(Id, f64)> {
        session.doc.project.sends(id).iter().map(|send| (send.target, send.level)).collect()
    }

    /// Cellos sends to Violas. While Cellos is out, the user sends Violas to
    /// Bass, which sends to Cellos: the send of Bass and its automation are
    /// left out when Cellos is back, by each open, and a save keeps them, of
    /// all files or of some. The rest of the song opens. The send is back when
    /// the user takes the new route out.
    #[test]
    fn a_route_that_makes_a_loop_with_a_newer_one_waits_in_the_files() {
        let dir = tempfile::tempdir().unwrap();
        let (song, parts) = linked_song(dir.path());
        let file = song.join("parts/Cellos/part.json");
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, "{").unwrap();
        let mut session = open_without(&song);
        let violas = other(&session, "Violas", 0);
        send(&mut session, violas, parts.bass, -1.0);
        save(&mut session);
        std::fs::write(&file, &whole).unwrap();

        let said = "the send from Bass to Cellos is left out, because it makes a loop: Bass > Cellos > Violas > Bass. The files keep it. To have it back, remove another route of the loop, type `:w`, then `:e!`";
        let left = [(parts.hall, -3.0), (parts.strings, -12.0), (parts.drums, 0.0)];
        open(&song).project_save_files(&["parts/Drums/devices.chain".into()], ChangedOutside::Refuse).unwrap();
        for time in ["after a save of some files", "after a save"] {
            let mut again = open(&song);
            let [key_loop, left_out] = &again.doc.warnings[..] else { panic!("{time}: {:?}", again.doc.warnings) };
            assert!(key_loop.starts_with("the routes of the song make a loop: Bass, Drums, Cellos, Violas, Bass."), "{time}: {key_loop}");
            assert_eq!(left_out, said, "{time}");
            assert_eq!(again.project_routes_left_out(), [said], "{time}");
            assert_eq!(sends(&again, parts.bass), left, "{time}");
            assert_eq!(sends(&again, violas), [(parts.bass, -1.0)], "{time}: the newer route");
            again.project_reload().unwrap();
            assert!(again.project_backup(&dir.path().join("copy.json"), &RecoveryNote::default()).is_ok());
            save(&mut again);
        }
        let mut copy = null_session();
        copy.project_recover(&dir.path().join("copy.json"), Some(&song.join(PROJECT_FILE))).unwrap();
        copy.project_save(None, ChangedOutside::WriteOver).unwrap();

        let mut again = open(&song);
        again.doc.edit(|p| { p.set_sends(violas, &[]); Ok(()) }).unwrap();
        save(&mut again);
        assert_eq!(again.project_routes_left_out(), [said], "until the project is read again");
        let again = open(&song);
        assert_eq!(again.doc.warnings, Vec::<String>::new());
        assert_eq!(again.project_routes_left_out(), Vec::<String>::new());
        assert_eq!(sends(&again, parts.bass), [(parts.hall, -3.0), (parts.cellos, -9.0), (parts.strings, -12.0), (parts.drums, 0.0)]);
        assert_eq!(again.doc.project.part(parts.bass).unwrap().curve_lanes().count(), 2, "with its automation");
    }

    /// A person writes the wire of an output into a file, and it makes a
    /// loop. Each open leaves out the same route, before and after a save.
    #[test]
    fn a_loop_from_an_edit_of_the_files_opens_without_one_route() {
        let dir = tempfile::tempdir().unwrap();
        let (song, parts) = linked_song(dir.path());
        let mut session = open(&song);
        session.doc.edit(|p| { p.set_sends(parts.bass, &[]); Ok(()) }).unwrap();
        save(&mut session);
        for (to, id, from) in [("Bass", parts.bass, "Hall"), ("Hall", parts.hall, "Bass")] {
            let file = song.join("parts").join(to).join("devices.chain");
            let text = std::fs::read_to_string(&file).unwrap();
            std::fs::write(&file, format!("{text}@\"{from}\" -> #{id}\n")).unwrap();
        }
        for time in 1..=3 {
            let mut again = open(&song);
            let project = &again.doc.project;
            assert_eq!((project.output(parts.bass), project.output(parts.hall)), (None, Some(parts.bass)), "open {time}");
            assert!(again.doc.warnings[0].starts_with("the output from Bass to Hall is left out, because it makes a loop: Bass > Hall > Bass."), "{:?}", again.doc.warnings);
            assert_eq!(again.doc.warnings.len(), 1);
            save(&mut again);
        }
    }

    /// Strings plays a note into its group Bass, and its compressor listens to
    /// the part `key`: to Bass, which is a loop that an older paw let the user
    /// make, or to the silent part Quiet.
    fn song_with_key(key: &str) -> Session {
        let mut session = null_session();
        let ids = ["Bass", "Strings", "Quiet"].map(|name| (name, add(&mut session, name)));
        let id = |name: &str| ids.iter().find(|(part, _)| *part == name).expect("a part").1;
        let bus = serde_json::from_value(serde_json::json!({ "role": "bus" })).unwrap();
        session.doc.node_set(id("Bass"), bus).unwrap();
        session.device_add(id("Strings"), "synth", DeviceOpts::default()).unwrap();
        let compressor = session.device_add(id("Strings"), "compressor", DeviceOpts::default()).unwrap();
        let notes = vec![serde_json::from_value(serde_json::json!({ "start": 0.0, "length": 1.0, "pitch": 57, "velocity": 100 })).unwrap()];
        session.clip_add(id("Strings"), ClipOpts { start: 0.0, length: Some(1.0), notes, ..ClipOpts::default() }).unwrap();
        let mut project = session.doc.project.clone();
        project.part_mut(id("Strings")).unwrap().parent = Some(id("Bass"));
        project.set_output(id("Strings"), Some(id("Bass")));
        project.device_mut(compressor).unwrap().sidechain = Some(id(key));
        session.doc.replace(project).unwrap();
        session.checkpoint();
        session
    }

    /// The folder, a safety copy, a state of the undo file and a project
    /// given as data each keep a loop through a side-chain. An open names it.
    #[test]
    fn a_loop_through_a_side_chain_from_an_older_paw_opens_whole() {
        let dir = tempfile::tempdir().unwrap();
        let [song, undo, copy] = ["song", "undo", "copy.json"].map(|name| dir.path().join(name));
        let mut session = song_with_key("Bass");
        let whole = |session: &Session| crate::document::route_edits::routes(&session.doc.project);
        let looped = whole(&session);
        session.project_backup(&copy, &RecoveryNote::default()).unwrap();
        session.project_save(Some(&song), Default::default()).unwrap();
        let mut recovered = null_session();
        recovered.project_recover(&copy, None).unwrap();
        for (way, session) in [("the copy", recovered), ("the folder", open(&song))] {
            assert_eq!(whole(&session), looped, "{way}");
            let [said] = &session.doc.warnings[..] else { panic!("{way}: {:?}", session.doc.warnings) };
            assert!(said.starts_with("the routes of the song make a loop: Bass, Strings, Bass."), "{way}: {said}");
        }
        crate::session::project::project_file_text(serde_json::from_slice(&std::fs::read(&copy).unwrap()).unwrap()).unwrap();

        add(&mut session, "Horns");
        session.checkpoint();
        save(&mut session);
        session.undo_file_write(&undo, u64::MAX);
        session.undo_file_wait();
        let mut again = open(&song);
        again.undo_file_open(&undo).unwrap();
        assert!(again.undo(), "{:?}", again.doc.warnings);
        assert_eq!(whole(&again), looped, "the undo file");
    }

    /// The route that closes the loop is silent, and each other one sounds:
    /// the song sounds as if the compressor listened to a silent part.
    #[test]
    fn a_song_with_a_loop_through_a_side_chain_plays_all_but_the_side_chain() {
        let dir = tempfile::tempdir().unwrap();
        let render = |key: &str| {
            let song = dir.path().join(key);
            song_with_key(key).project_save(Some(&song), Default::default()).unwrap();
            let file = dir.path().join(format!("{key}.wav"));
            let opts = crate::session::RenderOpts { end: Some(1.0), tail: 0.0, ..Default::default() };
            open(&song).render(&file, &opts).unwrap();
            std::fs::read(file).unwrap()
        };
        let looped = render("Bass");
        assert!(looped[44..].iter().any(|byte| *byte != 0), "it sounds");
        assert!(looped == render("Quiet"), "the two songs sound the same");
    }

    /// A song in `library` with the part Choir, whose send with a lane goes
    /// to Room there. Gives the folder of Choir.
    fn choir_folder(library: &Path) -> PathBuf {
        let mut session = null_session();
        let [choir, room] = ["Choir", "Room"].map(|name| add(&mut session, name));
        send(&mut session, choir, room, -20.0);
        let lane = Lane { points: vec![(0.0, -30.0), (4.0, 0.0)], ..Lane::new(session.doc.new_id(), LaneBase::Curve) };
        session.doc.edit(|p| {
            let node = p.part(choir).unwrap().send_nodes().next().unwrap().0;
            p.part_mut(choir).unwrap().add_lane(lane, &Target::Send { node, param: SendParam::Level });
            Ok(())
        }).unwrap();
        session.project_save(Some(library), Default::default()).unwrap();
        library.join("parts/Choir")
    }

    /// A saved song in `song` of the parts `names`, and Choir from outside.
    fn song_with_choir(song: &Path, choir: &Path, names: [&str; 2]) -> (Session, [Id; 3]) {
        let mut session = null_session();
        let [first, second] = names.map(|name| add(&mut session, name));
        let choir = session.part_import_folder(choir, None).unwrap();
        session.checkpoint();
        session.project_save(Some(song), Default::default()).unwrap();
        (session, [first, second, choir])
    }

    /// Bass sends to Choir, a part from outside, and Bus plays into Bass. A
    /// person writes a wire from Choir into the file of Bus.
    #[test]
    fn a_route_from_an_outside_part_is_in_a_loop_as_the_others_are() {
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("song");
        let (mut session, [bass, bus, choir]) = song_with_choir(&song, &choir_folder(&dir.path().join("library")), ["Bass", "Bus"]);
        send(&mut session, bass, choir, -7.0);
        session.doc.edit(|p| { p.set_output(bus, Some(bass)); Ok(()) }).unwrap();
        save(&mut session);
        let file = song.join("parts/Bus/devices.chain");
        let text = std::fs::read_to_string(&file).unwrap();
        std::fs::write(&file, format!("{text}@\"Choir\" -> #{bus}\n")).unwrap();
        for time in 1..=2 {
            let mut again = open(&song);
            let [said] = &again.doc.warnings[..] else { panic!("open {time}: {:?}", again.doc.warnings) };
            assert!(said.starts_with("the send from Bass to Choir is left out, because it makes a loop: Bass > Choir > Bus > Bass."), "open {time}: {said}");
            assert_eq!((sends(&again, bass), again.doc.project.output(choir)), (vec![], Some(bus)), "open {time}");
            save(&mut again);
        }
        let mut again = open(&song);
        again.doc.edit(|p| { p.set_output(choir, None); Ok(()) }).unwrap();
        save(&mut again);
        assert_eq!(sends(&open(&song), bass), [(choir, -7.0)], "the send is back without the output");
    }

    /// What the part `choir` has of links: its group, its output and its sends.
    fn links_of_choir(session: &Session, choir: Id) -> (Option<Id>, Option<Id>, Vec<(Id, f64)>) {
        let project = &session.doc.project;
        (project.part(choir).unwrap().parent, project.output(choir), sends(session, choir))
    }

    /// Two songs use the folder of Choir, each with its own routes. The song
    /// of the folder has others.
    #[test]
    fn two_songs_with_one_part_folder_have_each_their_own_routes_of_the_part() {
        let dir = tempfile::tempdir().unwrap();
        let library = dir.path().join("library");
        let folder = choir_folder(&library);
        let before = files_under(&library);
        let songs = [("first", -3.0), ("second", -9.0)].map(|(name, level)| {
            let song = dir.path().join(name);
            let (mut session, [group, hall, choir]) = song_with_choir(&song, &folder, ["Group", "Hall"]);
            session.doc.part_set(choir, PartChange::Parent(Some(group))).unwrap();
            session.checkpoint();
            send(&mut session, choir, hall, level);
            save(&mut session);
            (song, [group, hall, choir], level)
        });
        for (song, [group, hall, choir], level) in songs {
            let mut again = open(&song);
            assert_eq!(links_of_choir(&again, choir), (Some(group), Some(group), vec![(hall, level)]));
            assert_eq!(again.doc.project.part(choir).unwrap().source.as_deref(), Some(&*folder), "a group and a send keep the part from outside");
            let files = song_files(&song);
            save(&mut again);
            assert_eq!(song_files(&song), files);
        }
        assert_eq!(files_under(&library), before, "the folder of the other song");
    }

    /// The song of the folder gives Choir and Room other names, and while the
    /// folder is away the user makes a part with the old name of Choir.
    #[test]
    fn the_routes_of_an_outside_part_are_its_own_when_its_name_changes() {
        let dir = tempfile::tempdir().unwrap();
        let (library, away, song) = (dir.path().join("library"), dir.path().join("away"), dir.path().join("song"));
        let (mut session, [bass, bus, choir]) = song_with_choir(&song, &choir_folder(&library), ["Bass", "Bus"]);
        let room = session.part_import_folder(&library.join("parts/Room"), None).unwrap();
        session.checkpoint();
        send(&mut session, bass, choir, -7.0);
        send(&mut session, choir, room, -5.0);
        session.doc.edit(|p| { p.set_output(choir, Some(bus)); Ok(()) }).unwrap();
        save(&mut session);
        std::fs::rename(&library, &away).unwrap();
        let mut session = open_without(&song);
        let new = add(&mut session, "Choir");
        save(&mut session);
        std::fs::rename(&away, &library).unwrap();
        for (name, now) in [("Choir", "Voices"), ("Room", "Space")] {
            let file = library.join("parts").join(name).join("part.json");
            let text = std::fs::read_to_string(&file).unwrap();
            std::fs::write(&file, text.replace(&format!("{name:?}"), &format!("{now:?}"))).unwrap();
        }
        for time in 1..=2 {
            let mut again = open(&song);
            assert_eq!(again.doc.warnings, Vec::<String>::new(), "open {time}");
            assert_eq!(names(&again), ["Bass", "Bus", "Voices", "Space", "Choir"], "open {time}");
            assert_eq!((sends(&again, bass), links_of_choir(&again, choir)), (vec![(choir, -7.0)], (None, Some(bus), vec![(room, -5.0)])), "open {time}");
            assert_eq!(again.doc.project.output(new), None, "open {time}");
            save(&mut again);
        }
    }

    /// The song of the folder gives Choir another name, and a save writes some
    /// files of the song that uses it.
    #[test]
    fn a_save_of_some_files_keeps_the_routes_of_an_outside_part_with_a_new_name() {
        for only in ["project.toml", "parts/Bass/devices.chain", "parts/Bus/devices.chain"] {
            let dir = tempfile::tempdir().unwrap();
            let (library, song) = (dir.path().join("library"), dir.path().join("song"));
            let folder = choir_folder(&library);
            let (mut session, [bass, bus, choir]) = song_with_choir(&song, &folder, ["Bass", "Bus"]);
            session.doc.edit(|p| { p.set_output(choir, Some(bus)); Ok(()) }).unwrap();
            send(&mut session, choir, bass, -5.0);
            save(&mut session);
            let file = folder.join("part.json");
            let text = std::fs::read_to_string(&file).unwrap();
            std::fs::write(&file, text.replace("\"Choir\"", "\"Voices\"")).unwrap();
            open(&song).project_save_files(&[only.into()], ChangedOutside::Refuse).unwrap();
            let again = open(&song);
            assert_eq!(again.doc.warnings, Vec::<String>::new(), "{only}");
            assert_eq!(links_of_choir(&again, choir), (None, Some(bus), vec![(bass, -5.0)]), "{only}");
        }
    }

    /// Choir plays into Bass, and Bus into Choir. While the folder of Choir is
    /// away, the user sends Bass to Bus, and a save writes the files of these
    /// two. The new route wins when the folder is back.
    #[test]
    fn a_route_from_when_an_outside_part_was_away_wins_in_a_loop() {
        let dir = tempfile::tempdir().unwrap();
        let (library, away, song) = (dir.path().join("library"), dir.path().join("away"), dir.path().join("song"));
        let (mut session, [bass, bus, choir]) = song_with_choir(&song, &choir_folder(&library), ["Bass", "Bus"]);
        session.doc.edit(|p| { p.set_output(choir, Some(bass)); p.set_output(bus, Some(choir)); Ok(()) }).unwrap();
        save(&mut session);
        std::fs::rename(&library, &away).unwrap();
        let mut session = open_without(&song);
        send(&mut session, bass, bus, -1.0);
        let files = ["Bass", "Bus"].map(|name| Path::new("parts").join(name).join("devices.chain"));
        session.project_save_files(&files, ChangedOutside::Refuse).unwrap();
        std::fs::rename(&away, &library).unwrap();
        for time in 1..=2 {
            let mut again = open(&song);
            let [said] = &again.doc.warnings[..] else { panic!("open {time}: {:?}", again.doc.warnings) };
            assert!(said.starts_with("the output from Bus to Choir is left out, because it makes a loop"), "open {time}: {said}");
            assert_eq!((sends(&again, bass), again.doc.project.output(choir)), (vec![(bus, -1.0)], Some(bass)), "open {time}");
            save(&mut again);
        }
    }

    /// The song of Choir and its routes becomes a subproject of another song,
    /// which then makes it its own: the list of parts of the subproject has the
    /// links of Choir.
    #[test]
    fn an_outside_part_of_a_subproject_keeps_its_routes() {
        let dir = tempfile::tempdir().unwrap();
        let (inner, outer) = (dir.path().join("inner"), dir.path().join("outer"));
        let (mut session, [bus, hall, choir]) = song_with_choir(&inner, &choir_folder(&dir.path().join("library")), ["Bus", "Hall"]);
        session.doc.edit(|p| { p.set_output(choir, Some(bus)); Ok(()) }).unwrap();
        send(&mut session, choir, hall, -4.0);
        save(&mut session);
        let mut session = null_session();
        let row = add(&mut session, "Row");
        let nest = session.nest_import(&inner).unwrap();
        session.clip_add(row, ClipOpts { nest: Some(nest), start: 0.0, ..ClipOpts::default() }).unwrap();
        session.nest_own(nest).unwrap();
        session.checkpoint();
        session.project_save(Some(&outer), Default::default()).unwrap();
        let again = open(&outer);
        let part = |name: &str| again.doc.project.all_parts().find(|part| part.name == name).unwrap().clone();
        let choir = part("Choir");
        assert!(choir.source.is_some() && choir.nest == Some(nest));
        assert_eq!(links_of_choir(&again, choir.id()), (None, Some(part("Bus").id()), vec![(part("Hall").id(), -4.0)]));
    }

    /// An undo and a redo over a save, and a save under another name.
    #[test]
    fn the_routes_of_an_outside_part_are_in_each_state_that_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let (song, copy) = (dir.path().join("song"), dir.path().join("copy"));
        let (mut session, [bus, hall, choir]) = song_with_choir(&song, &choir_folder(&dir.path().join("library")), ["Bus", "Hall"]);
        let before = song_files(&song);
        session.doc.edit(|p| { p.set_output(choir, Some(bus)); Ok(()) }).unwrap();
        send(&mut session, choir, hall, -4.0);
        save(&mut session);
        let routed = song_files(&song);
        assert!(session.undo());
        save(&mut session);
        assert_eq!(song_files(&song), before, "the undo");
        assert!(session.redo());
        save(&mut session);
        assert_eq!(song_files(&song), routed, "the redo");
        session.project_save(Some(&copy), Default::default()).unwrap();
        assert_eq!(links_of_choir(&open(&copy), choir), (None, Some(bus), vec![(hall, -4.0)]));
    }

    /// An edit in the step that imports the part is an edit of the part, and
    /// the project then has all of it: the lane that the folder has for its own
    /// send moves no send of the song.
    #[test]
    fn a_part_that_is_edited_in_the_step_of_its_import_is_the_songs_own() {
        let dir = tempfile::tempdir().unwrap();
        let folder = choir_folder(&dir.path().join("library"));
        let song = dir.path().join("song");
        let mut session = null_session();
        let bass = add(&mut session, "Bass");
        let choir = session.part_import_folder(&folder, None).unwrap();
        send(&mut session, choir, bass, -4.0);
        session.doc.edit(|p| { p.part_mut(choir).unwrap().set_volume(-3.0); Ok(()) }).unwrap();
        session.checkpoint();
        session.project_save(Some(&song), Default::default()).unwrap();
        let again = open(&song);
        let part = again.doc.project.part(choir).unwrap();
        assert_eq!((part.source.as_ref(), part.volume(), sends(&again, choir)), (None, -3.0, vec![(bass, -4.0)]));
        assert_eq!((part.curve_lanes().count(), part.graph.lane_wires.len()), (1, 0));
    }

    /// Bass sends to Strings and is out. The user makes a folder of Strings:
    /// the wire has no place when Bass is back, and the message names it.
    #[test]
    fn a_route_into_a_part_that_became_a_folder_is_named() {
        let dir = tempfile::tempdir().unwrap();
        let song = dir.path().join("song");
        let mut session = null_session();
        let [bass, strings] = ["Bass", "Strings"].map(|name| add(&mut session, name));
        send(&mut session, bass, strings, -3.0);
        session.project_save(Some(&song), Default::default()).unwrap();
        let file = song.join("parts/Bass/part.json");
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, "{").unwrap();
        let mut session = open_without(&song);
        session.doc.node_set(strings, serde_json::from_value(json!({ "role": "folder" })).unwrap()).unwrap();
        save(&mut session);
        std::fs::write(&file, &whole).unwrap();
        let again = open(&song);
        let said = format!("the wire @\"Bass#s1\" -> #{strings} goes into a folder, which takes no sound. Send the sound to a part in the folder or to a group: it is left out");
        assert!(again.doc.warnings[0].ends_with(&said), "{:?}", again.doc.warnings);
        assert_eq!(sends(&again, bass), []);
    }

    /// Bass plays into Cellos. While Cellos is out, the user puts Bass into
    /// the group Strings: Bass stays there when Cellos is back.
    #[test]
    fn a_part_that_moved_to_a_group_does_not_go_back_to_its_old_output() {
        let dir = tempfile::tempdir().unwrap();
        let (song, parts) = linked_song(dir.path());
        let mut session = open(&song);
        session.doc.edit(|p| { p.set_sends(parts.bass, &[]); p.set_output(parts.bass, Some(parts.cellos)); Ok(()) }).unwrap();
        save(&mut session);
        let file = song.join("parts/Cellos/part.json");
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, "{").unwrap();
        let mut session = open_without(&song);
        session.doc.edit(|p| { p.part_mut(parts.bass).unwrap().parent = Some(parts.strings); Ok(()) }).unwrap();
        save(&mut session);
        std::fs::write(&file, &whole).unwrap();
        let again = open(&song);
        assert_eq!(again.doc.project.output(parts.bass), Some(parts.strings));
        assert_eq!(again.doc.warnings, Vec::<String>::new());
    }

    /// Hall is in the group Cellos, and Cellos in Strings. While Cellos is out,
    /// the user sends Strings to Hall. The groups make a loop with that send, so
    /// a group from before goes, and not the send.
    #[test]
    fn a_new_send_stays_when_the_groups_of_a_part_that_comes_back_make_a_loop_with_it() {
        let dir = tempfile::tempdir().unwrap();
        let (song, parts) = linked_song(dir.path());
        let mut session = open(&song);
        session.doc.edit(|p| {
            p.set_sends(parts.cellos, &[]);
            p.part_mut(parts.hall).unwrap().parent = Some(parts.cellos);
            p.device_mut(p.part(parts.hall).unwrap().devices()[0].id).unwrap().sidechain = None;
            Ok(())
        }).unwrap();
        save(&mut session);
        let file = song.join("parts/Cellos/part.json");
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, "{").unwrap();
        let mut session = open_without(&song);
        send(&mut session, parts.strings, parts.hall, -1.0);
        save(&mut session);
        std::fs::write(&file, &whole).unwrap();
        for time in ["the return", "the next open"] {
            let mut again = open(&song);
            assert_eq!(sends(&again, parts.strings), [(parts.hall, -1.0)], "{time}");
            assert_eq!(again.doc.warnings.len(), 1, "{time}: {:?}", again.doc.warnings);
            assert!(again.doc.warnings[0].starts_with("Cellos is not in the group Strings, because it makes a loop: Cellos > Strings > Hall > Cellos."), "{time}: {:?}", again.doc.warnings);
            save(&mut again);
        }
    }

    /// The side-chain of Hall comes from Cellos. Hall and Violas are out, and
    /// the user makes a new Cellos in place of the old one. Hall comes back
    /// before Violas: its side-chain is not from the new part.
    #[test]
    fn a_link_to_a_deleted_part_does_not_go_to_a_new_part_with_its_name() {
        let dir = tempfile::tempdir().unwrap();
        let (song, parts) = linked_song(dir.path());
        let files = ["Hall", "Violas"].map(|name| song.join("parts").join(name).join("part.json"));
        let whole = files.clone().map(|file| std::fs::read(file).unwrap());
        files.iter().for_each(|file| std::fs::write(file, "{").unwrap());
        let mut session = open_without(&song);
        session.doc.part_remove(parts.cellos).unwrap();
        add(&mut session, "Cellos");
        save(&mut session);
        for (file, whole) in files.iter().zip(whole) {
            std::fs::write(file, whole).unwrap();
            let mut session = open_without(&song);
            assert_eq!(session.doc.project.part(parts.hall).unwrap().devices()[0].sidechain, None, "{}", file.display());
            save(&mut session);
        }
        assert_eq!(open(&song).doc.warnings, Vec::<String>::new());
    }

    /// The user deletes the clips of two subprojects while Cellos is out: both
    /// go to `unused/`. Cellos plays one of them, which comes back with it.
    #[test]
    fn a_deleted_subproject_comes_back_only_with_a_part_that_plays_it() {
        let dir = tempfile::tempdir().unwrap();
        let (song, parts) = linked_song(dir.path());
        let mut session = open(&song);
        let coda = *session.doc.project.nests.keys().next().unwrap();
        let verse = session.doc.nest_add(NestOpts { name: Some("Verse".into()), length: Some(4.0), ..NestOpts::default() }).unwrap();
        let clips = [(coda, 32.0), (verse, 40.0)].map(|(nest, start)| session.clip_add(parts.drums, ClipOpts { nest: Some(nest), start, ..ClipOpts::default() }).unwrap());
        save(&mut session);
        let file = song.join("parts/Cellos/part.json");
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, "{").unwrap();

        let mut session = open_without(&song);
        clips.into_iter().for_each(|clip| session.doc.clip_remove(clip).unwrap());
        save(&mut session);
        let mut session = open_without(&song);
        save(&mut session);
        let there = |folder: &str| ["Coda", "Verse"].map(|name| song.join(folder).join(name).join("nest.toml").exists());
        assert_eq!((there("nests"), there("unused/nests")), ([false; 2], [true; 2]));

        std::fs::write(&file, &whole).unwrap();
        for time in ["the return", "the next open"] {
            let mut again = open(&song);
            assert_eq!(again.doc.warnings, Vec::<String>::new(), "{time}");
            assert_eq!(again.doc.project.nests.keys().copied().collect::<Vec<_>>(), [coda], "{time}");
            save(&mut again);
            assert_eq!(there("nests"), [true, false], "{time}");
        }
    }

    /// A part folder outside the song is not there for a time. The user
    /// renames the parts that it is linked to: its file names none of them, and
    /// each link comes back. A part that the user put into a group stays
    /// there.
    #[test]
    fn the_links_of_a_part_from_outside_follow_the_new_names() {
        let dir = tempfile::tempdir().unwrap();
        let (song, parts) = linked_song(dir.path());
        let (library, away) = (dir.path().join("library"), dir.path().join("away"));
        let mut session = null_session();
        add(&mut session, "Choir");
        session.project_save(Some(&library), Default::default()).unwrap();
        let mut session = open(&song);
        let choir = session.part_import_folder(&library.join("parts/Choir"), None).unwrap();
        send(&mut session, parts.bass, choir, -5.0);
        session.doc.edit(|p| { p.set_output(parts.hall, Some(choir)); p.set_output(parts.drums, Some(choir)); Ok(()) }).unwrap();
        save(&mut session);
        std::fs::rename(&library, &away).unwrap();

        let mut session = open_without(&song);
        rename(&mut session, parts.bass, "Low");
        rename(&mut session, parts.hall, "Room");
        session.doc.edit(|p| { p.part_mut(parts.drums).unwrap().parent = Some(parts.strings); Ok(()) }).unwrap();
        save(&mut session);
        let mut session = open_without(&song);
        save(&mut session);
        std::fs::rename(&away, &library).unwrap();
        let again = open(&song);
        assert_eq!(again.doc.warnings, Vec::<String>::new());
        assert_eq!(sends(&again, parts.bass).last(), Some(&(choir, -5.0)));
        let project = &again.doc.project;
        assert_eq!((project.output(parts.hall), project.output(parts.drums)), (Some(choir), Some(parts.strings)));
    }

    /// The links are kept in each state of the undo history, before and
    /// after a save and a read that brings the part back.
    #[test]
    fn an_undo_over_a_save_keeps_the_links_of_the_part() {
        let dir = tempfile::tempdir().unwrap();
        let (song, parts) = linked_song(dir.path());
        let before = song_files(&song);
        let file = song.join("parts/Cellos/part.json");
        let whole = std::fs::read(&file).unwrap();
        std::fs::write(&file, "{").unwrap();
        let mut session = open_without(&song);
        add(&mut session, "Horns");
        save(&mut session);
        std::fs::write(&file, &whole).unwrap();
        session.project_reload().unwrap();
        assert_eq!(session.project_left_out(), []);
        let levels = |session: &Session| session.doc.project.sends(parts.bass).iter().map(|send| send.level).collect::<Vec<_>>();
        assert_eq!(levels(&session), [-3.0, -9.0, -12.0, 0.0], "after the read");
        save(&mut session);
        assert!(session.undo(), "the read");
        assert_eq!(session.project_left_out().len(), 1);
        assert!(session.undo(), "the new part");
        save(&mut session);
        assert_eq!(song_files(&song), before, "the state of the open");
        assert!(session.redo() && session.redo());
        assert_eq!(session.project_left_out(), []);
        assert_eq!(levels(&session), [-3.0, -9.0, -12.0, 0.0]);
    }

    /// A save under another name is a song of its own: it opens with no
    /// problem, and names nothing of the part.
    #[test]
    fn a_copy_under_another_name_has_no_trace_of_the_part() {
        let dir = tempfile::tempdir().unwrap();
        let (song, _) = linked_song(dir.path());
        std::fs::write(song.join("parts/Cellos/part.json"), "{").unwrap();
        let mut session = open_without(&song);
        let copy = dir.path().join("copy");
        session.project_save(Some(&copy), Default::default()).unwrap();
        assert_eq!(session.project_left_out(), [], "the copy has each of its parts");
        assert_eq!(open(&copy).doc.warnings, Vec::<String>::new());
        let named: Vec<PathBuf> = song_files(&copy).into_iter().filter(|(_, text)| text.contains("Cellos")).map(|(file, _)| file).collect();
        assert_eq!(named, Vec::<PathBuf>::new());
    }

    /// A safety copy has only the project. Its recovery reads the links from
    /// the folder again.
    #[test]
    fn a_recovered_copy_keeps_the_links_of_the_part() {
        let dir = tempfile::tempdir().unwrap();
        let (song, _) = linked_song(dir.path());
        let before = song_files(&song);
        std::fs::write(song.join("parts/Cellos/part.json"), "{").unwrap();
        let copy = dir.path().join("copy.json");
        open_without(&song).project_backup(&copy, &RecoveryNote::default()).unwrap();
        let mut session = null_session();
        session.project_recover(&copy, Some(&song.join(PROJECT_FILE))).unwrap();
        session.project_save(None, ChangedOutside::WriteOver).unwrap();
        let mut after = song_files(&song);
        after.insert("parts/Cellos/part.json".into(), before[Path::new("parts/Cellos/part.json")].clone());
        assert_eq!(after, before);
    }

    fn files_under(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        use crate::session::project_files::ProjectFiles;
        DiskFiles.files_under(folder).into_iter().map(|file| (file.clone(), std::fs::read(&file).unwrap())).collect()
    }
}
