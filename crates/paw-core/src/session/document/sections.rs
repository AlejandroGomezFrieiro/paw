//! The sections of the project (`model/sections.rs`): files kept as bytes
//! for the extensions and for the project layer of the template store.

use std::sync::Arc;

use anyhow::Result;

use super::Document;
use crate::model::sections::RelPath;

impl Document {
    /// The bytes of the section at `path`, if there is one.
    pub(crate) fn section(&self, path: &RelPath) -> Option<&Arc<[u8]>> {
        self.project.sections.get(path)
    }

    /// The paths of the sections under the folder `prefix`, in order.
    pub(crate) fn section_paths(&self, prefix: &str) -> Vec<String> {
        self.project.sections.under(prefix).map(|p| p.as_str().to_owned()).collect()
    }

    /// Put `bytes` at `path`, or take the section away with `None`, as one
    /// undo step. The same bytes again make no step.
    pub(crate) fn section_set(&mut self, path: RelPath, bytes: Option<Vec<u8>>) -> Result<()> {
        if self.project.sections.holds(&path, bytes.as_deref()) {
            return Ok(());
        }
        self.edit(|p| {
            p.sections.set(path, bytes.map(Arc::from));
            Ok(())
        })
    }
}
