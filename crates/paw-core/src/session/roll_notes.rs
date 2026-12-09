//! The cut and the paste of notes in the piano roll (`paw.edit.roll`):
//! the notes that a region of the roll holds, the yank and the delete of
//! them into a register value, and the paste of a register into the clips
//! that the roll edits.
//!
//! The roll can edit several clips at once. Their beats count from the
//! start of the first clip (`offset`), and each note stays in its own
//! clip. A clip that plays a transpose at the top of its stack is edited
//! at the pitches that it plays (`shift`). A move of a controller that a
//! note owns goes with the note into the register and back. A clip that
//! refuses an edit (a derived take, or the look that shows what plays)
//! gives its refusal, and the edit changes nothing.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value, json};

use super::Session;
use super::document::ClipChange;
use super::document::notes::NotesEdit;
use super::paste::{LastPaste, PastedOn, pieces_span};
use super::words::{NOTHING_TO_PASTE, Notice, not_notes, notes_pasted, say_pieces};
use crate::model::{Control, Id, Note, NoteAttr, Velocity, de_attr};
use crate::view_state::tick_of;

/// Two beats closer than this are the same beat.
const EPS: f64 = 1e-9;

/// A clip that an edit of the roll reaches.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "RollClip")]
pub(crate) struct RollClip {
    /// The id of the clip.
    pub clip: Id,
    /// Beats from the start of the first clip of the edit to the start of
    /// this one.
    #[serde(default)]
    pub offset: f64,
    /// The semitones above its stored pitches at which the roll shows and
    /// edits its notes (`Clip:shifted`).
    #[serde(default)]
    pub shift: i32,
    /// Why the clip refuses a change of its notes, if it does
    /// (`Clip:locked`).
    #[serde(default)]
    pub refusal: Option<String>,
}

/// The shape of a region of the roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "NoteShape")]
pub(crate) enum NoteShape {
    /// A stretch of time at every pitch.
    Char,
    /// Whole pitches.
    Line,
    /// A stretch of time between two pitches.
    Block,
}

/// A region of the roll, as `paw.keymap` gives it: pitches `r0` to `r1`
/// and beats `c0` up to `c1` from the start of the first clip.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[schemars(rename = "NoteRegion")]
pub(crate) struct NoteRegion {
    pub kind: NoteShape,
    /// The lowest pitch, 0 when not given.
    #[serde(default)]
    pub r0: Option<f64>,
    /// The highest pitch, 127 when not given: the top of a register.
    #[serde(default)]
    pub r1: Option<f64>,
    /// The first beat.
    pub c0: f64,
    /// The beat after the last.
    pub c1: f64,
}

impl NoteRegion {
    /// The region in the beats of a clip that starts `offset` beats after
    /// the first clip. Whole pitches have no time.
    fn shifted(self, offset: f64) -> Self {
        if offset == 0.0 || self.kind == NoteShape::Line {
            return self;
        }
        Self { c0: self.c0 - offset, c1: self.c1 - offset, ..self }
    }

    /// A note at `pitch` that starts at `start` belongs to the region: it
    /// starts in its time, at one of its pitches.
    fn holds(&self, pitch: u8, start: f64) -> bool {
        let rows = || (self.r0.unwrap_or(0.0)..=self.r1.unwrap_or(127.0)).contains(&f64::from(pitch));
        let time = || start >= self.c0 - EPS && start < self.c1 - EPS;
        match self.kind {
            NoteShape::Char => time(),
            NoteShape::Line => rows(),
            NoteShape::Block => rows() && time(),
        }
    }
}

impl NoteRegion {
    /// A note belongs to the region and to the notes `chosen` when they
    /// are given. Without `clip`, a note of any clip with the id of the
    /// note is chosen.
    pub(crate) fn picks(&self, chosen: Option<&Chosen>, clip: Option<Id>, note: u64, pitch: u8, start: f64) -> bool {
        let named = chosen.is_none_or(|chosen| clip.map_or_else(|| chosen.names_in_any(note), |clip| chosen.names(clip, note)));
        named && self.holds(pitch, start)
    }
}

/// What the region rule reads of a note: its id, its pitch and its start.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[schemars(rename = "NoteAt")]
pub(crate) struct NoteAt {
    /// The id of the note, 0 when it has none.
    #[serde(default)]
    pub id: u64,
    pub pitch: u8,
    pub start: f64,
}

/// The notes of a selection of notes, by the id of their clip.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "ChosenNotes")]
pub(crate) struct ChosenNotes {
    pub clip: Id,
    /// The ids of the notes.
    pub notes: Vec<u64>,
}

/// The ids of the chosen notes of each clip.
pub(crate) struct Chosen(HashMap<Id, HashSet<u64>>);

impl Chosen {
    pub(crate) fn of(list: &[ChosenNotes]) -> Self {
        Self(list.iter().map(|chosen| (chosen.clip, chosen.notes.iter().copied().collect())).collect())
    }

    fn names(&self, clip: Id, note: u64) -> bool {
        self.0.get(&clip).is_some_and(|ids| ids.contains(&note))
    }

    fn names_in_any(&self, note: u64) -> bool {
        self.0.values().any(|ids| ids.contains(&note))
    }
}

/// A note of a clip at the pitch that the roll shows, and its place among
/// the notes of the clip, from 0.
pub(crate) struct Shown {
    pub place: usize,
    pub note: Note,
}

/// What an edit of the roll did, or why a clip refused it.
#[derive(Debug, PartialEq)]
pub(crate) enum Edited<T> {
    Done(T),
    Refused(String),
}

/// What a register holds, as a paste of notes reads it.
#[derive(Debug)]
pub(crate) enum Held {
    Nothing,
    Notes(HeldNotes),
    Pieces(HeldPieces),
    /// A value of another kind.
    Other(String),
}

impl Held {
    /// The register value `value`, or an error when a value of notes or
    /// pieces is not well made.
    pub(crate) fn of(value: Option<&Value>) -> Result<Self> {
        let Some(value) = value.filter(|value| !value.is_null()) else { return Ok(Self::Nothing) };
        match value.get("kind").and_then(Value::as_str).unwrap_or("nothing") {
            "notes" => Ok(Self::Notes(HeldNotes::deserialize(value).context("a register of notes")?)),
            "pieces" => {
                let pieces = value.get("pieces").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
                let piece = |piece: &Value| -> Result<HeldPiece> {
                    let beat = piece.get("beat").and_then(Value::as_f64).unwrap_or(0.0);
                    Ok(HeldPiece { beat, value: Self::of(piece.get("value"))? })
                };
                let held = pieces.iter().map(piece).collect::<Result<_>>()?;
                Ok(Self::Pieces(HeldPieces { pieces: held, span: pieces_span(pieces) }))
            }
            other => Ok(Self::Other(other.to_owned())),
        }
    }

    fn top(&self) -> Option<f64> {
        match self {
            Self::Notes(notes) => notes.top,
            _ => None,
        }
    }

    fn note_count(&self) -> usize {
        match self {
            Self::Notes(notes) => notes.notes.len(),
            _ => 0,
        }
    }
}

/// A register of pieces: its pieces, and the beats from the start of the
/// first to the end of the last (`paw.edit.pieces_span`).
#[derive(Debug)]
pub(crate) struct HeldPieces {
    pieces: Vec<HeldPiece>,
    span: f64,
}

/// A register of notes: the shape of the region that it came from, its
/// top pitch, its length in beats and its notes.
#[derive(Debug, Deserialize)]
pub(crate) struct HeldNotes {
    shape: NoteShape,
    #[serde(default)]
    top: Option<f64>,
    #[serde(default)]
    length: f64,
    #[serde(default, deserialize_with = "list")]
    notes: Vec<HeldNote>,
}

/// A note of a register: a note of a clip, the clip that it came from when
/// it was yanked from several, and its own moves, each from its start.
#[derive(Debug, Deserialize)]
struct HeldNote {
    start: f64,
    length: f64,
    pitch: u8,
    #[serde(default)]
    velocity: Velocity,
    #[serde(default, deserialize_with = "table")]
    meta: Map<String, Value>,
    #[serde(default)]
    lyric: Option<String>,
    #[serde(default, deserialize_with = "de_attr")]
    attr: Option<NoteAttr>,
    #[serde(default)]
    clip: Option<Id>,
    #[serde(default, deserialize_with = "list")]
    controls: Vec<Control>,
}

/// One member of a register of pieces: where it was from the first
/// member, in beats, and what it held.
#[derive(Debug)]
pub(crate) struct HeldPiece {
    beat: f64,
    value: Held,
}

/// A list, or an empty table of Lua, which crosses to JSON as `{}`.
fn list<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Vec<T>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Given<T> {
        List(Vec<T>),
        Table(Map<String, Value>),
    }
    match Given::deserialize(deserializer)? {
        Given::List(list) => Ok(list),
        Given::Table(table) if table.is_empty() => Ok(Vec::new()),
        Given::Table(_) => Err(serde::de::Error::custom("a list")),
    }
}

/// A table, or an empty table of Lua that crossed as `[]`.
fn table<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Map<String, Value>, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::Object(table) => Ok(table),
        Value::Array(list) if list.is_empty() => Ok(Map::new()),
        _ => Err(serde::de::Error::custom("a table")),
    }
}

/// Where a paste of notes goes: the top pitch and the beat of the first
/// clip.
#[derive(Clone, Copy, Debug)]
pub(crate) struct NoteSpot {
    pub pitch: i32,
    pub beat: f64,
}

/// What a paste of a register of notes did: the beat where the pasted
/// stretch ends (none when nothing was pasted), the count of notes pasted
/// and what it says.
#[derive(Debug, PartialEq)]
pub(crate) struct NotesPut {
    pub finish: Option<f64>,
    pub pasted: usize,
    pub said: Notice,
}

impl NotesPut {
    /// A paste that put nothing, and what it says.
    fn nothing(said: Notice) -> Self {
        Self { finish: None, pasted: 0, said }
    }
}

/// The cursor of a window of the roll and the clips that it edits, where
/// `p` and `P` paste.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "RollPasteSpot")]
pub(crate) struct RollPasteSpot {
    /// The clips that the roll edits, the active clip first
    /// (`paw.roll_clips.portions`).
    pub clips: Vec<RollClip>,
    /// The beat of the cursor, from the start of the active clip.
    pub beat: f64,
    /// The pitch of the cursor.
    pub pitch: i32,
    /// The step of the note grid in beats: a clip grows by whole steps.
    pub step: f64,
}

/// What `p` or `P` in the roll did: its messages in order, the beat that
/// the cursor goes to, and where the paste ended.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct RollPasted {
    pub said: Vec<Notice>,
    pub beat: Option<f64>,
    pub last: Option<LastPaste>,
}

/// The pitch at which a clip that adds `shift` semitones shows its stored
/// pitch `pitch`; none out of the MIDI range.
fn shown_pitch(pitch: u8, shift: i32) -> Option<u8> {
    u8::try_from(i32::from(pitch) + shift).ok().filter(|pitch| *pitch <= 127)
}

/// The moves of `controls` that `note` (at the pitch that a clip with
/// `shift` shows) owns, each with its start from the note's start: on its
/// key, from its start up to its end, and of two notes on the key the one
/// that `owners` names (`paw.note_data.relative`).
fn owned_moves(controls: &[Control], owners: &[u64], note: &Note, shift: i32) -> Vec<Control> {
    let finish = note.start + note.length - EPS;
    let on_key = |c: &Control| c.key.and_then(|key| shown_pitch(key, shift)) == Some(note.pitch);
    controls
        .iter()
        .zip(owners)
        .filter(|(c, owner)| on_key(c) && c.start >= note.start - EPS && c.start < finish && (note.id == 0 || **owner == note.id))
        .map(|(c, _)| Control { start: c.start - note.start, key: None, ..c.clone() })
        .collect()
}

/// A pitch of a region as a whole number.
#[expect(clippy::cast_possible_truncation, reason = "a pitch of a region is a whole number from 0 to 127")]
fn whole_pitch(pitch: f64) -> i32 {
    pitch.round() as i32
}

/// The length of a clip that reaches `finish` in whole steps of `step`.
fn grown(finish: f64, step: f64) -> f64 {
    if step <= EPS {
        return finish;
    }
    (finish / step - EPS).ceil() * step
}

/// A note to put into a clip: at the pitch that the roll shows, in the
/// beats of the clip, with its own moves.
struct Landing {
    note: Note,
    moves: Vec<Control>,
}

/// Where the notes of one put land, before any change: the notes for each
/// clip of the roll, the beat that each clip must reach, and the beat
/// where the paste ends. A put of a register that holds no notes says why.
struct PutPlan {
    landings: Vec<Vec<Landing>>,
    finish: Vec<Option<f64>>,
    end: Option<f64>,
    said: Option<Notice>,
}

impl PutPlan {
    fn nothing(said: Notice) -> Self {
        Self { landings: Vec::new(), finish: Vec::new(), end: None, said: Some(said) }
    }

    /// How many notes land.
    fn pasted(&self) -> usize {
        self.landings.iter().map(Vec::len).sum()
    }

    /// The refusal of the first clip of `clips` that a note lands in.
    fn refusal<'a>(&self, clips: &'a [RollClip]) -> Option<&'a String> {
        clips.iter().zip(&self.landings).find_map(|(clip, landing)| clip.refusal.as_ref().filter(|_| !landing.is_empty()))
    }
}

/// A change of the value of one note in the piano roll, as `view:change`
/// of the roll makes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum NoteValue {
    /// The pitch that the roll shows, this many semitones higher, kept in
    /// the MIDI range.
    Pitch(i32),
    /// The velocity, this much louder, kept from 1 to 127.
    Velocity(i32),
}

impl Session {
    /// The notes of `clip` that `region` holds, at the pitches that the
    /// roll shows, and only the notes of `chosen` when it is given
    /// (`paw.edit.roll.notes`).
    pub(crate) fn roll_notes(&self, clip: &RollClip, region: NoteRegion, chosen: Option<&Chosen>) -> Result<Vec<Shown>> {
        let region = region.shifted(clip.offset);
        let notes = self.doc.clip_notes(clip.clip)?;
        Ok(notes
            .iter()
            .enumerate()
            .filter_map(|(place, note)| {
                let pitch = shown_pitch(note.pitch, clip.shift)?;
                region.picks(chosen, Some(clip.clip), note.id, pitch, note.start).then(|| Shown { place, note: Note { pitch, ..note.clone() } })
            })
            .collect())
    }

    /// Change the note of `clips` that the roll shows on `pitch` and that
    /// sounds at `beat` of the roll by `change`: the note of the first clip
    /// that has one (`paw.roll_clips.note_in`). False when no clip has a
    /// note there.
    pub(crate) fn roll_note_value(&mut self, clips: &[RollClip], pitch: i64, beat: f64, change: NoteValue) -> Result<bool> {
        for clip in clips {
            let Ok(stored) = u8::try_from(pitch - i64::from(clip.shift)) else { continue };
            let Some((place, note)) = self.doc.clip_note_at(clip.clip, stored, beat - clip.offset)? else { continue };
            let mut set = super::document::notes::NoteChange::default();
            match change {
                NoteValue::Pitch(by) => {
                    let shown = (i32::from(note.pitch) + clip.shift + by).clamp(0, 127);
                    let stored = u8::try_from(shown - clip.shift).context("the note goes out of the range of MIDI pitches")?;
                    set.pitch = super::document::values::Patch::Set(stored);
                }
                NoteValue::Velocity(by) => {
                    let louder = u8::try_from((i32::from(note.velocity.0) + by).clamp(1, 127)).unwrap_or(127);
                    set.velocity = super::document::values::Patch::Set(Velocity(louder));
                }
            }
            self.doc.clip_note_set(clip.clip, place, &set)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// The notes of `region` in `clips` as a register value
    /// (`paw.edit.roll.yank`): `{ kind = "notes", shape, top, length,
    /// notes }`. Each note keeps its own moves (`controls`). Whole pitches
    /// keep their beats; the other shapes count from where the region
    /// starts. Taken from several clips, each note names its clip, and the
    /// notes are in the order of their start and pitch.
    pub(crate) fn roll_yank(&self, clips: &[RollClip], region: NoteRegion, chosen: Option<&Chosen>) -> Result<Value> {
        let single = clips.len() <= 1;
        let mut notes: Vec<(i64, u8, Value)> = Vec::new();
        for clip in clips {
            let controls = self.doc.clip_controls(clip.clip)?;
            let owners = if controls.is_empty() { Vec::new() } else { self.doc.clip_control_owners(clip.clip)? };
            for shown in self.roll_notes(clip, region, chosen)? {
                let moves = owned_moves(controls, &owners, &shown.note, clip.shift);
                let start = shown.note.start + clip.offset;
                let mut value = serde_json::to_value(&shown.note)?;
                value["start"] = json!(if region.kind == NoteShape::Line { start } else { start - region.c0 });
                if !single {
                    value["clip"] = json!(clip.clip);
                }
                if !moves.is_empty() {
                    value["controls"] = serde_json::to_value(&moves)?;
                }
                notes.push((tick_of(start), shown.note.pitch, value));
            }
        }
        if !single {
            notes.sort_by_key(|(start, pitch, _)| (*start, *pitch));
        }
        let notes: Vec<Value> = notes.into_iter().map(|(_, _, value)| value).collect();
        Ok(json!({ "kind": "notes", "shape": region.kind, "top": region.r1, "length": region.c1 - region.c0, "notes": notes }))
    }

    /// Take the notes of `region` out of `clips`, and give them as a
    /// register value (`paw.edit.roll.delete`). Nothing changes when a
    /// clip that holds some of them refuses the edit.
    pub(crate) fn roll_delete(&mut self, clips: &[RollClip], region: NoteRegion, chosen: Option<&Chosen>) -> Result<Edited<Value>> {
        let value = self.roll_yank(clips, region, chosen)?;
        let mut cuts = Vec::new();
        for clip in clips {
            let places: Vec<usize> = self.roll_notes(clip, region, chosen)?.into_iter().map(|shown| shown.place).collect();
            if !places.is_empty() {
                if let Some(refusal) = &clip.refusal {
                    return Ok(Edited::Refused(refusal.clone()));
                }
                cuts.push((clip.clip, places));
            }
        }
        for (clip, remove) in cuts {
            self.doc.clip_notes_edit(clip, NotesEdit { set: Vec::new(), remove, add: Vec::new() })?;
        }
        Ok(Edited::Done(value))
    }

    /// Put the notes of `held` into `clips` at `at` (`paw.edit.roll.paste`).
    /// A stretch of time keeps its pitches; a block or whole pitches go
    /// with their top at `at.pitch`. Notes yanked from one of `clips` go
    /// back into it, and the others into `into` (the first clip when it is
    /// not one of them). Notes that already sound where a new note lands
    /// on its pitch give way. A clip grows in whole steps of `step` beats
    /// to hold what lands in it, and the clip `into` to hold the whole
    /// stretch that was yanked. A note that lands out of the MIDI range is
    /// left out. Nothing changes when a clip that a note lands in refuses
    /// the edit.
    pub(crate) fn roll_put(&mut self, clips: &[RollClip], held: &Held, at: NoteSpot, into: Option<Id>, step: f64) -> Result<Edited<NotesPut>> {
        let plan = self.plan_put(clips, held, at, into)?;
        if let Some(refusal) = plan.refusal(clips) {
            return Ok(Edited::Refused(refusal.clone()));
        }
        Ok(Edited::Done(self.apply_put(clips, plan, step)?))
    }

    /// Where the notes of `held` land when `roll_put` puts them, with no
    /// change.
    fn plan_put(&self, clips: &[RollClip], held: &Held, at: NoteSpot, into: Option<Id>) -> Result<PutPlan> {
        let value = match held {
            Held::Notes(value) => value,
            Held::Nothing => return Ok(PutPlan::nothing(Notice::warn(NOTHING_TO_PASTE))),
            Held::Pieces(_) => return Ok(PutPlan::nothing(not_notes("pieces"))),
            Held::Other(kind) => return Ok(PutPlan::nothing(not_notes(kind))),
        };
        if clips.is_empty() {
            bail!("no clip to paste into");
        }
        let single = clips.len() <= 1;
        let into = into.filter(|_| !single).and_then(|id| clips.iter().position(|clip| clip.clip == id)).unwrap_or(0);
        let place_of = |clip: Option<Id>| clip.filter(|_| !single).and_then(|id| clips.iter().position(|c| c.clip == id)).unwrap_or(into);
        let top = whole_pitch(value.top.unwrap_or(0.0));
        let mut landings: Vec<Vec<Landing>> = clips.iter().map(|_| Vec::new()).collect();
        let mut finish: Vec<Option<f64>> = vec![None; clips.len()];
        for kept in &value.notes {
            let place = place_of(kept.clip);
            let start = if value.shape == NoteShape::Line { kept.start } else { at.beat + kept.start } - clips[place].offset;
            let pitch = if value.shape == NoteShape::Char { i32::from(kept.pitch) } else { i32::from(kept.pitch) + at.pitch - top };
            let Some(pitch) = u8::try_from(pitch).ok().filter(|pitch| *pitch <= 127) else { continue };
            let note = Note {
                start,
                length: kept.length,
                pitch,
                velocity: kept.velocity,
                meta: kept.meta.clone(),
                lyric: kept.lyric.clone(),
                id: 0,
                attr: kept.attr,
            };
            finish[place] = Some(finish[place].unwrap_or(0.0).max(start + kept.length));
            landings[place].push(Landing { note, moves: kept.controls.clone() });
        }
        if value.shape != NoteShape::Line
            && let Some(reach) = finish[into].as_mut()
        {
            *reach = reach.max(at.beat - clips[into].offset + value.length);
        }
        let end = if value.shape == NoteShape::Line { at.beat } else { at.beat + value.length };
        Ok(PutPlan { landings, finish, end: Some(end), said: None })
    }

    /// Put the notes of `plan` into `clips`.
    fn apply_put(&mut self, clips: &[RollClip], plan: PutPlan, step: f64) -> Result<NotesPut> {
        if let Some(said) = plan.said {
            return Ok(NotesPut::nothing(said));
        }
        let mut pasted = 0;
        for ((clip, landing), reach) in clips.iter().zip(&plan.landings).zip(&plan.finish) {
            if let Some(reach) = reach {
                self.put_notes(clip, landing, *reach, step)?;
                pasted += landing.len();
            }
        }
        Ok(NotesPut { finish: plan.end, pasted, said: notes_pasted(pasted) })
    }

    /// The length of each clip of `clips` that `plan` grows in steps of
    /// `step` beats goes into `lengths`.
    fn grow(&self, clips: &[RollClip], plan: &PutPlan, step: f64, lengths: &mut HashMap<Id, f64>) -> Result<()> {
        for (clip, reach) in clips.iter().zip(&plan.finish) {
            let Some(reach) = reach else { continue };
            let length = self.clip_length(clip.clip, lengths)?;
            if *reach > length + EPS {
                lengths.insert(clip.clip, grown(*reach, step));
            }
        }
        Ok(())
    }

    /// The length of `clip`, or the length that `lengths` gives it.
    fn clip_length(&self, clip: Id, lengths: &HashMap<Id, f64>) -> Result<f64> {
        match lengths.get(&clip) {
            Some(length) => Ok(*length),
            None => Ok(self.doc.project.clip(clip).with_context(|| format!("no clip {clip}"))?.length),
        }
    }

    /// Put `landing` into `clip`: the notes on a pitch that already sound
    /// where a new note lands give way, and the clip grows to reach
    /// `finish` in whole steps of `step` beats.
    fn put_notes(&mut self, clip: &RollClip, landing: &[Landing], finish: f64, step: f64) -> Result<()> {
        let overlaps = |old: &Note, new: &Note| old.start < new.start + new.length - EPS && old.start + old.length > new.start + EPS;
        let remove: Vec<usize> = self
            .doc
            .clip_notes(clip.clip)?
            .iter()
            .enumerate()
            .filter(|(_, old)| {
                let pitch = shown_pitch(old.pitch, clip.shift);
                landing.iter().any(|new| pitch == Some(new.note.pitch) && overlaps(old, &new.note))
            })
            .map(|(place, _)| place)
            .collect();
        let length = self.doc.project.clip(clip.clip).with_context(|| format!("no clip {}", clip.clip))?.length;
        if finish > length + EPS {
            self.doc.clip_set(clip.clip, ClipChange::Length(grown(finish, step)))?;
        }
        let stored = |pitch: u8| u8::try_from(i32::from(pitch) - clip.shift).context("a pitch below the MIDI range");
        let mut add = Vec::with_capacity(landing.len());
        let mut own = Vec::new();
        for Landing { note, moves } in landing {
            let pitch = stored(note.pitch)?;
            own.extend(moves.iter().map(|m| Control { start: note.start + m.start, key: Some(pitch), ..m.clone() }));
            add.push(Note { pitch, ..note.clone() });
        }
        self.doc.clip_notes_edit(clip.clip, NotesEdit { set: Vec::new(), remove, add })?;
        if !own.is_empty() {
            let mut moves = self.doc.clip_controls(clip.clip)?.to_vec();
            moves.extend(own);
            moves.sort_by(|a, b| a.start.total_cmp(&b.start));
            self.doc.clip_set_controls(clip.clip, moves)?;
        }
        Ok(())
    }

    /// Paste `held` `count` times one after another in the roll whose
    /// cursor and clips `spot` gives (`p`, and `P` with `before`): after
    /// the note under the cursor, at the cursor with `before`, or where
    /// the last paste of the seat `last` ended when the cursor and the
    /// project did not change since. A register of pieces puts each piece
    /// at its beat from the first, its top as far from the cursor as from
    /// the top of the first piece, each into the clip under its beat.
    /// Nothing changes when a clip that a note of any piece or any round
    /// lands in refuses the edit.
    pub(crate) fn roll_paste(&mut self, held: &Held, before: bool, count: u32, spot: &RollPasteSpot, last: Option<LastPaste>) -> Result<Edited<RollPasted>> {
        let Some(active) = spot.clips.first() else { return Ok(Edited::Done(RollPasted::default())) };
        let mut at = spot.beat;
        if !before {
            match last {
                Some(last) if last.on == PastedOn::Clip(active.clip) && tick_of(last.beat) == tick_of(at) && last.edits == self.doc.changes() => at = last.finish,
                _ => at = self.note_end(&spot.clips, spot.pitch, at)?.unwrap_or(at),
            }
        }
        let mut lengths = HashMap::new();
        let mut plans = Vec::new();
        let (mut start, mut landed, mut total, mut stopped) = (at, 0, 0, false);
        for _ in 0..count.max(1) {
            start = at;
            match held {
                Held::Pieces(HeldPieces { pieces, span }) => {
                    let top = whole_pitch(pieces.first().and_then(|piece| piece.value.top()).unwrap_or(0.0));
                    for piece in pieces {
                        let pitch = spot.pitch + piece.value.top().map_or(top, whole_pitch) - top;
                        let here = at + piece.beat;
                        let into = self.clip_at(&spot.clips, here, &lengths)?;
                        let plan = self.plan_put(&spot.clips, &piece.value, NoteSpot { pitch, beat: here }, into)?;
                        if plan.end.is_some() && plan.pasted() == piece.value.note_count() {
                            landed += 1;
                        }
                        self.grow(&spot.clips, &plan, spot.step, &mut lengths)?;
                        plans.push(plan);
                    }
                    total += pieces.len();
                    at += span;
                }
                _ => {
                    let into = self.clip_at(&spot.clips, at, &lengths)?;
                    let plan = self.plan_put(&spot.clips, held, NoteSpot { pitch: spot.pitch, beat: at }, into)?;
                    self.grow(&spot.clips, &plan, spot.step, &mut lengths)?;
                    let end = plan.end;
                    plans.push(plan);
                    let Some(end) = end else {
                        stopped = true;
                        break;
                    };
                    at = end;
                }
            }
        }
        if let Some(refusal) = plans.iter().find_map(|plan| plan.refusal(&spot.clips)) {
            return Ok(Edited::Refused(refusal.clone()));
        }
        let mut said = Vec::with_capacity(plans.len() + 1);
        for plan in plans {
            said.push(self.apply_put(&spot.clips, plan, spot.step)?.said);
        }
        if stopped {
            return Ok(Edited::Done(RollPasted { said, ..RollPasted::default() }));
        }
        if let Held::Pieces(pieces) = held {
            said.push(say_pieces(landed, total, pieces.span));
        }
        let last = LastPaste { on: PastedOn::Clip(active.clip), beat: start, finish: at, edits: self.doc.changes() };
        Ok(Edited::Done(RollPasted { said, beat: Some(start), last: Some(last) }))
    }

    /// Where the note on `pitch` that sounds at `beat` ends, in the beats
    /// of the first clip: the first such note of `clips`, the active clip
    /// first.
    fn note_end(&self, clips: &[RollClip], pitch: i32, beat: f64) -> Result<Option<f64>> {
        for clip in clips {
            let Ok(stored) = u8::try_from(pitch - clip.shift) else { continue };
            if shown_pitch(stored, clip.shift).is_none() {
                continue;
            }
            if let Some((_, note)) = self.doc.clip_note_at(clip.clip, stored, beat - clip.offset)? {
                return Ok(Some(note.start + note.length + clip.offset));
            }
        }
        Ok(None)
    }

    /// The clip of `clips` under `beat` (`paw.roll_clips.target`): the
    /// active clip when the beat is in it, else the first clip that holds
    /// the beat, else the active clip. A clip of `lengths` has that length.
    fn clip_at(&self, clips: &[RollClip], beat: f64, lengths: &HashMap<Id, f64>) -> Result<Option<Id>> {
        let mut spans = Vec::with_capacity(clips.len());
        for clip in clips {
            spans.push((clip.clip, clip.offset, self.clip_length(clip.clip, lengths)?));
        }
        let Some(&(active, _, active_length)) = spans.first() else { return Ok(None) };
        if beat >= -EPS && beat < active_length - EPS {
            return Ok(Some(active));
        }
        let holds = |(_, offset, length): &&(Id, f64, f64)| beat >= offset - EPS && beat < offset + length - EPS;
        Ok(Some(spans.iter().find(holds).map_or(active, |(id, _, _)| *id)))
    }
}


mod objects;
pub(crate) use objects::{VoiceNote, voice};

#[cfg(test)]
mod tests;
