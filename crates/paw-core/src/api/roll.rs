//! `paw.api`: the piano roll in the kernel. The view state of each of
//! its windows (`crate::view_state::RollWindow`), which
//! `paw.views.pianoroll` reads and writes through `paw.view_state`, and
//! the pitch map of each window (`crate::rows::pitch`), which
//! `paw.roll_window` and the motions of the roll read.

use std::rc::Rc;

use schemars::JsonSchema;
use serde::Serialize;

use crate::keymap::{Done, Mode, Native, RollMotion};
use crate::rows::pitch::{PitchInputs, PitchMap, PitchRead};
use crate::session::notes::NoteRange;
use crate::session::{ContextAsk, RollContext};
use crate::view_state::{RollWindow, WindowId, beat_of};

use super::Shared;
use super::LuaResult;
use super::typed::{Data, Many};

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

functions! {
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
