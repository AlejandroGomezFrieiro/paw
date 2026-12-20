//! What differs between two states of the project: the lines of
//! `paw.api.undo_diff`, and a count of each kind of thing that changed.
#![expect(clippy::float_cmp, reason = "a diff tells each change of a value, also the smallest")]
#![cfg_attr(test, expect(clippy::too_many_lines, reason = "debt: pay down"))]

use std::collections::HashMap;
use std::sync::Arc;

use serde::Serialize;

use crate::model::{Clip, ClipContent, CustomContent, DeviceInst, Id, Lane, Note, Notes, Project, Part};

/// Whether `a` and `b` give the same JSON.
pub(super) fn same<T: Serialize>(a: &T, b: &T) -> bool {
    match (serde_json::to_value(a), serde_json::to_value(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Readable lines in a diff, at most.
const DIFF_ITEMS: usize = 200;

/// How many of a kind of thing a diff added, removed and changed.
#[derive(Default, Serialize, schemars::JsonSchema)]
#[schemars(rename = "DiffCount")]
pub(super) struct Count {
    pub(super) added: usize,
    pub(super) removed: usize,
    pub(super) changed: usize,
}

impl Count {
    fn total(&self) -> usize {
        self.added + self.removed + self.changed
    }
}

/// What differs between two projects, as [`diff`] reports it. Each step
/// compares one area (the project's own fields, parts, devices, clips with
/// their notes, automation lanes) and adds its lines to `items` in that
/// order.
#[derive(Default, Serialize, schemars::JsonSchema)]
pub(crate) struct Diff {
    parts: Count,
    devices: Count,
    clips: Count,
    notes: Count,
    lanes: Count,
    project: Vec<&'static str>,
    items: Vec<String>,
    /// Nothing differs.
    same: bool,
    /// Lines left out after [`DIFF_ITEMS`].
    #[serde(skip)]
    #[schemars(skip)]
    more: usize,
}

/// Where every device, clip or lane of a project is: by its id, the part
/// holding it, and it.
type Index<'p, T> = HashMap<Id, (&'p Part, &'p Arc<T>)>;

fn index<'p, T: 'p, I: IntoIterator<Item = &'p Arc<T>>>(
    p: &'p Project,
    list: impl Fn(&'p Part) -> I,
    id: impl Fn(&T) -> Id,
) -> Index<'p, T> {
    p.all_parts()
        .flat_map(|t| list(t).into_iter().map(move |x| (t.as_ref(), x)))
        .map(|(t, x)| (id(x), (t, x)))
        .collect()
}

/// A thing on a part that the diff matches by id between two projects:
/// a device, a clip or an automation lane.
trait Member {
    /// Its count in the diff.
    fn count(d: &mut Diff) -> &mut Count;
    /// What a line calls it: "device synth", "clip verse", "pan automation".
    fn label(&self) -> String;
    /// What changed from `prev`, on `was_on`, to `self`, on `part`, as
    /// words for its line, or `None` when nothing did. Counts the notes of a
    /// clip into `d`.
    fn changes(&self, prev: &Self, was_on: &Part, part: &Part, d: &mut Diff)
    -> Option<Vec<String>>;
}

impl Member for DeviceInst {
    fn count(d: &mut Diff) -> &mut Count {
        &mut d.devices
    }

    fn label(&self) -> String {
        format!("device {}", self.kind)
    }

    fn changes(&self, prev: &Self, was_on: &Part, part: &Part, _: &mut Diff) -> Option<Vec<String>> {
        if std::ptr::eq(prev, self) && was_on.id() == part.id() {
            return None;
        }
        let mut fields = moved(was_on, part);
        if prev.bypass != self.bypass {
            fields.push("bypass".into());
        }
        let keys: std::collections::BTreeSet<&String> =
            prev.params.keys().chain(self.params.keys()).collect();
        for key in keys {
            if prev.params.get(key) != self.params.get(key) {
                fields.push(key.clone());
            }
        }
        if prev.state != self.state {
            fields.push("plugin state".into());
        }
        if prev.meta != self.meta {
            fields.push("meta".into());
        }
        (!fields.is_empty()).then_some(fields)
    }
}

impl Member for Clip {
    fn count(d: &mut Diff) -> &mut Count {
        &mut d.clips
    }

    fn label(&self) -> String {
        if self.name.is_empty() {
            format!("clip {}", self.id)
        } else {
            format!("clip {}", self.name)
        }
    }

    fn changes(&self, prev: &Self, was_on: &Part, part: &Part, d: &mut Diff) -> Option<Vec<String>> {
        if std::ptr::eq(prev, self) && was_on.id() == part.id() {
            return None;
        }
        let mut fields = moved(was_on, part);
        for (field, differs) in [
            ("name", prev.name != self.name),
            ("start", prev.start != self.start),
            ("length", prev.length != self.length),
            ("muted", prev.muted != self.muted),
            ("meta", prev.meta != self.meta),
        ] {
            if differs {
                fields.push(field.into());
            }
        }
        match (&prev.content, &self.content) {
            (ClipContent::Midi { notes: was, .. }, ClipContent::Midi { notes: now, .. }) => {
                let n = diff_notes(was, now);
                if let Some(line) = notes_line(&n) {
                    fields.push(line);
                }
                d.notes.added += n.added;
                d.notes.removed += n.removed;
                d.notes.changed += n.changed;
            }
            (ClipContent::Custom(was), ClipContent::Custom(now)) if was.kind == now.kind => {
                let changed = custom_changes(was, now);
                if !changed.is_empty() {
                    fields.push(format!("kind {}: {}", now.kind.as_str(), changed.join(", ")));
                }
            }
            (was, now) if was.kind() != now.kind() => fields.push(format!("kind {} to {}", was.kind(), now.kind())),
            (was, now) if !same(was, now) => fields.push("audio".into()),
            _ => {}
        }
        (!fields.is_empty()).then_some(fields)
    }
}

impl Member for Lane {
    fn count(d: &mut Diff) -> &mut Count {
        &mut d.lanes
    }

    fn label(&self) -> String {
        format!("{} automation", self.name.to_lowercase())
    }

    /// A lane's line names no fields, and a lane that only moved to another
    /// part is not changed.
    fn changes(&self, prev: &Self, _: &Part, _: &Part, _: &mut Diff) -> Option<Vec<String>> {
        let differs = !std::ptr::eq(prev, self)
            && (prev.points != self.points
                || prev.shapes != self.shapes
                || prev.states != self.states
                || prev.enabled != self.enabled
                || prev.name != self.name);
        differs.then(Vec::new)
    }
}

/// Which parts of a custom clip differ, by name: its data, sound, signals
/// and media, never the data itself.
fn custom_changes(was: &CustomContent, now: &CustomContent) -> Vec<&'static str> {
    [
        ("data", !same(&was.data, &now.data)),
        ("sound", !same(&was.sound, &now.sound)),
        ("signals", !same(&was.signals, &now.signals)),
        ("media", !same(&was.media, &now.media)),
        ("timeline", was.timeline != now.timeline || was.offset != now.offset),
    ]
    .into_iter()
    .filter_map(|(part, differs)| differs.then_some(part))
    .collect()
}

/// "moved from part X" when a device or clip changed parts.
fn moved(was_on: &Part, part: &Part) -> Vec<String> {
    if was_on.id() != part.id() {
        vec![format!("moved from {}", part_name(was_on))]
    } else {
        Vec::new()
    }
}

/// "2 notes added, 1 note removed", or `None` when no note differs.
fn notes_line(n: &Count) -> Option<String> {
    let mut parts = Vec::new();
    for (count, what) in [(n.added, "added"), (n.removed, "removed"), (n.changed, "changed")] {
        if count > 0 {
            parts.push(format!("{count} note{} {what}", if count == 1 { "" } else { "s" }));
        }
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

fn part_name(t: &Part) -> String {
    if t.nest.is_none() && t.role() == Some(crate::model::graph::Role::Master) {
        "the master part".into()
    } else {
        format!(
            "part {}",
            if t.name.is_empty() {
                t.id().to_string()
            } else {
                t.name.clone()
            }
        )
    }
}

/// The fields of `part` that differ from `prev`, by name
/// ([`Part::changed_fields`]), but for the lists that the history gives
/// a line of each item of, and `graph`, which `vcas` and `device order`
/// say in words.
fn part_changes(prev: &Part, part: &Part) -> Vec<&'static str> {
    const LISTED: [&str; 5] = ["devices", "clips", "cues", "lanes", "graph"];
    let mut fields: Vec<&'static str> = part.changed_fields(prev).into_iter().filter(|field| !LISTED.contains(field)).collect();
    if !prev.vcas().eq(part.vcas()) {
        fields.push("vcas");
    }
    // The same devices in another order.
    let order = |t: &Part| t.devices().iter().map(|d| d.id).collect::<Vec<_>>();
    if order(prev) != order(part)
        && order(prev)
            .iter()
            .all(|i| part.devices().iter().any(|d| d.id == *i))
        && order(part)
            .iter()
            .all(|i| prev.devices().iter().any(|d| d.id == *i))
    {
        fields.push("device order");
    }
    fields
}

impl Diff {
    fn item(&mut self, line: String) {
        if self.items.len() < DIFF_ITEMS {
            self.items.push(line);
        } else {
            self.more += 1;
        }
    }

    /// The project's own fields: name, tempo, time signature, key, frame
    /// rate, meta and the order of the parts both have.
    fn project(&mut self, a: &Project, b: &Project) {
        if a.name != b.name {
            self.project.push("name");
        }
        if a.tempo != b.tempo || a.tempo_ramp != b.tempo_ramp || a.tempo_changes != b.tempo_changes {
            self.project.push("tempo");
        }
        if (a.sig_num, a.sig_den) != (b.sig_num, b.sig_den) || a.sig_changes != b.sig_changes {
            self.project.push("time signature");
        }
        if a.key != b.key {
            self.project.push("key");
        }
        if a.frame_rate != b.frame_rate {
            self.project.push("frame rate");
        }
        if a.meta != b.meta {
            self.project.push("meta");
        }
        if a.nests != b.nests {
            self.project.push("subprojects");
        }
        let order = |p: &Project| p.parts.iter().map(|t| t.id()).collect::<Vec<_>>();
        if order(a) != order(b) {
            let ids_a: std::collections::HashSet<Id> = order(a).into_iter().collect();
            let ids_b: std::collections::HashSet<Id> = order(b).into_iter().collect();
            let common_a: Vec<Id> = order(a).into_iter().filter(|i| ids_b.contains(i)).collect();
            let common_b: Vec<Id> = order(b).into_iter().filter(|i| ids_a.contains(i)).collect();
            if common_a != common_b {
                self.project.push("part order");
            }
        }
        if !self.project.is_empty() {
            let line = format!("~ project: {}", self.project.join(", "));
            self.item(line);
        }
    }

    /// Parts added and changed, in `b`'s order, then those removed, in
    /// `a`'s.
    fn parts(&mut self, a: &Project, b: &Project) {
        let parts_a: HashMap<Id, &Arc<Part>> = a.all_parts().map(|t| (t.id(), t)).collect();
        let parts_b: HashMap<Id, &Arc<Part>> = b.all_parts().map(|t| (t.id(), t)).collect();
        let mut rerouted = b.rerouted_since(a);
        for part in b.all_parts() {
            let Some(prev) = parts_a.get(&part.id()) else {
                self.parts.added += 1;
                self.item(format!("+ {}", part_name(part)));
                continue;
            };
            let routes = rerouted.remove(&part.id()).unwrap_or_default();
            if Arc::ptr_eq(prev, part) && routes.is_empty() {
                continue;
            }
            let mut fields = part_changes(prev, part);
            fields.extend(routes.into_iter().filter(|route| !fields.contains(route)).collect::<Vec<_>>());
            if !fields.is_empty() {
                self.parts.changed += 1;
                let name = if prev.name != part.name {
                    format!("{} (was {})", part_name(part), prev.name)
                } else {
                    part_name(part)
                };
                self.item(format!("~ {name}: {}", fields.join(", ")));
            }
        }
        for part in a.all_parts() {
            if !parts_b.contains_key(&part.id()) {
                self.parts.removed += 1;
                self.item(format!("- {}", part_name(part)));
            }
        }
    }

    /// The parts of one kind added and changed, by id, then those removed.
    fn members<T: Member>(&mut self, a: &Index<T>, b: &Index<T>) {
        for (id, (part, now)) in sorted(b) {
            let line = match a.get(&id) {
                None => {
                    T::count(self).added += 1;
                    format!("+ {} on {}", now.label(), part_name(part))
                }
                Some((was_on, prev)) => match now.changes(prev, was_on, part, self) {
                    None => continue,
                    Some(fields) => {
                        T::count(self).changed += 1;
                        let line = format!("~ {} on {}", now.label(), part_name(part));
                        if fields.is_empty() {
                            line
                        } else {
                            format!("{line}: {}", fields.join(", "))
                        }
                    }
                },
            };
            self.item(line);
        }
        for (id, (part, gone)) in sorted(a) {
            if !b.contains_key(&id) {
                T::count(self).removed += 1;
                self.item(format!("- {} on {}", gone.label(), part_name(part)));
            }
        }
    }

    fn finish(mut self) -> Self {
        if self.more > 0 {
            let more = self.more;
            self.items.push(format!("… and {more} more"));
        }
        self.same = self.project.is_empty()
            && [&self.parts, &self.devices, &self.clips, &self.notes, &self.lanes]
                .iter()
                .all(|c| c.total() == 0);
        self
    }
}

/// What differs from `a` to `b`, counted per kind, with a line of text for
/// each thing added, removed or changed.
///
/// Notes are compared within clips present in both: a note at the same start
/// and pitch with anything else different is changed, a note that moved in
/// time or pitch is one removed and one added. Notes of clips added or
/// removed are not counted.
pub(super) fn diff(a: &Project, b: &Project) -> Diff {
    let mut d = Diff::default();
    d.project(a, b);
    d.parts(a, b);
    d.members(&index(a, |t| t.devices(), |x| x.id), &index(b, |t| t.devices(), |x| x.id));
    d.members(&index(a, |t| &t.clips, |x| x.id), &index(b, |t| &t.clips, |x| x.id));
    d.members(&index(a, |t| t.curve_lanes(), |x| x.id), &index(b, |t| t.curve_lanes(), |x| x.id));
    d.finish()
}

fn sorted<T>(map: &HashMap<Id, T>) -> Vec<(Id, &T)>
where
    T: Copy,
{
    let mut out: Vec<(Id, &T)> = map.iter().map(|(id, x)| (*id, x)).collect();
    out.sort_by_key(|(id, _)| *id);
    out
}

/// Two notes that sound the same and carry the same data: their ids may
/// differ (one state was written before notes had them).
fn same_note(a: &Note, b: &Note) -> bool {
    a.start == b.start && a.length == b.length && a.pitch == b.pitch && a.velocity == b.velocity && a.meta == b.meta
}

pub(super) fn diff_notes<'a>(was: impl IntoIterator<Item = &'a Note>, now: impl IntoIterator<Item = &'a Note>) -> Count {
    let mut count = Count::default();
    let mut left: HashMap<(u64, u8), Vec<&Note>> = HashMap::new();
    for note in was {
        left.entry((note.start.to_bits(), note.pitch))
            .or_default()
            .push(note);
    }
    let mut unmatched = Vec::new();
    // Exact matches first, so a changed note is not paired with an unchanged one.
    for note in now {
        let key = (note.start.to_bits(), note.pitch);
        match left
            .get_mut(&key)
            .and_then(|list| list.iter().position(|n| same_note(n, note)).map(|i| list.remove(i)))
        {
            Some(_) => {}
            None => unmatched.push(key),
        }
    }
    for key in unmatched {
        match left.get_mut(&key).and_then(|list| list.pop()) {
            Some(_) => count.changed += 1,
            None => count.added += 1,
        }
    }
    count.removed = left.values().map(Vec::len).sum();
    count
}

/// The notes added, removed and changed from `was` to `now`, paired by
/// their id, so a note that moved in time or pitch is one changed note.
/// The notes with no id (0) are paired as `diff_notes` pairs them.
pub(super) fn note_changes(was: &Notes, now: &Notes) -> Count {
    let named = |note: &&Note| note.id != 0;
    let mut before: HashMap<u64, &Note> = was.iter().filter(named).map(|note| (note.id, note)).collect();
    let mut count = diff_notes(was.iter().filter(|note| note.id == 0), now.iter().filter(|note| note.id == 0));
    for note in now.iter().filter(named) {
        match before.remove(&note.id) {
            Some(old) if old != note => count.changed += 1,
            Some(_) => {}
            None => count.added += 1,
        }
    }
    count.removed += before.len();
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{LaneBase, Target};
    use serde_json::{Value, json};

    fn diff(a: &Project, b: &Project) -> Value {
        serde_json::to_value(super::diff(a, b)).unwrap()
    }

    #[test]
    fn note_changes_pair_the_notes_by_id_so_a_moved_note_is_one_change() {
        let note = |id: u64, start: f64, pitch: u8| -> Note {
            serde_json::from_value(json!({ "id": id, "start": start, "length": 1.0, "pitch": pitch })).expect("a note")
        };
        let was: Notes = vec![note(1, 0.0, 60), note(2, 1.0, 62), note(3, 2.0, 64)].into();
        type Counts = (usize, usize, usize);
        let rows: [(&str, Vec<Note>, Counts); 4] = [
            ("one note up a semitone", vec![note(1, 0.0, 61), note(2, 1.0, 62), note(3, 2.0, 64)], (0, 0, 1)),
            ("every note down an octave", vec![note(1, 0.0, 48), note(2, 1.0, 50), note(3, 2.0, 52)], (0, 0, 3)),
            ("two notes deleted", vec![note(2, 1.0, 62)], (0, 2, 0)),
            ("a note added", vec![note(1, 0.0, 60), note(2, 1.0, 62), note(3, 2.0, 64), note(4, 3.0, 65)], (1, 0, 0)),
        ];
        for (what, now, want) in rows {
            let count = note_changes(&was, &now.into());
            assert_eq!((count.added, count.removed, count.changed), want, "{what}");
        }
    }

    #[test]
    fn diff_counts_each_kind() {
        let mut a = Project::default();
        let mut part = Part::new(1);
        part.name = "Bass".into();
        part.devices_mut().unwrap().push(Arc::new(DeviceInst {
            id: 2,
            kind: "synth".into(),
            bypass: false,
            params: Default::default(),
            state: None,
            meta: Default::default(),
            loaded: 0,
            name: None,
            offline: false,
            sidechain: None,
            sidechain_pre: false,
            outputs: Default::default(),
            param_ids: Default::default(),
            files: Default::default(),
        }));
        let note = |start: f64, pitch: u8| Note {
            start,
            length: 1.0,
            pitch,
            velocity: crate::model::Velocity(100),
            meta: Default::default(),
            lyric: None,
            id: 0,
            attr: None,
        };
        let notes = vec![note(0.0, 60), note(1.0, 62), note(2.0, 64)].into();
        part.clips.push(Arc::new(Clip {
            name: "verse".into(),
            length: 4.0,
            ..Clip::new(3, ClipContent::Midi { notes, controls: Vec::new() })
        }));
        let custom: Clip = serde_json::from_value(json!({
            "id": 9, "name": "cue", "start": 8.0, "length": 2.0, "muted": false,
            "content": { "kind": "custom", "type": "comment",
                "data": { "json": "{\"text\":\"one\"}" } },
        }))
        .unwrap();
        part.clips.push(Arc::new(custom));
        let mut eq = (*part.devices()[0]).clone();
        eq.id = 6;
        eq.kind = "eq".into();
        part.devices_mut().unwrap().push(Arc::new(eq));
        let lane = |id: Id| Lane { points: vec![(0.0, 0.0)], ..Lane::new(id, LaneBase::Curve) };
        part.add_lane(lane(5), &Target::Volume);
        a.parts.push(Arc::new(part));
        let empty = diff(&a, &a);
        assert_eq!(empty["same"], json!(true));

        let mut b = a.clone();
        b.tempo = 100.0;
        let mut added = Part::new(4);
        added.add_lane(lane(8), &Target::Pan);
        b.parts.push(Arc::new(added));
        {
            let t = Arc::make_mut(&mut b.parts[0]);
            t.name = "Low".into();
            t.set_volume(-6.0);
            t.devices_mut().unwrap().remove(1);
            Arc::make_mut(t.curve_lanes_mut().next().expect("a lane")).points.push((4.0, -6.0));
            Arc::make_mut(&mut t.devices_mut().unwrap()[0])
                .params
                .insert("cutoff".into(), 500.0);
            let clip = Arc::make_mut(&mut t.clips[0]);
            let ClipContent::Midi { notes, .. } = &mut clip.content else {
                unreachable!()
            };
            notes[1].velocity = crate::model::Velocity(50); // changed
            notes.remove(2); // removed
            notes.push(note(3.0, 67)); // added
            notes.push(note(3.5, 69)); // added
            let cue = Arc::make_mut(&mut t.clips[1]);
            let ClipContent::Custom(custom) = &mut cue.content else {
                unreachable!()
            };
            custom.data = serde_json::from_value(json!({ "json": "{\"text\":\"two\"}" })).unwrap();
        }
        let d = diff(&a, &b);
        assert_eq!(
            d,
            json!({
                "same": false,
                "project": ["tempo"],
                "parts": {"added": 1, "removed": 0, "changed": 1},
                "devices": {"added": 0, "removed": 1, "changed": 1},
                "clips": {"added": 0, "removed": 0, "changed": 2},
                "notes": {"added": 2, "removed": 1, "changed": 1},
                "lanes": {"added": 1, "removed": 0, "changed": 1},
                "items": [
                    "~ project: tempo",
                    "~ part Low (was Bass): name, volume",
                    "+ part 4",
                    "~ device synth on part Low: cutoff",
                    "- device eq on part Bass",
                    "~ clip verse on part Low: 2 notes added, 1 note removed, 1 note changed",
                    "~ clip cue on part Low: kind comment: data",
                    "~ volume automation on part Low",
                    "+ pan automation on part 4",
                ],
            })
        );
        let back = diff(&b, &a);
        assert_eq!(back["parts"]["removed"], json!(1));
        assert_eq!(
            back["items"],
            json!([
                "~ project: tempo",
                "~ part Bass (was Low): name, volume",
                "- part 4",
                "~ device synth on part Bass: cutoff",
                "+ device eq on part Bass",
                "~ clip verse on part Bass: 1 note added, 2 notes removed, 1 note changed",
                "~ clip cue on part Bass: kind comment: data",
                "~ volume automation on part Bass",
                "- pan automation on part 4",
            ])
        );
    }

    #[test]
    fn a_new_output_is_a_change_of_the_part_whose_output_it_is() {
        let mut a = Project::default();
        for (id, name) in [(1, "Bass"), (2, "Room")] {
            let mut part = Part::new(id);
            part.name = name.into();
            a.parts.push(Arc::new(part));
        }
        let mut b = a.clone();
        b.set_output(1, Some(2));
        assert_eq!(diff(&a, &b)["items"], json!(["~ part Bass: output"]));
    }
}
