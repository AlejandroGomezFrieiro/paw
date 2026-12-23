//! The project kept as a folder: open, recover and save it, list its
//! files, and save some of them. The files are in `session/folder.rs`.

use super::*;
use crate::history::StateId;
use crate::session::folder::{self, BrokenPart, ChangedOutside, CommitScope, Committed, Layout, LeftOut, PROJECT_FILE, SaveFolder};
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
        self.add_media_file(&mut layout, &dir);
        Ok(Some((dir, layout)))
    }

    /// Put `media.json` into the files of the folder `dir`, when the project
    /// uses any file.
    fn add_media_file(&mut self, layout: &mut Layout, dir: &Path) {
        let media = self.media_for_folder(dir);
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
        let known = self.opened.known.of(&dir, &self.doc.project, &left_out);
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
    pub(in crate::session) fn leave_out(&mut self, dir: &Path, left_out: Vec<LeftOut>) {
        const UNSEEN_IDS: u64 = 1_000_000;
        if let Some(last) = left_out.iter().map(|part| part.last_id).max() {
            self.doc.next_id = self.doc.next_id.max(last) + UNSEEN_IDS;
        }
        self.doc.warnings.extend(left_out.iter().map(LeftOut::warning));
        self.opened.known.leave_out(dir, left_out);
    }

    /// The parts of the folder `dir` that the project does not have in the
    /// undo state `state`, because they could not be read.
    pub(in crate::session) fn left_out_at(&self, dir: &Path, state: StateId) -> Vec<LeftOut> {
        let history = &self.doc.undo.history;
        let before = |state: &StateId| history.get(*state).and_then(|state| state.parent);
        let is_back = |part: &LeftOut| std::iter::successors(Some(state), before).any(|state| part.back.contains(&state));
        self.opened.known.left_out(dir).iter().filter(|part| !is_back(part)).cloned().collect()
    }

    /// Leave out the parts of the project folder at `file` that cannot be
    /// read and that the project, which came from a safety copy, does not
    /// have: a save then keeps their files. A part of the copy with the
    /// name of a broken one and an id from its time puts it right.
    pub(in crate::session) fn leave_out_unrecovered(&mut self, file: &Path) {
        if file.file_name().is_none_or(|name| name != PROJECT_FILE) {
            return;
        }
        let mut left_out = self.project_broken_parts(file);
        left_out.retain(|broken| !self.doc.project.song_parts().any(|part| broken.is_older_copy(part)));
        self.leave_out(&folder::dir_of(file), left_out);
    }

    /// The parts of the song in the project folder `path` that cannot be
    /// read, when the rest of the project opens without them. Empty when
    /// each part reads, and when something else stops the open.
    pub(crate) fn project_broken_parts(&self, path: &Path) -> Vec<LeftOut> {
        let Ok(file) = std::path::absolute(folder::project_file(path)) else { return Vec::new() };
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
        self.add_media_file(&mut layout, &dir);
        let known = self.opened.known.of(&dir, &self.doc.project, &left_out);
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
    use crate::session::loading::OpenOpts;
    use crate::session::{PartOpts, WireEnd};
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

    fn files_under(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
        use crate::session::project_files::ProjectFiles;
        DiskFiles.files_under(folder).into_iter().map(|file| (file.clone(), std::fs::read(&file).unwrap())).collect()
    }
}
