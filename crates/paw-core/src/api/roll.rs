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

use crate::keymap::{Done, Mode, Native, RollMotion};
use crate::rows::pitch::{PitchInputs, PitchMap, PitchRead};
use crate::session::notes::NoteRange;
use crate::model::Note;
use crate::session::{Chosen, ChosenNotes, ContextAsk, Edited, Held, NoteRegion, NoteSpot, RollClip, RollContext, RollPasteSpot};
use crate::view_state::{RollWindow, WindowId, beat_of};

use super::Shared;
use super::{LuaResult, to_lua};
use super::arrange::NoticeOut;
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
