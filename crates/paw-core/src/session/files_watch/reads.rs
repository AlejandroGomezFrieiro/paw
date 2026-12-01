//! The files that the project reads, wherever they are: the sound files and
//! clip files of its clips, and the files of part folders and chains kept
//! apart. The watch counts a change of each of them.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::model::{ClipContent, Part, Project};
use crate::session::{folder, media};

/// What paw does with a file that the project reads.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Access {
    /// paw writes it when it saves (a clip file, a part folder, a chain):
    /// the user chooses between paw's version and the one on the disk.
    Written,
    /// paw only reads it (a sound file): the one on the disk is the only
    /// version.
    Read,
}

/// The files that one part reads, sorted by path, with what paw does with
/// each.
type PartReads = Vec<(PathBuf, Access)>;

/// The files that each part of the project reads. A part's files are found
/// again only when the part changed: the `Arc` kept here holds the part as
/// it was, and an edit of the part makes a new one.
#[derive(Default)]
pub(super) struct ReadFiles {
    /// Each part as last seen, with the files it reads.
    parts: Vec<(Arc<Part>, PartReads)>,
    /// The files of all the parts. A file that one part writes and another
    /// only reads is written.
    files: BTreeMap<PathBuf, Access>,
}

impl ReadFiles {
    /// What paw does with the file at `path`, when the project reads it.
    pub(super) fn access(&self, path: &Path) -> Option<Access> {
        self.files.get(path).copied()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &PathBuf> {
        self.files.keys()
    }

    /// Follow the parts of `project`. Gives true when the files that it
    /// reads changed.
    pub(super) fn follow(&mut self, project: &Project) -> bool {
        let same = self.parts.len() == project.parts.len() + 1
            && self
                .parts
                .iter()
                .zip(project.all_parts())
                .all(|((was, _), part)| Arc::ptr_eq(was, part));
        if same {
            return false;
        }
        let mut old: HashMap<u64, (Arc<Part>, PartReads)> =
            std::mem::take(&mut self.parts).into_iter().map(|seen| (seen.0.id(), seen)).collect();
        let mut changed = false;
        for part in project.all_parts() {
            let files = match old.remove(&part.id()) {
                Some((was, files)) if Arc::ptr_eq(&was, part) => files,
                Some((_, was_files)) => {
                    let files = part_reads(part);
                    changed |= files != was_files;
                    files
                }
                None => {
                    let files = part_reads(part);
                    changed |= !files.is_empty();
                    files
                }
            };
            self.parts.push((Arc::clone(part), files));
        }
        changed |= old.values().any(|(_, files)| !files.is_empty());
        if changed {
            self.files.clear();
            for (path, access) in self.parts.iter().flat_map(|(_, files)| files) {
                let kept = self.files.entry(path.clone()).or_insert(*access);
                *kept = (*kept).min(*access);
            }
        }
        changed
    }
}

/// The files that one part reads, by path: its clips' files (see
/// [`media::part_files`]) and the sound files of its clips off the timeline,
/// which paw only reads, and the clip files of its clips and the files of
/// its folder and its chain when they are kept apart, which paw writes.
fn part_reads(part: &Part) -> PartReads {
    let folder = part
        .source
        .iter()
        .flat_map(|dir| [dir.join(folder::PART_FILE), dir.join(folder::DEVICES_FILE), dir.join(folder::CHAIN_FILE)]);
    let clips = part.clips.iter().chain(&part.cues);
    let written = folder
        .chain(part.chain_source.clone())
        .chain(clips.clone().filter_map(|clip| clip.source.clone()))
        .map(|path| (path, Access::Written));
    let sounds = clips.filter_map(|clip| match clip.playable() {
        Some(ClipContent::Audio { file, .. }) => Some(file.clone()),
        _ => None,
    });
    let read = sounds.chain(media::part_files(part)).map(|path| (path, Access::Read));
    let mut files: Vec<(PathBuf, Access)> = written.chain(read).collect();
    files.sort();
    files.dedup_by(|later, first| later.0 == first.0);
    files
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const SHARED: &str = "/song/shared.json";

    /// A part whose chain is kept in `chain` (a file paw writes) and whose
    /// one audio clip plays `sound` (a file paw only reads).
    fn part(id: u64, chain: Option<&str>, sound: &str) -> Arc<Part> {
        let clip = json!({ "id": id * 10, "name": "", "start": 0.0, "length": 1.0, "muted": false,
            "content": { "kind": "audio", "file": sound, "offset": 0.0, "gain": 0.0 } });
        Arc::new(
            serde_json::from_value(json!({ "id": id, "name": "", "volume": 0.0, "pan": 0.0, "mute": false,
                "solo": false, "armed": false, "output": null, "sends": [], "color": null,
                "devices": [], "clips": [clip], "chain_source": chain }))
            .unwrap(),
        )
    }

    fn access(parts: Vec<Arc<Part>>) -> Option<Access> {
        let mut project = Project::default();
        project.parts = parts;
        let mut reads = ReadFiles::default();
        reads.follow(&project);
        reads.access(Path::new(SHARED))
    }

    #[test]
    fn a_file_that_paw_writes_for_one_part_and_only_reads_for_another_counts_as_written() {
        let writes = part(1, Some(SHARED), "/song/a.wav");
        let reads = part(2, None, SHARED);
        assert_eq!(access(vec![writes.clone(), reads.clone()]), Some(Access::Written), "the writer first");
        assert_eq!(access(vec![reads, writes]), Some(Access::Written), "the reader first");
        assert_eq!(access(vec![part(3, Some(SHARED), SHARED)]), Some(Access::Written), "both in one part");
        assert_eq!(access(vec![part(4, None, SHARED)]), Some(Access::Read), "only read");
    }
}
