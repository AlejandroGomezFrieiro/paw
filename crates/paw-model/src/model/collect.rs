//! The rules that make what a project reads from outside its folder the
//! project's own: the parts read from a part folder, the chains read
//! from a chain file, the clips read from a MIDI clip file, and the
//! subprojects that refer to a project folder. `:collect` applies the
//! first three to the open project ([`crate::document::Document`]), and
//! `:pack` applies all of them to a copy of it.

use std::path::Path;
use std::sync::Arc;

use super::Project;

impl Project {
    /// Make every part read from a folder outside the project, and every
    /// chain read from a file outside it, the project's own: each keeps
    /// where it came from in its `origin`. Returns how many parts and
    /// how many chains. Run before [`Self::collect_clips`], which then
    /// takes such a part's clips.
    pub fn collect_parts(&mut self) -> (usize, usize) {
        let (mut parts, mut chains) = (0, 0);
        for part in &mut self.parts {
            if part.source.is_none() && part.chain_source.is_none() {
                continue;
            }
            let part = Arc::make_mut(part);
            if part.source.is_some() {
                part.origin = part.source.take();
                parts += 1;
            }
            if part.chain_source.is_some() {
                part.chain_origin = part.chain_source.take();
                chains += 1;
            }
        }
        (parts, chains)
    }

    /// Make every clip that refers to a file outside the project the
    /// project's own. Returns how many. `is_file` says whether a clip's
    /// file is there: a clip whose file is not is left as it is.
    pub fn collect_clips(&mut self, is_file: impl Fn(&Path) -> bool) -> usize {
        let ids: Vec<u64> = self
            .all_parts()
            .flat_map(|t| t.clips.iter().chain(&t.cues))
            .filter(|c| c.source.as_ref().is_some_and(|s| is_file(s)))
            .map(|c| c.id)
            .collect();
        for id in &ids {
            if let Some(clip) = self.clip_mut(*id) {
                clip.origin = clip.source.take();
            }
        }
        ids.len()
    }

    /// Make every subproject that refers to a project folder the
    /// project's own, with the subprojects that came with it. Returns
    /// the folders.
    pub fn collect_nests(&mut self) -> Vec<std::path::PathBuf> {
        let mut folders = Vec::new();
        for (top, group) in self.references() {
            folders.extend(self.nest(top).and_then(|n| n.source.clone()));
            self.own_reference(&group);
        }
        folders
    }
}
