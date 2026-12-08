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
use serde::Serialize;
use serde_json::Value;

use crate::keymap::{Action, Aimed, Binding, Change, Done, Level, Mode, Native, Operator, Repeat, RollMotion, RollNative, RollTarget, Said, Target, Typing};
use crate::rows::pitch::{PitchInputs, PitchMap, PitchRead};
use crate::session::notes::NoteRange;
use crate::model::Note;
use crate::session::{Chosen, ChosenNotes, ContextAsk, Edited, Held, NoteRegion, NoteSpot, RollClip, RollContext, RollPasteSpot};
use crate::view_state::{AutoName, AutoPlace, Look, RollCursor, RollWindow, WindowId, beat_of, tick_of};

use super::Shared;
use super::{LuaResult, to_lua};
use super::arrange::{NoticeOut, said};
use super::keymap::Operation;
use super::typed::{Data, Many, Raw};

/// The pitch map of the window `window` of the roll in the seat whose turn
/// it is, built again when its inputs changed since the last read.
fn read(sh: &Shared, window: WindowId) -> PitchRead {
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

/// Run the motion of the roll `motion` `count` times in the window of the
/// roll that `native` describes. A new pitch sounds on the part of the
/// clip under the cursor, and Lua moves the other windows on the clip at
/// the end of the turn. Gives false when the kernel cannot run it:
/// `native` is no roll, visual mode is on, no clip is open, or Lua walks
/// the note grid.
pub(crate) fn run(sh: &Shared, motion: RollMotion, count: Option<u32>, native: &Native) -> bool {
    let Some(roll) = native.roll.as_ref() else { return false };
    if sh.view_state.borrow().mode() != Mode::Normal {
        return false;
    }
    let map: Rc<PitchMap> = read(sh, native.window).map;
    let Some(moved) = motion.run(count, sh.view_state.borrow().roll(native.window), &map, roll) else { return false };
    if let Some(pitch) = moved.sounds {
        let origin = map.clips.first().map_or(0.0, |clip| clip.start);
        let beat = beat_of(moved.cursor.tick) - origin;
        if let Some(clip) = map.target(beat) {
            audition(sh, clip.part, pitch, roll.velocity);
        }
    }
    let seat = {
        let mut states = sh.view_state.borrow_mut();
        states.set_roll_cursor(native.window, moved.cursor);
        states.seat()
    };
    sh.keymap.borrow_mut().seats.done(seat, Done { moved: true, ..Done::default() });
    super::ask_redraw(sh);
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

/// Copy the notes of `region` of the clips of `map` for `y`, or take them
/// out for `d` in one undo step that the description of `operator` names.
fn take_notes(sh: &Shared, builtin: Operator, operator: &Binding, map: &PitchMap, region: NoteRegion) -> anyhow::Result<Value> {
    let clips: Vec<RollClip> = map.clips.iter().map(|clip| RollClip { clip: clip.id, offset: clip.offset, shift: i32::try_from(clip.shift).unwrap_or(0), refusal: None }).collect();
    let mut session = sh.session.borrow_mut();
    if builtin != Operator::Delete {
        return session.roll_yank(&clips, region, None);
    }
    session.doc.undo_label(None);
    session.doc.undo_label(operator.desc.clone());
    match session.roll_delete(&clips, region, None)? {
        Edited::Done(value) => Ok(value),
        Edited::Refused(refusal) => Err(anyhow::anyhow!(refusal)),
    }
}

/// Run the built-in operator `operator` (`d` or `y`) on the notes that
/// `target` gives after the keys of `typing` and the last key `key`, in
/// the window of the roll that `native` describes, as the operators of
/// runtime/lua/paw/defaults/keys.lua do: the notes go to the register, and
/// a delete is one undo step and the change that `.` does again. Lua
/// takes the key when the kernel cannot find the region, and for a delete
/// that a clip refuses, because Lua gives the words of the refusal.
pub(crate) fn operate(sh: &Shared, native: &Native, operator: &Binding, target: &Target, typing: &Typing, key: &str) -> Operation {
    let Some(roll_native) = native.roll.as_ref() else { return Operation::Key };
    let Some(builtin) = operator.operator().filter(|builtin| builtin.edits_notes()) else { return Operation::Key };
    let target = match target {
        Target::Rows => RollTarget::Rows,
        Target::Motion(Action::Roll(motion), binding) if !binding.inclusive => RollTarget::Motion { motion: *motion, linewise: binding.linewise },
        _ => return Operation::Key,
    };
    if sh.view_state.borrow().mode() != Mode::Normal {
        return Operation::Key;
    }
    let map: Rc<PitchMap> = read(sh, native.window).map;
    let roll = sh.view_state.borrow().roll(native.window).clone();
    if builtin == Operator::Delete && refuses_edits(sh, &roll, &map, roll_native) {
        return Operation::Key;
    }
    let aim = match crate::keymap::aim(target, typing.times(), &roll, &map, roll_native) {
        Aimed::Lua => return Operation::Key,
        Aimed::Nothing(cursor) => {
            sh.view_state.borrow_mut().set_roll_cursor(native.window, cursor);
            return Operation::Nothing;
        }
        Aimed::At(aim) => aim,
    };
    let Some(active) = map.clips.first() else { return Operation::Key };
    let cursor = aim.cursor.unwrap_or(RollCursor { pitch: roll.pitch, tick: roll.tick, want: roll.want });
    let seat = {
        let mut states = sh.view_state.borrow_mut();
        states.set_roll_cursor(native.window, cursor);
        let origin = beat_of(tick_of(active.start));
        let (c0, c1) = (aim.region.c0, aim.region.c1);
        let marks = states.marks_mut();
        marks.set(None, AutoName::ChangeStart, AutoPlace { beat: origin + c0, part: Some(active.part) });
        marks.set(None, AutoName::ChangeEnd, AutoPlace { beat: origin + c1, part: Some(active.part) });
        states.seat()
    };
    let taken = take_notes(sh, builtin, operator, &map, aim.region);
    let value = match taken {
        Ok(value) => value,
        Err(err) => return Operation::Done(said(format!("{err:#}"), Level::Warn)),
    };
    let notes = value.get("notes").and_then(Value::as_array).map_or(0, Vec::len);
    let message = (builtin == Operator::Yank).then(|| crate::session::taken(builtin.verb(), &value)).flatten();
    let mut keymap = sh.keymap.borrow_mut();
    let registers = keymap.seats.registers(seat);
    registers.set(value, typing.register.as_deref(), builtin == Operator::Yank);
    let edited = builtin == Operator::Delete && notes > 0;
    if edited && operator.joins.repeats == Repeat::Atom {
        registers.set_change(Change::Keys { keys: typing.keys_typed(key) });
    }
    Operation::Done(Done {
        edited_cell: edited.then(|| (f64::from(u8::try_from(cursor.pitch).unwrap_or_default()), beat_of(cursor.tick - tick_of(active.start)))),
        message: message.map(|text| Said { text, level: Level::Info }),
        moved: aim.cursor.is_some(),
        ..Done::default()
    })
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
    /// notes. A note belongs to the region it starts in.
    fn roll_notes(_, sh, clip: Data<RollClip>, region: Data<NoteRegion>, only: Option<Data<Vec<ChosenNotes>>>) -> Many<(Vec<Note>, Vec<usize>)> {
        let shown = sh.session.borrow().roll_notes(&clip.0, region.0, chosen(only).as_ref()).lua()?;
        Ok(Many(shown.into_iter().map(|shown| (shown.note, shown.place + 1)).unzip()))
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
    /// which closed.
    fn roll_window_forget(_, sh, window: WindowId) -> () {
        sh.view_state.borrow_mut().forget_roll(window);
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
