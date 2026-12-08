//! The motions of the piano roll that the kernel runs for a key with no
//! call into Lua: `j` `k` over the rows of the pitch map, `h` `l` over
//! the lines of the note grid, and an octave down or up. Each does what
//! its command in runtime/lua/paw/defaults/keys.lua does
//! (`view:move_row`, `view:move_time`, `view:move_pitch` of the roll).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::rows::pitch::PitchMap;
use crate::view_state::{RollWindow, tick_of};

/// What the kernel needs of a window of the piano roll for its motions,
/// beside its pitch map: what only Lua knows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct RollNative {
    /// The lines of the note grid of the window near its cursor, in ticks
    /// of the song, in order.
    pub lines: Vec<i64>,
    /// No line of the grid comes before the first of `lines`.
    pub first: bool,
    /// No line of the grid comes after the last of `lines`.
    pub last: bool,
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
    pub roll: RollWindow,
    pub sounds: Option<i64>,
}

/// The ticks of the song that the cursor can reach: the stretch of the
/// clips edited. None with no clip open.
fn bounds(map: &PitchMap) -> Option<(i64, i64)> {
    let origin = tick_of(map.clips.first()?.start);
    let (lo, hi) = map.span()?;
    Some((origin + tick_of(lo), origin + tick_of(hi)))
}

/// The tick `count` lines of `lines` after `from` (before it when not
/// `later`). None when the walk goes past the lines that Lua gave and the
/// grid has more there.
fn walk(native: &RollNative, from: i64, later: bool, count: u32) -> Option<i64> {
    let mut at = from;
    for _ in 0..count {
        let next = if later {
            native.lines.iter().copied().find(|&line| line > at)
        } else {
            native.lines.iter().rev().copied().find(|&line| line < at)
        };
        match next {
            Some(line) => at = line,
            None if (later && native.last) || (!later && native.first) => break,
            None => return None,
        }
    }
    Some(at)
}

impl RollMotion {
    /// Run the motion `count` times (once with no count) from the state
    /// `roll` of a window with the pitch map `map`. None when the kernel
    /// cannot run it: no clip is open, or the grid needs Lua.
    pub(crate) fn run(self, count: Option<u32>, roll: &RollWindow, map: &PitchMap, native: &RollNative) -> Option<RollMoved> {
        let (lo, hi) = bounds(map)?;
        let n = i64::from(count.unwrap_or(1));
        let mut moved = roll.clone();
        let pitch = match self {
            Self::Lines { later } => {
                let at = walk(native, roll.tick, later, count.unwrap_or(1))?;
                moved.want = at;
                moved.tick = at.clamp(lo, hi);
                return Some(RollMoved { roll: moved, sounds: None });
            }
            Self::Rows { up } if map.folded() => map.moved(roll.pitch, if up { -n } else { n }),
            Self::Rows { up } => roll.pitch + if up { n } else { -n },
            Self::Octave { up } => roll.pitch + if up { 12 * n } else { -12 * n },
        };
        moved.tick = roll.want.clamp(lo, hi);
        moved.pitch = pitch.clamp(0, 127);
        let sounds = (moved.pitch != roll.pitch).then_some(moved.pitch);
        Some(RollMoved { roll: moved, sounds })
    }
}

#[cfg(test)]
mod tests;
