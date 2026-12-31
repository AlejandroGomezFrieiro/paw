//! The notes of a range of the Ex line, found and snapped in the kernel
//! (`paw.api.note_span`, `paw.api.notes_snap`): `:%quantize` on a song of
//! 50 000 notes makes no table in Lua for each note.

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::Document;
use super::notes::NoteColumns;
use crate::model::modifiers::{Placed, QuantizeOptions, quantize};
use crate::model::{Clip, ClipContent, Id, Note, Project};

/// How near the start of a range a note may start and still be in it, in
/// beats. The Ex line in Lua reads it as `consts.RANGE_EPS`.
pub const RANGE_EPS: f64 = 1e-9;

/// The notes that a range of the Ex line holds: the MIDI clips of `clips`,
/// or else of `parts` that play in the time of the range, only those of
/// `only` when it is given, and in them the notes that start from `from`
/// to before `to` (beats of the song) with a pitch from `low` to `high`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct NoteSelection {
    pub parts: Option<Vec<Id>>,
    pub clips: Option<Vec<Id>>,
    pub only: Option<Vec<Id>>,
    pub from: Option<f64>,
    pub to: Option<f64>,
    pub low: Option<u8>,
    pub high: Option<u8>,
}

/// How `notes_snap` moves the notes: to the nearest of `lines` (beats of
/// the song, in order), `strength` of the way (0 to 1).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Snap {
    pub lines: Vec<f64>,
    pub strength: f64,
}

/// What a range holds: the count of its notes, and the first and the last
/// beat of the song that one of them starts on.
#[derive(Debug, PartialEq, serde::Serialize, schemars::JsonSchema)]
pub struct NoteSpan {
    pub count: usize,
    pub first: Option<f64>,
    pub last: Option<f64>,
    /// The clips where something moved one of these notes and said nothing,
    /// so that its written time is not known (`paw.written.settle`).
    pub unsettled: Vec<Id>,
}

/// A note that a selection holds: its clip, its place in the clip, and the
/// start of the clip.
struct Selected<'p> {
    clip: Id,
    place: usize,
    note: &'p Note,
    clip_start: f64,
}

impl NoteSelection {
    fn meets(&self, clip: &Clip) -> bool {
        match (self.from, self.to) {
            (Some(from), Some(to)) => clip.start < to && clip.start + clip.length > from - RANGE_EPS,
            _ => true,
        }
    }

    fn holds(&self, at: f64, pitch: u8) -> bool {
        let inside = match (self.from, self.to) {
            (Some(from), Some(to)) => at >= from - RANGE_EPS && at < to - RANGE_EPS,
            _ => true,
        };
        inside && pitch >= self.low.unwrap_or(0) && pitch <= self.high.unwrap_or(u8::MAX)
    }

    fn clips<'p>(&self, project: &'p Project) -> Result<Vec<&'p Clip>> {
        let mut clips: Vec<&Clip> = match (&self.clips, &self.parts) {
            (Some(ids), _) => ids
                .iter()
                .map(|&id| project.clip(id).map(AsRef::as_ref).with_context(|| format!("no clip {id}")))
                .collect::<Result<_>>()?,
            (None, Some(parts)) => {
                let mut out = Vec::new();
                for &id in parts {
                    let part = project.part(id).with_context(|| format!("no part {id}"))?;
                    let mut on_part: Vec<&Clip> = part.clips.iter().map(AsRef::as_ref).filter(|c| self.meets(c)).collect();
                    on_part.sort_by(|a, b| a.start.total_cmp(&b.start));
                    out.extend(on_part);
                }
                out
            }
            (None, None) => bail!("a selection of notes names its parts or its clips"),
        };
        if let Some(only) = &self.only {
            clips.retain(|c| only.contains(&c.id));
        }
        Ok(clips)
    }

    fn notes<'p>(&self, project: &'p Project) -> Result<Vec<Selected<'p>>> {
        let mut out = Vec::new();
        for clip in self.clips(project)? {
            let ClipContent::Midi { notes, .. } = &clip.content else {
                continue;
            };
            if !self.meets(clip) {
                continue;
            }
            for (place, note) in notes.iter().enumerate() {
                if self.holds(clip.start + note.start, note.pitch) {
                    out.push(Selected { clip: clip.id, place, note, clip_start: clip.start });
                }
            }
        }
        Ok(out)
    }
}

impl Document {
    /// The count of the notes of a selection, and the first and the last
    /// beat of the song that one of them starts on (`paw.api.note_span`).
    pub fn note_span(&self, selection: &NoteSelection) -> Result<NoteSpan> {
        let notes = selection.notes(&self.project)?;
        let beats = notes.iter().map(|n| n.clip_start + n.note.start);
        let mut unsettled: Vec<Id> = notes.iter().filter(|n| self.kinds.unsettled([n.note])).map(|n| n.clip).collect();
        unsettled.dedup();
        Ok(NoteSpan {
            count: notes.len(),
            first: beats.clone().reduce(f64::min),
            last: beats.reduce(f64::max),
            unsettled,
        })
    }

    /// Snap the starts of the notes of a selection to the lines of the
    /// song's grid, as one edit (`paw.api.notes_snap`). A note keeps its
    /// length, and its written time when it has one. Gives the count of the
    /// notes that moved: a note on a line already is not changed.
    pub fn notes_snap(&mut self, selection: &NoteSelection, snap: Snap) -> Result<usize> {
        let notes = selection.notes(&self.project)?;
        let placed = Placed {
            start: notes.iter().map(|n| n.note.start).collect(),
            length: vec![1.0; notes.len()],
            offset: notes.iter().map(|n| n.clip_start).collect(),
        };
        let params = Map::from_iter([("strength".to_owned(), Value::from(snap.strength))]);
        let options = QuantizeOptions { params, lines: snap.lines, ..QuantizeOptions::default() };
        let snapped = quantize(&placed, options)?;
        let mut columns = NoteColumns { start: Some(Vec::new()), ..NoteColumns::default() };
        for (note, start) in notes.iter().zip(snapped.start) {
            if start.to_bits() != note.note.start.to_bits() {
                columns.clip.push(note.clip);
                columns.place.push(note.place);
                columns.start.get_or_insert_default().push(start);
            }
        }
        let moved = columns.clip.len();
        if moved > 0 {
            self.notes_play(&columns)?;
        }
        Ok(moved)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::model::Part;

    /// A part 1 with clip 3 at beat 4 (notes at 0.1, 1.1 and 2.9 in the
    /// clip, pitches 60, 62 and 64) and an audio clip 5 at beat 0.
    fn document() -> Document {
        let midi: Clip = serde_json::from_value(json!({
            "id": 3, "name": "verse", "start": 4.0, "length": 4.0, "muted": false,
            "content": { "kind": "midi", "notes": [
                { "start": 0.1, "length": 1.0, "pitch": 60, "velocity": 100, "id": 1 },
                { "start": 1.1, "length": 1.0, "pitch": 62, "velocity": 100, "id": 2 },
                { "start": 2.9, "length": 1.0, "pitch": 64, "velocity": 100, "id": 3 },
            ] },
        }))
        .unwrap();
        let audio: Clip = serde_json::from_value(json!({
            "id": 5, "name": "loop", "start": 0.0, "length": 4.0, "muted": false,
            "content": { "kind": "audio", "file": "loop.wav", "offset": 0.0, "gain": 0.0 },
        }))
        .unwrap();
        let mut part = Part::new(1);
        part.clips.push(Arc::new(audio));
        part.clips.push(Arc::new(midi));
        let mut document = Document::default();
        document.project.parts.push(Arc::new(part));
        document
    }

    fn starts(document: &Document) -> Vec<f64> {
        let ClipContent::Midi { notes, .. } = &document.project.clip(3).unwrap().content else {
            panic!("clip 3 is a MIDI clip")
        };
        notes.iter().map(|n| n.start).collect()
    }

    fn selection(value: Value) -> NoteSelection {
        serde_json::from_value(value).unwrap()
    }

    #[test]
    fn a_selection_holds_the_notes_that_start_in_its_time_and_its_pitches() {
        let document = document();
        let span = |value: Value| document.note_span(&selection(value)).unwrap();
        let cases = [
            (json!({ "parts": [1] }), (3, Some(4.1), Some(6.9))),
            (json!({ "parts": [1], "from": 5.0, "to": 6.9 }), (1, Some(5.1), Some(5.1))),
            (json!({ "parts": [1], "low": 61 }), (2, Some(5.1), Some(6.9))),
            (json!({ "clips": [3], "high": 60 }), (1, Some(4.1), Some(4.1))),
            (json!({ "parts": [1], "only": [5] }), (0, None, None)),
            (json!({ "parts": [1], "from": 0.0, "to": 4.0 }), (0, None, None)),
        ];
        for (given, (count, first, last)) in cases {
            assert_eq!(span(given.clone()), NoteSpan { count, first, last, unsettled: Vec::new() }, "{given}");
        }
    }

    #[test]
    fn a_snap_moves_each_start_to_its_line_and_counts_the_moved_notes() {
        let mut document = document();
        let lines = (0..=10).map(f64::from).collect();
        let moved = document.notes_snap(&selection(json!({ "parts": [1] })), Snap { lines, strength: 1.0 }).unwrap();
        assert_eq!((moved, starts(&document)), (3, vec![0.0, 1.0, 3.0]));
        let lines = (0..=10).map(f64::from).collect();
        let again = document.notes_snap(&selection(json!({ "parts": [1] })), Snap { lines, strength: 1.0 }).unwrap();
        assert_eq!(again, 0, "notes on the lines already do not move");
    }

    #[test]
    fn a_selection_of_no_part_and_no_clip_is_an_error() {
        let error = document().note_span(&NoteSelection::default()).unwrap_err();
        assert_eq!(error.to_string(), "a selection of notes names its parts or its clips");
    }
}
