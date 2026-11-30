//! The converter of the keys of `meta` that became fields: a clip's
//! `meta.takes` becomes `Clip::takes` (`model/takes.rs`), a part's
//! `meta.kind` becomes `Part::kind`, its `meta.group` becomes
//! `Part::parent`, a note's `meta.lyric` becomes `Note::lyric`, and the
//! `meta.markers` of the song and of each nest become its marks, regions
//! and key changes ([`convert_markers`]). Each open runs it: the reader of
//! a project folder, the open of a project in one JSON file and the open
//! of a safety copy. So a project that an older paw saved keeps its part
//! kinds, groups, lyrics and markers.
//! The next save writes only the fields.
//! It also keeps the read of a lyric in the `paw:` text of an older clip
//! file ([`clip_lyric`]).
//!
//! paw keeps no backward compatibility before its first release. Remove
//! this module at the first release, when no project of the older form is
//! left to open.

use std::sync::Arc;

use serde_json::{Map, Value};

use crate::model::{Clip, ClipContent, KeyChange, Mark, Markings, Part, Project, Region};

/// The lyric of a note in the `paw:` text of an older clip file, which
/// now writes it as a Flex Data Lyrics message.
pub(crate) fn clip_lyric(extra: &Map<String, Value>) -> Option<String> {
    extra.get("lyric").and_then(Value::as_str).map(str::to_owned)
}

/// Move the old keys of `meta` of each part, clip and note of `project`
/// into their fields. A field that has a value keeps it, and the old key
/// goes. Gives a line for each set of takes in a clip's meta that it
/// leaves out.
pub(crate) fn convert(project: &mut Project) -> Vec<String> {
    let mut problems = Vec::new();
    for part in project.parts.iter_mut().chain(std::iter::once(&mut project.master)) {
        problems.extend(convert_one(part));
    }
    convert_markers(&mut project.meta, &mut project.markings);
    for nest in project.nests.values_mut() {
        if nest.meta.contains_key("markers") {
            let nest = Arc::make_mut(nest);
            convert_markers(&mut nest.meta, &mut nest.markings);
        }
    }
    problems
}

/// The part of [`convert`] for one part and its clips and cues: also for
/// a part folder from outside the project.
pub(crate) fn convert_one(part: &mut Arc<Part>) -> Vec<String> {
    let mut problems = Vec::new();
    if needs_part(part) {
        convert_part(Arc::make_mut(part));
    }
    let old_takes = |c: &Arc<Clip>| c.meta.contains_key("takes");
    if part.clips.iter().chain(&part.cues).any(old_takes) {
        let part = Arc::make_mut(part);
        for clip in part.clips.iter_mut().chain(part.cues.iter_mut()).filter(|c| old_takes(c)) {
            crate::model::takes::from_meta(Arc::make_mut(clip), &mut problems);
        }
    }
    drop_bad_takes(part, &mut problems);
    problems
}

/// Take away the takes of each clip of `part` that break the rules of
/// takes (`ClipTakes::check`), with a line in `problems`: the clip keeps
/// what it plays, and the rest of the project opens.
fn drop_bad_takes(part: &mut Arc<Part>, problems: &mut Vec<String>) {
    let bad = |c: &Arc<Clip>| c.takes.as_deref().is_some_and(|t| t.check(c.content.kind()).is_err());
    if !part.clips.iter().chain(&part.cues).any(bad) {
        return;
    }
    let part = Arc::make_mut(part);
    for clip in part.clips.iter_mut().chain(part.cues.iter_mut()).filter(|c| bad(c)) {
        let clip = Arc::make_mut(clip);
        if let Some(Err(e)) = clip.takes.as_deref().map(|t| t.check(clip.content.kind())) {
            problems.push(format!("clip {}: its takes are left out: {e:#}", clip.name));
        }
        clip.takes = None;
    }
}

/// Move each entry of the list `meta.markers` into `markings`, after what
/// they hold, and take the list out of `meta`:
///
/// - an entry with a `length` becomes a region, with its id, name, color
///   and key;
/// - an entry named `key <text>` or `key: <text>` becomes a key change at
///   its beat, with the text;
/// - each other entry becomes a mark, with its id, name and color.
///
/// An entry with no beat goes. An entry with no id takes the next free id.
fn convert_markers(meta: &mut Map<String, Value>, markings: &mut Markings) {
    let Some(Value::Array(entries)) = meta.remove("markers") else { return };
    let given = entries.iter().filter_map(|e| e.get("id").and_then(Value::as_u64));
    let mut next = given.max().map_or(1, |id| id + 1);
    for entry in &entries {
        let Some(beat) = entry.get("beat").and_then(Value::as_f64) else { continue };
        let text = |key: &str| entry.get(key).and_then(Value::as_str).filter(|t| !t.is_empty()).map(str::to_owned);
        let id = entry.get("id").and_then(Value::as_u64).unwrap_or_else(|| {
            next += 1;
            next - 1
        });
        let name = text("name");
        if let Some(length) = entry.get("length").and_then(Value::as_f64) {
            markings.regions.push(Region { id, beat, length, name, color: text("color"), key: text("key") });
        } else if let Some(key) = name.as_deref().and_then(key_change_text) {
            markings.key_changes.push(KeyChange { beat, key: key.to_owned() });
        } else {
            markings.marks.push(Mark { name, color: text("color"), ..Mark::new(id, beat) });
        }
    }
}

/// The text of a key change in the name of an old marker: what follows
/// `key` or `key:` and white space, as `paw.harmony` read it.
fn key_change_text(name: &str) -> Option<&str> {
    let rest = name.strip_prefix("key")?;
    let rest = rest.strip_prefix(':').unwrap_or(rest);
    let text = rest.trim_start();
    (text.len() < rest.len() && !text.is_empty()).then_some(text)
}

/// True when `part` holds an old key, in its own `meta` or in a note.
fn needs_part(part: &Part) -> bool {
    part.meta.contains_key("kind")
        || part.meta.contains_key("group")
        || part.clips.iter().chain(part.cues.iter()).any(|clip| needs_clip(clip))
}

fn needs_clip(clip: &Clip) -> bool {
    match &clip.content {
        ClipContent::Midi { notes, .. } => notes.iter().any(|n| n.meta.get("lyric").is_some_and(Value::is_string)),
        _ => false,
    }
}

fn convert_part(part: &mut Part) {
    // A kind that is no name of a kind stays in `meta`, where the user can
    // still read it.
    if let Some(kind) = part.meta.get("kind").and_then(Value::as_str).and_then(|word| word.parse().ok()) {
        part.kind.get_or_insert(kind);
        part.meta.remove("kind");
    }
    if let Some(group) = part.meta.get("group").and_then(Value::as_u64) {
        part.parent.get_or_insert(group);
        part.meta.remove("group");
    }
    for clips in [&mut part.clips, &mut part.cues] {
        if clips.iter().any(|clip| needs_clip(clip)) {
            for clip in clips.iter_mut() {
                if needs_clip(clip) {
                    convert_clip(Arc::make_mut(clip));
                }
            }
        }
    }
}

fn convert_clip(clip: &mut Clip) {
    let ClipContent::Midi { notes, .. } = &mut clip.content else { return };
    for note in notes.iter_mut() {
        if let Some(Value::String(lyric)) = note.meta.get("lyric") {
            note.lyric.get_or_insert_with(|| lyric.clone());
            note.meta.remove("lyric");
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::NestId;
    use crate::model::nest::tests::{add_nest, song};

    /// One old entry of each row of the converter: a region, a key change
    /// of each spelling, a mark, a name that only starts with `key`, and a
    /// mark with no name.
    fn old_markers() -> Value {
        json!([
            { "id": 3, "beat": 0.0, "length": 16.0, "name": "Intro", "color": "red", "key": "A minor" },
            { "id": 4, "beat": 16.0, "name": "key D minor" },
            { "id": 5, "beat": 20.0, "name": "key: F major" },
            { "id": 6, "beat": 24.0, "name": "Solo", "color": "#ff8800" },
            { "id": 7, "beat": 28.0, "name": "keyboard" },
            { "id": 8, "beat": 30.0, "name": "" },
        ])
    }

    #[test]
    fn old_markers_become_regions_key_changes_and_marks_with_their_ids_and_colors() {
        let mut p = song(10);
        add_nest(&mut p, 10, "Bridge", Vec::new());
        p.meta.insert("markers".into(), old_markers());
        p.meta.insert("other".into(), json!(1));
        let bridge = p.nest_mut(NestId(10)).expect("Bridge");
        bridge.meta.insert("markers".into(), json!([{ "id": 1, "beat": 2.0, "name": "Lift" }]));

        convert(&mut p);

        let m = &p.markings;
        assert_eq!(
            m.regions,
            [Region { id: 3, beat: 0.0, length: 16.0, name: Some("Intro".into()), color: Some("red".into()), key: Some("A minor".into()) }]
        );
        assert_eq!(
            m.key_changes,
            [KeyChange { beat: 16.0, key: "D minor".into() }, KeyChange { beat: 20.0, key: "F major".into() }]
        );
        let marks: Vec<_> = m.marks.iter().map(|m| (m.id, m.beat, m.name.as_deref(), m.color.as_deref())).collect();
        assert_eq!(marks, [(6, 24.0, Some("Solo"), Some("#ff8800")), (7, 28.0, Some("keyboard"), None), (8, 30.0, None, None)]);
        assert_eq!(p.meta.keys().collect::<Vec<_>>(), ["other"], "the old list goes, the rest of meta stays");
        let nest = &p.nests[&NestId(10)];
        assert_eq!(nest.markings.marks.iter().map(|m| (m.id, m.name.as_deref())).collect::<Vec<_>>(), [(1, Some("Lift"))]);
        assert!(!nest.meta.contains_key("markers"));
        p.validate().expect("the converted project is valid");
    }
}
