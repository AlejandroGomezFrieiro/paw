//! `paw.api`: the piano roll in the kernel. The view state of each of
//! its windows (`crate::view_state::RollWindow`), which
//! `paw.views.pianoroll` reads and writes through `paw.view_state`, and
//! the pitch map of each window (`crate::rows::pitch`), which
//! `paw.roll_window` and the motions of the roll read, and the cut and the
//! paste of notes (`crate::session::roll_notes`), which `paw.edit.roll`
//! calls.

use std::rc::Rc;

use mlua::{Lua, LuaSerdeExt};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::closing::Closing;
use crate::keymap::{Action, Aimed, Binding, Change, Done, Edit, Level, Mode, Native, NoteGrid, Object, Operator, Region, RegionKind, Repeat, RollMotion, RollNative, RollStep, RollTarget, Said, Target, Typing};
use crate::rows::pitch::{PitchInputs, PitchMap, PitchRead};
use crate::session::notes::{NoteRange, NoteStep};
use crate::model::Note;
use crate::session::{Chosen, ChosenNotes, ContextAsk, Edited, Held, Lines, NoteAt, NoteRegion, NoteShape, NoteSpot, NoteValue, RollClip, RollContext, RollPasteSpot, VoiceNote, inside_each};
use crate::view_state::{AutoName, AutoPlace, Look, RollCursor, RollWindow, WindowId, beat_of, tick_of};

use super::Shared;
use super::{LuaResult, to_lua};
use super::arrange::{NoticeOut, said};
use super::keymap::{Operate, Operation};
use super::typed::{Data, Many, Raw};

/// The pitch map of the window `window` of the roll in the seat whose turn
/// it is, built again when its inputs changed since the last read.
pub(super) fn read(sh: &Shared, window: WindowId) -> PitchRead {
    let states = sh.view_state.borrow();
    let session = sh.session.borrow();
    let played = |id, ink| {
        let played = session.clip_played(id, &NoteRange::default(), ink);
        played.map(|played| played.notes.iter().map(|note| note.pitch).collect()).unwrap_or_default()
    };
    let inputs = PitchInputs { project: &session.doc.project, roll: states.roll(window), levels: states.scope(window), played: &played };
    let read = sh.rows.borrow_mut().pitch.read(states.seat(), window, &inputs);
    sh.calls.read_rows();
    if read.built {
        sh.calls.built_rows();
    }
    read
}

/// How long a pitch that a motion of the roll reaches sounds.
const AUDITION_MS: f64 = 180.0;

/// The stretch of a window of the roll that its scope cuts, in beats from
/// the start of the active clip (`paw.roll_clips.span`).
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[schemars(rename = "RollSpan")]
pub(crate) struct RollSpan {
    pub from: f64,
    pub to: f64,
}

/// A move of the cursor of a window of the roll that a command of Lua
/// asks for (`paw.api.roll_move`): what the key of a motion gives the
/// kernel at the end of a turn, and the stretch that a scope cuts.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[schemars(rename = "RollMove")]
pub(crate) struct MoveAsk {
    pub step: RollStep,
    /// The note grid of the window, or none when it is of seconds or frames.
    #[serde(default)]
    pub grid: Option<NoteGrid>,
    /// The stretch that the cursor can reach when the scope of the window
    /// cuts the clips edited, else none.
    #[serde(default)]
    pub span: Option<RollSpan>,
    /// The velocity of a new pitch that sounds, or none for no sound.
    #[serde(default)]
    pub velocity: Option<f64>,
}

/// Move the cursor of the window `window` of the roll as `ask` says: the
/// one rule of [`RollStep::run`] for a key of the kernel and for a command
/// of Lua. A new pitch sounds on the part of the clip under the cursor
/// when `ask` gives a velocity. Gives false when the kernel cannot move
/// it: no clip is open, or the move goes over lines of a grid that only
/// Lua walks.
fn move_cursor(sh: &Shared, window: WindowId, ask: &MoveAsk) -> bool {
    let map: Rc<PitchMap> = read(sh, window).map;
    let span = ask.span.map(|span| (span.from, span.to));
    let Some(bounds) = crate::keymap::roll_bounds(&map, span) else { return false };
    let Some(moved) = ask.step.run(sh.view_state.borrow().roll(window), &map, ask.grid.as_ref(), bounds) else { return false };
    if let (Some(pitch), Some(velocity)) = (moved.sounds, ask.velocity) {
        let origin = map.clips.first().map_or(0.0, |clip| clip.start);
        let beat = beat_of(moved.cursor.tick) - origin;
        if let Some(clip) = map.target(beat) {
            audition(sh, clip.part, pitch, velocity);
        }
    }
    sh.view_state.borrow_mut().set_roll_cursor(window, moved.cursor);
    true
}

/// Run the motion of the roll `motion` `count` times in the window of the
/// roll that `native` describes ([`move_cursor`]). Lua moves the other
/// windows on the clip at the end of the turn. Gives false when the kernel
/// cannot run it: `native` is no roll, visual mode is on, no clip is open,
/// or Lua walks the note grid.
pub(crate) fn run(sh: &Shared, motion: RollMotion, count: Option<u32>, native: &Native) -> bool {
    let Some(roll) = native.roll.as_ref() else { return false };
    if sh.view_state.borrow().mode() != Mode::Normal {
        return false;
    }
    let ask = MoveAsk { step: motion.step(count), grid: roll.grid.clone(), span: None, velocity: Some(roll.velocity) };
    if !move_cursor(sh, native.window, &ask) {
        return false;
    }
    let seat = sh.view_state.borrow().seat();
    sh.keymap.borrow_mut().seats.done(seat, Done { moved: true, ..Done::default() });
    super::ask_redraw(sh, super::Redraw::Move);
    true
}

/// True when Lua must say why a clip edited in the window refuses a
/// delete: an extension gives the refusals, the window shows what plays,
/// or a clip plays a derived take.
/// `paw.roll_clips` gives the words of the refusal.
fn refuses_edits(sh: &Shared, roll: &RollWindow, map: &PitchMap, native: &RollNative) -> bool {
    let project = &sh.session.borrow().doc.project;
    let derived = |id| project.clip(id).is_some_and(|clip| crate::model::provenance::playing(clip).is_some());
    native.custom_refusal || roll.look == Some(Look::Played) || map.clips.iter().any(|clip| derived(clip.id))
}

/// The clips of `map` as the rules of the cut and the paste take them.
/// The kernel gives a clip that refuses an edit to Lua first
/// ([`refuses_edits`]), so no clip has a refusal here. `grid` is the note
/// grid of the window.
fn edited(map: &PitchMap, grid: Option<&NoteGrid>) -> Vec<RollClip> {
    let swung = grid.filter(|grid| grid.swing != 0);
    let clip = |clip: &crate::rows::pitch::EditedClip| RollClip {
        clip: clip.id,
        offset: clip.offset,
        shift: i32::try_from(clip.shift).unwrap_or(0),
        refusal: None,
        swung: swung.cloned(),
    };
    map.clips.iter().map(clip).collect()
}

/// Where an operator of the roll acts: the region, the notes of a
/// selection of notes in it (`only`), the count of members of that set,
/// and where the cursor goes first (none when it stays).
struct Aim {
    region: NoteRegion,
    only: Option<Chosen>,
    members: usize,
    cursor: Option<RollCursor>,
}

/// What an operator finds after its keys.
enum Found {
    Lua,
    Nothing(Option<RollCursor>),
    At(Aim),
}

impl From<Aimed> for Found {
    fn from(aimed: Aimed) -> Self {
        match aimed {
            Aimed::Lua => Self::Lua,
            Aimed::Nothing(cursor) => Self::Nothing(Some(cursor)),
            Aimed::At(aim) => Self::At(Aim { region: aim.region, only: None, members: 1, cursor: aim.cursor }),
        }
    }
}

/// What the note object `in` (`an` with `around`) names `count` times at
/// the cursor of `roll`: the cursor goes to where it starts, on its pitch.
fn note_object(sh: &Shared, map: &PitchMap, roll: &RollWindow, count: Option<u32>, around: bool) -> anyhow::Result<Found> {
    let Some(active) = map.clips.first() else { return Ok(Found::Lua) };
    let origin = tick_of(active.start);
    let beat = beat_of(roll.tick - origin);
    let object = sh.session.borrow().note_object(&edited(map, None), roll.pitch, beat, count.unwrap_or(1), around)?;
    let Some(object) = object else { return Ok(Found::Nothing(None)) };
    let cursor = crate::keymap::roll_cursor_at(map, roll.pitch, object.region.c0);
    Ok(Found::At(Aim { region: object.region, only: object.only, members: object.members, cursor }))
}

/// What an operator of the roll does: `builtin` with the undo step
/// `label`, the register that `"` named, and the keys that `.` types again
/// when the change `repeats`.
struct Take<'a> {
    builtin: Operator,
    label: Option<String>,
    repeats: bool,
    register: Option<&'a str>,
    keys: Vec<String>,
    /// The note grid of the window.
    grid: Option<&'a NoteGrid>,
}

/// The name of the undo step of `binding` on a set of `members`: with two
/// or more, their count (`Delete 2 notes`).
fn step_label(binding: &Binding, members: usize) -> Option<String> {
    let desc = binding.desc.clone()?;
    Some(if members < 2 { desc } else { format!("{desc} {members} notes") })
}

/// Copy the notes of `aim` in the clips of `map` for `y`, or take them out
/// for `d` in one undo step that `label` names.
fn take_notes(sh: &Shared, take: &Take, map: &PitchMap, aim: &Aim) -> anyhow::Result<Value> {
    let clips = edited(map, take.grid);
    let mut session = sh.session.borrow_mut();
    if take.builtin != Operator::Delete {
        return session.roll_yank(&clips, aim.region, aim.only.as_ref());
    }
    session.doc.undo_label(None);
    session.doc.undo_describe(take.label.clone());
    match session.roll_delete(&clips, aim.region, aim.only.as_ref())? {
        Edited::Done(value) => Ok(value),
        Edited::Refused(refusal) => Err(anyhow::anyhow!(refusal)),
    }
}

/// The region and the cursor of an operator of the roll: what `target`
/// gives after the keys of `typing`.
fn aim_of(sh: &Shared, target: &Target, typing: &Typing, roll: &RollWindow, map: &PitchMap, native: &RollNative) -> anyhow::Result<Found> {
    let target = match target {
        Target::Rows => RollTarget::Rows,
        Target::Motion(Action::Roll(motion), binding) if !binding.inclusive => RollTarget::Motion { motion: *motion, linewise: binding.linewise },
        Target::Object(Object::Note { around }, _) => return note_object(sh, map, roll, typing.times(), *around),
        _ => return Ok(Found::Lua),
    };
    Ok(crate::keymap::aim(target, typing.times(), roll, map, native).into())
}

/// Run the built-in operator `operator` (`d` or `y`) on the notes that
/// `target` gives after the keys of `typing` and the last key `key`, in
/// the window of the roll that `native` describes, as the operators of
/// runtime/lua/paw/defaults/keys.tl do: the notes go to the register, and
/// a delete is one undo step and the change that `.` does again. Lua
/// takes the key when the kernel cannot find the region, and for a delete
/// that a clip refuses, because Lua gives the words of the refusal.
pub(crate) fn operate(sh: &Shared, native: &Native, operator: &Binding, target: &Target, typing: &Typing, key: &str) -> Operation {
    let Some(roll_native) = native.roll.as_ref() else { return Operation::Key };
    if sh.view_state.borrow().mode() != Mode::Normal {
        return Operation::Key;
    }
    let Some(builtin) = operator.operator().filter(|builtin| builtin.edits_notes()) else {
        return operate_in_lua(sh, native, operator, target, typing, key);
    };
    let map: Rc<PitchMap> = read(sh, native.window).map;
    let roll = sh.view_state.borrow().roll(native.window).clone();
    if builtin == Operator::Delete && refuses_edits(sh, &roll, &map, roll_native) {
        return Operation::Key;
    }
    let aim = match aim_of(sh, target, typing, &roll, &map, roll_native) {
        Ok(Found::Lua) => return Operation::Key,
        Ok(Found::Nothing(cursor)) => {
            if let Some(cursor) = cursor {
                sh.view_state.borrow_mut().set_roll_cursor(native.window, cursor);
            }
            return Operation::Nothing;
        }
        Ok(Found::At(aim)) => aim,
        Err(err) => return Operation::Done(said(format!("{err:#}"), Level::Warn)),
    };
    let take = Take {
        builtin,
        label: step_label(operator, aim.members),
        repeats: operator.joins.repeats == Repeat::Atom,
        register: typing.register.as_deref(),
        keys: typing.keys_typed(key),
        grid: roll_native.grid.as_ref(),
    };
    Operation::Done(act(sh, native.window, &take, &map, &roll, &aim))
}

/// An operator of Lua, or `c`, in the roll: it runs one time in Lua
/// (`paw.keymap.operate`) with the region that [`crate::keymap::aim`]
/// gives a built-in operator, and Lua puts the cursor where the region
/// starts. Lua takes the key when the kernel cannot find the region, and
/// for a text object, whose notes a region does not name.
fn operate_in_lua(sh: &Shared, native: &Native, operator: &Binding, target: &Target, typing: &Typing, key: &str) -> Operation {
    let Some(roll_native) = native.roll.as_ref() else { return Operation::Key };
    let target = match target {
        Target::Rows => RollTarget::Rows,
        Target::Motion(Action::Roll(motion), binding) if !binding.inclusive => RollTarget::Motion { motion: *motion, linewise: binding.linewise },
        _ => return Operation::Key,
    };
    let motion_count = if target == RollTarget::Rows { Some(typing.count.unwrap_or(1)) } else { typing.count };
    let map: Rc<PitchMap> = read(sh, native.window).map;
    let roll = sh.view_state.borrow().roll(native.window).clone();
    let aim = match crate::keymap::aim(target, typing.times(), &roll, &map, roll_native) {
        Aimed::Lua => return Operation::Key,
        Aimed::Nothing(cursor) => {
            sh.view_state.borrow_mut().set_roll_cursor(native.window, cursor);
            return Operation::Nothing;
        }
        Aimed::At(aim) => aim,
    };
    let Some(region) = operator_region(aim.region) else { return Operation::Key };
    Operation::Lua(Operate {
        operator: operator.id,
        count: typing.operator.as_ref().and_then(|waiting| waiting.count),
        motion_count,
        register: typing.register.clone(),
        keys: typing.keys_typed(key),
        region,
    })
}

/// The region of notes `region` as an operator of Lua takes it: rows are
/// pitches. None for a block, which [`crate::keymap::aim`] does not give.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the pitch is a whole number from 0 to 127 here")]
fn operator_region(region: NoteRegion) -> Option<Region> {
    let kind = match region.kind {
        NoteShape::Char => RegionKind::Char,
        NoteShape::Line => RegionKind::Line,
        NoteShape::Block => return None,
    };
    let pitch = |at: Option<f64>| at.filter(|at| (0.0..=127.0).contains(at)).map(|at| at as u32);
    Some(Region { kind, r0: pitch(region.r0)?, r1: pitch(region.r1)?, c0: region.c0, c1: region.c1 })
}

/// Run `take` on the notes of `aim` in the window `window` whose state is
/// `roll`: the cursor and the marks `[` `]` first, then the notes, the
/// register and the change of `.`.
fn act(sh: &Shared, window: WindowId, take: &Take, map: &PitchMap, roll: &RollWindow, aim: &Aim) -> Done {
    let Some(active) = map.clips.first() else { return Done::default() };
    let cursor = aim.cursor.unwrap_or(RollCursor { pitch: roll.pitch, tick: roll.tick, want: roll.want });
    let seat = {
        let mut states = sh.view_state.borrow_mut();
        states.set_roll_cursor(window, cursor);
        let origin = beat_of(tick_of(active.start));
        let marks = states.marks_mut();
        marks.set(None, AutoName::ChangeStart, AutoPlace { beat: origin + aim.region.c0, part: Some(active.part) });
        marks.set(None, AutoName::ChangeEnd, AutoPlace { beat: origin + aim.region.c1, part: Some(active.part) });
        states.seat()
    };
    let value = match take_notes(sh, take, map, aim) {
        Ok(value) => value,
        Err(err) => return said(format!("{err:#}"), Level::Warn),
    };
    let notes = value.get("notes").and_then(Value::as_array).map_or(0, Vec::len);
    let yank = take.builtin == Operator::Yank;
    let message = yank.then(|| crate::session::taken(take.builtin.verb(), &value)).flatten();
    let mut keymap = sh.keymap.borrow_mut();
    let registers = keymap.seats.registers(seat);
    registers.set(value, take.register, yank);
    let edits = !yank && notes > 0;
    if edits && take.repeats {
        registers.set_change(Change::Keys { keys: take.keys.clone() });
    }
    Done {
        edited_cell: edits.then(|| cell_of(cursor, active.start)),
        message: message.map(|text| Said { text, level: Level::Info }),
        moved: aim.cursor.is_some(),
        ..Done::default()
    }
}

/// The place of `cursor` in the change list of a view whose grid gives
/// cells: its pitch and its beat from `start`, the start of the active
/// clip.
fn cell_of(cursor: RollCursor, start: f64) -> (f64, f64) {
    (f64::from(u8::try_from(cursor.pitch).unwrap_or_default()), beat_of(cursor.tick - tick_of(start)))
}

/// Run the built-in edit `edit` of `binding` (`x`, `p`, `P`) after the
/// keys of `typing` and the last key `key`, in the window of the roll
/// that `native` describes: what it leaves to Lua. None when Lua takes
/// the key: visual mode, no clip is open, a clip refuses the edit, or `x`
/// with a set open (the pointer chose controller moves or notes).
pub(crate) fn edit(sh: &Shared, native: &Native, edit: Edit, binding: &Binding, typing: &Typing, key: &str) -> Option<Vec<Done>> {
    let roll_native = native.roll.as_ref()?;
    if sh.view_state.borrow().mode() != Mode::Normal {
        return None;
    }
    let map: Rc<PitchMap> = read(sh, native.window).map;
    map.clips.first()?;
    let roll = sh.view_state.borrow().roll(native.window).clone();
    if refuses_edits(sh, &roll, &map, roll_native) {
        return None;
    }
    let keys = typing.keys_typed(key);
    match edit {
        Edit::DeleteNote => delete_note(sh, native, binding, typing, keys, &map, &roll),
        Edit::Paste | Edit::PasteBefore => Some(paste(sh, native.window, roll_native, edit == Edit::PasteBefore, binding, typing, keys, &map, &roll)),
        Edit::NotePitch { by } => Some(note_value(sh, native.window, roll_native, NoteValue::Pitch(by), binding, typing, keys, &map, &roll)),
        Edit::NoteVelocity { by } => Some(note_value(sh, native.window, roll_native, NoteValue::Velocity(by), binding, typing, keys, &map, &roll)),
        Edit::DeleteClip | Edit::History { .. } | Edit::Text(_) => None,
    }
}

/// `+`, `-`, `]` and `[` of the roll: the note under the cursor `change`
/// times the count, and after a change of its pitch the cursor goes with
/// it and the new pitch sounds (`view:change` and `view:move_pitch`).
/// A change of a note is the change that `.` does again. Nothing with no
/// note under the cursor.
#[expect(clippy::too_many_arguments, reason = "the parts of one key of the roll")]
fn note_value(sh: &Shared, window: WindowId, native: &RollNative, change: NoteValue, binding: &Binding, typing: &Typing, keys: Vec<String>, map: &PitchMap, roll: &RollWindow) -> Vec<Done> {
    let Some(active) = map.clips.first() else { return Vec::new() };
    let times = i32::try_from(typing.count.unwrap_or(1)).unwrap_or(i32::MAX);
    let change = match change {
        NoteValue::Pitch(by) => NoteValue::Pitch(by.saturating_mul(times)),
        NoteValue::Velocity(by) => NoteValue::Velocity(by.saturating_mul(times)),
    };
    let beat = beat_of(roll.tick - tick_of(active.start));
    let changed = sh.session.borrow_mut().roll_note_value(&edited(map, None), roll.pitch, beat, change);
    match changed {
        Ok(true) => {}
        Ok(false) => return Vec::new(),
        Err(err) => return vec![said(format!("{err:#}"), Level::Warn)],
    }
    if binding.joins.repeats == Repeat::Atom {
        let seat = sh.view_state.borrow().seat();
        sh.keymap.borrow_mut().seats.registers(seat).set_change(Change::Keys { keys });
    }
    let mut done = Done { edited_cell: Some(cell_of(RollCursor { pitch: roll.pitch, tick: roll.tick, want: roll.want }, active.start)), ..Done::default() };
    if let NoteValue::Pitch(by) = change
        && let Some(moved) = crate::keymap::pitch_moved(roll, map, i64::from(by))
    {
        let at = beat_of(moved.cursor.tick - tick_of(active.start));
        if let (Some(pitch), Some(clip)) = (moved.sounds, map.target(at)) {
            audition(sh, clip.part, pitch, native.velocity);
        }
        sh.view_state.borrow_mut().set_roll_cursor(window, moved.cursor);
        done.moved = true;
    }
    vec![done]
}

/// `x`: the operator of the key `d` on the note under the cursor and the
/// next notes of its voice, as many as the count (`3x` is `3din`). The
/// change that `.` does again is `x`. None while a set is open: Lua takes
/// the moves or the notes that the pointer chose.
fn delete_note(sh: &Shared, native: &Native, binding: &Binding, typing: &Typing, keys: Vec<String>, map: &PitchMap, roll: &RollWindow) -> Option<Vec<Done>> {
    if sh.view_state.borrow().selections().is_some_and(|sets| sets.open_set().is_some()) {
        return None;
    }
    let found = note_object(sh, map, roll, typing.count, false);
    let aim = match found {
        Ok(Found::At(aim)) => aim,
        Ok(Found::Lua) => return None,
        Ok(Found::Nothing(_)) => return Some(Vec::new()),
        Err(err) => return Some(vec![said(format!("{err:#}"), Level::Warn)]),
    };
    let take = Take {
        builtin: Operator::Delete,
        label: binding.desc.clone(),
        repeats: binding.joins.repeats == Repeat::Atom,
        register: typing.register.as_deref(),
        keys,
        grid: native.roll.as_ref().and_then(|roll| roll.grid.as_ref()),
    };
    Some(vec![act(sh, native.window, &take, map, roll, &aim)])
}

/// `p` and `P` in the roll: the paste of the register that `"` named, as
/// many times as the count, after the note under the cursor, at the
/// cursor, or on from the last paste (`paw.api.roll_paste`). One undo
/// step that the description of `binding` names, and the change that `.`
/// does again.
#[expect(clippy::too_many_arguments, reason = "the parts of one key of the roll")]
fn paste(sh: &Shared, window: WindowId, native: &RollNative, before: bool, binding: &Binding, typing: &Typing, keys: Vec<String>, map: &PitchMap, roll: &RollWindow) -> Vec<Done> {
    let Some(active) = map.clips.first() else { return Vec::new() };
    let seat = sh.view_state.borrow().seat();
    let (held, last) = {
        let mut keymap = sh.keymap.borrow_mut();
        let last = keymap.seats.last_paste(seat);
        (Held::of(keymap.seats.registers(seat).get(typing.register.as_deref())), last)
    };
    let pitch = i32::try_from(roll.pitch).unwrap_or_default();
    let spot = RollPasteSpot { clips: edited(map, native.grid.as_ref()), beat: beat_of(roll.tick - tick_of(active.start)), pitch, step: native.step };
    let pasted = held.and_then(|held| {
        let mut session = sh.session.borrow_mut();
        session.doc.undo_label(None);
        session.doc.undo_describe(binding.desc.clone());
        session.roll_paste(&held, before, typing.count.unwrap_or(1), &spot, last)
    });
    let pasted = match pasted {
        Ok(Edited::Done(pasted)) => pasted,
        Ok(Edited::Refused(refusal)) => return vec![said(refusal, Level::Warn)],
        Err(err) => return vec![said(format!("{err:#}"), Level::Warn)],
    };
    let mut out: Vec<Done> = pasted.said.into_iter().map(|notice| said(notice.text, if notice.warn { Level::Warn } else { Level::Info })).collect();
    let Some(beat) = pasted.beat else { return out };
    let grown = read(sh, window).map;
    let cursor = crate::keymap::roll_cursor_at(&grown, roll.pitch, beat);
    if let Some(cursor) = cursor {
        sh.view_state.borrow_mut().set_roll_cursor(window, cursor);
    }
    let mut keymap = sh.keymap.borrow_mut();
    keymap.seats.pasted(seat, pasted.last);
    if binding.joins.repeats == Repeat::Atom {
        keymap.seats.registers(seat).set_change(Change::Keys { keys });
    }
    if let (Some(done), Some(cursor)) = (out.last_mut(), cursor) {
        done.edited_cell = Some(cell_of(cursor, active.start));
        done.moved = true;
    }
    out
}

/// Sound `pitch` on the part `part` for [`AUDITION_MS`], and keep the
/// frames of what moves going, as `Part:note_on` does: a meter shows it.
fn audition(sh: &Shared, part: crate::model::Id, pitch: i64, velocity: f64) {
    let (Ok(pitch), Ok(velocity)) = (u8::try_from(pitch), super::midi::live_velocity(Some(velocity))) else { return };
    super::bars::poke(sh, None);
    if sh.session.borrow_mut().live_note(part, pitch, velocity, paw_types::Attr::NONE).is_ok() {
        super::start_timer(sh, AUDITION_MS, super::Fire::NoteOff { part, pitch });
    }
}

/// A pitch map as Lua reads it, with its serial.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "PitchMapRead")]
pub(crate) struct PitchMapRead {
    /// Another serial is another map.
    serial: u64,
    map: PitchMap,
}

/// What a paste of notes did: the beat where the pasted stretch ends (nil
/// when nothing was pasted), the count of notes pasted and what it says;
/// or `refused`, why a clip refused it.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "RollPut")]
struct PutOut {
    #[serde(skip_serializing_if = "Option::is_none")]
    finish: Option<f64>,
    pasted: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    said: Option<NoticeOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<String>,
}

/// What `p` or `P` in the roll did: its messages in order and the beat
/// that the cursor goes to; or `refused`, why a clip refused it.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "RollPasted")]
struct PastedOut {
    said: Vec<NoticeOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    beat: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    refused: Option<String>,
}

/// A register value that Lua gives, as a paste of notes reads it.
fn held(lua: &Lua, value: Raw) -> mlua::Result<Held> {
    let value: Option<Value> = lua.from_value(value.0)?;
    Held::of(value.as_ref()).lua()
}

/// The chosen notes that Lua gives, if any.
fn chosen(list: Option<Data<Vec<ChosenNotes>>>) -> Option<Chosen> {
    list.map(|list| Chosen::of(&list.0))
}

functions! {
    /// The notes of the clip `clip` that the region `region` of the roll
    /// holds, at the pitches that the roll shows, and the place of each
    /// among the notes of the clip (from 1). With `only`, only those
    /// notes. A note belongs to the region it starts in, and one that plays
    /// less than an eighth of a beat from its written place to the region
    /// that it is written in.
    fn roll_notes(_, sh, clip: Data<RollClip>, region: Data<NoteRegion>, only: Option<Data<Vec<ChosenNotes>>>) -> Many<(Vec<Note>, Vec<usize>)> {
        let shown = sh.session.borrow().roll_notes(&clip.0, region.0, chosen(only).as_ref()).lua()?;
        Ok(Many(shown.into_iter().map(|shown| (shown.note, shown.place + 1)).unzip()))
    }
    /// For each note of `notes`, whether it belongs to the region `region`,
    /// in the order of `notes`. A note has its id `id`, its pitch `pitch` and
    /// its start `start` in beats of its clip. With `only`, a note must also
    /// be one of those notes: of the clip `clip`, or, without it, of any
    /// clip. A note belongs to the region it starts in, and one that plays
    /// less than an eighth of a beat from its written place (its `meta` and
    /// `length` tell it) to the region that it is written in. `swung` is the
    /// note grid of the window when it swings (`RollClip`).
    fn roll_inside_each(_, sh, region: Data<NoteRegion>, notes: Data<Vec<NoteAt>>, clip: Option<crate::model::Id>, only: Option<Data<Vec<ChosenNotes>>>, swung: Option<Data<NoteGrid>>) -> Vec<bool> {
        let session = sh.session.borrow();
        let origin = clip.and_then(|clip| session.doc.project.clip(clip)).map_or(0.0, |clip| clip.start);
        let lines = Lines::new(&session.doc.kinds, swung.as_ref().map(|grid| &grid.0), origin);
        Ok(inside_each(lines, region.0, chosen(only).as_ref(), clip, &notes.0))
    }
    /// Where the beat `beat` of the first of the clips `clips` is for a
    /// command: where a note that starts there is written, when it plays less
    /// than an eighth of a beat from that place, else the beat.
    fn roll_stands(_, sh, clips: Data<Vec<RollClip>>, beat: f64) -> f64 {
        sh.session.borrow().roll_stands(&clips.0, beat).lua()
    }
    /// The notes of the region `region` of the clips `clips` as a register
    /// value: `{ kind = "notes", shape, top, length, notes }`. Each note
    /// keeps its own controller moves (`controls`, each from the note's
    /// start), and names its clip (`clip`) when there are several clips.
    /// With `only`, only those notes.
    /// @type function(clips: {types.RollClip}, region: types.NoteRegion, only?: {types.ChosenNotes}): types.Meta
    fn roll_yank(lua, sh, clips: Data<Vec<RollClip>>, region: Data<NoteRegion>, only: Option<Data<Vec<ChosenNotes>>>) -> Raw {
        let value = sh.session.borrow().roll_yank(&clips.0, region.0, chosen(only).as_ref()).lua()?;
        to_lua(lua, &value).map(Raw)
    }
    /// Take the notes of the region `region` out of the clips `clips`, and
    /// give them as a register value, as `roll_yank` does. Nothing changes
    /// when a clip that holds some of them refuses an edit: then it gives
    /// nil and the reason.
    /// @type function(clips: {types.RollClip}, region: types.NoteRegion, only?: {types.ChosenNotes}): types.Meta, string
    fn roll_delete(lua, sh, clips: Data<Vec<RollClip>>, region: Data<NoteRegion>, only: Option<Data<Vec<ChosenNotes>>>) -> Many<(Raw, Option<String>)> {
        match sh.session.borrow_mut().roll_delete(&clips.0, region.0, chosen(only).as_ref()).lua()? {
            Edited::Done(value) => Ok(Many((Raw(to_lua(lua, &value)?), None))),
            Edited::Refused(refusal) => Ok(Many((Raw(mlua::Value::Nil), Some(refusal)))),
        }
    }
    /// The line that the first note of the region `region` of the clips
    /// `clips` counts from (`note_stands`), and where that line is on the page,
    /// in beats of the first clip, or nil when the region has no note. With
    /// `only`, only those notes.
    /// @type function(clips: {types.RollClip}, region: types.NoteRegion, only?: {types.ChosenNotes}): number, number
    fn roll_first(_, sh, clips: Data<Vec<RollClip>>, region: Data<NoteRegion>, only: Option<Data<Vec<ChosenNotes>>>) -> Many<(Option<f64>, Option<f64>)> {
        Ok(Many(sh.session.borrow().roll_first(&clips.0, region.0, chosen(only).as_ref()).lua()?.unzip()))
    }
    /// Move the notes of the region `region` by `step.by` beats, on the page
    /// too, and make them `step.louder` louder. Gives how many notes there
    /// are. Nothing changes when a clip that holds some of them refuses an
    /// edit: then it gives nil and the reason.
    /// @type function(clips: {types.RollClip}, region: types.NoteRegion, step: types.NoteStep, only?: {types.ChosenNotes}): integer, string
    fn roll_step(_, sh, clips: Data<Vec<RollClip>>, region: Data<NoteRegion>, step: Data<NoteStep>, only: Option<Data<Vec<ChosenNotes>>>) -> Many<(Option<usize>, Option<String>)> {
        Ok(Many(match sh.session.borrow_mut().roll_step(&clips.0, region.0, step.0, chosen(only).as_ref()).lua()? {
            Edited::Done(count) => (Some(count), None),
            Edited::Refused(refusal) => (None, Some(refusal)),
        }))
    }
    /// Put the register value `value` into the clips `clips` at pitch
    /// `pitch` and beat `beat` of the first clip. Notes yanked from one of
    /// the clips go back into it, the others into the clip `into`. A clip
    /// grows in whole steps of `step` beats.
    /// @type function(clips: {types.RollClip}, value: types.Meta, pitch: integer, beat: number, into?: integer, step: number): types.RollPut
    fn roll_put(lua, sh, clips: Data<Vec<RollClip>>, value: Raw, pitch: i32, beat: f64, into: Option<crate::model::Id>, step: f64) -> PutOut {
        let held = held(lua, value)?;
        let put = sh.session.borrow_mut().roll_put(&clips.0, &held, NoteSpot { pitch, beat }, into, step).lua()?;
        Ok(match put {
            Edited::Done(put) => PutOut { finish: put.finish, pasted: put.pasted, said: Some(put.said.into()), refused: None },
            Edited::Refused(refusal) => PutOut { finish: None, pasted: 0, said: None, refused: Some(refusal) },
        })
    }
    /// Paste the register value `value` `count` times in the roll whose
    /// cursor and clips `spot` gives: after the note under the cursor, at
    /// the cursor with `before`, or after the last paste of the seat when
    /// nothing changed since (`p` and `P`).
    /// @type function(value: types.Meta, before: boolean, count: integer, spot: types.RollPasteSpot): types.RollPasted
    fn roll_paste(lua, sh, value: Raw, before: Option<bool>, count: Option<u32>, spot: Data<RollPasteSpot>) -> PastedOut {
        let held = held(lua, value)?;
        let seat = sh.view_state.borrow().seat();
        let last = sh.keymap.borrow().seats.last_paste(seat);
        let pasted = sh.session.borrow_mut().roll_paste(&held, before.unwrap_or(false), count.unwrap_or(1), &spot.0, last).lua()?;
        Ok(match pasted {
            Edited::Done(pasted) => {
                if pasted.last.is_some() {
                    sh.keymap.borrow_mut().seats.pasted(seat, pasted.last);
                }
                PastedOut { said: pasted.said.into_iter().map(NoticeOut::from).collect(), beat: pasted.beat, refused: None }
            }
            Edited::Refused(refusal) => PastedOut { said: Vec::new(), beat: None, refused: Some(refusal) },
        })
    }
    /// The voice of the note at place `of` (from 1) of `notes`, which are
    /// in the order that they start, lower pitches first in a chord: the
    /// places (from 1) of the notes of its line in the texture. The lowest
    /// of the notes that sound together is the bass, else the n-th from
    /// the top is voice n. A note that sounds alone is in the top voice
    /// and in the bass. Empty when `of` is no place of `notes`.
    fn note_voice(_, _sh, notes: Data<Vec<VoiceNote>>, of: usize) -> Vec<usize> {
        let voice = of.checked_sub(1).map(|of| crate::session::voice(&notes.0, of)).unwrap_or_default();
        Ok(voice.into_iter().map(|place| place + 1).collect())
    }
    /// Move the cursor of the window `window` of the piano roll by
    /// `ask.step`: rows of its pitch map, lines of its note grid,
    /// semitones or ticks, as the keys `j`, `k`, `h`, `l` and an octave
    /// move it.
    /// The cursor stays in the clips edited, or in `ask.span`, and goes back
    /// to the tick that the last move of time asked for. A new pitch sounds
    /// with `ask.velocity`. False when it cannot move: no clip is open, or
    /// the grid is of seconds or frames (`ask.grid` is nil).
    fn roll_move(_, sh, window: WindowId, ask: Data<MoveAsk>) -> bool {
        Ok(move_cursor(&sh, window, &ask.0))
    }
    /// The view state of the window `window` of the piano roll in the
    /// seat: `clip` (the active clip), `edited` (the clips edited with
    /// it), `pitch`, `tick` and `want` of the cursor, `scroll` (the beat
    /// at the left edge, from the start of the active clip), `top` (the
    /// pitch of the top row), `folds` (of the rows of pitch) and `look`.
    /// Window 0 is the roll while no window shows it.
    fn roll_window(_, sh, window: WindowId) -> RollWindow {
        Ok(sh.view_state.borrow().roll(window).clone())
    }
    /// Give the window `window` of the piano roll the view state `state`.
    /// It is no undo step. Gives `view_revision` before and after it.
    fn roll_window_set(_, sh, window: WindowId, state: Data<RollWindow>) -> Many<(u64, u64)> {
        let mut states = sh.view_state.borrow_mut();
        let before = states.view_revision();
        states.set_roll(window, state.0);
        Ok(Many((before, states.view_revision())))
    }
    /// Give the window `to` of the piano roll the view state of the window
    /// `from`: a split starts where its window is.
    fn roll_window_copy(_, sh, from: WindowId, to: WindowId) -> () {
        sh.view_state.borrow_mut().copy_roll(from, to);
        Ok(())
    }
    /// Forget the view state of the window `window` of the piano roll,
    /// which closed, and what the painter kept of it.
    fn roll_window_forget(_, sh, window: WindowId) -> () {
        let seat = sh.view_state.borrow().seat();
        sh.view_state.borrow_mut().forget_roll(window);
        sh.screen.roll.borrow_mut().forget_window(seat, window);
        sh.screen.kept_roll.borrow_mut().remove(&window);
        Ok(())
    }
    /// The rows of pitch of the window `window` of the piano roll in the
    /// seat, with its `serial`: `rows` from pitch 127 down (`{ pitch,
    /// count }`, a gap row of `count` hidden pitches from `pitch` down),
    /// `gaps`, `used` (the pitches with a note) and `clips` (the clips
    /// edited, the active clip first: `{ id, offset, length, shift }`).
    /// Nil when the serial is `known`: the map is the one that Lua has.
    fn pitch_map(_, sh, window: WindowId, known: Option<u64>) -> Option<PitchMapRead> {
        let read = read(&sh, window);
        Ok((known != Some(read.serial)).then(|| PitchMapRead { serial: read.serial, map: (*read.map).clone() }))
    }
    /// The context of a window of the piano roll that asks `ask`: the
    /// color of the active clip's part, the parts near the roll that have
    /// a MIDI clip (`{ id, name, color, drums, on }`, `on` when their
    /// notes show), and the notes of the other MIDI clips that sound
    /// behind the clips edited (`{ pitch, start, length, velocity, clip,
    /// part }`, in beats from the start of the active clip), with its
    /// `key`. A part's color is its own, else its group's, else the hue of
    /// its place from `ask.theme`. Nil when the key is `known`: the caller
    /// has the context. An error when the notes of a clip cannot be read.
    fn roll_context(_, sh, ask: Data<ContextAsk>, known: Option<u64>) -> Option<RollContext> =
        sh.session.borrow().roll_context(&ask.0, known).lua();
}
