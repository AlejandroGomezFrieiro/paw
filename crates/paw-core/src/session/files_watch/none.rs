//! A build without the feature `native` watches no folder: a change made
//! outside paw is not seen until the project opens again.

use std::path::Path;

use super::Change;
use crate::doorbell::Doorbell;

/// No watch: a value of this type cannot be made.
pub(super) enum Watcher {}

impl Watcher {
    pub(super) fn open(_doorbell: &Doorbell) -> Option<Self> {
        None
    }

    pub(super) fn add(&self, _dir: &Path) -> Option<i32> {
        match *self {}
    }

    pub(super) fn remove(&self, _wd: i32) {
        match *self {}
    }

    pub(super) fn read(&self) -> Vec<Change> {
        match *self {}
    }
}
