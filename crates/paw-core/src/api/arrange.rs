//! `paw.api`: the edits of the arrange view on a stretch of time
//! (`session/cut.rs`, `session/paste.rs`, the words of their messages in
//! `session/words.rs`): the cut of the clips of a part, the copy of what it
//! holds, the paste of a register, and parts, clips and devices made again
//! from their snapshots (`session/restore.rs`). `paw.edit.arrange`,
//! `paw.restore_part`, `paw.restore_clip`, `paw.restore_device` and
//! `paw.stretch` call them. The kernel runs `x`, `p`, `P` and the operators
//! `d`, `y` and `c` on a stretch of time with them, with no call into Lua.

use std::collections::HashSet;

use anyhow::anyhow;
use mlua::LuaSerdeExt;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::keymap::{Binding, Change, Done, Edit, Level, Object, Operator, Region, RegionKind, Repeat, Said, Typing, part_of, set_part};
use crate::model::rearrange::{self, Piece, Refusal};
use crate::model::{Id, NestId, Project};
use crate::rows::{Lens, RowMap, WindowTime, no_block, skipped_words};
use crate::session::{Carry, PieceMoved, RippleMode, Timeline, carried_words, ClipSnapshot, ClipTime, DeviceSnapshot, EPS, Moved, Notice, PartSnapshot, PasteMove, PastePlace, Pasted, Pieces, Range, Register, Session, clip_shown, taken as taken_words};
use crate::view_state::WindowId;
use crate::view_state::{AutoName, AutoPlace, Cursor, beat_of, tick_of};

use super::typed::{Data, Many, Raw};
use super::keymap::Shape;
use super::{LuaResult, Shared, to_lua};

/// Where `paw.edit.arrange.paste` puts a register: the view and the
/// cursor as Lua reads them.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PasteSpot")]
struct PasteSpot {
    /// The window of the arrange view: its row map gives the rows, the
    /// subproject where new parts go, the time and the blocks of the parts
    /// open in place.
    window: WindowId,
    /// The part of the cursor, if any.
    #[serde(default)]
    part: Option<Id>,
    /// The cursor is on the master.
    #[serde(default)]
    on_master: bool,
    /// The beat of the cursor.
    beat: f64,
    /// `paw.opt.ripple`.
    #[serde(default)]
    ripple: RippleMode,
}

/// A message of an edit, and whether it is a warning.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "EditNotice")]
pub(super) struct NoticeOut {
    text: String,
    warn: bool,
}

/// What a paste did: its messages in order, and the part or the beat that
/// the cursor goes to.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "Pasted")]
struct PastedOut {
    said: Vec<NoticeOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    beat: Option<f64>,
}

impl From<Notice> for NoticeOut {
    fn from(notice: Notice) -> Self {
        Self { text: notice.text, warn: notice.warn }
    }
}

/// What a rearrange moves.
#[derive(Clone, Copy, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "RearrangeCarry")]
enum CarryKind {
    /// The clips, the lanes, the marks, the regions, the key changes and
    /// the tempo map.
    #[default]
    All,
    /// The clips and the lanes only.
    Parts,
}

/// The plan of `paw.api.time_rearrange`.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "RearrangePlan")]
struct RearrangePlan {
    /// The first beat of the time that goes.
    from: f64,
    /// The beat after the time that goes: the time after it moves by the
    /// change of length.
    to: f64,
    /// The spans of the old time that take the place of the time that
    /// goes, in a row from `from`. None deletes the time.
    #[serde(default)]
    pieces: Vec<Piece>,
    /// What moves: `all` (the default), or `parts` for the clips and the
    /// lanes only.
    #[serde(default)]
    carry: CarryKind,
    /// The parts that move, with the carry `parts`: the other parts stay as
    /// they are. None is every part of the timeline, with its master.
    #[serde(default)]
    parts: Option<Vec<Id>>,
    /// For a move: the one of the two `pieces` that moves. A region that an
    /// edge cuts then does not stop the plan. It gets shorter where these
    /// beats leave it, and longer where they land inside it.
    #[serde(default)]
    taken: Option<Piece>,
    /// The name of the undo step.
    #[serde(default)]
    label: Option<String>,
    /// The window whose timeline the plan is on: the song, or the
    /// subproject that the window shows. None is the song.
    #[serde(default)]
    window: Option<WindowId>,
}

/// What one piece of a rearrange put at its new place.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "RearrangedPiece")]
struct RearrangedPiece {
    from: f64,
    to: f64,
    /// Its new start.
    at: f64,
    clips: usize,
    /// The parts that have a clip of the piece.
    parts: usize,
    marks: usize,
    regions: usize,
    /// The tempo, meter and key that the piece brings, where they differ
    /// from the values at its new place before the rearrange.
    #[serde(skip_serializing_if = "Option::is_none")]
    tempo: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    meter: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<String>,
    /// What it moved in words: "14 clips on 9 parts, 2 marks and 1
    /// region, with 78 bpm, 6/8 and A minor".
    words: String,
}

/// Why a rearrange stopped.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "RearrangeRefusal")]
enum RefusalKind {
    /// A piece edge at `edge` cuts the region `region`, from `beat` for
    /// `length` beats.
    Region,
    /// The song has key changes and no key before the first one, and the
    /// stretch from `beat` (for `length` beats, or to the end) would take
    /// a key that it never had.
    Key,
}

/// What stopped a rearrange: a region that a piece edge cuts, or a
/// stretch with no key.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "RearrangeRefused")]
struct RearrangeRefused {
    kind: RefusalKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    region: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
    beat: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    length: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    edge: Option<f64>,
}

impl From<Refusal> for RearrangeRefused {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::CutRegion { region, edge } => Self {
                kind: RefusalKind::Region,
                region: Some(region.id),
                name: region.name,
                beat: region.beat,
                length: Some(region.length),
                edge: Some(edge),
            },
            Refusal::NoKey { from, to } => {
                Self { kind: RefusalKind::Key, region: None, name: None, beat: from, length: to.map(|to| to - from), edge: None }
            }
        }
    }
}

/// What a rearrange did: each piece, or the region that stopped it.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "Rearranged")]
struct RearrangedOut {
    pieces: Vec<RearrangedPiece>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<RearrangeRefused>,
}

impl RearrangedOut {
    fn new(plan: &rearrange::Plan, result: Result<Vec<PieceMoved>, Refusal>) -> Self {
        let moved = match result {
            Ok(moved) => moved,
            Err(refusal) => return Self { pieces: Vec::new(), refused: Some(refusal.into()) },
        };
        let pieces = plan
            .placed()
            .zip(moved)
            .map(|(placed, moved)| RearrangedPiece {
                from: placed.piece.from,
                to: placed.piece.to,
                at: placed.at,
                clips: moved.clips,
                parts: moved.parts,
                marks: moved.carried.marks,
                regions: moved.carried.regions,
                tempo: moved.carried.tempo,
                meter: moved.carried.meter.map(|(num, den)| format!("{num}/{den}")),
                key: moved.carried.key.clone(),
                words: carried_words(&moved),
            })
            .collect();
        Self { pieces, refused: None }
    }
}

/// The seconds of the window that `time` describes, for the rules of
/// [`ClipTime`].
fn seconds_in(session: &Session, time: WindowTime) -> impl Fn(f64, f64) -> f64 + '_ {
    move |beats, at| session.window_seconds(time, beats, at)
}

functions! {
    /// What part `part` holds from beat `from` to beat `to`: a snapshot of
    /// each piece of its clips, with its takes, its start counted from
    /// `from`. `time` is the time of the window (`paw.time`): `{ clip }` in
    /// a subproject with its own time, else `{ origin }`.
    fn arrange_copy(_, sh, part: Id, from: f64, to: f64, time: Option<Data<WindowTime>>) -> Vec<ClipSnapshot> {
        sh.session.borrow().arrange_copy(part, (from, to), time.map(|t| t.0).unwrap_or_default()).lua()
    }
    /// The piece of clip `id` from beat `from` to beat `to` of the window as
    /// a snapshot, at its place in the window; nil when the clip has nothing
    /// there. With `takes`, the snapshot holds the takes of the piece.
    fn clip_piece(_, sh, id: Id, from: f64, to: f64, takes: Option<bool>, time: Option<Data<WindowTime>>) -> Option<ClipSnapshot> {
        sh.session.borrow().clip_piece(id, (from, to), takes.unwrap_or(false), time.map(|t| t.0).unwrap_or_default()).lua()
    }
    /// Empty part `part` from beat `from` to beat `to`, and cut the clips
    /// that reach across either end: each clip stays as what is left of
    /// it. With `from` equal to `to`, only cut there. With `only`, a list
    /// of clip ids, the other clips stay as they are.
    fn arrange_clear(_, sh, part: Id, from: f64, to: f64, only: Option<Vec<Id>>, time: Option<Data<WindowTime>>) -> () {
        let only: Option<HashSet<Id>> = only.map(|ids| ids.into_iter().collect());
        sh.session.borrow_mut().arrange_clear(part, (from, to), only.as_ref(), time.map(|t| t.0).unwrap_or_default()).lua()
    }
    /// Move each clip of part `part` that starts at or after beat `from` by
    /// `by` beats, not before the start of the song, and the points of its
    /// curve and state lanes after `from`. With `by` below 0, the points
    /// from `from + by` to `from` go, but the last of them moves to
    /// `from + by`.
    fn arrange_ripple(_, sh, part: Id, from: f64, by: f64) -> () {
        sh.session.borrow_mut().arrange_ripple(part, from, by).lua()
    }
    /// After the parts `parts` of an edit in window `window` moved by
    /// `from` and `by` (`arrange_ripple`), move the rest of the timeline of
    /// the window as the mode of `paw.opt.ripple` says: the other parts,
    /// the marks, the regions and the tempo map. Gives whether it moved.
    /// @type function(window: integer, parts: {integer}, from: number, by: number, mode: types.RippleMode): boolean
    fn arrange_ripple_timeline(_, sh, window: WindowId, parts: Vec<Id>, from: f64, by: f64, mode: Data<RippleMode>) -> bool {
        let map = super::rows::row_map(&sh, window);
        let timeline = Timeline { nest: map.nest.map(NestId), time: map.time };
        sh.session.borrow_mut().ripple_timeline(mode.0, timeline, &parts, from, by).lua()
    }
    /// Put the register value `value` at the cursor that `spot` gives,
    /// `count` times one after another (`paw.edit.arrange.paste`). Parts go
    /// below the part of the cursor, or above it with `before`. A stretch
    /// of time goes after the clip under the cursor, at the cursor with
    /// `before`, or after the last paste of the seat when nothing changed
    /// since. Gives its messages and where the cursor goes.
    /// @type function(value: types.Meta, before: boolean, count: integer, spot: types.PasteSpot): types.Pasted
    fn arrange_paste(lua, sh, value: Raw, before: Option<bool>, count: Option<u32>, spot: Data<PasteSpot>) -> PastedOut {
        let value: Option<Value> = lua.from_value(value.0)?;
        let spot = spot.0;
        let seat = sh.view_state.borrow().seat();
        let last = sh.keymap.borrow().seats.last_paste(seat);
        let map = super::rows::row_map(&sh, spot.window);
        let place = PastePlace { map: &map, part: spot.part, on_master: spot.on_master, beat: spot.beat, ripple: spot.ripple, last };
        let pasted = sh.session.borrow_mut().arrange_paste(value.as_ref().filter(|value| !value.is_null()), before.unwrap_or(false), count.unwrap_or(1), &place).lua()?;
        if pasted.last.is_some() {
            sh.keymap.borrow_mut().seats.pasted(seat, pasted.last);
        }
        let (part, beat) = match pasted.moved {
            Some(PasteMove::Part(part)) => (Some(part), None),
            Some(PasteMove::Beat(beat)) => (None, Some(beat)),
            None => (None, None),
        };
        Ok(PastedOut { said: pasted.said.into_iter().map(NoticeOut::from).collect(), part, beat })
    }
    /// Rearrange the time of a timeline by `plan`, as one undo step named
    /// `plan.label`: the time from `plan.from` to `plan.to` goes, and the
    /// pieces of the old time take its place in a row (`paw.time.rearrange`).
    /// Nothing changes when a piece edge cuts a region and the plan has no
    /// `taken`, or when the song has no key before its first key change and
    /// the plan puts a stretch with no key where a key is: the result names
    /// it in `refused`.
    /// @type function(plan: types.RearrangePlan): types.Rearranged
    fn time_rearrange(_, sh, plan: Data<RearrangePlan>) -> RearrangedOut {
        let input = plan.0;
        let timeline = match input.window {
            Some(window) => {
                let map = super::rows::row_map(&sh, window);
                Timeline { nest: map.nest.map(NestId), time: map.time }
            }
            None => Timeline { nest: None, time: WindowTime::default() },
        };
        let carry = match (input.carry, input.parts) {
            (CarryKind::Parts, parts) => Carry::Parts(parts),
            (CarryKind::All, None) => Carry::All,
            (CarryKind::All, Some(_)) => return Err(anyhow!("a rearrange of some parts cannot carry the time: use carry = \"parts\"")).lua(),
        };
        let mut plan = rearrange::Plan::new(input.from, input.to, input.pieces).lua()?;
        if let Some(taken) = input.taken {
            plan = plan.taking(taken).lua()?;
        }
        let mut session = sh.session.borrow_mut();
        if let Some(label) = input.label {
            session.doc.undo_label(None);
            session.doc.undo_label(Some(label));
        }
        let result = session.rearrange(&plan, &carry, timeline).lua()?;
        Ok(RearrangedOut::new(&plan, result))
    }
    /// The beats from the start of the first piece of a register of pieces
    /// to the end of its last piece: the stretch that a paste of it fills.
    fn pieces_span(_, _sh, value: Data<Pieces>) -> f64 {
        Ok(crate::session::pieces_span(&value.0.pieces))
    }
    /// `n` with the word for its unit, as `%g` writes the number: "4
    /// beats", "1 beat", "0.5 beats" (`paw.util.amount`).
    fn amount(_, _sh, n: f64, word: String) -> String {
        Ok(crate::session::amount(n, &word))
    }
    /// What a delete or a yank that took the register value `value` says,
    /// with `verb` before it: "deleted 4 beats", "yanked part Bass". Nil
    /// for a value of pieces or of another kind.
    /// @type function(verb: string, value: types.Meta): string
    fn taken_said(lua, _sh, verb: String, value: Raw) -> Option<String> {
        let value: Value = lua.from_value(value.0)?;
        Ok(taken_words(&verb, &value))
    }
    /// What a paste of `total` pieces over `span` beats says, when only
    /// `landed` of them fit (`paw.edit.say_pieces`).
    fn pieces_said(_, _sh, landed: usize, total: usize, span: f64) -> NoticeOut {
        Ok(crate::session::say_pieces(landed, total, span).into())
    }
    /// Make a part from its snapshot (`Part:snapshot`) at place `index`
    /// (from 1) among the parts of its place, in the subproject `nest` or
    /// the song. Gives the part and what it says of the routes that it
    /// could not keep.
    fn part_restore(_, sh, snap: Data<PartSnapshot>, index: Option<usize>, nest: Option<u64>) -> Many<(Id, Vec<String>)> {
        let snap = snap.0;
        let restored = sh.session.borrow_mut().part_restore(&snap, index, nest.map(NestId)).lua()?;
        Ok(Many((restored.id, restored.warnings)))
    }
    /// Add a clip to part `part` from its snapshot (`Clip:snapshot`). A
    /// field that `types.ClipSnapshot` does not name is left out.
    fn clip_restore(_, sh, snap: Data<ClipSnapshot>, part: Id) -> Id {
        sh.session.borrow_mut().clip_restore(snap.0, part).lua()
    }
    /// Add a device to part `part` from its snapshot (`Device:snapshot`),
    /// at the end of the chain or at `index` (from 1). Gives the device and
    /// what it says of the routes that it could not keep.
    fn device_restore(_, sh, snap: Data<DeviceSnapshot>, part: Id, index: Option<usize>) -> Many<(Id, Vec<String>)> {
        let snap = snap.0;
        let restored = sh.session.borrow_mut().device_restore(&snap, part, index).lua()?;
        Ok(Many((restored.id, restored.warnings)))
    }
    /// Where a clip (a table as `clip_get` gives it) plays from when its
    /// start moves `by` beats later, its sound at the same time
    /// (`paw.stretch.moved`): `shift`, `offset` and `loop_start`.
    /// @type function(clip: types.Clip, by: number, time?: types.WindowTime): types.ClipMoved
    fn clip_moved(lua, sh, clip: Raw, by: f64, time: Option<Data<WindowTime>>) -> Moved {
        let clip: ClipTime = lua.from_value(clip.0)?;
        let session = sh.session.borrow();
        Ok(clip.moved(&seconds_in(&session, time.map(|t| t.0).unwrap_or_default()), by))
    }
    /// The fields of how a clip plays that a piece of it from `by` beats
    /// into it holds, and where it plays from (`paw.stretch.carry`).
    /// @type function(clip: types.Clip, by: number, time?: types.WindowTime): types.Meta, types.ClipMoved
    fn clip_carry(lua, sh, clip: Raw, by: f64, time: Option<Data<WindowTime>>) -> Many<(Raw, Moved)> {
        let clip: ClipTime = lua.from_value(clip.0)?;
        let session = sh.session.borrow();
        let (carried, moved) = clip.carry(&seconds_in(&session, time.map(|t| t.0).unwrap_or_default()), by);
        Ok(Many((Raw(to_lua(lua, &carried)?), moved)))
    }
    /// The time of the file of an audio clip that plays `by` beats after
    /// its start (`paw.stretch.file_at`).
    /// @type function(clip: types.Clip, by: number, time?: types.WindowTime): number
    fn clip_file_at(lua, sh, clip: Raw, by: f64, time: Option<Data<WindowTime>>) -> f64 {
        let clip: ClipTime = lua.from_value(clip.0)?;
        let session = sh.session.borrow();
        Ok(clip.file_at(&seconds_in(&session, time.map(|t| t.0).unwrap_or_default()), by))
    }
    /// The seconds of the file of an audio clip that `beats` beats from
    /// beat `at` (its start when nil) play (`paw.stretch.file_seconds`).
    /// @type function(clip: types.Clip, beats: number, at?: number, time?: types.WindowTime): number
    fn clip_file_seconds(lua, sh, clip: Raw, beats: f64, at: Option<f64>, time: Option<Data<WindowTime>>) -> f64 {
        let clip: ClipTime = lua.from_value(clip.0)?;
        let session = sh.session.borrow();
        Ok(clip.file_seconds(&seconds_in(&session, time.map(|t| t.0).unwrap_or_default()), beats, at))
    }
    /// The seconds of its file that an audio clip would play before its
    /// start if it were longer at the start (`paw.stretch.lead`).
    /// @type function(clip: types.Clip, time?: types.WindowTime): number
    fn clip_lead(lua, sh, clip: Raw, time: Option<Data<WindowTime>>) -> f64 {
        let clip: ClipTime = lua.from_value(clip.0)?;
        let session = sh.session.borrow();
        Ok(clip.lead(&seconds_in(&session, time.map(|t| t.0).unwrap_or_default())))
    }
}

/// A built-in operator as it acts: its binding, the register that `"`
/// named and the change that `.` does again: the typed keys, or for a
/// visual operator the set that it acted on.
pub(super) struct Acting<'a> {
    pub builtin: Operator,
    pub binding: &'a Binding,
    pub register: Option<&'a str>,
    pub change: Change,
    /// True when the operator deletes the clip under the cursor: its undo
    /// step and its message then name that clip.
    pub names_clip: bool,
}

impl Acting<'_> {
    /// Make the change of the operator the change that `.` does again,
    /// when the operator removes something, `.` repeats its binding, and
    /// the project changed since the count `before` (`doc.changes()`).
    /// A visual operator and a typed one follow this one rule.
    pub(super) fn keep_change(&self, sh: &Shared, before: u64) {
        let kept = self.builtin.removes() && self.binding.joins.repeats == Repeat::Atom && sh.session.borrow().doc.changes() != before;
        if kept {
            let seat = sh.view_state.borrow().seat();
            sh.keymap.borrow_mut().seats.registers(seat).set_change(self.change.clone());
        }
    }
}

/// The region of the built-in text object `object` at `cursor`, on the row
/// `row` of the view: the clip under the cursor, at the beats where the
/// window shows it. None when there is none.
pub(super) fn object_region(object: Object, cursor: Cursor, row: u32, project: &Project, map: &RowMap) -> Option<Region> {
    match object {
        Object::Clip => {
            let (clip, shift) = clip_shown(project, map, part_of(cursor, project)?, beat_of(cursor.tick))?;
            let c0 = clip.start + shift;
            Some(Region { kind: RegionKind::Char, r0: row, r1: row, c0, c1: c0 + clip.length })
        }
        Object::Note { .. } => None,
    }
}

/// The stretch of time that the operator `builtin` acts on in `region`:
/// its beats; for `c` on whole parts, from the start of the song to the
/// end of their last clip; for `c` on no time, a new clip of
/// `clip_length` beats at `beat`.
fn span_of(builtin: Operator, region: Region, parts: &[Id], beat: f64, clip_length: f64, project: &Project) -> (f64, f64) {
    let (c0, c1) = if region.kind == RegionKind::Line {
        let clips = parts.iter().filter_map(|&part| project.part(part)).flat_map(|part| part.clips.iter());
        (0.0, clips.fold(0.0, |end: f64, clip| end.max(clip.start + clip.length)))
    } else {
        (region.c0, region.c1)
    };
    if builtin == Operator::Change && c1 - c0 < EPS {
        return (beat, beat + clip_length);
    }
    (c0, c1)
}

/// What a delete or a yank of a stretch of time took: the register value
/// and the name of its first clip.
struct Taken {
    value: Value,
    first: Option<String>,
}

/// The beats of a part where an edit acts, and the time that they count in.
type PartSpan = ((f64, f64), WindowTime);

/// Where an edit of a stretch of time acts: the stretch `span` of the
/// window, and on each part of its rows the beats of the part and the time
/// that they count in, or None for a part open in place that it passes
/// by. `clamped` when the stretch ran past the block under the cursor.
struct Plan {
    span: (f64, f64),
    parts: Vec<(Id, Option<PartSpan>)>,
    clamped: bool,
}

impl Plan {
    /// Where the edit of the stretch `span` of the window acts on `parts`.
    /// With `whole`, the stretch is whole parts, at the beats of each part.
    /// Else each part takes its lens once, at the beat `beat` of the cursor
    /// on the part `on`, and the stretch stays in the blocks under it. The
    /// words of the refusal when `on` is open in place with no block there.
    fn of(project: &Project, parts: &[Id], span: (f64, f64), whole: bool, (on, beat): (Option<Id>, f64), map: &RowMap) -> Result<Self, String> {
        if whole {
            return Ok(Self { span, parts: parts.iter().map(|&part| (part, Some((span, map.time)))).collect(), clamped: false });
        }
        let lenses: Vec<(Id, Option<Lens>)> = parts.iter().map(|&part| (part, map.lens(project, part, beat))).collect();
        let on = on.filter(|on| parts.contains(on)).or_else(|| parts.first().copied());
        if let Some(on) = on
            && lenses.iter().any(|&(part, lens)| part == on && lens.is_none())
        {
            return Err(no_block(project, on));
        }
        let (from, to) = lenses.iter().filter_map(|(_, lens)| *lens).fold((span.0, span.1), |(from, to), lens| (from.max(lens.from), to.min(lens.to)));
        let clamped = from > span.0 + EPS || to < span.1 - EPS;
        let span = (from, to.max(from));
        let parts = lenses.into_iter().map(|(part, lens)| (part, lens.map(|lens| (lens.on_part(span), lens.time)))).collect();
        Ok(Self { span, parts, clamped })
    }

    /// The words for the parts that the edit passes by.
    fn skipped(&self, project: &Project) -> impl Iterator<Item = String> {
        self.parts.iter().filter(|(_, at)| at.is_none()).map(|&(part, _)| skipped_words(project, part))
    }
}

/// Copy the stretch of `plan` on each of its parts into a register value,
/// and with `removes` take it out: what follows moves up with `ripple`.
fn take_time(session: &mut Session, plan: &Plan, removes: bool, ripple: RippleMode, timeline: Timeline) -> anyhow::Result<Taken> {
    let mut rows = Vec::with_capacity(plan.parts.len());
    for &(part, at) in &plan.parts {
        rows.push(match at {
            Some((span, time)) => session.arrange_copy(part, span, time)?,
            None => Vec::new(),
        });
    }
    let first = rows.first().and_then(|row| row.first()).and_then(|clip| clip.fields.name.clone());
    if removes {
        let mut rippled = Vec::new();
        for &(part, at) in &plan.parts {
            let Some((span, time)) = at else { continue };
            session.arrange_clear(part, span, None, time)?;
            if ripple.is_on() {
                session.arrange_ripple(part, span.1, span.0 - span.1)?;
                rippled.push(part);
            }
        }
        session.ripple_timeline(ripple, timeline, &rippled, plan.span.1, plan.span.0 - plan.span.1)?;
    }
    Ok(Taken { value: Register::Range(Range { length: plan.span.1 - plan.span.0, rows }).to_value()?, first })
}

/// The words when the cursor is on a part open in place with no block
/// under it: an edit there acts on nothing.
pub(super) fn off_block(project: &Project, map: &RowMap, cursor: Cursor) -> Option<String> {
    let part = part_of(cursor, project)?;
    map.lens(project, part, beat_of(cursor.tick)).is_none().then(|| no_block(project, part))
}

/// A message of a command of the kernel.
pub(super) fn said(text: String, level: Level) -> Done {
    Done { message: Some(Said { text, level }), ..Done::default() }
}

/// Delete, yank or change the stretch of time of `region` on its parts,
/// as `paw.edit.arrange.delete` and `yank` do: it goes to the register,
/// the cursor goes to its start, and after `c` a new MIDI clip in its
/// place waits for notes in insert mode. A delete or a change becomes the
/// change that `.` does again.
pub(super) fn on_time(sh: &Shared, acting: &Acting, region: Region, shape: &Shape, cursor: Cursor) -> Done {
    let Acting { builtin, binding, register, names_clip, .. } = *acting;
    let before = sh.session.borrow().doc.changes();
    let map = &shape.map;
    let parts = region.parts(&map.parts).to_vec();
    let whole = region.kind == RegionKind::Line;
    let plan = {
        let session = sh.session.borrow();
        let project = &session.doc.project;
        let beat = if whole { beat_of(cursor.tick) } else { region.c0 };
        let span = span_of(builtin, region, &parts, beat, shape.native.clip_length, project);
        Plan::of(project, &parts, span, whole, (part_of(cursor, project), beat_of(cursor.tick)), map)
    };
    let plan = match plan {
        Ok(plan) => plan,
        Err(text) => return said(text, Level::Warn),
    };
    let (c0, c1) = if whole { (region.c0, region.c1) } else { plan.span };
    let mut at = cursor;
    if whole {
        if let Some(&first) = parts.first()
            && cursor.part != Some(first)
        {
            set_part(&mut at, first);
        }
    } else {
        crate::keymap::set_tick(&mut at, tick_of(c0));
    }
    super::view_state::put_cursor(sh, at);
    {
        let mut states = sh.view_state.borrow_mut();
        let marks = states.marks_mut();
        marks.set(map.nest, AutoName::ChangeStart, AutoPlace { beat: c0, part: at.part });
        marks.set(map.nest, AutoName::ChangeEnd, AutoPlace { beat: c1, part: at.part });
    }
    let taken = {
        let mut session = sh.session.borrow_mut();
        let timeline = Timeline { nest: map.nest.map(NestId), time: map.time };
        let result = take_time(&mut session, &plan, builtin.removes(), shape.native.ripple, timeline);
        if builtin.removes() {
            let clip = names_clip.then(|| result.as_ref().ok().and_then(|taken| taken.first.clone())).flatten().filter(|name| !name.is_empty());
            session.doc.undo_label(None);
            match clip {
                Some(name) => session.doc.undo_label(Some(format!("delete the clip {name}"))),
                None => session.doc.undo_describe(binding.desc.clone()),
            }
        }
        result.map(|taken| (taken, plan.skipped(&session.doc.project).collect::<Vec<_>>()))
    };
    let (taken, skipped) = match taken {
        Ok(taken) => taken,
        Err(err) => return said(format!("{err:#}"), Level::Warn),
    };
    let clip_words = names_clip.then(|| taken.first.as_ref().filter(|name| !name.is_empty()).map(|name| format!("{} the clip {name}", builtin.verb()))).flatten();
    let message = clip_words.or_else(|| taken_words(builtin.verb(), &taken.value)).map(|text| {
        let text = if plan.clamped { format!("{text}, as far as the block goes") } else { text };
        let level = if skipped.is_empty() { Level::Info } else { Level::Warn };
        Said { text: std::iter::once(text).chain(skipped).collect::<Vec<_>>().join("; "), level }
    });
    let seat = sh.view_state.borrow().seat();
    sh.keymap.borrow_mut().seats.registers(seat).set(taken.value, register, builtin == Operator::Yank);
    acting.keep_change(sh, before);
    match builtin {
        Operator::Yank => Done { message, ..Done::default() },
        Operator::Delete => Done { edited: Some(AutoPlace { beat: beat_of(at.tick), part: at.part }), message, ..Done::default() },
        Operator::Change => change_to_clip(sh, at, &plan, taken.first),
    }
}

/// The end of `c`: a new MIDI clip on the stretch of `plan` on the part of
/// the cursor, with the name of the first clip that went, and the cursor
/// at its start. Lua opens it in the editor of its kind, in insert mode
/// (`paw.editor.open`).
fn change_to_clip(sh: &Shared, mut at: Cursor, plan: &Plan, name: Option<String>) -> Done {
    let Some(part) = at.part else { return Done::default() };
    let Some((start, end)) = plan.parts.iter().find(|&&(on, _)| on == part).and_then(|&(_, at)| at).map(|(span, _)| span) else { return Done::default() };
    crate::keymap::set_tick(&mut at, tick_of(plan.span.0));
    super::view_state::put_cursor(sh, at);
    let opts = json!({ "start": start, "length": end - start, "name": name });
    let made = serde_json::from_value(opts).map_err(anyhow::Error::from).and_then(|opts| sh.session.borrow_mut().clip_add(part, opts));
    let edited = Some(AutoPlace { beat: plan.span.0, part: Some(part) });
    match made {
        Ok(clip) => Done { edited, insert: Some(clip), ..Done::default() },
        Err(err) => Done { edited, ..said(format!("{err:#}"), Level::Warn) },
    }
}

/// Run the built-in edit `edit` of the binding `binding`, after the keys of
/// `typing` and the last key `key` of the seat whose turn it is: what it
/// leaves to Lua, oldest first. None when the kernel cannot run it: Lua
/// has no shape for the seat, the kernel takes only the motions in the
/// window (`RowMap::moves_only`), or the cursor is on the master or on no
/// row (Lua says why there).
pub(crate) fn edit(sh: &Shared, edit: Edit, binding: &Binding, typing: &Typing, key: &str) -> Option<Vec<Done>> {
    let seat = sh.view_state.borrow().seat();
    let cursor = sh.view_state.borrow().cursor();
    let shape = super::keymap::shape(sh, seat).filter(|shape| !shape.map.moves_only())?;
    let map = &shape.map;
    let row = {
        let session = sh.session.borrow();
        let part = part_of(cursor, &session.doc.project)?;
        let index = map.parts.iter().position(|&row| row == part)?;
        u32::try_from(index + 1).ok()?
    };
    let keys = typing.keys_typed(key);
    match edit {
        Edit::DeleteClip => {
            let (region, off) = {
                let session = sh.session.borrow();
                let project = &session.doc.project;
                (object_region(Object::Clip, cursor, row, project, map), off_block(project, map, cursor))
            };
            let acting = Acting { builtin: Operator::Delete, binding, register: typing.register.as_deref(), change: Change::Keys { keys }, names_clip: true };
            match (region, off) {
                (Some(region), _) => Some(vec![on_time(sh, &acting, region, &shape, cursor)]),
                (None, off) => Some(off.map(|text| said(text, Level::Warn)).into_iter().collect()),
            }
        }
        Edit::Paste | Edit::PasteBefore => Some(paste(sh, edit == Edit::PasteBefore, binding, typing, keys, &shape, cursor)),
        Edit::DeleteNote | Edit::NotePitch { .. } | Edit::NoteVelocity { .. } | Edit::History { .. } | Edit::Text(_) => None,
    }
}

/// `p` and `P` in the kernel: the paste of the register that `"` named,
/// as many times as the count. One undo step that the description of
/// `binding` names, and the change that `.` does again.
fn paste(sh: &Shared, before: bool, binding: &Binding, typing: &Typing, keys: Vec<String>, shape: &Shape, cursor: Cursor) -> Vec<Done> {
    let seat = sh.view_state.borrow().seat();
    let (value, last) = {
        let mut keymap = sh.keymap.borrow_mut();
        let last = keymap.seats.last_paste(seat);
        (keymap.seats.registers(seat).get(typing.register.as_deref()).cloned(), last)
    };
    let pasted = {
        let mut session = sh.session.borrow_mut();
        let place = PastePlace {
            map: &shape.map,
            part: part_of(cursor, &session.doc.project),
            on_master: false,
            beat: beat_of(cursor.tick),
            ripple: shape.native.ripple,
            last,
        };
        session.doc.undo_label(None);
        session.doc.undo_describe(binding.desc.clone());
        session.arrange_paste(value.as_ref(), before, typing.count.unwrap_or(1), &place)
    };
    let Pasted { said: notices, moved, last } = match pasted {
        Ok(pasted) => pasted,
        Err(err) => return vec![said(format!("{err:#}"), Level::Warn)],
    };
    let mut at = cursor;
    match moved {
        Some(PasteMove::Part(part)) => set_part(&mut at, part),
        Some(PasteMove::Beat(beat)) => crate::keymap::set_tick(&mut at, tick_of(beat)),
        None => {}
    }
    super::view_state::put_cursor(sh, at);
    {
        let mut keymap = sh.keymap.borrow_mut();
        if last.is_some() {
            keymap.seats.pasted(seat, last);
        }
        if moved.is_some() && binding.joins.repeats == Repeat::Atom {
            keymap.seats.registers(seat).set_change(Change::Keys { keys });
        }
    }
    let mut out: Vec<Done> = notices
        .into_iter()
        .map(|notice| said(notice.text, if notice.warn { Level::Warn } else { Level::Info }))
        .collect();
    if moved.is_some()
        && let Some(done) = out.last_mut()
    {
        done.edited = Some(AutoPlace { beat: beat_of(at.tick), part: at.part });
    }
    out
}
