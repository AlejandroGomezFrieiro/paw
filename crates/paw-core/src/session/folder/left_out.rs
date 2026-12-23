//! The parts of a song that cannot be read, left out of an open so that
//! the rest of the song opens. A save keeps their folders and their places
//! in `project.toml`, so a part comes back when its files are put right.

use super::*;
use crate::history::StateId;
use super::read::{check_part, is_outside};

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
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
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
    /// The undo states in which a read of the changed files brought the
    /// part back: it is in the project in these and the states after them.
    #[serde(skip)]
    pub(crate) back: Vec<StateId>,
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
            "{} is left out: {}. A save keeps its folder {} and its place in the project",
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
        out.push(LeftOut {
            name: part.folder.file_name().unwrap_or(part.folder.as_os_str()).to_string_lossy().into_owned(),
            error: format!("{error:#}"),
            last_id: if is_outside(&part) { 0 } else { last_id(fs, &dir.join(&part.folder)) },
            folder: part.folder,
            place,
            entry,
            back: Vec::new(),
        });
    }
    *order = kept;
    out
}

/// Put the entries of `left_out` back into `order` at their places.
pub(super) fn place_in(order: &mut Vec<PartListEntry>, left_out: &[LeftOut]) {
    for part in left_out {
        order.insert(part.place.min(order.len()), part.entry.clone());
    }
}

/// The names in `parts/` that the folders of `left_out` have, in small
/// letters, as [`unique`] compares them.
pub(super) fn names_of(left_out: &[LeftOut]) -> BTreeSet<String> {
    left_out
        .iter()
        .filter_map(|part| match &part.entry {
            PartListEntry::Name(name) => Some(name.to_lowercase()),
            PartListEntry::Outside { .. } => None,
        })
        .collect()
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
