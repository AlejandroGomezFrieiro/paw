//! The project that is open: where its file is, the screen that it keeps,
//! how the next project opens, and the project put aside.

use std::path::PathBuf;

use serde_json::Value;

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
}
