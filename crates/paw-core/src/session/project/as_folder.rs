//! The project kept as a folder: open, recover and save it, list its
//! files, and save some of them. The files are in `session/folder.rs`.

use super::*;
use crate::session::folder::{self, ChangedOutside, CommitScope, Committed, Layout, PROJECT_FILE, SaveFolder};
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
        let mut layout = folder::layout(&project, &transport, self.opened.screen.as_ref(), &SaveFolder::on_disk(&dir, &self.places.home))?;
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
        let read = folder::read_with(&DiskFiles, &self.places.home, &dir, head)?;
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
        let mut layout = folder::layout(&project, &transport, self.opened.screen.as_ref(), &SaveFolder::on_disk(&dir, &self.places.home))?;
        self.add_media_file(&mut layout, &dir);
        let known = self.opened.known.of(&dir, &self.doc.project);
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
