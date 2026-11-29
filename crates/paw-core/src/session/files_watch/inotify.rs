//! The watch of folders with inotify, with the feature `native`.

use std::ffi::OsStr;
use std::mem::MaybeUninit;
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use rustix::fs::inotify;

use super::{Change, ChangeKind};
use crate::doorbell::{Doorbell, Woken};

/// An inotify descriptor that does not block.
pub(super) struct Watcher(OwnedFd);

impl Watcher {
    /// A new descriptor, which rings `doorbell` when it can be read; none
    /// when the system gives none.
    pub(super) fn open(doorbell: &Doorbell) -> Option<Self> {
        let fd = inotify::init(inotify::CreateFlags::NONBLOCK | inotify::CreateFlags::CLOEXEC).ok()?;
        // A loop that cannot watch it looks at the next turn.
        let _ = doorbell.watch(fd.as_raw_fd(), Woken::FILES);
        Some(Self(fd))
    }

    /// Watch the folder `dir`: the number of the watch, or none when the
    /// folder cannot be watched.
    pub(super) fn add(&self, dir: &Path) -> Option<i32> {
        let mask = inotify::WatchFlags::CLOSE_WRITE
            | inotify::WatchFlags::MOVED_TO
            | inotify::WatchFlags::MOVED_FROM
            | inotify::WatchFlags::CREATE
            | inotify::WatchFlags::DELETE
            | inotify::WatchFlags::ONLYDIR;
        inotify::add_watch(&self.0, dir, mask).ok()
    }

    /// Stop the watch `wd`. It may be gone already (its folder was removed).
    pub(super) fn remove(&self, wd: i32) {
        let _ = inotify::remove_watch(&self.0, wd);
    }

    /// The events that the descriptor holds, in the order they came.
    pub(super) fn read(&self) -> Vec<Change> {
        let mut changes = Vec::new();
        let mut buf = [MaybeUninit::<u8>::uninit(); 8192];
        let mut events = inotify::Reader::new(&self.0, &mut buf);
        // The descriptor does not block: an error ends the reading, and
        // so does "nothing more to read". The loop is woken only when it
        // gets more, so it is read to its end.
        while let Ok(event) = events.next() {
            let flags = event.events();
            let name = OsStr::from_bytes(event.file_name().map_or(&[][..], |n| n.to_bytes())).to_os_string();
            let kind = if flags.contains(inotify::ReadFlags::IGNORED) {
                ChangeKind::Ended
            } else if !flags.contains(inotify::ReadFlags::ISDIR) {
                ChangeKind::File
            } else if flags.intersects(inotify::ReadFlags::CREATE | inotify::ReadFlags::MOVED_TO) {
                ChangeKind::FolderArrived
            } else if flags.contains(inotify::ReadFlags::MOVED_FROM) {
                ChangeKind::FolderLeft
            } else {
                ChangeKind::OtherFolder
            };
            changes.push(Change { wd: event.wd(), name, kind });
        }
        changes
    }
}
