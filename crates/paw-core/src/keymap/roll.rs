//! The motions of the piano roll that the kernel runs for a key with no
//! call into Lua: `j` `k` over the rows of the pitch map, `h` `l` over
//! the lines of the note grid, and an octave down or up. Each does what
//! its command in runtime/lua/paw/defaults/keys.lua does
//! (`view:move_row`, `view:move_time`, `view:move_pitch` of the roll).
//! The region of the notes that an operator of the roll acts on, after its
//! own key again or one of these motions, is here too ([`aim`]): the
//! region and the cursor that `paw.keymap` gives an operator of Lua.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::rows::pitch::PitchMap;
use crate::session::{NoteRegion, NoteShape};

pub(crate) use grid::NoteGrid;
use crate::view_state::{RollCursor, RollWindow, beat_of, tick_of};

/// What the kernel needs of a window of the piano roll for its motions,
/// beside its pitch map: what only Lua knows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct RollNative {
    /// The note grid of the window, or none when the kernel cannot walk
    /// it (a grid of frames or of seconds): then `h` and `l` go to Lua.
    #[serde(default)]
    pub grid: Option<NoteGrid>,
    /// The velocity of a pitch that sounds (`paw.opt.velocity`).
    pub velocity: f64,
    /// The step of the note grid in beats (`view:grid_step`): a paste
    /// grows a clip by whole steps.
    pub step: f64,
    /// An extension gives the refusal of a clip (`paw.roll_clips.refusal`):
    /// the kernel gives each delete to Lua, which asks it.
    #[serde(default)]
    pub custom_refusal: bool,
}

/// A motion of the roll, by the line of its command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RollMotion {
    /// `roll.down`, `roll.up`: rows of the pitch map, a gap row one row.
    Rows { up: bool },
    /// `roll.left`, `roll.right`: lines of the note grid.
    Lines { later: bool },
    /// `roll.octave_down`, `roll.octave_up`: twelve semitones.
    Octave { up: bool },
}

impl RollMotion {
    pub(crate) fn plain(name: &str) -> Option<Self> {
        Some(match name {
            "roll.down" => Self::Rows { up: false },
            "roll.up" => Self::Rows { up: true },
            "roll.left" => Self::Lines { later: false },
            "roll.right" => Self::Lines { later: true },
            "roll.octave_down" => Self::Octave { up: false },
            "roll.octave_up" => Self::Octave { up: true },
            _ => return None,
        })
    }
}

/// Where a motion put the cursor of a window, and the pitch that sounds:
/// a move to a new pitch sounds it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct RollMoved {
    pub cursor: RollCursor,
    pub sounds: Option<i64>,
}

/// The ticks of the song that the cursor can reach: the stretch of the
/// clips edited. None with no clip open.
fn bounds(map: &PitchMap) -> Option<(i64, i64)> {
    let origin = tick_of(map.clips.first()?.start);
    let (lo, hi) = map.span()?;
    Some((origin + tick_of(lo), origin + tick_of(hi)))
}

/// The tick `count` lines of `grid` after `from` (before it when not
/// `later`). It stops at tick 0.
fn walk(grid: &NoteGrid, from: i64, later: bool, count: u32) -> i64 {
    let mut at = from;
    for _ in 0..count {
        let to = if later { grid.next(at) } else { grid.prev(at) };
        if to == at {
            break;
        }
        at = to;
    }
    at
}

impl RollMotion {
    /// Run the motion `count` times (once with no count) from the state
    /// `roll` of a window with the pitch map `map`. None when the kernel
    /// cannot run it: no clip is open, or Lua walks the grid.
    pub(crate) fn run(self, count: Option<u32>, roll: &RollWindow, map: &PitchMap, native: &RollNative) -> Option<RollMoved> {
        let (lo, hi) = bounds(map)?;
        let n = i64::from(count.unwrap_or(1));
        let pitch = match self {
            Self::Lines { later } => {
                let grid = native.grid.as_ref().filter(|grid| grid.is_valid())?;
                let at = walk(grid, roll.tick, later, count.unwrap_or(1));
                let cursor = RollCursor { pitch: roll.pitch, tick: at.clamp(lo, hi), want: at };
                return Some(RollMoved { cursor, sounds: None });
            }
            Self::Rows { up } if map.folded() => map.moved(roll.pitch, if up { -n } else { n }),
            Self::Rows { up } => roll.pitch + if up { n } else { -n },
            Self::Octave { up } => roll.pitch + if up { 12 * n } else { -12 * n },
        };
        Some(to_pitch(roll, (lo, hi), pitch))
    }
}

/// The cursor of `roll` on `pitch`, kept in the MIDI range, at the tick
/// that it wants, kept in the ticks `lo` to `hi` (`view:to_pitch` of the
/// roll). A new pitch sounds.
fn to_pitch(roll: &RollWindow, (lo, hi): (i64, i64), pitch: i64) -> RollMoved {
    let cursor = RollCursor { pitch: pitch.clamp(0, 127), tick: roll.want.clamp(lo, hi), want: roll.want };
    let sounds = (cursor.pitch != roll.pitch).then_some(cursor.pitch);
    RollMoved { cursor, sounds }
}

/// The cursor of `roll` `by` semitones higher, as `view:move_pitch` of
/// the roll moves it after a transpose of the note under it. None with no
/// clip open.
pub(crate) fn pitch_moved(roll: &RollWindow, map: &PitchMap, by: i64) -> Option<RollMoved> {
    Some(to_pitch(roll, bounds(map)?, roll.pitch.saturating_add(by)))
}

/// What gives the region of an operator of the roll.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RollTarget {
    /// The operator's own key again: whole pitches from the cursor down,
    /// as many as the count.
    Rows,
    /// A motion of the roll: from the cursor to where it moves. A
    /// `linewise` motion gives whole pitches.
    Motion { motion: RollMotion, linewise: bool },
}

/// Where an operator of the roll acts: the region of notes, in beats from
/// the start of the active clip, and where the cursor goes first (none
/// when it stays).
#[derive(Clone, Copy, Debug)]
pub(crate) struct RollAim {
    pub region: NoteRegion,
    pub cursor: Option<RollCursor>,
}

/// What an operator of the roll finds after its keys.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Aimed {
    /// The kernel cannot find the region: no clip is open, or Lua walks
    /// the note grid.
    Lua,
    /// The motion did not move: the operator acts on nothing, and the
    /// cursor takes the tick that the motion asked for (`want`).
    Nothing(RollCursor),
    At(RollAim),
}

/// The region that `target` gives `count` times from the cursor of the
/// window state `roll`, as `paw.keymap` gives it to an operator of Lua
/// (runtime/lua/paw/keymap.tl): the rows go down from the pitch of the
/// cursor. After a motion the cursor goes to the highest pitch of whole
/// pitches at its beat, else to the start of the stretch of time.
pub(crate) fn aim(target: RollTarget, count: Option<u32>, roll: &RollWindow, map: &PitchMap, native: &RollNative) -> Aimed {
    let (Some(active), Some((lo, hi))) = (map.clips.first(), bounds(map)) else { return Aimed::Lua };
    let origin = tick_of(active.start);
    let col = beat_of(roll.tick - origin);
    let (motion, linewise) = match target {
        RollTarget::Rows => {
            let rows = i64::from(count.unwrap_or(1).max(1)) - 1;
            let region = pitches(roll.pitch - rows, roll.pitch, (col, col), NoteShape::Line);
            return Aimed::At(RollAim { region, cursor: None });
        }
        RollTarget::Motion { motion, linewise } => (motion, linewise),
    };
    let Some(moved) = motion.run(count, roll, map, native) else { return Aimed::Lua };
    let to = moved.cursor;
    if !linewise && to.pitch == roll.pitch && to.tick == roll.tick {
        return Aimed::Nothing(to);
    }
    let (r0, r1) = (roll.pitch.min(to.pitch), roll.pitch.max(to.pitch));
    let c2 = beat_of(to.tick - origin);
    let (c0, c1) = (col.min(c2), col.max(c2));
    let kind = if linewise { NoteShape::Line } else { NoteShape::Char };
    let (row, beat) = if linewise { (r1, col) } else { (roll.pitch, c0) };
    let cursor = place(origin, (lo, hi), row, beat);
    Aimed::At(RollAim { region: pitches(r0, r1, (c0, c1), kind), cursor: Some(cursor) })
}

/// The cursor on `pitch` at `beat` from the tick `origin`, kept in the
/// ticks `lo` to `hi`. It wants the tick of the beat.
fn place(origin: i64, (lo, hi): (i64, i64), pitch: i64, beat: f64) -> RollCursor {
    let at = origin + tick_of(beat);
    RollCursor { pitch: pitch.clamp(0, 127), tick: at.clamp(lo, hi), want: at }
}

/// The cursor on `pitch` at `beat` of the first clip of `map`, kept in
/// the clips edited, as `view:set` of the roll puts it. None with no clip
/// open.
pub(crate) fn roll_cursor_at(map: &PitchMap, pitch: i64, beat: f64) -> Option<RollCursor> {
    let origin = tick_of(map.clips.first()?.start);
    Some(place(origin, bounds(map)?, pitch, beat))
}

/// The region of the shape `kind` from pitch `r0` up to pitch `r1`, over
/// the beats `c0` to `c1`.
#[expect(clippy::cast_precision_loss, reason = "a pitch of the roll is far under 2^52")]
fn pitches(r0: i64, r1: i64, (c0, c1): (f64, f64), kind: NoteShape) -> NoteRegion {
    NoteRegion { kind, r0: Some(r0 as f64), r1: Some(r1 as f64), c0, c1 }
}

mod grid;

#[cfg(test)]
mod tests;
