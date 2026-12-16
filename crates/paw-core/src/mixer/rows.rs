//! The rows of a strip of the mixer that `j` and `k` move along
//! (`paw/mixer_rows.tl`): its inserts, its sends, the fader, the pan and
//! its switches. A window keeps the key of the row of its cursor
//! (`insert2`, `volume`, `mute`), and the cursor goes to the row of that
//! key on each strip, or to the nearest of its kind.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::model::graph::{Role, Routes};
use crate::model::{Id, Project};

/// What a row of a strip is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "MixerRowKind")]
pub(crate) enum RowKind {
    Insert,
    Send,
    Volume,
    Pan,
    Toggle,
}

impl RowKind {
    /// The word of the kind, as its serde name and the start of the key of
    /// its rows.
    fn word(self) -> &'static str {
        match self {
            Self::Insert => "insert",
            Self::Send => "send",
            Self::Volume => "volume",
            Self::Pan => "pan",
            Self::Toggle => "toggle",
        }
    }

    /// The kind of the numbered rows whose keys start with `word`: an
    /// insert or a send.
    fn numbered(word: &str) -> Option<Self> {
        [Self::Insert, Self::Send].into_iter().find(|kind| kind.word() == word)
    }
}

/// The row of a strip that the cursor is on, as the strips mark it: its
/// kind, the place of its insert or its send (from 1), and the switch of
/// a toggle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "MixerHere")]
pub(crate) struct Here {
    pub kind: RowKind,
    #[serde(default)]
    pub index: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
}

/// The highlight groups that mark the row of the cursor on a strip. The
/// view takes each group from the focus rule of the cursor
/// (`paw.cursor_focus`): the filled groups in the window with the keys,
/// the hollow group in another window.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(rename = "MixerRowMark")]
pub(crate) struct RowMark {
    /// The group of the row beside the mark.
    pub line: String,
    /// The group of the mark at the left edge of the strip.
    pub mark: String,
    /// The group of the chip of a switch.
    pub switch: String,
}

/// A row of a strip: its key and what it is.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "MixerRow")]
pub(crate) struct StripRow {
    pub key: String,
    #[serde(flatten)]
    pub here: Here,
}

/// The switches of the head of a part, in the order of its chips
/// (`paw/head_kind.tl`): `M S R I` for a strip, `M S` for a bus, a VCA, a
/// folder or the return row of a subproject, none for the master.
pub(crate) fn flags(project: &Project, part: Id, returns: bool) -> &'static [&'static str] {
    const ALL: [&str; 4] = ["mute", "solo", "armed", "monitor"];
    const MIX: [&str; 2] = ["mute", "solo"];
    let Some(t) = project.part(part) else { return &[] };
    match t.role() {
        Some(Role::Master) => &[],
        Some(Role::Strip) if !returns => &ALL,
        _ => &MIX,
    }
}

/// The rows of the strip of `part`, top to bottom: none for a folder.
/// `returns`: the part is the return row of a subproject.
pub(crate) fn rows(project: &Project, routes: &Routes, part: Id, returns: bool) -> Vec<StripRow> {
    let Some(t) = project.part(part) else { return Vec::new() };
    if crate::painter::is_folder(t) {
        return Vec::new();
    }
    let vca = t.role() == Some(Role::Vca);
    let row = |key: String, kind: RowKind, index: usize, field: Option<&str>| StripRow { key, here: Here { kind, index, field: field.map(str::to_owned) } };
    let mut out = Vec::new();
    if !vca {
        out.extend((1..=t.devices().len()).map(|i| row(format!("{}{i}", RowKind::Insert.word()), RowKind::Insert, i, None)));
        out.extend((1..=routes.sends(t).len()).map(|i| row(format!("{}{i}", RowKind::Send.word()), RowKind::Send, i, None)));
    }
    out.push(row(RowKind::Volume.word().to_owned(), RowKind::Volume, 0, None));
    if !vca {
        out.push(row(RowKind::Pan.word().to_owned(), RowKind::Pan, 0, None));
    }
    out.extend(flags(project, part, returns).iter().map(|flag| row((*flag).to_owned(), RowKind::Toggle, 0, Some(flag))));
    out
}

/// Whether `key` has the shape of the key of a row: a word of lower case
/// letters and then the digits of a place, at most 16 characters.
pub(crate) fn is_key(key: &str) -> bool {
    let word = key.trim_end_matches(|c: char| c.is_ascii_digit());
    !word.is_empty() && key.len() <= 16 && word.chars().all(|c| c.is_ascii_lowercase())
}

/// The place (from 0) of the row of `key` in `rows`: the row of that key,
/// else the last of its kind whose place is not after it, else the fader,
/// else the first.
pub(crate) fn index_on(rows: &[StripRow], key: &str) -> usize {
    if let Some(i) = rows.iter().position(|row| row.key == key) {
        return i;
    }
    let numbered = key.find(|c: char| c.is_ascii_digit()).and_then(|at| Some((&key[..at], key[at..].parse::<usize>().ok()?)));
    if let Some((word, n)) = numbered.filter(|(word, _)| !word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic())) {
        let numbered_kind = RowKind::numbered(word);
        if let Some(i) = rows.iter().rposition(|row| numbered_kind == Some(row.here.kind) && row.here.index <= n) {
            return i;
        }
    }
    rows.iter().position(|row| row.here.kind == RowKind::Volume).unwrap_or(0)
}

/// The key of the row `steps` rows under the row of `key` (over it when
/// negative), kept on the strip. None for a strip with no rows.
pub(crate) fn moved(rows: &[StripRow], key: &str, steps: i64) -> Option<String> {
    let last = i64::try_from(rows.len().checked_sub(1)?).ok()?;
    let at = i64::try_from(index_on(rows, key)).ok()?;
    let to = usize::try_from((at + steps).clamp(0, last)).ok()?;
    rows.get(to).map(|row| row.key.clone())
}
