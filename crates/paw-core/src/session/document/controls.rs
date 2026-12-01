//! The moves of a clip in a range: read and replaced without the rest.
//!
//! A clip of a long song has many moves. A view of one note (its own pitch
//! bend in a lane of the piano roll) reads and writes only the moves of
//! that note, so a key does not send each move of the clip to Lua and back.

pub(crate) mod reads;

use std::collections::HashSet;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use super::Document;
use super::carry::owners;
use super::values::check_controls;
use crate::model::{ClipContent, Control, ControlKind, Id, Note, Notes, Project};

/// The ends of a range are found to a millionth of a beat, far under a
/// tick: a time in Lua as text (a triplet) is a little off its true value.
const EPS: f64 = 1e-6;

/// A type of move, as Lua names it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum KindName {
    Cc,
    Bend,
    Pressure,
    Registered,
    Assignable,
    Program,
}

impl KindName {
    fn of(kind: &ControlKind) -> Self {
        match kind {
            ControlKind::Cc { .. } => Self::Cc,
            ControlKind::Bend => Self::Bend,
            ControlKind::Pressure => Self::Pressure,
            ControlKind::Registered { .. } => Self::Registered,
            ControlKind::Assignable { .. } => Self::Assignable,
            ControlKind::Program { .. } => Self::Program,
        }
    }
}

/// The number of a controller: a CC's number, the index of a registered or
/// assignable controller.
fn number_of(kind: &ControlKind) -> Option<u8> {
    match *kind {
        ControlKind::Cc { number } => Some(number),
        ControlKind::Registered { index, .. } | ControlKind::Assignable { index, .. } => Some(index),
        _ => None,
    }
}

/// Which moves of a clip: from `from` up to `to` (beats of the clip, `to`
/// not included), on the key `key`, of the type `kind` and the controller
/// `number`, and with `note`, only the moves that the note of that id owns
/// (see `carry`). A field that is not given matches each move.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct ControlRange {
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub key: Option<u8>,
    #[serde(rename = "type")]
    #[schemars(with = "Option<String>", extend("x-teal" = "ControlType"))]
    pub kind: Option<KindName>,
    pub number: Option<u8>,
    pub note: Option<u64>,
}

impl ControlRange {
    fn within(&self, c: &Control) -> bool {
        self.from.is_none_or(|from| c.start >= from - EPS) && self.to.is_none_or(|to| c.start < to - EPS)
    }

    fn matches(&self, c: &Control) -> bool {
        self.within(c)
            && self.key.is_none_or(|key| c.key == Some(key))
            && self.kind.is_none_or(|kind| KindName::of(&c.what) == kind)
            && self.number.is_none_or(|number| number_of(&c.what) == Some(number))
    }

    /// The places from the first move at `from` or after it up to the
    /// first at `to` or after it: the moves are in the order of their start.
    fn window(&self, controls: &[Control]) -> (usize, usize) {
        let first = self.from.map_or(0, |from| controls.partition_point(|c| c.start < from - EPS));
        let to = self.to.unwrap_or(f64::INFINITY);
        (first, first + controls[first..].partition_point(|c| c.start < to - EPS))
    }

    /// The places in `controls` of the moves in the range.
    fn picked(&self, notes: &Notes, controls: &[Control]) -> HashSet<usize> {
        let (first, end) = self.window(controls);
        let window = &controls[first..end];
        let owned: Option<HashSet<usize>> = self.note.map(|id| {
            owners(notes, window).into_iter().filter(|(_, n)| n.id == id).map(|(place, _)| place).collect()
        });
        window
            .iter()
            .enumerate()
            .filter(|(place, c)| self.matches(c) && owned.as_ref().is_none_or(|o| o.contains(place)))
            .map(|(place, _)| first + place)
            .collect()
    }
}

/// Put `new` in place of the moves of `controls` in `range`.
fn replace(notes: &Notes, controls: &mut Vec<Control>, range: &ControlRange, new: Vec<Control>) -> Result<()> {
    if let Some(c) = new.iter().find(|c| !range.matches(c)) {
        bail!("the move {c:?} is outside the range {range:?}");
    }
    if let Some(id) = range.note {
        if !notes.iter().any(|n| n.id == id) {
            bail!("the clip has no note {id} now: open the curve of the note again");
        }
        let mut sorted = new.clone();
        sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
        let owned = owners(notes, &sorted);
        if let Some((_, c)) = sorted.iter().enumerate().find(|(place, _)| owned.get(place).is_none_or(|n| n.id != id)) {
            bail!("a move at beat {} of the clip belongs to another note than note {id}", c.start);
        }
    }
    let picked = range.picked(notes, controls);
    let mut place = 0;
    controls.retain(|_| {
        place += 1;
        !picked.contains(&(place - 1))
    });
    controls.extend(new);
    controls.sort_by(|a, b| a.start.total_cmp(&b.start));
    Ok(())
}

fn midi_mut(project: &mut Project, id: Id) -> Result<(&Notes, &mut Vec<Control>)> {
    match &mut project.clip_mut(id).with_context(|| format!("no clip {id}"))?.content {
        ClipContent::Midi { notes, controls } => Ok((notes, controls)),
        ClipContent::Audio { .. } => bail!("clip {id} is an audio clip"),
        other => bail!("clip {id} is a clip of the kind `{}`", other.kind()),
    }
}

/// The owner of each move of `controls` among `notes`, both in any order,
/// by the rule of [`owners`]: the place of the note in `notes` from 1, or
/// 0 for a move of no note. A list in no clip (a take that does not play)
/// gets its owners by the same rule as a clip.
pub(crate) fn owner_places(mut notes: Vec<Note>, controls: &[Control]) -> Vec<usize> {
    for (place, note) in notes.iter_mut().enumerate() {
        note.id = place as u64 + 1;
    }
    notes.sort_by(|a, b| a.start.total_cmp(&b.start));
    let mut sorted = Notes::new();
    sorted.assign(notes);
    let mut order: Vec<usize> = (0..controls.len()).collect();
    order.sort_by(|&a, &b| controls[a].start.total_cmp(&controls[b].start));
    let in_order: Vec<Control> = order.iter().map(|&i| controls[i].clone()).collect();
    let mut places = vec![0; controls.len()];
    for (at, note) in owners(&sorted, &in_order) {
        places[order[at]] = usize::try_from(note.id).unwrap_or(0);
    }
    places
}

impl Document {
    /// The moves of a MIDI clip in `range`, in the order of their start.
    pub(crate) fn clip_controls_in(&self, id: Id, range: &ControlRange) -> Result<Vec<&Control>> {
        let controls = self.clip_controls(id)?;
        let picked = range.picked(self.clip_notes(id)?, controls);
        Ok(controls.iter().enumerate().filter(|(place, _)| picked.contains(place)).map(|(_, c)| c).collect())
    }

    /// The id of the note that owns each move of a MIDI clip, in the order
    /// of the moves: 0 for a move of no note.
    pub(crate) fn clip_control_owners(&self, id: Id) -> Result<Vec<u64>> {
        let controls = self.clip_controls(id)?;
        let owners = owners(self.clip_notes(id)?, controls);
        Ok((0..controls.len()).map(|place| owners.get(&place).map_or(0, |n| n.id)).collect())
    }

    /// Put `new` in place of the moves of a MIDI clip in `range`, as one
    /// edit. Each move of `new` is in the range.
    pub(crate) fn clip_replace_controls(&mut self, id: Id, range: &ControlRange, new: Vec<Control>) -> Result<()> {
        let new = check_controls(new)?;
        self.edit(|p| {
            let (notes, controls) = midi_mut(p, id)?;
            replace(notes, controls, range, new)
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::Note;

    fn control(value: serde_json::Value) -> Control { serde_json::from_value(value).unwrap() }

    fn range(value: serde_json::Value) -> ControlRange { serde_json::from_value(value).unwrap() }

    /// C4 (id 1) at 1 for two beats, and C4 (id 2) at 1.5 over it.
    fn notes() -> Notes {
        let list: Vec<Note> = serde_json::from_value(json!([
            { "start": 1.0, "length": 2.0, "pitch": 60, "id": 1 },
            { "start": 1.5, "length": 1.0, "pitch": 60, "id": 2 },
        ]))
        .unwrap();
        let mut notes = Notes::new();
        notes.assign(list);
        notes
    }

    /// A modulation at 0, 1 and 3, and bends on key 60 at 1, 1.25 and 2.
    fn moves() -> Vec<Control> {
        vec![
            control(json!({ "start": 0.0, "type": "cc", "number": 1, "value": 0.1 })),
            control(json!({ "start": 1.0, "type": "cc", "number": 1, "value": 0.2 })),
            control(json!({ "start": 1.0, "type": "bend", "key": 60, "value": 0.0 })),
            control(json!({ "start": 1.25, "type": "bend", "key": 60, "value": 0.25 })),
            control(json!({ "start": 2.0, "type": "bend", "key": 60, "value": 0.5 })),
            control(json!({ "start": 3.0, "type": "cc", "number": 1, "value": 0.3 })),
        ]
    }

    fn values(all: &[Control], places: &HashSet<usize>) -> Vec<f64> {
        let mut out: Vec<f64> = places.iter().map(|&p| all[p].value).collect();
        out.sort_by(f64::total_cmp);
        out
    }

    #[test]
    fn a_range_finds_the_moves_of_one_note() {
        let (notes, all) = (notes(), moves());
        let first = range(json!({ "from": 1.0, "to": 3.0, "key": 60, "type": "bend", "note": 1 }));
        assert_eq!(values(&all, &first.picked(&notes, &all)), [0.0, 0.25], "the move at 2 is the note that started later");
        let second = range(json!({ "from": 1.5, "to": 2.5, "key": 60, "type": "bend", "note": 2 }));
        assert_eq!(values(&all, &second.picked(&notes, &all)), [0.5], "its own move");
        let modulation = range(json!({ "type": "cc", "number": 1 }));
        assert_eq!(modulation.picked(&notes, &all).len(), 3, "with no times, every move of CC 1");
    }

    #[test]
    fn the_ends_of_a_range_allow_a_time_written_as_text() {
        let (notes, mut all) = (notes(), moves());
        all.push(control(json!({ "start": 2.0 / 3.0, "type": "pressure", "key": 60, "value": 0.5 })));
        all.sort_by(|a, b| a.start.total_cmp(&b.start));
        let triplet = range(json!({ "from": 0.66666666666667, "to": 1.0, "type": "pressure" }));
        assert_eq!(values(&all, &triplet.picked(&notes, &all)), [0.5], "the move at 2/3 is in a range from 0.66666666666667");
    }

    #[test]
    fn a_replace_keeps_the_moves_outside_the_range_and_refuses_a_move_outside_it() {
        let (notes, mut all) = (notes(), moves());
        let first = range(json!({ "from": 1.0, "to": 3.0, "key": 60, "type": "bend", "note": 1 }));
        replace(&notes, &mut all, &first, vec![control(json!({ "start": 1.125, "type": "bend", "key": 60, "value": 0.75 }))])
            .unwrap();
        let after: Vec<(f64, f64)> = all.iter().map(|c| (c.start, c.value)).collect();
        assert_eq!(
            after,
            [(0.0, 0.1), (1.0, 0.2), (1.125, 0.75), (2.0, 0.5), (3.0, 0.3)],
            "the new bend in place of the two of the first note"
        );
        let outside = control(json!({ "start": 5.0, "type": "bend", "key": 60, "value": 0.1 }));
        assert!(replace(&notes, &mut all, &first, vec![outside]).is_err(), "a move after the range");
        let of_second = control(json!({ "start": 1.75, "type": "bend", "key": 60, "value": 0.1 }));
        let error = replace(&notes, &mut all, &first, vec![of_second]).unwrap_err().to_string();
        assert!(error.contains("belongs to another note"), "a move in the time of the second note: {error}");
        let gone = range(json!({ "from": 1.0, "to": 3.0, "key": 60, "type": "bend", "note": 9 }));
        let error = replace(&notes, &mut all, &gone, vec![]).unwrap_err().to_string();
        assert!(error.contains("has no note 9"), "a note that is not there: {error}");
    }

    #[test]
    fn the_owners_of_a_list_in_no_clip_are_places_in_the_list() {
        let list: Vec<Note> = serde_json::from_value(json!([
            { "start": 1.5, "length": 1.0, "pitch": 60 },
            { "start": 1.0, "length": 2.0, "pitch": 60 },
        ]))
        .unwrap();
        let mut all = moves();
        all.reverse();
        assert_eq!(
            owner_places(list, &all),
            [0, 1, 2, 2, 0, 0],
            "the bend at 2 is the note at 1.5 (place 1), the bends at 1 and 1.25 the note at 1 (place 2)"
        );
    }
}
