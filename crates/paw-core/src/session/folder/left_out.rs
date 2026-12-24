//! The parts of a song that cannot be read, left out of an open so that
//! the rest of the song opens. A save keeps their folders and their places
//! in `project.toml`, so a part comes back when its files are put right.

use chain_syntax::Role;

use super::*;
use super::chain_file::PartLink;
use super::kept::{Kept, KeptEnds};
use super::read::{check_part, is_outside};
use crate::model::{Id, NestId};

/// What a read of a project folder does with a part of the song that
/// cannot be read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum BrokenPart {
    /// The project does not open.
    #[default]
    Refuse,
    /// The project opens without the part ([`Read::left_out`]).
    LeaveOut,
}

/// A part of the song that cannot be read, which an open can leave out.
#[derive(Clone, Debug, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct LeftOut {
    /// The name of its folder.
    pub name: String,
    /// Its folder: a path in the project folder, or the path of a part
    /// folder outside it.
    pub folder: PathBuf,
    /// Why it cannot be read, with the file.
    pub error: String,
    /// Its place in the list of parts of `project.toml`.
    #[serde(skip)]
    place: usize,
    #[serde(skip)]
    entry: PartListEntry,
    /// The largest number in its files that can be an id: a new thing of
    /// the project takes a larger one, so that the part can come back.
    #[serde(skip)]
    pub(crate) last_id: u64,
    /// Its id and its name, when its files still give them.
    #[serde(skip)]
    pub(super) known: Option<(Id, String)>,
}

/// What a project folder has and the open project does not: the parts that
/// a read left out, and what the rest of the files names in them.
#[derive(Clone, Debug, Default)]
pub(crate) struct LeftOutParts {
    pub list: Vec<LeftOut>,
    pub kept: Kept,
}

impl LeftOutParts {
    /// What a read that gave `project` does not have of the files of the
    /// folder `dir`: the parts `list`, the links `ends`, and `loops`, the
    /// links that the last save left out because of a loop.
    pub(super) fn new(fs: &dyn ProjectFiles, dir: &Path, project: &Project, list: Vec<LeftOut>, ends: KeptEnds, loops: Vec<PartLink>) -> Self {
        let links = if list.is_empty() { Vec::new() } else { fs.files_under(&dir.join(LINKED_DIR).join(LINKED_NOTES_DIR)) };
        if list.is_empty() && ends.is_empty() {
            return Self::default();
        }
        let kept = Kept::new(project, ends, &list, loops, links);
        Self { list, kept }
    }

    /// Whether the project has all that the files have.
    pub(crate) fn is_empty(&self) -> bool {
        self.list.is_empty() && self.kept.is_empty()
    }

    /// Whether the project does not have each part of the files.
    pub(crate) fn misses_parts(&self) -> bool {
        !self.list.is_empty()
    }

    /// The subprojects that a save of `project` writes to `nests/`.
    pub(super) fn nests(&self, project: &Project) -> BTreeSet<NestId> {
        if self.misses_parts() { self.kept.nests(project) } else { project.nests_in_use() }
    }

    /// Whether the file `rel` of the folder is not for a save to move: a
    /// file of a part left out, or linked notes, which such a part can use.
    pub(crate) fn holds(&self, rel: &Path) -> bool {
        self.list.iter().any(|part| rel.starts_with(&part.folder)) || (self.misses_parts() && rel.starts_with(LINKED_DIR))
    }

    /// Take the parts that `project`, a safety copy of the folder, has as
    /// they were before their files broke out of this.
    pub(crate) fn without_parts_of(mut self, project: &Project) -> Self {
        self.list.retain(|broken| !project.song_parts().any(|part| broken.is_older_copy(part)));
        if self.misses_parts() {
            self.kept.forget_parts_of(project);
        } else {
            self.kept.keep_loops_only();
        }
        self
    }

    /// The words for each route of the files that `project` is without
    /// because it makes a loop.
    pub(crate) fn routes(&self, project: &Project) -> Vec<String> {
        self.kept.routes_left_out(project)
    }

    /// The links that a save which keeps `ends` leaves out because they make
    /// a loop.
    pub(super) fn loops(&self, ends: &KeptEnds) -> BTreeSet<PartLink> {
        self.kept.loops(ends, self.misses_parts())
    }

    /// The entries that a save of `project` keeps in the list of parts of
    /// `project.toml`, each with its place.
    pub(super) fn entries(&self, project: &Project) -> Vec<KeptEntry> {
        self.list
            .iter()
            .map(|part| {
                let (folder, before) = match &part.entry {
                    PartListEntry::Name(folder) => (folder, None),
                    PartListEntry::Since { folder, since } => (folder, Some(since)),
                    PartListEntry::Outside { folder, id, links, since } => {
                        let has_new_routes = self.kept.since(project, since.as_ref()).is_some_and(|since| since.new_routes);
                        let since = has_new_routes.then(|| Since { new_routes: true, ..Since::default() });
                        let entry = PartListEntry::Outside { folder: folder.clone(), id: *id, links: links.clone(), since };
                        return KeptEntry { place: part.place, entry };
                    }
                };
                let entry = match self.kept.since(project, before) {
                    Some(since) => PartListEntry::Since { folder: folder.clone(), since },
                    None => PartListEntry::Name(folder.clone()),
                };
                KeptEntry { place: part.place, entry }
            })
            .collect()
    }
}

/// The entry of a part left out in the list of parts that a save writes.
pub(super) struct KeptEntry {
    place: usize,
    entry: PartListEntry,
}

/// What changed in the project while a part was left out, and makes the
/// file of the part older than the project: the read of the part follows
/// this, and the next save of the part writes its file again.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Since {
    /// The names by which the file knows other parts, by the id of the part:
    /// each part that had a name that is not the name of the same one part
    /// now.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub names: BTreeMap<String, String>,
    /// The parts whose output or group the user changed since: the file does
    /// not give them an output.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub routed: BTreeSet<Id>,
    /// Whether a part feeds a part now that it did not feed then: a link of
    /// the file that makes a loop with such a route is the older one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub new_routes: bool,
    /// The subprojects that a save moved to `unused/nests/` since, because
    /// the parts of the project do not play them: the file can.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub nests: BTreeSet<u64>,
}

impl Since {
    /// Whether this gives the name of the part `id`.
    pub(crate) fn has(&self, id: Id) -> bool {
        self.names.contains_key(&id.to_string())
    }
}

impl LeftOut {
    /// Whether `part` is this part as it was before its files broke: it
    /// gives the same folder name, and its id is not newer than the files.
    pub(crate) fn is_older_copy(&self, part: &Part) -> bool {
        file_name(&part.name).to_lowercase() == self.name.to_lowercase() && part.id() <= self.last_id
    }

    /// The words of the warning at the open.
    pub(crate) fn warning(&self) -> String {
        format!(
            "{} is left out: {}. A save keeps its folder {}, its place in the project and what the other parts send to it",
            self.name,
            self.error,
            self.folder.display()
        )
    }
}

/// Take the entries of `order` whose parts cannot be read out of it.
pub(super) fn leave_out(fs: &dyn ProjectFiles, home: &Home, dir: &Path, order: &mut Vec<PartListEntry>) -> Vec<LeftOut> {
    let mut out = Vec::new();
    let mut kept = Vec::with_capacity(order.len());
    for (place, entry) in std::mem::take(order).into_iter().enumerate() {
        let part = PartEntry::of(&entry, Path::new(""), None);
        let Err(error) = check_part(fs, home, dir, &part) else {
            kept.push(entry);
            continue;
        };
        let known = known_part(fs, &home.resolve(&part.folder, dir));
        out.push(LeftOut {
            known: match &entry {
                PartListEntry::Outside { id, links, .. } => links.name.clone().or(known.map(|(_, name)| name)).map(|name| (*id, name)),
                _ => known,
            },
            name: part.folder.file_name().unwrap_or(part.folder.as_os_str()).to_string_lossy().into_owned(),
            error: format!("{error:#}"),
            last_id: if is_outside(&part) { 0 } else { last_id(fs, &dir.join(&part.folder)) },
            folder: part.folder,
            place,
            entry,
        });
    }
    *order = kept;
    out
}

/// Put the entries `kept` back into `order` at their places.
pub(super) fn place_in(order: &mut Vec<PartListEntry>, kept: Vec<KeptEntry>) {
    for KeptEntry { place, entry } in kept {
        order.insert(place.min(order.len()), entry);
    }
}

/// The names in `parts/` that the folders of `kept` have, in small
/// letters, as [`unique`] compares them.
pub(super) fn names_of(kept: &[KeptEntry]) -> BTreeSet<String> {
    kept.iter()
        .filter_map(|part| match &part.entry {
            PartListEntry::Name(folder) | PartListEntry::Since { folder, .. } => Some(folder.to_lowercase()),
            PartListEntry::Outside { .. } => None,
        })
        .collect()
}

/// The id and the name of the part in `folder`, from the file that can be
/// read: `part.json`, else the head line and the first line of
/// `devices.chain`.
fn known_part(fs: &dyn ProjectFiles, folder: &Path) -> Option<(Id, String)> {
    let part = read_json(fs, &folder.join(PART_FILE)).ok();
    let from_part = part.and_then(|part| Some((part.get("id")?.as_u64()?, part.get("name")?.as_str()?.to_owned())));
    from_part.or_else(|| {
        let bytes = fs.read(&folder.join(CHAIN_FILE)).ok()?;
        let document = chain_syntax::parse(std::str::from_utf8(&bytes).ok()?).document;
        let head = document.graph_nodes().find(|node| matches!(node.role, Role::Strip | Role::Bus | Role::Vca))?;
        Some((head.id.as_deref()?.parse().ok()?, document.header.name.clone()?))
    })
}

/// The largest id in the files under `folder`, read as text because a file
/// there is broken: a number after `"id":` in a JSON file, or after `#` in
/// a `devices.chain`.
fn last_id(fs: &dyn ProjectFiles, folder: &Path) -> u64 {
    let ids_after = |text: &str, mark: &str| {
        text.split(mark)
            .skip(1)
            .filter_map(|rest| {
                let rest = rest.trim_start();
                rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())].parse::<u64>().ok()
            })
            .filter(|id| *id < u64::from(u32::MAX))
            .max()
            .unwrap_or(0)
    };
    fs.files_under(folder)
        .iter()
        .filter_map(|file| {
            let mark = match file.extension()?.to_str()? {
                "json" => "\"id\":",
                "chain" => "#",
                _ => return None,
            };
            Some(ids_after(&String::from_utf8_lossy(&fs.read(file).ok()?), mark))
        })
        .max()
        .unwrap_or(0)
}
