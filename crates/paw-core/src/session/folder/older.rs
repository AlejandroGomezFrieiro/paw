//! The keys that only an older paw wrote. paw reads only the files of
//! today (ADR 0008), so a file with such a key is refused with a line
//! that names the file and the key, and says what to do. Without this
//! check serde would drop the key, and the next save would lose its data.

use std::path::Path;

use anyhow::{Error, anyhow};
use serde_json::Value;

use crate::model::OLDER_FILE_FIX;

/// The keys of a part record that an older paw wrote.
const PART_KEYS: [&str; 5] = ["clip_lanes", "armed", "input", "monitor", "midi_input"];
/// The keys of the `meta` of a part that an older paw wrote.
const PART_META_KEYS: [&str; 2] = ["kind", "group"];

/// The error for the file `file`, which an older paw saved: `what` names
/// the old key and where it is.
pub(crate) fn refused(file: &Path, what: &str) -> Error {
    anyhow!("{} was saved by an older paw ({what}): {OLDER_FILE_FIX}", file.display())
}

/// The old key of a `part.json` from when it held the mix of the part, with
/// the name of the part, or `None`: `devices.chain` holds the mix today.
pub(crate) fn mix_in_part(part: &Value) -> Option<String> {
    let name = part.get("name").and_then(Value::as_str).unwrap_or_default();
    let key = ["volume", "pan", "sends", "devices"].into_iter().find(|key| part.get(key).is_some())?;
    Some(format!("the part \"{name}\" has `{key}`"))
}

/// The old key of a part record, with the name of the part, or `None`.
pub(crate) fn in_part(part: &Value) -> Option<String> {
    let name = part.get("name").and_then(Value::as_str).unwrap_or_default();
    let key = PART_KEYS.iter().find(|key| part.get(**key).is_some()).copied().or_else(|| {
        let meta = part.get("meta")?;
        PART_META_KEYS.iter().find(|key| meta.get(**key).is_some()).map(|key| match *key {
            "kind" => "meta.kind",
            _ => "meta.group",
        })
    });
    if let Some(key) = key {
        return Some(format!("the part \"{name}\" has `{key}`"));
    }
    ["clips", "cues"].iter().flat_map(|list| part.get(*list).and_then(Value::as_array)).flatten().find_map(in_clip)
}

/// The old key of a clip record, with the name of the clip, or `None`.
pub(crate) fn in_clip(clip: &Value) -> Option<String> {
    let name = clip.get("name").and_then(Value::as_str).unwrap_or_default();
    let mut takes = clip.pointer("/takes/list").and_then(Value::as_array).into_iter().flatten();
    let mut notes = clip.pointer("/content/notes").and_then(Value::as_array).into_iter().flatten();
    let what = if clip.get("overrides").is_some() {
        "`overrides`"
    } else if clip.pointer("/meta/takes").is_some() {
        "`meta.takes`"
    } else if takes.any(|take| take.get("recipe").is_some()) {
        "a take with a recipe"
    } else if notes.any(|note| note.pointer("/meta/lyric").is_some_and(Value::is_string)) {
        "a note with `meta.lyric`"
    } else {
        return None;
    };
    Some(format!("the clip \"{name}\" has {what}"))
}

/// The old key of the `meta` of a project or a subproject, or `None`.
pub(crate) fn in_meta(meta: &Value) -> Option<String> {
    meta.get("markers").map(|_| "its meta has `markers`".to_owned())
}

/// The old key of a whole project as one file keeps it, or `None`.
pub(crate) fn in_project(project: &Value) -> Option<String> {
    let mut parts = project.get("parts").and_then(Value::as_array).into_iter().flatten().chain(project.get("master"));
    let mut nests = project.get("nests").and_then(Value::as_array).into_iter().flatten().filter_map(|nest| nest.get("meta"));
    parts.find_map(in_part).or_else(|| project.get("meta").and_then(in_meta)).or_else(|| nests.find_map(in_meta))
}
