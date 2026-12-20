//! The project that is open: where its file is, the screen that it keeps,
//! how the next project opens, and the project put aside.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde_json::Value;

use super::folder::{LANE_FILE, OrphanLane};
use super::{Transport, loading, undo_file};
use crate::history::History;
use crate::model::Project;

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
}

/// The files of a project folder that the session knows: the files that
/// its open read and the files that its saves wrote, by their path in the
/// folder. A full save moves to `unused/` only a file that the session
/// knows (`folder::CommitScope`).
#[derive(Clone, Debug, Default)]
pub(crate) struct Known {
    /// The folder, or an empty path before an open or a save of one.
    dir: PathBuf,
    files: BTreeSet<PathBuf>,
    /// The lane folders that the open found in the part folders and did
    /// not read, because no `part.json` names them.
    orphans: Vec<OrphanLane>,
}

/// The files known in a folder that the session did not open or save.
static NONE_KNOWN: BTreeSet<PathBuf> = BTreeSet::new();

impl Known {
    /// The files that the open of the folder `dir` read, and the lane
    /// folders that it did not read.
    pub(crate) fn read(dir: &Path, files: BTreeSet<PathBuf>, orphans: Vec<OrphanLane>) -> Self {
        Self { dir: dir.to_path_buf(), files, orphans }
    }

    /// The lane folders that the open did not read and that the session
    /// does not know yet: a lane that [`Session::lane_adopt`](super::Session::lane_adopt)
    /// read is known.
    pub(crate) fn orphans(&self) -> impl Iterator<Item = &OrphanLane> {
        self.orphans.iter().filter(|orphan| !self.files.contains(&orphan.folder.join(LANE_FILE)))
    }

    /// The files known in the folder `dir`: none for a folder that the
    /// session did not open or save.
    pub(crate) fn of(&self, dir: &Path) -> &BTreeSet<PathBuf> {
        if self.dir == dir { &self.files } else { &NONE_KNOWN }
    }

    /// Take in a save in the folder `dir`: `kept` are the files of the
    /// project that are now on the disk as it has them, and `gone` the
    /// files that left their place.
    pub(crate) fn saved<'a>(
        &mut self,
        dir: &Path,
        kept: impl IntoIterator<Item = &'a PathBuf>,
        gone: impl IntoIterator<Item = &'a PathBuf>,
    ) {
        if self.dir != dir {
            *self = Self::read(dir, BTreeSet::new(), Vec::new());
        }
        for rel in gone {
            self.files.remove(rel);
        }
        self.files.extend(kept.into_iter().cloned());
    }

    /// Take in the files that the session read in the folder `dir` after
    /// the open.
    pub(crate) fn read_more(&mut self, dir: &Path, files: impl IntoIterator<Item = PathBuf>) {
        if self.dir == dir {
            self.files.extend(files);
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
}
