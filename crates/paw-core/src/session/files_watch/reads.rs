//! The files that the project reads, wherever they are: the sound files and
//! clip files of its clips, and the files of part folders and chains kept
//! apart. The watch counts a change of each of them.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::model::{ClipContent, Part, Project};
use crate::session::media;

/// The files that each part of the project reads. A part's files are found
/// again only when the part changed: the `Arc` kept here holds the part as
/// it was, and an edit of the part makes a new one.
#[derive(Default)]
pub(super) struct ReadFiles {
    /// Each part as last seen, with the files it reads.
    parts: Vec<(Arc<Part>, Vec<PathBuf>)>,
    /// The files of all the parts.
    files: BTreeSet<PathBuf>,
}

impl ReadFiles {
    /// Whether the project reads the file at `path`.
    pub(super) fn contains(&self, path: &Path) -> bool {
        self.files.contains(path)
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &PathBuf> {
        self.files.iter()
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
        let mut old: HashMap<u64, (Arc<Part>, Vec<PathBuf>)> =
            std::mem::take(&mut self.parts).into_iter().map(|seen| (seen.0.id, seen)).collect();
        let mut changed = false;
        for part in project.all_parts() {
            let files = match old.remove(&part.id) {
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
            self.files = self.parts.iter().flat_map(|(_, files)| files.iter().cloned()).collect();
        }
        changed
    }
}

/// The files that one part reads: its clips' files (see
/// [`media::part_files`]), the sound files and clip files of its clips and
/// of its clips off the timeline, and the files of its folder and its chain
/// when they are kept apart.
fn part_reads(part: &Part) -> Vec<PathBuf> {
    let folder = part
        .source
        .iter()
        .flat_map(|dir| [dir.join("part.json"), dir.join("devices.json")]);
    let clips = part.clips.iter().chain(&part.cues).flat_map(|clip| {
        let sound = match clip.playable() {
            Some(ClipContent::Audio { file, .. }) => Some(file.clone()),
            _ => None,
        };
        clip.source.clone().into_iter().chain(sound)
    });
    let mut files: Vec<PathBuf> = folder
        .chain(part.chain_source.clone())
        .chain(clips)
        .chain(media::part_files(part))
        .collect();
    files.sort();
    files.dedup();
    files
}
