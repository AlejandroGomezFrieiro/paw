//! The search for missing files: by name and by size, in folders read
//! once, and only a file with the same hash is taken.

use std::collections::{HashMap, HashSet};
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

use super::files::{derived_files, files, map_files};
use crate::media::{MediaRecord, Sources};
use crate::model::Project;

/// How deep, and how far, the search for a missing file by name looks.
const SEARCH_DEPTH: usize = 8;
const SEARCH_ENTRIES: usize = 50_000;

/// What happened to a project's files on opening it.
#[derive(Default)]
pub(super) struct Found {
    /// Files found somewhere other than where the project said: (was, now).
    pub(super) moved: Vec<(PathBuf, PathBuf)>,
    /// Files that are nowhere to be found, by the path the project gave.
    pub(super) missing: Vec<PathBuf>,
    /// Missing files for which only files with other bytes turned up:
    /// (missing, the first of those).
    pub(super) refused: Vec<(PathBuf, PathBuf)>,
}

/// The result of a search for one missing file.
enum Search {
    Found(PathBuf),
    /// Only files with other bytes: the first of them.
    Refused(PathBuf),
    Nothing,
}

/// A directory tree read once: its files by name and by size.
#[derive(Default)]
struct Tree {
    names: HashMap<OsString, Vec<PathBuf>>,
    sizes: HashMap<u64, Vec<PathBuf>>,
}

/// Looks for missing files by name and size, in directory trees it reads once.
#[derive(Default)]
pub(super) struct Finder {
    /// Directories where missing files have been found, searched first.
    dirs: Vec<PathBuf>,
    /// Trees already read, by root.
    trees: HashMap<PathBuf, Tree>,
}

impl Finder {
    /// A finder that searches `dir` first.
    pub(super) fn searching(dir: PathBuf) -> Self {
        Self { dirs: vec![dir], ..Self::default() }
    }
}

impl Finder {
    /// Read a directory tree into the index, once.
    fn tree(&mut self, root: &Path) -> &Tree {
        self.trees.entry(root.to_path_buf()).or_insert_with(|| {
            let mut tree = Tree::default();
            let mut stack = vec![(root.to_path_buf(), 0usize)];
            let mut seen = 0usize;
            'walk: while let Some((dir, depth)) = stack.pop() {
                let Ok(entries) = std::fs::read_dir(&dir) else {
                    continue;
                };
                for entry in entries.flatten() {
                    seen += 1;
                    if seen > SEARCH_ENTRIES {
                        break 'walk;
                    }
                    let name = entry.file_name();
                    let Ok(kind) = entry.file_type() else {
                        continue;
                    };
                    if kind.is_dir() {
                        if depth < SEARCH_DEPTH && !name.to_string_lossy().starts_with('.') {
                            stack.push((entry.path(), depth + 1));
                        }
                    } else {
                        if let Ok(meta) = entry.metadata() {
                            tree.sizes.entry(meta.len()).or_default().push(entry.path());
                        }
                        tree.names.entry(name).or_default().push(entry.path());
                    }
                }
            }
            // The shallowest first, then by name, so that the choice repeats.
            for paths in tree.names.values_mut().chain(tree.sizes.values_mut()) {
                paths.sort_by_key(|p| (p.components().count(), p.clone()));
            }
            tree
        })
    }

    /// Where a file that is not at `file` is now, looking under `roots`:
    /// relative to each root, beside other files found, by name, then (when
    /// its record is known) by size. With a record, only a file of the same
    /// size and hash is taken.
    fn find(
        &mut self,
        file: &Path,
        roots: &[PathBuf],
        expect: Option<&MediaRecord>,
        sources: &mut Sources,
    ) -> Search {
        let Some(name) = file.file_name().map(OsStr::to_os_string) else {
            return Search::Nothing;
        };
        let mut near: Vec<PathBuf> = Vec::new();
        // Relative to each root: the last few steps of the old path, longest first.
        let parts: Vec<_> = file.components().collect();
        for root in roots {
            for k in (1..=parts.len().min(4)).rev() {
                let mut candidate = root.clone();
                for part in &parts[parts.len() - k..] {
                    candidate.push(part);
                }
                near.push(candidate);
            }
        }
        near.extend(self.dirs.iter().map(|dir| dir.join(&name)));
        let mut refused = None;
        let mut tried = HashSet::new();
        let mut take = |candidate: &Path, sources: &mut Sources| -> bool {
            if !tried.insert(candidate.to_path_buf()) || !candidate.is_file() {
                return false;
            }
            match expect {
                Some(record) if !sources.is(candidate, record) => {
                    refused.get_or_insert_with(|| candidate.to_path_buf());
                    false
                }
                _ => true,
            }
        };
        if let Some(found) = near.into_iter().find(|c| take(c, sources)) {
            return Search::Found(found);
        }
        for root in roots {
            let tree = self.tree(root);
            let by_name = tree.names.get(&name).into_iter().flatten();
            let by_size = expect
                .and_then(|r| tree.sizes.get(&r.size))
                .into_iter()
                .flatten();
            let far: Vec<PathBuf> = by_name.chain(by_size).cloned().collect();
            if let Some(found) = far.into_iter().find(|c| take(c, sources)) {
                return Search::Found(found);
            }
        }
        match refused {
            Some(other) => Search::Refused(other),
            None => Search::Nothing,
        }
    }

    /// Remember where a file turned up, to look there for the others.
    fn found_in(&mut self, path: &Path) {
        if let Some(dir) = path.parent()
            && !self.dirs.iter().any(|d| d == dir)
        {
            self.dirs.push(dir.to_path_buf());
        }
    }

    /// Point every clip whose file is missing at where it is found under
    /// `roots`. Files that are still missing are left as they were.
    pub(super) fn relink(&mut self, project: &mut Project, roots: &[PathBuf], sources: &mut Sources) -> Found {
        let mut found = Found::default();
        let mut moved: HashMap<PathBuf, PathBuf> = HashMap::new();
        let derived = derived_files(project);
        for file in files(project) {
            if file.is_file() {
                continue;
            }
            let expect = sources.record(&file).cloned();
            match self.find(&file, roots, expect.as_ref(), sources) {
                Search::Found(now) => {
                    self.found_in(&now);
                    moved.insert(file.clone(), now.clone());
                    found.moved.push((file, now));
                }
                _ if derived.contains(&file) => {}
                Search::Refused(other) => {
                    found.refused.push((file.clone(), other));
                    found.missing.push(file);
                }
                Search::Nothing => found.missing.push(file),
            }
        }
        map_files(project, |file| moved.get(file).cloned());
        found
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;

    use super::*;
    use crate::model::ClipContent;
    use crate::session::media::{files, other_sound};

    /// A project in `dir` whose one clip plays `media/take.wav`, which held
    /// `bytes` when the project recorded it, and which is gone now.
    fn lost_take(dir: &Path, bytes: &[u8]) -> (Project, Sources) {
        let file = dir.join("media/take.wav");
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(&file, bytes).unwrap();
        let mut sources = Sources::default();
        sources.complete([file.as_path()]);
        std::fs::remove_file(&file).unwrap();
        let mut p = Project::default();
        Arc::make_mut(&mut p.master).clips = vec![Arc::new(clip(1, file.to_str().unwrap()))].into();
        (p, sources)
    }

    fn put(path: &Path, bytes: &[u8]) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn a_moved_and_renamed_file_is_found_by_its_hash() {
        let dir = tempfile::tempdir().unwrap();
        let (mut p, mut sources) = lost_take(dir.path(), b"the take's bytes");
        // The same size, other bytes: not it.
        put(&dir.path().join("a/decoy.wav"), b"other bytes 1234");
        put(&dir.path().join("b/renamed.wav"), b"the take's bytes");
        let found = Finder::default().relink(&mut p, &[dir.path().to_path_buf()], &mut sources);
        assert_eq!(found.missing, Vec::<PathBuf>::new());
        assert_eq!(files(&p), BTreeSet::from([dir.path().join("b/renamed.wav")]));
    }

    #[test]
    fn a_file_of_the_same_name_with_other_bytes_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let (mut p, mut sources) = lost_take(dir.path(), b"the take's bytes");
        let other = dir.path().join("old/take.wav");
        put(&other, b"another take");
        let found = Finder::default().relink(&mut p, &[dir.path().to_path_buf()], &mut sources);
        let lost = dir.path().join("media/take.wav");
        assert_eq!(found.missing, std::slice::from_ref(&lost));
        assert_eq!(found.refused, [(lost.clone(), other.clone())]);
        assert_eq!(files(&p), BTreeSet::from([lost.clone()]), "the clip keeps its path");
        assert!(other_sound(&lost, &other).ends_with("take.wav has the same name but other sound"));
    }

    fn clip(id: u64, file: &str) -> crate::model::Clip {
        let audio = ClipContent::Audio { file: file.into(), offset: 0.0, gain: 0.0, edits: Vec::new() };
        crate::model::Clip { length: 1.0, ..crate::model::Clip::new(id, audio) }
    }
}
