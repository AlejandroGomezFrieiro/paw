//! The one rule of the moves of the cursor of the piano roll
//! ([`RollStep`]): rows of the pitch map, lines of the note grid,
//! semitones and ticks. The kernel runs it for `j` `k` `h` `l` and an
//! octave with no call into Lua, and the commands of Lua (`view:move_row`,
//! `view:move_time`, `view:move_pitch`, `view:to_pitch` and
//! `view:set_tick` of the roll) run it through `paw.api.roll_move`. Lua
//! walks a grid of seconds or frames itself, then moves by ticks. The region of the notes that an operator of the roll
//! acts on, after its own key again or one of these motions, is here too
//! ([`aim`]): the kernel gives it to a built-in operator and to an
//! operator of Lua.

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

/// What a move of the roll counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum RollUnit {
    /// The rows of the pitch map: a gap row of folded pitches is one row.
    Rows,
    /// The lines of the note grid.
    Lines,
    /// Semitones.
    Pitches,
    /// Ticks of the song: a move to an exact place in time.
    Ticks,
}

/// A move of the cursor of the roll: `by` units up or later, or down or
/// earlier when `by` is below 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct RollStep {
    pub over: RollUnit,
    pub by: i64,
}

/// The ticks of the song that the cursor can reach: the stretch of the
/// clips edited, or `span` (in beats from the start of the active clip)
/// when it is given. None with no clip open.
pub(crate) fn roll_bounds(map: &PitchMap, span: Option<(f64, f64)>) -> Option<(i64, i64)> {
    let origin = tick_of(map.clips.first()?.start);
    let (lo, hi) = span.or_else(|| map.span())?;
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
    /// The move of the motion `count` times (once with no count).
    pub(crate) fn step(self, count: Option<u32>) -> RollStep {
        let n = i64::from(count.unwrap_or(1));
        let (over, by) = match self {
            Self::Rows { up } => (RollUnit::Rows, if up { n } else { -n }),
            Self::Lines { later } => (RollUnit::Lines, if later { n } else { -n }),
            Self::Octave { up } => (RollUnit::Pitches, if up { 12 * n } else { -12 * n }),
        };
        RollStep { over, by }
    }

    /// Run the motion `count` times from the state `roll` of a window with
    /// the pitch map `map`. None when the kernel cannot run it: no clip is
    /// open, or Lua walks the grid.
    pub(crate) fn run(self, count: Option<u32>, roll: &RollWindow, map: &PitchMap, native: &RollNative) -> Option<RollMoved> {
        self.step(count).run(roll, map, native.grid.as_ref(), roll_bounds(map, None)?)
    }
}

impl RollStep {
    /// Move the cursor of `roll` in a window with the pitch map `map` and
    /// the note grid `grid`, kept in the ticks `lo` to `hi`. None when
    /// the move goes over lines and the kernel cannot walk `grid` (none,
    /// or a grid of seconds or frames): then Lua walks it.
    pub(crate) fn run(self, roll: &RollWindow, map: &PitchMap, grid: Option<&NoteGrid>, (lo, hi): (i64, i64)) -> Option<RollMoved> {
        let pitch = match self.over {
            RollUnit::Lines => {
                let grid = grid.filter(|grid| grid.is_valid())?;
                let lines = u32::try_from(self.by.unsigned_abs()).unwrap_or(u32::MAX);
                return Some(to_tick(roll, (lo, hi), walk(grid, roll.tick, self.by > 0, lines)));
            }
            RollUnit::Ticks => return Some(to_tick(roll, (lo, hi), roll.tick.saturating_add(self.by))),
            RollUnit::Rows if map.folded() => map.moved(roll.pitch, self.by.saturating_neg()),
            RollUnit::Rows | RollUnit::Pitches => roll.pitch.saturating_add(self.by),
        };
        Some(to_pitch(roll, (lo, hi), pitch))
    }
}

/// The cursor of `roll` at the tick `at`, kept in the ticks `lo` to `hi`.
/// It wants `at`, also when the bounds stop it before (paw/motion.tl,
/// rule 3).
fn to_tick(roll: &RollWindow, (lo, hi): (i64, i64), at: i64) -> RollMoved {
    RollMoved { cursor: RollCursor { pitch: roll.pitch, tick: at.clamp(lo, hi), want: at }, sounds: None }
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
    RollStep { over: RollUnit::Pitches, by }.run(roll, map, None, roll_bounds(map, None)?)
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
    let (Some(active), Some((lo, hi))) = (map.clips.first(), roll_bounds(map, None)) else { return Aimed::Lua };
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
    Some(place(origin, roll_bounds(map, None)?, pitch, beat))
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
