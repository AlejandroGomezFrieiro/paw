//! The painter of the audio clip view: the band of fades, the band of
//! slices and the two-sided waveform of one audio clip, in cells, from the
//! peaks of each column. The view lays out the window and gives the
//! columns; the kernel draws the cells on the grid and in the scene, so a
//! scene client gets the cells of the terminal.

use paw_scene::description::{Rows, ViewDescription};
use schemars::JsonSchema;
use serde::Deserialize;

use super::{Decline, eighths};

/// The glyphs of the description of the audio clip view.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct WaveLook {
    /// The eight blocks from the lowest.
    pub eighths: Vec<String>,
    /// The line of a fade at full level, the mark of a slice, the mark of
    /// the time outside the clip, and the line of zero.
    pub fade_flat: String,
    pub slice: String,
    pub outside: String,
    pub zero: String,
    /// The glyphs are ASCII: no cell draws in reverse.
    pub ascii: bool,
}

impl WaveLook {
    /// The look that `description` gives.
    ///
    /// # Errors
    ///
    /// The description is not of a waveform, or lacks a glyph.
    pub(crate) fn of(description: &ViewDescription) -> Result<Self, Decline> {
        if description.rows != Rows::Wave {
            return Err(Decline::NoLook);
        }
        let glyph = |name: &str| description.glyphs.get(name).cloned().ok_or(Decline::NoLook);
        Ok(WaveLook {
            eighths: eighths(&glyph("eighths")?)?,
            fade_flat: glyph("fade_flat")?,
            slice: glyph("slice")?,
            outside: glyph("outside")?,
            zero: glyph("zero")?,
            ascii: description.ascii,
        })
    }

    /// The block of `n` eighths of a row from its bottom, 1 to 8.
    fn eighth(&self, n: i32) -> &str {
        let at = usize::try_from(n.clamp(1, 8) - 1).unwrap_or(0);
        &self.eighths[at]
    }

    fn full(&self) -> &str {
        self.eighth(8)
    }
}

/// How the body draws the sound of a column: both halves about a line of
/// zero (`bipolar`), or the level in decibels from the bottom (`level`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "WaveShape")]
pub(crate) enum WaveShape {
    #[default]
    Bipolar,
    Level,
}

/// The sound of one column: the lowest and the highest sample of the
/// clip in it, of the file outside the clip (`Hidden`), or no sound
/// because the column is outside the clip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Sound {
    Clip { low: f32, high: f32 },
    Hidden { low: f32, high: f32 },
    Outside,
}

/// What a cell shows, which gives its highlight group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Ink {
    Blank,
    Wave,
    /// A peak that the zoom of the amplitude cuts.
    Cut,
    Hidden,
    Zero,
    Fade,
    Slice,
    /// The mark of a slice under the level of a loud slice.
    Quiet,
    Outside,
}

/// One cell: its glyph, what it shows, and whether the terminal draws it
/// in reverse (a block that grows from the top of the cell).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Cell<'a> {
    pub glyph: &'a str,
    pub ink: Ink,
    pub flip: bool,
}

impl Cell<'_> {
    const BLANK: Cell<'static> = Cell { glyph: " ", ink: Ink::Blank, flip: false };
}

/// What goes over the cells of a column: the cursor block, its first
/// column, or the range of visual mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Over {
    Cursor,
    Edge,
    Visual,
}

/// The highlight group of `cell` under `over`. A cell in reverse swaps
/// its colors again under the cursor and the selection, so that the wave
/// keeps its shape.
pub(crate) fn group(cell: Cell<'_>, over: Option<Over>) -> &'static str {
    match (over, cell.flip) {
        (Some(Over::Cursor), false) => "AudioCursor",
        (Some(Over::Cursor), true) => "AudioCursorFlip",
        (Some(Over::Edge), false) => "AudioCursorEdge",
        (Some(Over::Edge), true) => "AudioCursorEdgeFlip",
        (Some(Over::Visual), false) => "AudioVisual",
        (Some(Over::Visual), true) => "AudioVisualFlip",
        (None, flip) => match (cell.ink, flip) {
            (Ink::Blank, _) => "Normal",
            (Ink::Wave, false) => "AudioWave",
            (Ink::Wave, true) => "AudioWaveFlip",
            (Ink::Cut, false) => "AudioWaveCut",
            (Ink::Cut, true) => "AudioWaveCutFlip",
            (Ink::Hidden, false) => "AudioWaveHidden",
            (Ink::Hidden, true) => "AudioWaveHiddenFlip",
            (Ink::Zero, _) => "AudioWaveZero",
            (Ink::Fade, _) => "AudioFade",
            (Ink::Slice, _) => "AudioSlice",
            (Ink::Quiet, _) => "AudioSliceQuiet",
            (Ink::Outside, _) => "AudioOutside",
        },
    }
}

/// A sample under this size is silence.
const SILENT: f64 = 1e-4;

/// The body of `rows` rows: for each column of `columns`, its cells from
/// the top, and whether the zoom `amp` cut a peak of the window.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Body<'a> {
    pub columns: &'a [Sound],
    pub rows: i32,
    pub amp: f64,
    pub shape: WaveShape,
}

/// The eighths of a column of the body, from the top: the first and the
/// one after the last that the wave covers, and whether the zoom cut its
/// top or its bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    top: i32,
    bottom: i32,
    cut_top: bool,
    cut_bottom: bool,
}

impl Body<'_> {
    /// The cells of the body, a row from the top for each row, and true
    /// when the zoom cut a peak.
    pub(crate) fn cells<'l>(&self, look: &'l WaveLook) -> (Vec<Vec<Cell<'l>>>, bool) {
        let rows = self.rows.max(0);
        let mut out = vec![Vec::with_capacity(self.columns.len()); usize::try_from(rows).unwrap_or(0)];
        let mut cut = false;
        for &sound in self.columns {
            let (ink, low, high) = match sound {
                Sound::Clip { low, high } => (Ink::Wave, f64::from(low), f64::from(high)),
                Sound::Hidden { low, high } => (Ink::Hidden, f64::from(low), f64::from(high)),
                Sound::Outside => {
                    self.outside_column(&mut out, look);
                    continue;
                }
            };
            let span = match self.shape {
                WaveShape::Bipolar => self.bipolar(low, high),
                WaveShape::Level => self.level(low, high),
            };
            cut |= span.is_some_and(|span| span.cut_top || span.cut_bottom);
            for (row, line) in (0..rows).zip(out.iter_mut()) {
                line.push(self.cell(span, row, ink, look));
            }
        }
        (out, cut)
    }

    /// The span of both halves: the highest sample up from the line of
    /// zero and the lowest down from it, on a linear scale. A sound that
    /// is not silence shows at least one eighth on each side.
    #[expect(clippy::cast_possible_truncation, reason = "an eighth of a few rows")]
    fn bipolar(&self, low: f64, high: f64) -> Option<Span> {
        if high - low <= SILENT && high.abs() <= SILENT {
            return None;
        }
        let total = self.rows * 8;
        let half = f64::from(total) / 2.0;
        let centre = total / 2;
        let (high, low) = (high * self.amp, low * self.amp);
        let place = |value: f64| (half - value.clamp(-1.0, 1.0) * half).round() as i32;
        Some(Span {
            top: place(high).min(centre - 1).max(0),
            bottom: place(low).max(centre + 1).min(total),
            cut_top: high > 1.0,
            cut_bottom: low < -1.0,
        })
    }

    /// The span of the level of the larger sample in decibels from -48,
    /// up from the bottom.
    #[expect(clippy::cast_possible_truncation, reason = "an eighth of a few rows")]
    fn level(&self, low: f64, high: f64) -> Option<Span> {
        let peak = low.abs().max(high.abs()) * self.amp;
        if peak <= SILENT {
            return None;
        }
        let total = self.rows * 8;
        let reach = ((20.0 * peak.log10() + 48.0) / 48.0).clamp(0.0, 1.0);
        let height = ((reach * f64::from(total)).round() as i32).max(1);
        Some(Span { top: total - height, bottom: total, cut_top: peak > 1.0, cut_bottom: false })
    }

    /// The cell of row `row` of a column of `span`.
    fn cell<'l>(&self, span: Option<Span>, row: i32, ink: Ink, look: &'l WaveLook) -> Cell<'l> {
        let Some(span) = span else {
            return self.zero_cell(row, look);
        };
        let from = (span.top - row * 8).max(0);
        let to = (span.bottom - row * 8).min(8);
        if to <= from {
            return self.zero_cell(row, look);
        }
        let ink = if (span.cut_top && row == 0) || (span.cut_bottom && row == self.rows - 1) { Ink::Cut } else { ink };
        let (glyph, flip) = if from == 0 && to == 8 {
            (look.full(), false)
        } else if to == 8 {
            (look.eighth(8 - from), false)
        } else if from == 0 && look.ascii {
            (if to >= 4 { look.full() } else { " " }, false)
        } else if from == 0 {
            (look.eighth(8 - to), true)
        } else {
            (look.eighth(to - from), false)
        };
        Cell { glyph, ink, flip }
    }

    /// The cell of row `row` where no sound is: the line of zero on the
    /// row over the middle of a two-sided body, else blank.
    fn zero_cell<'l>(&self, row: i32, look: &'l WaveLook) -> Cell<'l> {
        if self.shape == WaveShape::Bipolar && row == self.rows / 2 - 1 {
            Cell { glyph: &look.zero, ink: Ink::Zero, flip: false }
        } else {
            Cell::BLANK
        }
    }

    /// A column outside the clip: its mark on the line of zero.
    fn outside_column<'l>(&self, out: &mut [Vec<Cell<'l>>], look: &'l WaveLook) {
        let middle = if self.shape == WaveShape::Bipolar { self.rows / 2 - 1 } else { self.rows - 1 };
        for (row, line) in (0..).zip(out.iter_mut()) {
            line.push(if row == middle { Cell { glyph: &look.outside, ink: Ink::Outside, flip: false } } else { Cell::BLANK });
        }
    }
}

/// The band of fades: for each column, the stretch of the clip that it
/// shows (`from`, `to` in beats of the clip, when it is in the clip). It
/// rises from nothing over the fade in, and falls over the fade out.
#[expect(clippy::cast_possible_truncation, reason = "an eighth of a row")]
pub(crate) fn fade_cells<'l>(columns: &[Option<(f64, f64)>], length: f64, fade_in: f64, fade_out: f64, look: &'l WaveLook) -> Vec<Cell<'l>> {
    columns
        .iter()
        .map(|column| {
            let Some((from, to)) = *column else {
                return Cell::BLANK;
            };
            let middle = (from + to) / 2.0;
            let rise = if fade_in > 0.0 { (middle / fade_in).min(1.0) } else { 1.0 };
            let fall = if fade_out > 0.0 { ((length - middle) / fade_out).min(1.0) } else { 1.0 };
            let level = rise.min(fall).max(0.0);
            if level >= 1.0 {
                return Cell { glyph: &look.fade_flat, ink: Ink::Fade, flip: false };
            }
            Cell { glyph: look.eighth((level * 8.0).round() as i32), ink: Ink::Fade, flip: false }
        })
        .collect()
}

/// A start of a slice in the band of slices: its column, and whether it
/// is quiet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[schemars(rename = "WaveSliceMark")]
pub(crate) struct SliceMark {
    pub x: i32,
    #[serde(default)]
    pub quiet: bool,
}

/// The band of slices, `width` columns: the mark of each start of a slice
/// in its column.
pub(crate) fn slice_cells<'l>(width: i32, marks: &[SliceMark], look: &'l WaveLook) -> Vec<Cell<'l>> {
    let mut out = vec![Cell::BLANK; usize::try_from(width.max(0)).unwrap_or(0)];
    for mark in marks {
        if let Some(cell) = usize::try_from(mark.x).ok().and_then(|at| out.get_mut(at)) {
            *cell = Cell { glyph: &look.slice, ink: if mark.quiet { Ink::Quiet } else { Ink::Slice }, flip: false };
        }
    }
    out
}

/// A run of cells of one group on one line: its first column, its text
/// and its highlight group.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Run {
    pub x: i32,
    pub text: String,
    pub group: &'static str,
}

/// The runs of a line of cells, with `over` for each column.
pub(crate) fn runs(line: &[Cell<'_>], over: impl Fn(i32) -> Option<Over>) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for (x, cell) in (0..).zip(line) {
        let group = group(*cell, over(x));
        match out.last_mut() {
            Some(run) if run.group == group => run.text.push_str(cell.glyph),
            _ => out.push(Run { x, text: cell.glyph.to_owned(), group }),
        }
    }
    out
}

#[cfg(test)]
mod tests;
