//! The cut of the clips of a part at the edges of a stretch of time, and
//! the paste of a stretch of time: what the operators of the arrange view
//! do to the clips that a region reaches into (`paw.edit.arrange`).
//!
//! A piece of a clip plays as the clip did: stretched, shifted and looped
//! from where it begins, with its takes and its comp. A MIDI piece keeps
//! the notes that start in it, and a note that is written at the cut and
//! plays a little before it starts at the cut. Each note of a clip with
//! takes or a comp stays whole past the cut. A move of a controller goes with the
//! note that owns it. An audio piece keeps a fade only on an edge of the
//! clip.

use std::collections::HashSet;

use anyhow::{Context, Result};
use serde_json::json;

use super::Session;
use super::clip_time::{ClipTime, EPS, Moved};
use super::snapshot::{ClipFields, ClipSnapshot, retyped};
use crate::document::ClipChange;
use crate::document::controls::owner_places;
use crate::document::written::WrittenChange;
use crate::rows::WindowTime;
use crate::model::{Clip, ClipContent, Control, Id, NestId, Note, freeze};

/// A clip as a cut reads it: the clip, the fields of its view as
/// `clip_get` gives them, how it plays, and its notes when it is a MIDI
/// clip.
struct Cutting<'a> {
    clip: &'a Clip,
    fields: ClipFields,
    muted: bool,
    has_takes: bool,
    has_controls: bool,
    played: ClipTime,
    notes: Option<Vec<Note>>,
    controls: Vec<Control>,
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

    fn offset(&self) -> f64 {
        self.fields.offset.unwrap_or(0.0)
    }
}

impl Session {
    /// Where a piece that starts `by` beats into the clip `c` plays from.
    fn moved(&self, c: &Cutting, time: WindowTime, by: f64) -> Moved {
        c.played.moved(&|beats, at| self.window_seconds(time, beats, at), by)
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

    /// Whether `note` is written at the beat `edge` of its clip or later, and
    /// plays a little before it: a cut there puts the note after it.
    fn plays_before(&self, note: &Note, edge: f64) -> bool {
        note.start < edge - EPS && !note.meta.is_empty() && self.doc.kinds.stands(&note.meta, note.start, note.length).0 > edge - EPS
    }

    /// The part of the clip `c` between two beats as a snapshot, or none
    /// when there is none. With `with_takes`, the snapshot holds the takes
    /// of the piece.
    fn piece(&self, c: &Cutting, time: WindowTime, (from, to): (f64, f64), with_takes: bool) -> Result<Option<ClipSnapshot>> {
        let (a, b) = (c.start().max(from), c.end().min(to));
        if b - a <= EPS {
            return Ok(None);
        }
        let keeps_end = c.end() - b < EPS;
        let (carried, moved) = c.played.carry(&|beats, at| self.window_seconds(time, beats, at), a - c.start());
        let mut fields = ClipFields {
            name: c.fields.name.clone(),
            kind: c.fields.kind.clone(),
            comp: c.fields.comp,
            start: Some(a),
            length: Some(b - a),
            ..carried
        };
        let takes = if with_takes && c.has_takes {
            let shift = c.clip.looped.then_some(moved.shift);
            self.doc.clip_takes(c.clip.id, Some((a - c.start(), b - c.start())), shift)?
        } else {
            None
        };
        if a - c.start() < EPS && keeps_end {
            fields.meta.clone_from(&c.clip.meta);
        } else if !c.clip.meta.is_empty() {
            let times = self.doc.meta_times();
            if c.clip.looped {
                fields.meta = times.declared(&c.clip.meta);
                times.shift(&mut fields.meta, moved.shift);
            } else {
                fields.meta = times.piece(&c.clip.meta, (a - c.start(), b - c.start()), c.clip.length);
            }
        }
        match (&c.clip.content, &c.notes) {
            (ClipContent::Midi { .. }, Some(notes)) if c.clip.looped => {
                let shifted = |start: f64| start + moved.shift;
                fields.notes = Some(notes.iter().map(|n| note_at(n, shifted(n.start), n.length)).collect());
                let moves: Vec<Control> = c.controls.iter().map(|m| control_at(m, shifted(m.start))).collect();
                fields.controls = (!moves.is_empty()).then_some(moves);
            }
            (ClipContent::Nest { nest, .. }, _) => {
                fields.nest = c.fields.nest;
                fields.play = c.fields.play;
                fields.offset = Some(self.nest_offset(c, *nest, time, a)?);
            }
            (ClipContent::Midi { .. }, Some(notes)) => {
                let whole = c.has_takes || c.clip.comp.is_some();
                let mut kept = Vec::new();
                let cut = |edge: f64| (edge - c.start()).abs() > EPS && (edge - c.end()).abs() > EPS;
                for note in notes {
                    let start = c.start() + note.start;
                    let early = |edge: f64| cut(edge) && self.plays_before(note, edge - c.start());
                    if (start >= a - EPS || early(a)) && start < b - EPS && !early(b) {
                        let from = start.max(a);
                        let length = note.length - (from - start);
                        let length = if whole { length } else { length.min(b - from) };
                        let mut piece = note_at(note, from - a, length);
                        let over = c.start() + self.doc.kinds.stands(&note.meta, note.start, note.length).1 - b;
                        let change = WrittenChange {
                            by: Some(c.start() - a),
                            longer: (!whole && cut(b) && over > EPS).then_some(-over),
                            ..WrittenChange::plays(from - a, length)
                        };
                        self.doc.kinds.retime(&mut piece.meta, (note.start, note.length), &change);
                        kept.push(piece);
                    }
                }
                fields.notes = Some(kept);
                let mut moves = Vec::new();
                for (move_, at) in c.controls.iter().zip(Self::move_places(notes, &c.controls, whole)) {
                    let owner_start = c.start() + at;
                    if owner_start >= a - EPS && owner_start < b - EPS {
                        moves.push(control_at(move_, c.start() + move_.start - a));
                    }
                }
                fields.controls = (!moves.is_empty()).then_some(moves);
            }
            _ => {
                let fade = |fade: Option<f64>, on_edge: bool| if on_edge { fade.unwrap_or(0.0).min(b - a) } else { 0.0 };
                fields.file.clone_from(&c.fields.file);
                fields.gain = c.fields.gain;
                fields.offset = moved.offset;
                let keeps_start = a - c.start() < EPS;
                fields.fade_in = Some(fade(c.fields.fade_in, keeps_start));
                fields.fade_out = Some(fade(c.fields.fade_out, keeps_end));
                fields.fade_in_curve = c.fields.fade_in_curve.filter(|_| keeps_start);
                fields.fade_out_curve = c.fields.fade_out_curve.filter(|_| keeps_end);
            }
        }
        Ok(Some(ClipSnapshot { fields, muted: c.muted, takes }))
    }

    /// The beat of the subproject `nest` that its block `c` plays at the
    /// beat `at` of a window that counts time as `time` does.
    fn nest_offset(&self, c: &Cutting, nest: NestId, time: WindowTime, at: f64) -> Result<f64> {
        let project = &self.doc.project;
        let held = project.nest(nest).with_context(|| format!("no subproject {nest}"))?;
        let outer = freeze::inner_timing(project, time.path.as_slice())?;
        let song_beat = outer.as_ref().map_or(at, |outer| outer.song_beat(at));
        Ok(held.timing(project.tempo_map(), outer.as_ref(), c.start(), c.offset()).nest_beat(song_beat))
    }

    /// The clip `clip` of `part` as a cut reads it now.
    fn cutting_of<'a>(&self, clip: &'a Clip, part: Id) -> Result<Cutting<'a>> {
        let view = self.listed_view(clip, part);
        let (notes, controls) = match &clip.content {
            ClipContent::Midi { .. } => (Some(self.doc.clip_notes(clip.id)?.to_vec()), self.doc.clip_controls(clip.id)?.to_vec()),
            _ => (None, Vec::new()),
        };
        Ok(Cutting {
            clip,
            fields: retyped(&view, "a clip")?,
            muted: view.is_muted(),
            has_takes: view.has_takes(),
            has_controls: view.has_controls(),
            played: retyped(&view, "a clip")?,
            notes,
            controls,
        })
    }

    /// The piece of the clip `id` between two beats as a snapshot, or none
    /// when the clip has nothing there. With `with_takes`, the snapshot
    /// holds the takes of the piece.
    pub(crate) fn clip_piece(&self, id: Id, span: (f64, f64), with_takes: bool, time: WindowTime) -> Result<Option<ClipSnapshot>> {
        let (part, clip) = self.doc.project.need_clip_on_lane(id)?;
        self.piece(&self.cutting_of(clip, part)?, time, span, with_takes)
    }

    /// What `part` holds between two beats: snapshots of the pieces of its
    /// clips, each from `from`, with their takes (`paw.edit.arrange.copy`).
    /// The clip of a freeze is not in it: the freeze belongs to the part,
    /// and a put on another part would freeze that part to this sound.
    pub(crate) fn arrange_copy(&self, part: Id, (from, to): (f64, f64), time: WindowTime) -> Result<Vec<ClipSnapshot>> {
        let mut out = Vec::new();
        for clip in self.doc.clips_in_order(part)? {
            if clip.start.max(from) + EPS >= (clip.start + clip.length).min(to) || freeze::freeze_of(clip).is_some() {
                continue;
            }
            let c = self.cutting_of(clip, part)?;
            if let Some(mut piece) = self.piece(&c, time, (from, to), true)? {
                piece.fields.start = Some(piece.fields.start.unwrap_or(from) - from);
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
                let clip = self.doc.project.need_clip(id)?;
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
        let takes_from = |at: f64| c.has_takes.then(|| (at - c.start(), c.clip.looped.then(|| self.moved(c, time, at - c.start()).shift)));
        let keep_start = left.as_ref().or(right.as_ref()).and_then(|keep| keep.fields.start).unwrap_or(c.start());
        Ok(Cut {
            id: c.clip.id,
            start: c.start(),
            finish: c.end(),
            right_takes: takes_from(to),
            keep_takes: takes_from(keep_start),
            midi: c.is_midi(),
            moves: c.has_controls,
            left,
            right,
        })
    }

    /// Make the cut `cut` on `part`: the clip goes, or stays as its left
    /// piece with the right piece as a new clip, or as its one piece.
    fn apply_cut(&mut self, part: Id, cut: Cut) -> Result<()> {
        let Cut { id, start, finish, right_takes, keep_takes, midi, moves, left, right } = cut;
        let keep = match (left, right) {
            (None, None) => return self.doc.clip_remove(id),
            (Some(left), Some(right)) => {
                let made = self.clip_restore(right, part)?;
                self.rec.cut(id, made);
                if let Some((at, shift)) = right_takes {
                    self.doc.clip_takes_piece(made, id, (at, finish - start), shift)?;
                }
                left
            }
            (Some(keep), None) | (None, Some(keep)) => keep,
        };
        let keep = keep.fields;
        let (keep_start, keep_length) = (keep.start.unwrap_or(start), keep.length.unwrap_or(0.0));
        if let Some((at, shift)) = keep_takes {
            self.doc.clip_takes_piece(id, id, (at, at + keep_length), shift)?;
        }
        self.clip_patch(id, serde_json::from_value(json!({ "start": keep_start, "length": keep_length }))?)?;
        if !keep.meta.is_empty() {
            let mut meta = self.doc.project.need_clip(id)?.meta.clone();
            meta.extend(keep.meta);
            self.doc.clip_set(id, ClipChange::Meta(meta))?;
        }
        if let Some(loop_start) = keep.loop_start {
            self.clip_patch(id, serde_json::from_value(json!({ "loop_start": loop_start }))?)?;
        }
        if midi {
            self.doc.clip_set_notes(id, keep.notes.unwrap_or_default(), false)?;
            if moves {
                self.doc.clip_set_controls(id, keep.controls.unwrap_or_default())?;
            }
            return Ok(());
        }
        let played = ClipFields {
            offset: keep.offset,
            fade_in: keep.fade_in,
            fade_out: keep.fade_out,
            fade_in_curve: keep.fade_in_curve,
            fade_out_curve: keep.fade_out_curve,
            ..ClipFields::default()
        };
        let patch = serde_json::to_value(&played)?;
        if patch.as_object().is_some_and(|fields| !fields.is_empty()) {
            self.clip_patch(id, serde_json::from_value(patch)?)?;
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
    left: Option<ClipSnapshot>,
    right: Option<ClipSnapshot>,
}

/// A note as a snapshot holds it, at `start` and `length`.
fn note_at(note: &Note, start: f64, length: f64) -> Note {
    Note { start, length, ..note.clone() }
}

/// A move of a controller as a snapshot holds it, at `start`.
fn control_at(control: &Control, start: f64) -> Control {
    Control { start, ..control.clone() }
}
