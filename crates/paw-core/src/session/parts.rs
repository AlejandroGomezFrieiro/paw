//! Parts: what a change of a part does beyond the model. The model's
//! part is in `document/parts.rs`.

use super::*;

impl Session {
    /// Make the changes of `patch` to part `id`, in the order of their keys
    /// ([`Document::part_set`]). A fader or pan knob moved while the song
    /// plays writes automation (`session/write.rs`).
    pub(crate) fn part_patch(&mut self, id: Id, patch: PartPatch) -> Result<()> {
        for change in patch.changes()? {
            if let Some(moved) = self.doc.part_set(id, change)? {
                self.touch(id, moved.target, moved.before, moved.to);
            }
        }
        Ok(())
    }
}

impl Session {
    /// Every id the project gives out now, and the next one it will, so that
    /// parts and devices from outside get ids of their own.
    pub(super) fn used_ids(&self) -> BTreeSet<u64> {
        let mut used: BTreeSet<u64> = self.doc.project.own_ids().into_iter().collect();
        used.insert(self.doc.next_id);
        used
    }

    /// Add the part of a part folder outside the project (one with a
    /// `part.json`), at `index` (from 1; the end when `None`). The project
    /// refers to the folder and keeps no copy, until the part's first edit.
    /// Returns the part's id.
    pub(crate) fn part_import_folder(&mut self, folder: &Path, index: Option<usize>) -> Result<u64> {
        let folder = folder::tidy(&std::path::absolute(folder)?);
        if !folder.join(folder::PART_FILE).is_file() {
            bail!("{} is not a part folder: it has no {}", folder.display(), folder::PART_FILE);
        }
        let mut used = self.used_ids();
        let read = folder::read_part_folder(&project_files::DiskFiles, &self.places.home, &folder, &mut used)?;
        let folder::OutsidePart { part, links, racks, mut problems } = read;
        let mut candidate = self.doc.project.clone();
        let at = index.map_or(usize::MAX, |i| i.saturating_sub(1)).min(candidate.parts.len());
        let id = part.id();
        candidate.parts.insert(at, Arc::new(part));
        problems.extend(candidate.link_imported(&links));
        problems.extend(candidate.settle_routes());
        candidate.bring_racks(id, &racks)?;
        self.doc.edit(|p| {
            *p = candidate;
            Ok(())
        })?;
        self.doc.undo.imported.extend(self.doc.project.parts.iter().find(|part| part.id() == id).cloned());
        self.doc.next_id = self.doc.next_id.max(used.last().map_or(0, |last| last + 1)).max(self.doc.project.max_id() + 1);
        self.doc.warnings.extend(problems);
        self.watch_project_files();
        Ok(id)
    }
}
