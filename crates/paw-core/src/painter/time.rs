//! The time axis of a window of the arrange view in cells, as
//! `runtime/lua/paw/axis.tl` has it: the beat at the left edge, the
//! columns of a beat and the closed time folds. A beat goes to the cell
//! that holds it, and a box starts in the cell of its first beat.

use paw_scene::props::Jump;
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
/// the columns of a beat, and its closed time folds in order of time,
/// each one narrow column (`Jump`: the beats it folds and its width in
/// the beats of the view). A beat inside a fold is drawn on its column,
/// and the beats after a fold move left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TimeAxis<'a> {
    left: f64,
    zoom: f64,
    folds: &'a [Jump],
    /// The place of `left` in the beats of the view.
    origin: f64,
}

#[cfg(test)]
impl TimeAxis<'static> {
    /// An axis with no time fold.
    pub(crate) const fn plain(left: f64, zoom: f64) -> Self {
        TimeAxis { left, zoom, folds: &[], origin: left }
    }
}

impl<'a> TimeAxis<'a> {
    /// The axis from the beat `left` at `zoom` columns a beat, with the
    /// time folds `folds` in order of time.
    pub(crate) fn new(left: f64, zoom: f64, folds: &'a [Jump]) -> Self {
        TimeAxis { left, zoom, folds, origin: Jump::view(folds, left) }
    }

    /// The beat at the left edge.
    pub(crate) fn left(&self) -> f64 {
        self.left
    }

    /// The columns of a beat.
    pub(crate) fn zoom(&self) -> f64 {
        self.zoom
    }

    /// The time folds, each with its width in the beats of the view.
    pub(crate) fn folds(&self) -> &'a [Jump] {
        self.folds
    }

    /// The place of the left edge in the beats of the view.
    pub(crate) fn origin(&self) -> f64 {
        self.origin
    }

    /// The place of `beat` in the beats of the view ([`Jump::view`]).
    pub(crate) fn view(&self, beat: f64) -> f64 {
        Jump::view(self.folds, beat)
    }

    /// Where `beat` is, in cells from the left edge, with the fraction.
    pub(crate) fn exact(&self, beat: f64) -> f64 {
        (self.view(beat) - self.origin) * self.zoom
    }

    /// The cell that holds `beat`.
    pub(crate) fn x_of(&self, beat: f64) -> i32 {
        cell(self.exact(beat))
    }

    /// How far into its first cell a box begins that is placed at `v` in
    /// the beats of the view, from 0 up to 1.
    pub(crate) fn phase_of_view(&self, v: f64) -> f64 {
        let x = (v - self.origin) * self.zoom;
        x - f64::from(cell(x))
    }

    /// How far into its first cell a box that starts at `beat` begins,
    /// from 0 up to 1.
    pub(crate) fn phase_at(&self, beat: f64) -> f64 {
        self.phase_of_view(self.view(beat))
    }

    /// The cells of a box from `beat` for `length` beats: its first, and
    /// how many, one at least (`along` of `roles.tl`).
    pub(crate) fn along(&self, beat: f64, length: f64) -> (i32, i32) {
        let first = self.x_of(beat);
        (first, (self.x_of(beat + length) - first).max(1))
    }

    /// The cells of a box placed at `v` in the beats of the view for
    /// `length` beats of the view: its first, and how many, one at least.
    pub(crate) fn along_view(&self, v: f64, length: f64) -> (i32, i32) {
        let at = |v: f64| cell((v - self.origin) * self.zoom);
        let first = at(v);
        (first, (at(v + length) - first).max(1))
    }

    /// The beat at the column `x`: on the column of a fold, the start of
    /// what it folds.
    pub(crate) fn beat_of(&self, x: f64) -> f64 {
        Jump::unview(self.folds, self.origin + x / self.zoom)
    }

    /// `cells` in beats.
    pub(crate) fn beats(&self, cells: f64) -> f64 {
        cells / self.zoom
    }

    /// The stretches of `from` to `to` that no fold folds away, in order.
    pub(crate) fn unfolded(&self, from: f64, to: f64) -> Vec<(f64, f64)> {
        let mut out = Vec::with_capacity(1);
        let mut at = from;
        for &Jump(fold_from, fold_to, _) in self.folds {
            if fold_to > at && fold_from < to {
                if fold_from > at {
                    out.push((at, fold_from));
                }
                at = at.max(fold_to);
            }
        }
        if at < to {
            out.push((at, to));
        }
        out
    }

    /// Whether `beat` is inside a closed time fold, not at its edges.
    pub(crate) fn folded(&self, beat: f64) -> bool {
        self.folds.iter().any(|&Jump(from, to, _)| beat > from + 1e-9 && beat < to - 1e-9)
    }

    /// Whether column `x` shows a closed time fold: its cells start in the
    /// cell of its first beat.
    pub(crate) fn fold_at(&self, x: i32) -> bool {
        self.folds.iter().any(|&Jump(from, _, width)| {
            let x0 = self.x_of(from);
            x >= x0 && f64::from(x - x0) < (width * self.zoom).round()
        })
    }

    /// The bar lines and the beat lines that `width` columns show, as
    /// `paw.draw.grid_lines` gives them: each beat, and whether a bar
    /// starts there. None inside a time fold. `bars` is the map that the
    /// window counts its bars in, and the beat of that map at beat 0 of
    /// the window (`WindowClock::bars`).
    pub(crate) fn grid_lines(&self, bars: (&TempoMap, f64), width: i32) -> Vec<(f64, bool)> {
        self.numbered_lines(bars, width).into_iter().map(|(beat, bar)| (beat, bar.is_some())).collect()
    }

    /// The lines of [`grid_lines`](Self::grid_lines), each with the number
    /// of its bar (from 1) on a bar line.
    pub(crate) fn numbered_lines(&self, (map, origin): (&TempoMap, f64), width: i32) -> Vec<(f64, Option<i64>)> {
        let last = self.beat_of(f64::from(width)) + EDGE;
        let mut lines = Vec::new();
        for (from, to) in self.unfolded(self.left, last) {
            map.lines(from + origin - 1e-9, to + origin + 1e-9, |line| {
                let beat = line.beat - origin;
                if beat >= from - 1e-9 && beat < to - 1e-9 {
                    lines.push((beat, (line.index == 0).then(|| line.bar.saturating_add(1))));
                }
                true
            });
        }
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Beats 4 to 12 folded into a column 3 cells wide, and beats 20 to
    /// 24 into one 2 cells wide, at 2 columns a beat.
    const FOLDS: [Jump; 2] = [Jump(4.0, 12.0, 1.5), Jump(20.0, 24.0, 1.0)];

    #[test]
    fn a_beat_goes_to_its_cell_and_a_cell_to_its_beat_across_the_time_folds() {
        let axis = TimeAxis::new(0.0, 2.0, &FOLDS);
        let cells = [
            (0.0, 0, "the left edge"),
            (3.999_999_9, 8, "a beat a little short of the edge of a cell"),
            (4.0, 8, "the start of a fold"),
            (11.999, 8, "inside a fold, its column"),
            (12.0, 11, "the end of a fold, after its column"),
            (13.0, 13, "a beat after a fold moves left"),
            (22.0, 27, "inside the second fold"),
            (24.0, 29, "after both folds"),
        ];
        for (beat, x, what) in cells {
            assert_eq!(axis.x_of(beat), x, "the cell of beat {beat}: {what}");
        }
        let beats = [(0.0, 0.0), (8.0, 4.0), (10.0, 4.0), (11.0, 12.0), (12.0, 12.5), (27.0, 20.0), (29.0, 24.0)];
        for (x, beat) in beats {
            assert_eq!(axis.beat_of(x).to_bits(), f64::to_bits(beat), "the beat at column {x}: {}", axis.beat_of(x));
        }
        let after = TimeAxis::new(13.0, 2.0, &FOLDS);
        assert_eq!((after.x_of(13.0), after.x_of(20.0), after.beat_of(0.0).to_bits()), (0, 14, 13f64.to_bits()), "a left edge after a fold");
        assert_eq!(TimeAxis::plain(3.0, 2.0).x_of(5.0), 4, "an axis with no fold");
        let touching = [Jump(0.0, 4.0, 1.0), Jump(4.0, 8.0, 1.0)];
        let axis = TimeAxis::new(0.0, 2.0, &touching);
        let cells: Vec<i32> = [0.0, 3.0, 4.0, 5.0, 8.0].into_iter().map(|beat| axis.x_of(beat)).collect();
        assert_eq!(cells, [0, 0, 2, 2, 4], "a fold at beat 0 and a fold that touches it");
        let beats: Vec<f64> = [0.0, 2.0, 4.0].into_iter().map(|x| axis.beat_of(x)).collect();
        assert_eq!(beats, [0.0, 4.0, 8.0], "the beats of the columns of two folds that touch");
    }

    #[test]
    fn a_window_draws_the_bar_lines_of_the_map_that_it_counts_in() {
        let waltz = TempoMap::constant(120.0, 3, 4);
        let axis = TimeAxis::plain(0.0, 1.0);
        let bars = |origin| -> Vec<f64> { axis.grid_lines((&waltz, origin), 8).into_iter().filter(|line| line.1).map(|line| line.0).collect() };
        let rows = [(0.0, vec![0.0, 3.0, 6.0], "the song"), (4.0, vec![2.0, 5.0, 8.0], "a window from the song's beat 4"), (3.0, vec![0.0, 3.0, 6.0], "a window from a bar line")];
        for (origin, want, what) in rows {
            assert_eq!(bars(origin), want, "the bars of {what}, in the beats of the window");
        }
        assert_eq!(axis.grid_lines((&waltz, 4.0), 8).len(), 9, "a line on each beat of the window, to its right edge");
    }

    #[test]
    fn a_fold_takes_its_cells_at_a_zoom_that_is_not_a_whole_number() {
        let rows = [(0.7, 3, 7, "3 cells, a little short at 0.7 columns a beat"), (0.3, 7, 3, "7 cells, a little over at 0.3 columns a beat")];
        for (zoom, cells, x0, what) in rows {
            let folds = [Jump(10.0, 40.0, f64::from(cells) / zoom)];
            let axis = TimeAxis::new(0.0, zoom, &folds);
            let taken: Vec<i32> = (0..20).filter(|&x| axis.fold_at(x)).collect();
            let want: Vec<i32> = (x0..x0 + cells).collect();
            assert_eq!(taken, want, "the columns of a fold of {what}");
        }
    }

    #[test]
    fn the_folds_leave_the_stretches_around_them() {
        let axis = TimeAxis::new(0.0, 2.0, &FOLDS);
        let cases = [
            ((0.0, 30.0), vec![(0.0, 4.0), (12.0, 20.0), (24.0, 30.0)]),
            ((5.0, 10.0), vec![]),
            ((2.0, 6.0), vec![(2.0, 4.0)]),
            ((4.0, 12.0), vec![]),
            ((12.0, 13.0), vec![(12.0, 13.0)]),
        ];
        for ((from, to), want) in cases {
            assert_eq!(axis.unfolded(from, to), want, "the stretches of {from} to {to}");
        }
    }
}
