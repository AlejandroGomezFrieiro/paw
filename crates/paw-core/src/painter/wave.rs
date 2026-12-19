//! The waveform of an audio clip in cells, as `paw.draw.waveform` draws it
//! with two points a column (`halves`) and `paw.plot.wave_cells` styles it.

use paw_scene::description::WaveScale;

use super::Look;

use crate::cast;

/// The half blocks of a column whose sound starts in its right half or
/// ends in its left half: a tall wave, the upper and the lower part.
const RIGHT: [&str; 3] = ["▐", "▗", "▝"];
const LEFT: [&str; 3] = ["▌", "▖", "▘"];

/// A column with sound in one half only.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    Right,
}

/// What a cell of a waveform is besides its glyph: a cell whose upper part
/// is the wave (`flip`, drawn in reverse), in a column at full scale
/// (`clip`), or both.
#[derive(Clone, Copy)]
struct Mark {
    clip: bool,
    flip: bool,
}

impl Mark {
    /// The highlight group of the mark, or none for a plain cell.
    fn group(self) -> Option<&'static str> {
        match (self.clip, self.flip) {
            (false, false) => None,
            (false, true) => Some("ClipWaveFlip"),
            (true, false) => Some("ClipWaveClip"),
            (true, true) => Some("ClipWaveClipFlip"),
        }
    }
}

/// How far a sample of size `a` goes up the waveform, from 0 to 1.
fn reach(a: f64, scale: WaveScale) -> f64 {
    let a = a.abs().min(1.0);
    match scale {
        WaveScale::Linear => a,
        WaveScale::Db if a <= 1e-4 => 0.0,
        WaveScale::Db => ((20.0 * a.log10() + 48.0) / 48.0).clamp(0.0, 1.0),
    }
}

/// Whether the lowest and highest sample `(low, high)` make a sound.
fn sounds((low, high): (f64, f64)) -> bool {
    high - low > 1e-4 || high.abs() > 1e-4
}

/// The eighth of a row where a sample of height `a` is, from the top of
/// `rows` rows.
#[expect(clippy::cast_possible_truncation, reason = "an eighth of a few rows")]
fn eighth(a: f64, rows: i32, scale: WaveScale) -> i32 {
    let half = f64::from(rows * 4);
    let sign = if a < 0.0 { -1.0 } else { 1.0 };
    (half - sign * reach(a, scale) * half + 0.5).floor() as i32
}

/// The cells of `rows` rows of a waveform from `peaks`, two a column (the
/// left and the right half): for each row, each column's glyph and its
/// highlight group, none for a cell that keeps the style of the body.
pub(super) fn cells<'a>(peaks: &[[f32; 3]], rows: i32, look: &'a Look) -> Vec<Vec<(&'a str, Option<&'static str>)>> {
    let plain = look.ascii;
    let point = |p: &[f32; 3]| (f64::from(p[0]), f64::from(p[1]));
    let columns: Vec<((f64, f64), Option<Side>)> = peaks
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let (l, r) = (point(&pair[0]), point(&pair[1]));
            let side = (!plain && sounds(l) != sounds(r)).then(|| if sounds(r) { Side::Right } else { Side::Left });
            ((l.0.min(r.0), l.1.max(r.1)), side)
        })
        .collect();
    let mut out = vec![Vec::with_capacity(columns.len()); cast::count(rows)];
    for &((low, high), side) in &columns {
        let clip = high >= 0.999 || low <= -0.999;
        let lit = sounds((low, high));
        let mut top = eighth(high, rows, look.wave_scale);
        let mut bottom = eighth(low, rows, look.wave_scale);
        if bottom <= top {
            top = top.min(rows * 8 - 1);
            bottom = top + 1;
        }
        for (row, line) in (0..rows).zip(out.iter_mut()) {
            let from = (top - row * 8).max(0);
            let to = (bottom - row * 8).min(8);
            let (mut glyph, mut flip) = (" ", false);
            if lit && to > from {
                let mid = f64::from(from + to) / 2.0;
                glyph = if from == 0 && to == 8 {
                    &look.full
                } else if to == 8 {
                    look.eighth(8 - from)
                } else if from == 0 {
                    flip = !plain;
                    if plain { &look.upper } else { look.eighth(8 - to) }
                } else if to - from >= 5 {
                    &look.full
                } else if to - from <= 2 {
                    if plain { &look.peak } else { "─" }
                } else if mid < 4.0 {
                    &look.upper
                } else {
                    &look.lower
                };
            }
            let blocks = match side {
                Some(Side::Right) => Some(RIGHT),
                Some(Side::Left) => Some(LEFT),
                None => None,
            };
            if let Some(blocks) = blocks
                && glyph != " "
                && to - from >= 3
            {
                let mid = f64::from(from + to) / 2.0;
                glyph = if to - from >= 6 { blocks[0] } else if mid >= 4.0 { blocks[1] } else { blocks[2] };
                flip = false;
            }
            let group = if glyph == " " { None } else { Mark { clip, flip }.group() };
            line.push((glyph, group));
        }
    }
    out
}
