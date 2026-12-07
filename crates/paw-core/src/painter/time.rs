//! The time axis of a window of the arrange view in cells, as
//! `runtime/lua/paw/axis.tl` has it with no time fold: the beat at the
//! left edge and the columns of a beat. A beat goes to the cell that holds
//! it, and a box starts in the cell of its first beat.

use paw_types::TempoMap;

/// How much of a cell a sum of beats can come short of the edge of a
/// cell and still be on the edge (`EDGE` of `axis.tl`).
const EDGE: f64 = 1e-6;

/// The cell that a place `x` (in fractions of a cell) is in. NaN is 0,
/// and the cell is at most a quarter of `i32::MAX` either way, so that a
/// sum of two never overflows: a cell that far is off every screen.
#[expect(clippy::cast_possible_truncation, reason = "clamped to a quarter of the range of i32")]
pub(crate) fn cell(x: f64) -> i32 {
    const FAR: f64 = (i32::MAX / 4) as f64;
    (x + EDGE).floor().clamp(-FAR, FAR) as i32
}

/// The time axis of a window: `left` the beat at its left edge, `zoom`
/// the columns of a beat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TimeAxis {
    pub left: f64,
    pub zoom: f64,
}

impl TimeAxis {
    /// Where `beat` is, in cells from the left edge, with the fraction.
    pub(crate) fn exact(&self, beat: f64) -> f64 {
        (beat - self.left) * self.zoom
    }

    /// The cell that holds `beat`.
    pub(crate) fn x_of(&self, beat: f64) -> i32 {
        cell(self.exact(beat))
    }

    /// How far into its first cell a box that starts at `beat` begins,
    /// from 0 up to 1.
    pub(crate) fn phase_at(&self, beat: f64) -> f64 {
        let x = self.exact(beat);
        x - f64::from(cell(x))
    }

    /// The cells of a box from `beat` for `length` beats: its first, and
    /// how many, one at least (`along` of `roles.tl`).
    pub(crate) fn along(&self, beat: f64, length: f64) -> (i32, i32) {
        let first = self.x_of(beat);
        (first, (self.x_of(beat + length) - first).max(1))
    }

    /// The beat at the column `x`.
    pub(crate) fn beat_of(&self, x: f64) -> f64 {
        self.left + x / self.zoom
    }

    /// `cells` in beats.
    pub(crate) fn beats(&self, cells: f64) -> f64 {
        cells / self.zoom
    }

    /// The bar lines and the beat lines that `width` columns show, as
    /// `paw.draw.grid_lines` gives them: each beat, and whether a bar
    /// starts there.
    pub(crate) fn grid_lines(&self, map: &TempoMap, width: i32) -> Vec<(f64, bool)> {
        let (from, last) = (self.left, self.beat_of(f64::from(width)) + EDGE);
        let mut lines = Vec::new();
        map.lines(from - 1e-9, last + 1e-9, |line| {
            if line.beat >= from - 1e-9 && line.beat < last - 1e-9 {
                lines.push((line.beat, line.index == 0));
            }
            true
        });
        lines
    }
}
