//! One note at a time: `paw.api.clip_note_*`.
//!
//! A clip's notes are kept in the order they start, lower pitches first
//! within a chord, and a note is named by its place in that order. These
//! calls change one note, or a few, without the whole list crossing into Lua
//! and back, which is what an editor does most. `paw.api.notes_set` changes
//! many notes of many clips, given as columns of values (a command over a
//! range, such as `:%quantize`).
//!
//! Indices here count from 0; `paw.api` shows them counting from 1.

use std::cmp::Ordering;
use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use paw_types::tempo::{EPS, TPQ};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::Document;
use super::carry::carry;
use super::values::Patch;
use super::written::WrittenChange;
use crate::model::check_notes;
use crate::model::{Id, Note, NoteAttr, Notes, Project, Velocity, de_attr};

/// What to change about a note. Fields left out stay as they are.
#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct NoteChange {
    /// Which note, in [`NotesEdit::set`].
    pub index: Option<usize>,
    pub start: Patch<f64>,
    pub length: Patch<f64>,
    pub pitch: Patch<u8>,
    pub velocity: Patch<Velocity>,
    /// Nil gives the note no meta.
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Patch<Map<String, Value>>,
    /// The words sung on the note; nil gives it none.
    pub lyric: Patch<String>,
    /// A new attribute, or none (`false`, or nil in the key form) to take
    /// it away. `false` is not a `NoteAttr`, so serde reads the field with
    /// `de_attr`, and a value left out keeps the attribute.
    #[serde(deserialize_with = "some_attr")]
    #[schemars(extend("x-teal" = "NoteAttr | boolean"))]
    pub attr: Option<Option<NoteAttr>>,
}

/// An attribute given in a change, as opposed to one left out.
fn some_attr<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Option<NoteAttr>>, D::Error> {
    de_attr(d).map(Some)
}

/// The tick nearest to `beat`, in beats.
fn on_tick(beat: f64) -> f64 {
    (beat * f64::from(TPQ)).round() / f64::from(TPQ)
}

/// Put the value of `patch` in `slot`: a field that has no empty state
/// refuses nil, which names `key`.
fn put<T: Clone>(patch: &Patch<T>, key: &str, slot: &mut T) -> Result<()> {
    match patch {
        Patch::Keep => {}
        Patch::Clear => bail!("`{key}` cannot be nil"),
        Patch::Set(value) => *slot = value.clone(),
    }
    Ok(())
}

impl NoteChange {
    fn apply(&self, note: &mut Note) -> Result<()> {
        put(&self.start, "start", &mut note.start)?;
        put(&self.length, "length", &mut note.length)?;
        put(&self.pitch, "pitch", &mut note.pitch)?;
        put(&self.velocity, "velocity", &mut note.velocity)?;
        match &self.meta {
            Patch::Clear => note.meta = Map::new(),
            meta => put(meta, "meta", &mut note.meta)?,
        }
        match &self.lyric {
            Patch::Keep => {}
            Patch::Clear => note.lyric = None,
            Patch::Set(lyric) => note.lyric = Some(lyric.clone()),
        }
        if let Some(attr) = self.attr {
            note.attr = attr;
        }
        Ok(())
    }
}

/// Several changes to one clip's notes, made together. Every index is a
/// note's place before any of them is made.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct NotesEdit {
    pub set: Vec<NoteChange>,
    pub remove: Vec<usize>,
    pub add: Vec<Note>,
}

/// One step of notes: how far they go in the clip and on the page of
/// notation, and how much louder they play.
#[derive(Clone, Copy, Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct NoteStep {
    /// In beats. No note goes before the start of its clip.
    pub by: f64,
    /// How far they go on the page, in beats: `by` when not given. They
    /// differ on a grid that swings.
    pub page: Option<f64>,
    /// Added to the velocity, from 1 to 127.
    pub louder: i64,
}

/// New values for many notes of many clips, as columns
/// (`paw.api.notes_set`): entry `i` of each column is about the note at
/// `place[i]` of clip `clip[i]`. A column that is not there keeps that
/// field of each note. Each place is the note's place before the change.
///
/// Columns and not a list of changes, so that an edit of thousands of
/// notes (`:%quantize`) crosses from Lua as a few lists of numbers, with
/// no table for each note.
#[derive(Debug, Default, schemars::JsonSchema)]
pub struct NoteColumns {
    pub clip: Vec<Id>,
    pub place: Vec<usize>,
    pub start: Option<Vec<f64>>,
    pub length: Option<Vec<f64>>,
    pub pitch: Option<Vec<u8>>,
    pub velocity: Option<Vec<u8>>,
}

/// The notes of one clip that a [`NoteColumns`] changes: each with its
/// place, as it is after the change.
struct ClipChanges {
    id: Id,
    changed: Vec<(usize, Note)>,
}

impl NoteColumns {
    /// Each column has an entry for each entry of `clip`.
    fn check_lengths(&self) -> Result<()> {
        let count = self.clip.len();
        let lengths = [
            ("place", Some(self.place.len())),
            ("start", self.start.as_ref().map(Vec::len)),
            ("length", self.length.as_ref().map(Vec::len)),
            ("pitch", self.pitch.as_ref().map(Vec::len)),
            ("velocity", self.velocity.as_ref().map(Vec::len)),
        ];
        for (name, length) in lengths {
            if let Some(length) = length
                && length != count
            {
                bail!("`{name}` has {length} entries, and `clip` has {count}");
            }
        }
        Ok(())
    }

    /// True when the change can move a note to another place in its clip.
    fn moves(&self) -> bool {
        self.start.is_some() || self.pitch.is_some()
    }

    /// Give `note` the values of entry `entry`.
    fn apply(&self, entry: usize, note: &mut Note) {
        if let Some(start) = &self.start {
            note.start = start[entry];
        }
        if let Some(length) = &self.length {
            note.length = length[entry];
        }
        if let Some(pitch) = &self.pitch {
            note.pitch = pitch[entry];
        }
        if let Some(velocity) = &self.velocity {
            note.velocity = Velocity(velocity[entry]);
        }
    }

    /// The changed notes of each clip, in the order the clips first come,
    /// each list in the order of the places. It checks everything and
    /// changes nothing: a wrong entry stops the change before it starts.
    fn changes(&self, project: &Project) -> Result<Vec<ClipChanges>> {
        self.check_lengths()?;
        // Each clip once, with its notes: a look for a clip walks the parts.
        let mut clips: Vec<(ClipChanges, &Notes)> = Vec::new();
        let mut slot_of: HashMap<Id, usize> = HashMap::new();
        for (entry, (&id, &place)) in self.clip.iter().zip(&self.place).enumerate() {
            let slot = match slot_of.get(&id) {
                Some(&slot) => slot,
                None => {
                    let found = ClipChanges { id, changed: Vec::new() };
                    clips.push((found, project.midi(id)?.0));
                    slot_of.insert(id, clips.len() - 1);
                    clips.len() - 1
                }
            };
            let (found, notes) = &mut clips[slot];
            let mut note = notes
                .get(place)
                .ok_or_else(|| no_note(id, place, notes.len()))?
                .clone();
            self.apply(entry, &mut note);
            check_notes(std::slice::from_ref(&note))
                .with_context(|| format!("note {} of clip {id}", place + 1))?;
            found.changed.push((place, note));
        }
        clips
            .into_iter()
            .map(|(mut found, _)| {
                // Two entries for one note would leave the result to their order.
                found.changed.sort_by_key(|(place, _)| *place);
                if let Some(pair) = found.changed.windows(2).find(|pair| pair[0].0 == pair[1].0) {
                    bail!("note {} of clip {} is in the columns twice", pair[0].0 + 1, found.id);
                }
                Ok(found)
            })
            .collect()
    }
}

/// Write the changes that [`NoteColumns::changes`] found, and keep each
/// clip's notes in their order when a note can have moved.
fn write_changes(project: &mut Project, changes: Vec<ClipChanges>, moves: bool) -> Result<()> {
    for ClipChanges { id, changed } in changes {
        edit_notes(project, id, |notes| {
            for (place, note) in changed {
                notes[place] = note;
            }
            if moves {
                // Stable, so notes that did not move keep their order.
                notes.sort_by(order);
            }
            Ok(())
        })?;
    }
    Ok(())
}

/// Which of a clip's notes to return. Bounds left out are open.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct NoteRange {
    /// Beats from the start of the clip: notes sounding anywhere in `from..to`.
    pub from: Option<f64>,
    pub to: Option<f64>,
    /// Pitches, both included.
    pub low: Option<u8>,
    pub high: Option<u8>,
}

/// The order notes are kept in.
fn order(a: &Note, b: &Note) -> Ordering {
    a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch))
}


/// Change the notes of clip `id` with `change`. The moves that belong to
/// one note (a key and a start in it) go with it (`carry`).
pub(super) fn edit_notes<R>(project: &mut Project, id: Id, change: impl FnOnce(&mut Notes) -> Result<R>) -> Result<R> {
    let (notes, controls) = project.midi_in(id)?;
    let before = controls.iter().any(|c| c.key.is_some()).then(|| notes.clone());
    let result = change(notes)?;
    if let Some(before) = before {
        carry(&before, notes, controls);
    }
    Ok(result)
}

fn no_note(id: Id, index: usize, count: usize) -> anyhow::Error {
    anyhow::anyhow!("clip {id} has no note {}: it has {count} notes", index + 1)
}

/// Put a note where it belongs, after any that start with it on its pitch.
fn insert(notes: &mut Notes, note: Note) -> usize {
    let at = notes.partition_point(|n| order(n, &note) != Ordering::Greater);
    notes.insert(at, note);
    at
}

impl Document {
    /// Add one note, and say where in the clip's notes it went.
    pub fn clip_note_add(&mut self, id: Id, mut note: Note) -> Result<usize> {
        check_notes(std::slice::from_ref(&note))?;
        // Named here, as `name_notes` would name it (the next free id), with
        // one look at the ids and nothing made: adding notes one by one to a
        // clip of many thousands stays quick.
        let notes = self.project.midi(id)?.0;
        let (mut last, mut taken) = (0, false);
        for other in notes {
            last = last.max(other.id);
            taken |= other.id == note.id;
        }
        if note.id == 0 || taken {
            note.id = last + 1;
        }
        self.edit_named(|p| Ok(insert(p.midi_in(id)?.0, note)))
    }

    /// Change one note, and say where it is afterwards: a note that starts
    /// at another time, or moves to another pitch, changes place.
    pub fn clip_note_set(&mut self, id: Id, index: usize, change: &NoteChange) -> Result<usize> {
        let notes = self.project.midi(id)?.0;
        let before = notes
            .get(index)
            .ok_or_else(|| no_note(id, index, notes.len()))?;
        let mut note = before.clone();
        change.apply(&mut note)?;
        let stays = order(before, &note) == Ordering::Equal;
        check_notes(std::slice::from_ref(&note))?;
        self.edit_named(|p| {
            edit_notes(p, id, |notes| {
                if stays {
                    notes[index] = note;
                    Ok(index)
                } else {
                    notes.remove(index);
                    Ok(insert(notes, note))
                }
            })
        })
    }

    pub fn clip_note_remove(&mut self, id: Id, index: usize) -> Result<()> {
        let count = self.project.midi(id)?.0.len();
        if index >= count {
            return Err(no_note(id, index, count));
        }
        self.edit_named(|p| {
            edit_notes(p, id, |notes| {
                notes.remove(index);
                Ok(())
            })
        })
    }

    /// Change, remove and add several notes as one edit.
    pub fn clip_notes_edit(&mut self, id: Id, edit: NotesEdit) -> Result<()> {
        let notes = self.project.midi(id)?.0;
        let count = notes.len();
        let mut changed = Vec::with_capacity(edit.set.len());
        for change in &edit.set {
            let index = change
                .index
                .context("every entry of `set` needs the `index` of its note")?;
            let mut note = notes
                .get(index)
                .ok_or_else(|| no_note(id, index, count))?
                .clone();
            change.apply(&mut note)?;
            changed.push((index, note));
        }
        if let Some(&index) = edit.remove.iter().find(|i| **i >= count) {
            return Err(no_note(id, index, count));
        }
        check_notes(&edit.add)?;
        for (_, note) in &changed {
            check_notes(std::slice::from_ref(note))?;
        }
        self.edit(|p| {
            edit_notes(p, id, |notes| {
                for (index, note) in changed {
                    notes[index] = note;
                }
                if !edit.remove.is_empty() {
                    let mut gone = vec![false; notes.len()];
                    edit.remove.iter().for_each(|i| gone[*i] = true);
                    let mut at = 0;
                    notes.retain(|_| {
                        at += 1;
                        !gone[at - 1]
                    });
                }
                notes.extend(edit.add);
                // Stable, so notes that did not move keep their order.
                notes.sort_by(order);
                Ok(())
            })
        })
    }

    /// Take the notes at `places` of a clip a step on, as one edit. Their
    /// written times and what marks added to their loudness go along.
    pub fn clip_notes_step(&mut self, id: Id, places: &[usize], step: NoteStep) -> Result<()> {
        let notes = self.project.midi(id)?.0;
        let ticks = f64::from(TPQ);
        let mut set = Vec::with_capacity(places.len());
        for &place in places {
            let note = notes.get(place).ok_or_else(|| no_note(id, place, notes.len()))?;
            let mut change = NoteChange { index: Some(place), ..NoteChange::default() };
            let mut told = WrittenChange::plays(note.start, note.length);
            if step.by.abs() > EPS {
                told.start = ((note.start + step.by) * ticks).round().max(0.0) / ticks;
                told.by = Some(step.page.unwrap_or(step.by));
                change.start = Patch::Set(told.start);
            }
            if step.louder != 0 {
                let velocity = (i64::from(note.velocity.0) + step.louder).clamp(1, 127);
                told.louder = Some(velocity - i64::from(note.velocity.0));
                change.velocity = Patch::Set(Velocity(u8::try_from(velocity)?));
            }
            if !note.meta.is_empty() {
                let mut meta = note.meta.clone();
                if self.kinds.retime(&mut meta, (note.start, note.length), &told) {
                    change.meta = Patch::Set(meta);
                }
            }
            set.push(change);
        }
        self.clip_notes_edit(id, NotesEdit { set, ..NotesEdit::default() })
    }

    /// Change many notes of many clips as one edit (`paw.api.notes_set`).
    /// A wrong entry changes nothing.
    pub fn notes_set(&mut self, columns: &NoteColumns) -> Result<()> {
        let changes = columns.changes(&self.project)?;
        let moves = columns.moves();
        // No note is added, and each changed note keeps its id.
        self.edit_named(|p| write_changes(p, changes, moves))
    }

    /// Change how many notes play, as one edit: each keeps its written time
    /// when it has one.
    pub(super) fn notes_play(&mut self, columns: &NoteColumns) -> Result<()> {
        let mut changes = columns.changes(&self.project)?;
        for clip in &mut changes {
            let (old, _) = self.project.midi(clip.id)?;
            for (place, note) in clip.changed.iter_mut().filter(|(_, note)| !note.meta.is_empty()) {
                let was = (old[*place].start, old[*place].length);
                let plays = WrittenChange::plays(note.start, note.length);
                self.kinds.retime(&mut note.meta, was, &plays);
            }
        }
        let moves = columns.moves();
        self.edit_named(|p| write_changes(p, changes, moves))
    }

    /// The last note on `pitch` to start of those that sound at `beat`, and its place. A note
    /// starts and ends at its nearest ticks, where a cursor on it is.
    pub fn clip_note_at(&self, id: Id, pitch: u8, beat: f64) -> Result<Option<(usize, &Note)>> {
        let (notes, _) = self.project.midi(id)?;
        Ok(notes
            .iter()
            .enumerate()
            // Notes are in the order they start: nothing later can be under the beat.
            .take_while(|(_, n)| on_tick(n.start) - EPS <= beat)
            .filter(|(_, n)| n.pitch == pitch && beat < on_tick(n.start + n.length).max(on_tick(n.start) + 1.0 / f64::from(TPQ)) - EPS)
            .last())
    }

    /// The notes within a range, each with its place.
    pub fn clip_notes_in(&self, id: Id, range: &NoteRange) -> Result<Vec<(usize, &Note)>> {
        let (low, high) = (range.low.unwrap_or(0), range.high.unwrap_or(u8::MAX));
        let from = range.from.unwrap_or(f64::NEG_INFINITY);
        let to = range.to.unwrap_or(f64::INFINITY);
        let (notes, _) = self.project.midi(id)?;
        Ok(notes
            .iter()
            .enumerate()
            .take_while(|(_, n)| n.start < to)
            .filter(|(_, n)| n.start + n.length > from && n.pitch >= low && n.pitch <= high)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::model::{Clip, Part};

    /// A project with clip 3: C4, D4 and E4 a beat apart, named 1 to 3.
    fn project() -> Project {
        let clip: Clip = serde_json::from_value(json!({
            "id": 3, "name": "verse", "start": 0.0, "length": 8.0, "muted": false,
            "content": { "kind": "midi", "notes": [
                { "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 100, "id": 1 },
                { "start": 1.0, "length": 1.0, "pitch": 62, "velocity": 100, "id": 2 },
                { "start": 2.0, "length": 1.0, "pitch": 64, "velocity": 100, "id": 3 },
            ] },
        }))
        .unwrap();
        let mut part = Part::new(1);
        part.clips.push(Arc::new(clip));
        let mut project = Project::default();
        project.parts.push(Arc::new(part));
        project
    }

    /// Each note of clip 3 as (id, start, pitch, velocity).
    fn notes(project: &Project) -> Vec<(u64, f64, u8, u8)> {
        project
            .midi(3)
            .unwrap()
            .0
            .iter()
            .map(|n| (n.id, n.start, n.pitch, n.velocity.0))
            .collect()
    }

    /// What `Document::notes_set` does to the project.
    fn set(project: &mut Project, columns: &NoteColumns) -> Result<()> {
        let changes = columns.changes(project)?;
        write_changes(project, changes, columns.moves())
    }

    #[test]
    fn columns_move_notes_and_the_clip_keeps_them_in_order() {
        let mut project = project();
        let columns = NoteColumns {
            clip: vec![3, 3],
            place: vec![2, 0],
            start: Some(vec![0.5, 2.5]),
            ..NoteColumns::default()
        };
        set(&mut project, &columns).unwrap();
        assert_eq!(
            notes(&project),
            [(3, 0.5, 64, 100), (2, 1.0, 62, 100), (1, 2.5, 60, 100)],
            "the moved notes, in the order of their starts, with their ids"
        );
    }

    #[test]
    fn a_column_that_is_not_there_keeps_that_value() {
        let mut project = project();
        let columns = NoteColumns {
            clip: vec![3],
            place: vec![1],
            velocity: Some(vec![40]),
            ..NoteColumns::default()
        };
        set(&mut project, &columns).unwrap();
        assert_eq!(notes(&project), [(1, 0.0, 60, 100), (2, 1.0, 62, 40), (3, 2.0, 64, 100)]);
    }

    #[test]
    fn a_wrong_entry_gives_an_error_and_changes_nothing() {
        let columns = |clip: Vec<Id>, place: Vec<usize>, length: Vec<f64>| NoteColumns {
            clip,
            place,
            length: Some(length),
            ..NoteColumns::default()
        };
        let cases = [
            (columns(vec![3], vec![0], vec![]), "`length` has 0 entries, and `clip` has 1"),
            (columns(vec![3], vec![5], vec![2.0]), "clip 3 has no note 6: it has 3 notes"),
            (columns(vec![9], vec![0], vec![2.0]), "no clip 9"),
            (columns(vec![3, 3], vec![1, 1], vec![2.0, 3.0]), "note 2 of clip 3 is in the columns twice"),
            (
                columns(vec![3, 3], vec![0, 1], vec![2.0, 0.0]),
                "note 2 of clip 3: a note needs a finite start and a length above 0, not start 1 length 0",
            ),
        ];
        let before = notes(&project());
        for (columns, want) in cases {
            let mut project = project();
            let Err(error) = set(&mut project, &columns) else { panic!("{columns:?} was taken") };
            assert_eq!(format!("{error:#}"), want, "{columns:?}");
            assert_eq!(notes(&project), before, "{columns:?} changed the notes");
        }
    }

    /// A note that a player made late starts and ends between two ticks, and
    /// the cursor is on a tick.
    #[test]
    fn the_note_at_a_beat_is_the_last_to_start_of_those_that_sound_on_its_tick() {
        let mut project = project();
        let clip: Clip = serde_json::from_value(json!({
            "id": 4, "name": "late", "start": 8.0, "length": 8.0, "muted": false,
            "content": { "kind": "midi", "notes": [
                { "start": 1.000_000_4, "length": 1.0, "pitch": 60, "velocity": 100, "id": 11 },
                { "start": 1.5, "length": 1.0, "pitch": 60, "velocity": 100, "id": 12 },
                { "start": 2.6, "length": 0.000_000_1, "pitch": 60, "velocity": 100, "id": 13 },
            ] },
        }))
        .unwrap();
        Arc::make_mut(&mut project.parts[0]).clips.push(Arc::new(clip));
        let mut document = Document::new(0.0);
        document.project = project;
        let at = |beat: f64| document.clip_note_at(4, 60, beat).unwrap().map(|(_, note)| note.id);
        for (beat, want) in [(0.9, None), (1.0, Some(11)), (1.5, Some(12)), (2.0, Some(12)), (2.5, None), (2.6, Some(13))] {
            assert_eq!(at(beat), want, "at {beat}");
        }
    }
}
