//! The project that is open: where its file is, the screen that it keeps,
//! how the next project opens, and the project put aside.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;

use super::folder::{Layout, LeftOutParts, Orphan};
use super::project_files::{Contents, KnownFiles};
use super::{Transport, loading, undo_file};
use crate::history::{History, StateId};
use crate::model::{Id, PartLane, Project};

/// The open project's place and what goes with it from one open to the
/// next.
#[derive(Default)]
pub(crate) struct Opened {
    /// The file or folder of the project, or `None` for a project that is
    /// not saved.
    pub(crate) path: Option<PathBuf>,
    /// The screen the project file keeps (`ProjectFile::screen`).
    pub(crate) screen: Option<Value>,
    /// How the next project opened is to be opened (plugins offline).
    pub(super) open_opts: loading::OpenOpts,
    /// The project put aside while a scratch one is open: see
    /// [`Session::project_shelve`](super::Session::project_shelve).
    pub(super) shelf: Option<Shelf>,
    /// The files of the project folder that the session knows.
    pub(super) known: Known,
    /// The files of the takes that the safety copy of the project names and
    /// that could not become clips.
    pub(super) takes_left: Vec<PathBuf>,
}

/// The files of a project folder that the session knows: the files that
/// its open read and the files that its saves wrote, by their path in the
/// folder, each with what it held then. A full save moves to `unused/`
/// only a file that the session knows, and a save writes over a known file
/// only when it still holds that (`folder::CommitScope`).
#[derive(Clone, Debug, Default)]
pub(crate) struct Known {
    /// The folder as [`same_folder`] gives it, or an empty path before an
    /// open or a save of one.
    dir: PathBuf,
    files: KnownFiles,
    /// The files that the open found in the folders that paw manages and
    /// did not read, because no file of the project names them.
    orphans: Vec<Orphan>,
    /// The parts of the song that a read left out, because it could not
    /// read them, and the links that make a loop: those of the open, then those of each read of the changed
    /// files, with the undo state that the read made. They are true in the
    /// states after it.
    left_out: Vec<(StateId, Arc<LeftOutParts>)>,
    /// The folder of `left_out`, as `dir`: a recovered safety copy leaves
    /// parts out of a folder that the session did not open.
    left_out_of: PathBuf,
    /// The lane folders that [`Session::lane_adopt`](super::Session::lane_adopt)
    /// read and that no save wrote since.
    adopted: Vec<Adopted>,
}

/// A lane folder that the session read into a part after the open.
#[derive(Clone, Debug)]
struct Adopted {
    /// Its place, as [`Orphan::path`] gives it.
    path: PathBuf,
    files: KnownFiles,
    part: Id,
    /// The ids of the lanes that the read gave the part.
    lanes: Vec<Id>,
}

impl Adopted {
    /// Whether the part still has a lane of the read: an undo takes them
    /// away, and the folder is an orphan again.
    fn is_live(&self, project: &Project) -> bool {
        project.part(self.part).is_some_and(|part| {
            part.lanes.iter().any(|lane| matches!(lane, PartLane::Clips(clips) if self.lanes.contains(&clips.id.get())))
        })
    }
}

/// `dir` with each link and each `..` resolved, so that two names of one
/// folder are equal: `dir` itself when the folder is not there.
pub(crate) fn same_folder(dir: &Path) -> PathBuf {
    std::fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf())
}

impl Known {
    /// The files that the open of the folder `dir` read, and the files
    /// that it did not read.
    pub(crate) fn read(dir: &Path, files: KnownFiles, orphans: Vec<Orphan>) -> Self {
        Self { dir: same_folder(dir), files, orphans, ..Self::default() }
    }

    /// Keep `left_out` as the parts of the folder `dir` that the project
    /// does not have, because they cannot be read, from the undo state
    /// `state` on.
    pub(crate) fn leave_out(&mut self, dir: &Path, left_out: LeftOutParts, state: StateId) {
        self.left_out_of = same_folder(dir);
        self.left_out.clear();
        if !left_out.is_empty() {
            self.left_out.push((state, Arc::new(left_out)));
        }
    }

    /// Take in a read of the changed files of the folder `dir`, which made
    /// the undo state `state` and could not read `left_out`: the other parts
    /// that were left out are back from that state on.
    pub(crate) fn read_again(&mut self, dir: &Path, left_out: LeftOutParts, state: StateId) {
        if self.left_out.is_empty() {
            self.leave_out(dir, left_out, state);
        } else if self.left_out_of == same_folder(dir) {
            self.left_out.push((state, Arc::new(left_out)));
        }
    }

    /// The parts of the folder `dir` that each read left out, with the undo
    /// state of the read, the open first: none for another folder, where a
    /// save writes a copy without them.
    pub(crate) fn left_out(&self, dir: &Path) -> &[(StateId, Arc<LeftOutParts>)] {
        if self.left_out_of == same_folder(dir) { &self.left_out } else { &[] }
    }

    /// The files that the open did not read, but for the lane folders that
    /// a part of `project` holds now.
    pub(crate) fn orphans<'a>(&'a self, project: &'a Project) -> impl Iterator<Item = &'a Orphan> {
        self.orphans
            .iter()
            .filter(move |orphan| !self.adopted.iter().any(|adopted| adopted.path == orphan.path && adopted.is_live(project)))
    }

    /// The files known in the folder `dir` for a save of `project` as the
    /// files of `layout`: none for a folder that the session did not open or
    /// save, and none that the save is to leave where it is for a part of
    /// `left_out`.
    pub(crate) fn of(&self, dir: &Path, project: &Project, left_out: &LeftOutParts, layout: &Layout) -> KnownFiles {
        if self.dir != same_folder(dir) {
            return KnownFiles::new();
        }
        let live = self.adopted.iter().filter(|adopted| adopted.is_live(project));
        self.files.iter().chain(live.flat_map(|adopted| &adopted.files))
            .filter(|(rel, _)| layout.files.contains_key(*rel) || !left_out.holds(rel))
            .map(|(rel, held)| (rel.clone(), *held))
            .collect()
    }

    /// Take in a save of `project` in the folder `dir`: `kept` are the
    /// files of the project that are now on the disk as it has them, with
    /// their bytes, and `gone` the files that left their place. A lane
    /// folder that a part holds is known from now on, and is not an orphan
    /// any more.
    pub(crate) fn saved<'a>(
        &mut self,
        dir: &Path,
        project: &Project,
        kept: impl IntoIterator<Item = (&'a PathBuf, &'a Vec<u8>)>,
        gone: impl IntoIterator<Item = &'a PathBuf>,
    ) {
        if self.dir != same_folder(dir) {
            let (left_out, left_out_of) = (std::mem::take(&mut self.left_out), std::mem::take(&mut self.left_out_of));
            *self = Self { left_out, left_out_of, ..Self::read(dir, KnownFiles::new(), Vec::new()) };
        }
        let (live, waiting): (Vec<Adopted>, Vec<Adopted>) = std::mem::take(&mut self.adopted).into_iter().partition(|adopted| adopted.is_live(project));
        self.adopted = waiting;
        for adopted in live {
            self.orphans.retain(|orphan| orphan.path != adopted.path);
            self.files.extend(adopted.files);
        }
        for rel in gone {
            self.files.remove(rel);
        }
        self.files.extend(kept.into_iter().map(|(rel, bytes)| (rel.clone(), Contents::of(bytes))));
    }

    /// Take in the files of the lane folder at `path` in the folder `dir`
    /// that the session read into the part `part` as the lanes `lanes`.
    pub(crate) fn adopted(&mut self, dir: &Path, path: &Path, files: KnownFiles, part: Id, lanes: Vec<Id>) {
        if self.dir == same_folder(dir) {
            self.adopted.push(Adopted { path: path.to_path_buf(), files, part, lanes });
        }
    }

    /// Take in the files that the session read in the folder `dir` after
    /// the open.
    pub(crate) fn read_more(&mut self, dir: &Path, files: KnownFiles) {
        if self.dir == same_folder(dir) {
            self.files.extend(files);
        }
    }

    /// Take the files of the folder `dir` that `takes` names as they are on
    /// the disk now for what the session read: the next save writes over
    /// them.
    pub(crate) fn accept(&mut self, dir: &Path, takes: impl Fn(&Path) -> bool) {
        if self.dir != same_folder(dir) {
            return;
        }
        for (rel, held) in &mut self.files {
            if takes(rel) && let Ok(bytes) = std::fs::read(dir.join(rel)) {
                *held = Contents::of(&bytes);
            }
        }
    }
}

/// An open project, with its undo history, put aside whole.
pub(super) struct Shelf {
    pub project: Project,
    pub history: History<Project>,
    pub touched: bool,
    pub transport: Transport,
    pub position: f64,
    pub path: Option<PathBuf>,
    /// The states of its undo tree that are still only in its undo file.
    pub lazy: undo_file::Lazy,
    /// The gate of the bakes was open: it opens again when the project
    /// comes back.
    pub bakes_open: bool,
    /// The files of its folder that the session knows.
    pub known: Known,
    pub takes_left: Vec<PathBuf>,
}
