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
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Map, Value, json};

use super::Session;
use super::clip_time::{ClipTime, Moved};
use super::document::controls::owner_places;
use crate::model::{Clip, ClipContent, Control, Id, NestId, Note, Project};
use crate::tempo_api::NestTime;

/// A snapshot as a table of fields.
pub(crate) type Fields = Map<String, Value>;

/// Two beats closer than this are one place.
const EPS: f64 = 1e-9;

/// How the window counts time, as `paw.time` does: the own map of the
/// subproject that the block `clip` places, when it has one; else the
/// song's map from `origin`, the song's beat of beat 0 of the window. The
/// sound of a piece of an audio clip starts where the seconds of this map
/// say.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct WindowTime {
    pub clip: Option<Id>,
    pub origin: f64,
}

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
fn number(fields: &Fields, key: &str) -> Option<f64> {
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
    /// The seconds of `beats` beats from the beat `at` of the window, in
    /// the time of the window (`paw.time.seconds`).
    pub(crate) fn window_seconds(&self, time: WindowTime, beats: f64, at: f64) -> f64 {
        let project = &self.doc.project;
        let own = time.clip.and_then(|clip| NestTime::of(project, clip));
        let (map, at) = match &own {
            Some(own) => (&own.map, at),
            None => (&**project.tempo_map(), at + time.origin),
        };
        map.seconds(at + beats) - map.seconds(at)
    }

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

/// Where a paste of the kernel puts a register: the view and the cursor
/// as `paw.edit.arrange.paste` reads them.
#[derive(Clone, Debug)]
pub(crate) struct PastePlace<'a> {
    /// The parts on the rows of the view, from the top (`paw.groups.rows`).
    pub rows: &'a [Id],
    /// The part of the cursor, or none.
    pub part: Option<Id>,
    /// The cursor is on the master.
    pub on_master: bool,
    /// The beat of the cursor.
    pub beat: f64,
    /// The subproject that the window shows, where parts go.
    pub nest: Option<NestId>,
    /// `paw.opt.ripple`: a stretch of time pushes what follows along.
    pub ripple: bool,
    pub time: WindowTime,
    /// Where the last paste of the seat ended.
    pub last: Option<LastPaste>,
}

/// Where a paste of a stretch of time put the cursor and where it ended,
/// at a count of the edits of the project: a paste right after it goes on
/// from its end.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LastPaste {
    pub row: i64,
    pub beat: f64,
    pub finish: f64,
    pub edits: u64,
}

/// A message of a paste, and whether it is a warning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Notice {
    pub text: String,
    pub warn: bool,
}

impl Notice {
    fn info(text: String) -> Self {
        Self { text, warn: false }
    }

    fn warn(text: impl Into<String>) -> Self {
        Self { text: text.into(), warn: true }
    }
}

/// Where a paste puts the cursor.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum PasteMove {
    /// On the first part that it made.
    Part(Id),
    /// At the beat where the stretch of time starts.
    Beat(f64),
}

/// What a paste did: its messages in order, where the cursor goes, and
/// the place of a paste of a stretch of time.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Pasted {
    pub said: Vec<Notice>,
    pub moved: Option<PasteMove>,
    pub last: Option<LastPaste>,
}

impl Pasted {
    fn said(notice: Notice) -> Self {
        Self { said: vec![notice], ..Self::default() }
    }
}

/// The clip of `part` under the beat `beat`: the later one in the order of
/// the timeline where two overlap (`paw.cursor.clip`).
pub(crate) fn clip_under(project: &Project, part: Id, beat: f64) -> Option<&Clip> {
    let mut clips: Vec<&Clip> = project.part(part)?.clips.iter().map(AsRef::as_ref).collect();
    clips.sort_by(|a, b| a.start.total_cmp(&b.start));
    clips.into_iter().rev().find(|clip| beat >= clip.start && beat < clip.start + clip.length)
}

/// `n` with the word for its unit, as `paw.util.amount` writes it
/// (`%g`): "4 beats", "1 beat", "0.5 beats".
pub(crate) fn amount(n: f64, word: &str) -> String {
    let plural = if (n - 1.0).abs() < f64::EPSILON { "" } else { "s" };
    format!("{} {word}{plural}", short_number(n))
}

/// A number with at most six digits that count and no zeros at the end,
/// as `%g` writes it in the range of a song.
fn short_number(n: f64) -> String {
    if n == 0.0 || !n.is_finite() {
        return format!("{n}");
    }
    #[expect(clippy::cast_possible_truncation, reason = "the exponent of a finite f64 fits")]
    let exponent = n.abs().log10().floor() as i32;
    if !(-4..6).contains(&exponent) {
        return format!("{n:e}");
    }
    let decimals = usize::try_from(5 - exponent).unwrap_or(0);
    let text = format!("{n:.decimals$}");
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_owned() } else { text }
}

/// The list at `key` of `value`, or an empty list.
fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default()
}

/// The rows that a piece of a register lies below the first piece: the
/// whole rows of `rows`, as Lua's `math.floor` gives them.
#[expect(clippy::cast_possible_truncation, reason = "a piece lies a few rows below the first, far under 2^53")]
fn whole_rows(rows: f64) -> i64 {
    rows.floor() as i64
}

/// The beats from the start of the first piece of a register of pieces to
/// the end of its last piece.
pub(crate) fn pieces_span(pieces: &[Value]) -> f64 {
    pieces.iter().fold(0.0, |span, piece| {
        let beat = piece.get("beat").and_then(Value::as_f64).unwrap_or(0.0);
        let length = piece.get("value").and_then(|value| value.get("length")).and_then(Value::as_f64).unwrap_or(0.0);
        f64::max(span, beat + length)
    })
}

/// What a paste of `total` pieces over `span` beats says: a warning when
/// only `landed` of them fit.
pub(crate) fn say_pieces(landed: usize, total: usize, span: f64) -> Notice {
    let words = |n: usize| if n == 1 { "1 piece".to_owned() } else { format!("{n} pieces") };
    let over = format!(" over {}", amount(span, "beat"));
    if landed < total {
        return Notice::warn(format!("pasted {landed} of {}{over}: the others do not fit", words(total)));
    }
    Notice::info(format!("pasted {}{over}", words(total)))
}

impl Session {
    /// The place of `part` among the parts of its place, from 1
    /// (`paw.cursor.index`).
    fn index_in_place(&self, part: Id) -> Option<usize> {
        let project = &self.doc.project;
        let nest = project.part(part)?.nest;
        project.place_parts(nest).position(|other| other.id() == part).map(|index| index + 1)
    }

    /// Put the register `value` at the place `place`, `count` times one
    /// after another (`paw.edit.arrange.paste`). Parts go below the part of
    /// the cursor, or above it with `before`. A stretch of time goes after
    /// the clip under the cursor, or at the cursor with `before`, or after
    /// the last paste when the cursor and the project did not change since.
    pub(crate) fn arrange_paste(&mut self, value: Option<&Value>, before: bool, count: u32, place: &PastePlace) -> Result<Pasted> {
        let Some(value) = value else { return Ok(Pasted::said(Notice::warn("nothing to paste yet"))) };
        let count = count.max(1);
        let kind = value.get("kind").and_then(Value::as_str).unwrap_or("nothing");
        if kind == "parts" {
            return self.paste_parts(list(value, "parts"), before, count, place);
        }
        if kind != "range" && kind != "pieces" {
            return Ok(Pasted::said(Notice::warn(format!("that register holds {kind}, which does not go on the timeline"))));
        }
        let pieces = (kind == "pieces").then(|| list(value, "pieces"));
        if pieces.unwrap_or_default().iter().any(|piece| piece.get("value").and_then(|value| value.get("kind")) != Some(&json!("range"))) {
            return Ok(Pasted::said(Notice::warn(
                "the register holds pieces of whole parts: `p` in visual mode on as many members puts them",
            )));
        }
        let Some((part, row)) = place.part.and_then(|part| Some((part, i64::try_from(self.index_in_place(part)?).ok()?))) else {
            let text = if place.on_master { "the master part has no clips: paste on a part" } else { "no part to paste on" };
            return Ok(Pasted::said(Notice::warn(text)));
        };
        let mut at = place.beat;
        if !before {
            match place.last {
                Some(last) if last.row == row && (last.beat - at).abs() < EPS && last.edits == self.doc.changes() => at = last.finish,
                _ => at = clip_under(&self.doc.project, part, at).map_or(at, |clip| clip.start + clip.length),
            }
        }
        let length = pieces.map_or_else(|| value.get("length").and_then(Value::as_f64).unwrap_or(0.0), pieces_span);
        let (mut start, mut landed) = (at, 0);
        for _ in 0..count {
            start = at;
            match pieces {
                Some(pieces) => {
                    for piece in pieces {
                        let rows = whole_rows(piece.get("row").and_then(Value::as_f64).unwrap_or(0.0));
                        let beat = piece.get("beat").and_then(Value::as_f64).unwrap_or(0.0);
                        if self.put_range(&piece["value"], place, row + rows, at + beat)? {
                            landed += 1;
                        }
                    }
                }
                None => {
                    self.put_range(value, place, row, at)?;
                }
            }
            at += length;
        }
        let total = usize::try_from(count).unwrap_or(usize::MAX);
        let said = match pieces {
            Some(pieces) => say_pieces(landed, pieces.len().saturating_mul(total), length),
            None => Notice::info(format!("pasted {}", amount(length * f64::from(count), "beat"))),
        };
        let last = LastPaste { row, beat: start, finish: at, edits: self.doc.changes() };
        Ok(Pasted { said: vec![said], moved: Some(PasteMove::Beat(start)), last: Some(last) })
    }

    /// Put the parts `parts` `count` times below the part of the cursor, or
    /// above it with `before`; on the master, after the last part.
    fn paste_parts(&mut self, parts: &[Value], before: bool, count: u32, place: &PastePlace) -> Result<Pasted> {
        let mut at = if place.on_master {
            self.doc.project.place_parts(None).count() + 1
        } else {
            place.part.and_then(|part| self.index_in_place(part)).unwrap_or(0) + usize::from(!before)
        };
        let mut pasted = Pasted::default();
        let mut first = None;
        for _ in 0..count {
            for snap in parts {
                let restored = self.part_restore(snap.as_object().context("a part snapshot is a table")?, Some(at), place.nest)?;
                pasted.said.extend(restored.warnings.into_iter().map(Notice::warn));
                first = first.or(Some(restored.id));
                at += 1;
            }
        }
        pasted.moved = first.map(PasteMove::Part);
        let n = parts.len().saturating_mul(usize::try_from(count).unwrap_or(usize::MAX));
        pasted.said.push(Notice::info(if n == 1 { "pasted 1 part".to_owned() } else { format!("pasted {n} parts") }));
        Ok(pasted)
    }

    /// Put the stretch of time `value` at `at` on the part of row `row` of
    /// `place` and the parts below it: it replaces what is there, or with
    /// `ripple` pushes it along. Gives false, and puts nothing, when it does
    /// not fit: a row with no part, or a time before the song.
    fn put_range(&mut self, value: &Value, place: &PastePlace, row: i64, at: f64) -> Result<bool> {
        let rows = list(value, "rows");
        let part_at = |index: i64| usize::try_from(index - 1).ok().and_then(|index| place.rows.get(index)).copied();
        let count = i64::try_from(rows.len()).unwrap_or(i64::MAX);
        if at < 0.0 || row < 1 || part_at(row + count - 1).is_none() {
            return Ok(false);
        }
        let length = value.get("length").and_then(Value::as_f64).unwrap_or(0.0);
        for (i, clips) in (0..).zip(rows) {
            let Some(part) = part_at(row + i) else { continue };
            if place.ripple {
                self.arrange_clear(part, (at, at), None, place.time)?;
                self.arrange_ripple(part, at, length)?;
            } else {
                self.arrange_clear(part, (at, at + length), None, place.time)?;
            }
            self.paste_clips(clips.as_array().map(Vec::as_slice).unwrap_or_default(), at, part)?;
        }
        Ok(true)
    }

    /// Put the clips of one row of a register on `part` from beat `at`. The
    /// copies of the pieces of one comp are a comp of their own, so that a
    /// note of the comp does not play on into a copy beside it.
    fn paste_clips(&mut self, clips: &[Value], at: f64, part: Id) -> Result<()> {
        let mut comps: Vec<(Value, Id)> = Vec::new();
        for snap in clips {
            let mut copy = snap.as_object().context("a clip snapshot is a table")?.clone();
            let start = number(&copy, "start").unwrap_or(0.0);
            copy.insert("start".into(), json!(at + start));
            let comp = copy.remove("comp").filter(|comp| !comp.is_null());
            let id = self.clip_restore(&copy, part)?;
            if let Some(comp) = comp {
                let made = match comps.iter().find(|(key, _)| key == &comp) {
                    Some(&(_, made)) => made,
                    None => {
                        comps.push((comp, id));
                        id
                    }
                };
                self.clip_patch(id, serde_json::from_value(json!({ "comp": made }))?)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_is_written_as_the_messages_of_lua_write_it() {
        for (n, want) in [(4.0, "4 beats"), (1.0, "1 beat"), (0.5, "0.5 beats"), (1.0 / 3.0, "0.333333 beats"), (128.25, "128.25 beats")] {
            assert_eq!(amount(n, "beat"), want, "{n} beats");
        }
    }
}
