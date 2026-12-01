//! Where the session finds and keeps the files that are not in the
//! project.

use std::path::PathBuf;

use paw_proto::dirs::Dirs;

use super::folder;

/// The folders and files of the user that the session uses. The kernel
/// sets them once, at the start.
#[derive(Default)]
pub(crate) struct Places {
    /// The home folder that `~/` names in the project's files, from
    /// `KernelOpts::home`; none until the kernel sets it.
    pub(crate) home: folder::Home,
    /// The user's base directories: where the recordings of a project with
    /// no file, the safety copy of a panic and the caches go. From
    /// `KernelOpts::dirs`; none until the kernel sets them (the temporary
    /// directory).
    pub(crate) dirs: Dirs,
    /// Where the devices chosen with
    /// [`audio_use`](super::Session::audio_use) are remembered, or `None`
    /// not to remember them.
    pub(crate) device_file: Option<PathBuf>,
}
