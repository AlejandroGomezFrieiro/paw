//! The motions of the piano roll that the kernel runs for a key with no
//! call into Lua: `j` `k` over the rows of the pitch map, `h` `l` over
//! the lines of the note grid, and an octave down or up. Each does what
//! its command in runtime/lua/paw/defaults/keys.lua does
//! (`view:move_row`, `view:move_time`, `view:move_pitch` of the roll).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::rows::pitch::PitchMap;

pub(crate) use grid::NoteGrid;
use crate::view_state::{RollCursor, RollWindow, tick_of};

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
        let cursor = RollCursor { pitch: pitch.clamp(0, 127), tick: roll.want.clamp(lo, hi), want: roll.want };
        let sounds = (cursor.pitch != roll.pitch).then_some(cursor.pitch);
        Some(RollMoved { cursor, sounds })
    }
}

mod grid;

#[cfg(test)]
mod tests;
