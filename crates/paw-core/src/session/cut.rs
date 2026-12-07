//! The cut of the clips of a part at the edges of a stretch of time, and
//! the paste of a stretch of time: what the operators of the arrange view
//! do to the clips that a region reaches into (`paw.edit.arrange`).
//!
//! A piece of a clip plays as the clip did: stretched, shifted and looped
//! from where it begins, with its takes and its comp. A MIDI piece keeps
//! the notes that start in it, and each note of a clip with takes or a
//! comp stays whole past the cut. A move of a controller goes with the
//! note that owns it. An audio piece keeps a fade only on an edge of the
//! clip.

use std::collections::HashSet;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use super::Session;
use super::clip_time::{ClipTime, EPS, Moved};
use super::document::controls::owner_places;
use super::snapshot::Fields;
use super::window_time::WindowTime;
use crate::model::{Clip, ClipContent, Control, Id, Note};

/// A clip as a cut reads it: the clip, its view as `clip_get` gives it,
/// how it plays, and its notes when it is a MIDI clip.
struct Cutting<'a> {
    clip: &'a Clip,
    view: Fields,
    played: ClipTime,
    notes: Option<Vec<Note>>,
    controls: Vec<Control>,
}

/// The value of the number `key` of `fields`.
pub(super) fn number(fields: &Fields, key: &str) -> Option<f64> {
    fields.get(key).and_then(Value::as_f64)
}

/// Put `value` at `key` in `fields`, when there is a value.
fn put(fields: &mut Fields, key: &str, value: Option<Value>) {
    if let Some(value) = value.filter(|value| !value.is_null()) {
        fields.insert(key.to_owned(), value);
    }
}

impl Cutting<'_> {
    fn start(&self) -> f64 {
        self.clip.start
    }

    fn end(&self) -> f64 {
        self.clip.start + self.clip.length
    }

    fn is_midi(&self) -> bool {
        self.notes.is_some()
    }

    fn has_takes(&self) -> bool {
        self.view.contains_key("takes")
    }

    fn offset(&self) -> f64 {
        number(&self.view, "offset").unwrap_or(0.0)
    }
}

impl Session {
    /// Where a piece that starts `by` beats into the clip `c` plays from.
    fn moved(&self, c: &Cutting, time: WindowTime, by: f64) -> Moved {
        c.played.moved(&|beats, at| self.window_seconds(time, beats, at), by)
    }

    /// Give `snap` the way the clip `c` plays, from `by` beats into it.
    fn carry(&self, c: &Cutting, time: WindowTime, snap: &mut Fields, by: f64) -> Moved {
        let (fields, moved) = c.played.carry(&|beats, at| self.window_seconds(time, beats, at), by);
        snap.extend(fields);
        moved
    }

    /// The beats from the start of the clip where each move of `moves`
    /// goes when the notes are cut into pieces: the start of the note that
    /// owns it when the notes stay `whole` past a cut, else its own start
    /// (`paw.edit.move_places`).
    fn move_places(notes: &[Note], moves: &[Control], whole: bool) -> Vec<f64> {
        let owners = if whole && !moves.is_empty() { owner_places(notes.to_vec(), moves) } else { Vec::new() };
        moves
            .iter()
            .enumerate()
            .map(|(i, move_)| {
                let owner = owners.get(i).copied().and_then(|place| place.checked_sub(1)).and_then(|place| notes.get(place));
                owner.map_or(move_.start, |note| note.start)
            })
            .collect()
    }

    /// The part of the clip `c` between two beats as a snapshot, or none
    /// when there is none. With `with_takes`, the snapshot holds the takes
    /// of the piece.
    fn piece(&self, c: &Cutting, time: WindowTime, (from, to): (f64, f64), with_takes: bool) -> Result<Option<Fields>> {
        let (a, b) = (c.start().max(from), c.end().min(to));
        if b - a <= EPS {
            return Ok(None);
        }
        let keeps_end = c.end() - b < EPS;
        let mut snap = Fields::new();
        for key in ["name", "kind", "muted", "comp"] {
            put(&mut snap, key, c.view.get(key).cloned());
        }
        snap.insert("start".into(), json!(a));
        snap.insert("length".into(), json!(b - a));
        let moved = self.carry(c, time, &mut snap, a - c.start());
        if with_takes && c.has_takes() {
            let shift = c.clip.looped.then_some(moved.shift);
            let takes = self.doc.clip_takes(c.clip.id, Some((a - c.start(), b - c.start())), shift)?;
            put(&mut snap, "takes", takes.map(serde_json::to_value).transpose()?);
        }
        if a - c.start() < EPS && keeps_end && !c.clip.meta.is_empty() {
            snap.insert("meta".into(), Value::Object(c.clip.meta.clone()));
        }
        match (&c.clip.content, &c.notes) {
            (ClipContent::Midi { .. }, Some(notes)) if c.clip.looped => {
                let shifted = |start: f64| start + moved.shift;
                snap.insert("notes".into(), Value::Array(notes.iter().map(|n| note_at(n, shifted(n.start), n.length)).collect::<Result<_>>()?));
                let moves: Vec<Value> = c.controls.iter().map(|m| control_at(m, shifted(m.start))).collect::<Result<_>>()?;
                if !moves.is_empty() {
                    snap.insert("controls".into(), Value::Array(moves));
                }
            }
            (ClipContent::Nest { .. }, _) => {
                put(&mut snap, "nest", c.view.get("nest").cloned());
                put(&mut snap, "play", c.view.get("play").cloned());
                snap.insert("offset".into(), json!(c.offset() + (a - c.start())));
            }
            (ClipContent::Midi { .. }, Some(notes)) => {
                let whole = c.has_takes() || c.clip.comp.is_some();
                let mut kept = Vec::new();
                for note in notes {
                    let start = c.start() + note.start;
                    if start >= a - EPS && start < b - EPS {
                        let length = if whole { note.length } else { note.length.min(b - start) };
                        kept.push(note_at(note, start - a, length)?);
                    }
                }
                snap.insert("notes".into(), Value::Array(kept));
                let mut moves = Vec::new();
                for (move_, at) in c.controls.iter().zip(Self::move_places(notes, &c.controls, whole)) {
                    let owner_start = c.start() + at;
                    if owner_start >= a - EPS && owner_start < b - EPS {
                        moves.push(control_at(move_, c.start() + move_.start - a)?);
                    }
                }
                if !moves.is_empty() {
                    snap.insert("controls".into(), Value::Array(moves));
                }
            }
            _ => {
                put(&mut snap, "file", c.view.get("file").cloned());
                put(&mut snap, "gain", c.view.get("gain").cloned());
                put(&mut snap, "offset", moved.offset.map(|offset| json!(offset)));
                let fade = |key: &str, on_edge: bool| if on_edge { number(&c.view, key).unwrap_or(0.0).min(b - a) } else { 0.0 };
                snap.insert("fade_in".into(), json!(fade("fade_in", a - c.start() < EPS)));
                snap.insert("fade_out".into(), json!(fade("fade_out", keeps_end)));
            }
        }
        Ok(Some(snap))
    }

    /// The clip `clip` of `part` as a cut reads it now.
    fn cutting_of<'a>(&self, clip: &'a Clip, part: Id) -> Result<Cutting<'a>> {
        let Value::Object(view) = serde_json::to_value(self.listed_view(clip, part))? else {
            anyhow::bail!("a clip view is a table")
        };
        let (notes, controls) = match &clip.content {
            ClipContent::Midi { .. } => (Some(self.doc.clip_notes(clip.id)?.to_vec()), self.doc.clip_controls(clip.id)?.to_vec()),
            _ => (None, Vec::new()),
        };
        let played = serde_json::from_value(Value::Object(view.clone()))?;
        Ok(Cutting { clip, view, played, notes, controls })
    }

    /// The piece of the clip `id` between two beats as a snapshot, or none
    /// when the clip has nothing there. With `with_takes`, the snapshot
    /// holds the takes of the piece.
    pub(crate) fn clip_piece(&self, id: Id, span: (f64, f64), with_takes: bool, time: WindowTime) -> Result<Option<Fields>> {
        let (part, _) = self.doc.project.find_clip(id).with_context(|| format!("no clip {id}"))?;
        let clip = self.doc.project.clip(id).with_context(|| format!("no clip {id}"))?;
        self.piece(&self.cutting_of(clip, part)?, time, span, with_takes)
    }

    /// What `part` holds between two beats: snapshots of the pieces of its
    /// clips, each from `from`, with their takes (`paw.edit.arrange.copy`).
    pub(crate) fn arrange_copy(&self, part: Id, (from, to): (f64, f64), time: WindowTime) -> Result<Vec<Fields>> {
        let mut out = Vec::new();
        for clip in self.doc.clips_in_order(part)? {
            if clip.start.max(from) + EPS >= (clip.start + clip.length).min(to) {
                continue;
            }
            let c = self.cutting_of(clip, part)?;
            if let Some(mut piece) = self.piece(&c, time, (from, to), true)? {
                let start = number(&piece, "start").unwrap_or(from);
                piece.insert("start".into(), json!(start - from));
                out.push(piece);
            }
        }
        Ok(out)
    }

    /// Empty `part` between two beats, and cut the clips that reach across
    /// either end. With `from` equal to `to`, only cut there. With `only`,
    /// the other clips stay as they are (`paw.edit.arrange.clear`). A clip
    /// stays as what is left of it, so that its id lives on.
    pub(crate) fn arrange_clear(&mut self, part: Id, (from, to): (f64, f64), only: Option<&HashSet<Id>>, time: WindowTime) -> Result<()> {
        let ids: Vec<Id> = self.doc.clips_in_order(part)?.iter().map(|clip| clip.id).collect();
        for id in ids {
            let plan = {
                let clip = self.doc.project.clip(id).with_context(|| format!("no clip {id}"))?;
                let inside = clip.start < to - EPS && clip.start + clip.length > from + EPS && only.is_none_or(|only| only.contains(&id));
                if !inside {
                    continue;
                }
                self.plan_cut(&self.cutting_of(clip, part)?, (from, to), time)?
            };
            self.apply_cut(part, plan)?;
        }
        Ok(())
    }

    /// What a cut of the clip `c` between two beats leaves of it.
    fn plan_cut(&self, c: &Cutting, (from, to): (f64, f64), time: WindowTime) -> Result<Cut> {
        let left = self.piece(c, time, (c.start(), from), false)?;
        let right = self.piece(c, time, (to, c.end()), false)?;
        let takes_from = |at: f64| c.has_takes().then(|| (at - c.start(), c.clip.looped.then(|| self.moved(c, time, at - c.start()).shift)));
        let keep_start = left.as_ref().or(right.as_ref()).and_then(|keep| number(keep, "start")).unwrap_or(c.start());
        Ok(Cut {
            id: c.clip.id,
            start: c.start(),
            finish: c.end(),
            right_takes: takes_from(to),
            keep_takes: takes_from(keep_start),
            midi: c.is_midi(),
            moves: c.view.get("control_count").and_then(Value::as_u64).is_some_and(|n| n > 0),
            left,
            right,
        })
    }

    /// Make the cut `cut` on `part`: the clip goes, or stays as its left
    /// piece with the right piece as a new clip, or as its one piece.
    fn apply_cut(&mut self, part: Id, cut: Cut) -> Result<()> {
        let Cut { id, start, finish, right_takes, keep_takes, midi, moves, left, right } = cut;
        let Some(keep) = left.as_ref().or(right.as_ref()) else {
            return self.doc.clip_remove(id);
        };
        if let (Some(_), Some(right)) = (&left, &right) {
            let made = self.clip_restore(right, part)?;
            if let Some((at, shift)) = right_takes {
                self.doc.clip_takes_piece(made, id, (at, finish - start), shift)?;
            }
        }
        let (keep_start, keep_length) = (number(keep, "start").unwrap_or(start), number(keep, "length").unwrap_or(0.0));
        if let Some((at, shift)) = keep_takes {
            self.doc.clip_takes_piece(id, id, (at, at + keep_length), shift)?;
        }
        self.clip_patch(id, serde_json::from_value(json!({ "start": keep_start, "length": keep_length }))?)?;
        if let Some(loop_start) = keep.get("loop_start") {
            self.clip_patch(id, serde_json::from_value(json!({ "loop_start": loop_start }))?)?;
        }
        if midi {
            let notes: Vec<Note> = serde_json::from_value(keep.get("notes").cloned().unwrap_or_else(|| json!([])))?;
            self.doc.clip_set_notes(id, notes, false)?;
            if moves {
                let controls: Vec<Control> = serde_json::from_value(keep.get("controls").cloned().unwrap_or_else(|| json!([])))?;
                self.doc.clip_set_controls(id, controls)?;
            }
            return Ok(());
        }
        for key in ["offset", "fade_in", "fade_out"] {
            if let Some(value) = keep.get(key) {
                self.clip_patch(id, serde_json::from_value(json!({ key: value }))?)?;
            }
        }
        Ok(())
    }

    /// Move each clip of `part` that starts at or after `from` by `by`
    /// beats, not before the start of the song (`paw.edit.arrange.ripple`).
    pub(crate) fn arrange_ripple(&mut self, part: Id, from: f64, by: f64) -> Result<()> {
        let moving: Vec<(Id, f64)> =
            self.doc.clips_in_order(part)?.iter().filter(|clip| clip.start >= from - EPS).map(|clip| (clip.id, clip.start)).collect();
        for (id, start) in moving {
            self.clip_patch(id, serde_json::from_value(json!({ "start": (start + by).max(0.0) }))?)?;
        }
        Ok(())
    }
}

/// What a cut leaves of one clip, made before the project changes.
struct Cut {
    id: Id,
    start: f64,
    finish: f64,
    /// Where the takes of the right piece start in the clip, and how far a
    /// looped clip shifts them; none for a clip with no takes.
    right_takes: Option<(f64, Option<f64>)>,
    /// The same for the piece that the clip keeps.
    keep_takes: Option<(f64, Option<f64>)>,
    midi: bool,
    /// The clip has moves of controllers.
    moves: bool,
    left: Option<Fields>,
    right: Option<Fields>,
}

/// A note as a snapshot holds it, at `start` and `length`.
fn note_at(note: &Note, start: f64, length: f64) -> Result<Value> {
    let mut value = serde_json::to_value(note)?;
    let fields = value.as_object_mut().context("a note is a table")?;
    fields.insert("start".into(), json!(start));
    fields.insert("length".into(), json!(length));
    Ok(value)
}

/// A move of a controller as a snapshot holds it, at `start`.
fn control_at(control: &Control, start: f64) -> Result<Value> {
    let mut value = serde_json::to_value(control)?;
    value.as_object_mut().context("a move is a table")?.insert("start".into(), json!(start));
    Ok(value)
}
