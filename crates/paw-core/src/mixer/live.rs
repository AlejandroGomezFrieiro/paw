//! The live parts of a strip of the mixer: its two level meters, lit from
//! the bottom, with the loudest level of late and the clip light on top,
//! and the peak in dB under the fader (the roles `meter` and `peak` of
//! `roles/widgets.lua`). The kernel draws them again with the levels of
//! each frame.

use paw_scene::cells::{Rect, Style};

use super::{Look, Surface};
use crate::model::Id;

/// A piece of a strip that moves with the levels.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum StripPiece {
    /// The meters, a column for each side.
    Meter { v: char, full: String, peak: String, upper: String, eighths: Vec<String> },
    /// The loudest level of late in dB, at the right of its cells.
    Peak,
}

/// A live part of a strip: its cells on the screen, the cells it may
/// draw on, its part, and the piece.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct StripLive {
    pub rect: Rect,
    pub clip: Rect,
    pub part: Id,
    pub piece: StripPiece,
}

/// The levels that a live part shows: the peaks of the two sides, the
/// loudest of late (linear), and whether the clip light is on.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StripLevels {
    pub left: f32,
    pub right: f32,
    pub hold: f32,
    pub clipped: bool,
}

impl StripLive {
    /// The meters of a strip at `rect`.
    pub(super) fn meter(rect: Rect, clip: Rect, part: Id, look: &Look) -> Self {
        let piece = StripPiece::Meter { v: look.v, full: look.full.clone(), peak: look.peak.clone(), upper: look.upper.clone(), eighths: look.eighths.clone() };
        StripLive { rect, clip, part, piece }
    }

    /// The cells that the part takes.
    pub(crate) fn area(&self) -> Rect {
        self.rect.intersect(&self.clip)
    }

    /// Draw the part with `levels` on `surface`.
    pub(crate) fn draw(&self, surface: &mut impl Surface, levels: StripLevels, styles: &dyn Fn(&str) -> Style) {
        let Rect { x, y, w, h } = self.rect;
        match &self.piece {
            StripPiece::Meter { v, full, peak, upper, eighths } => {
                let sides = [levels.left, levels.right];
                for (column, level) in (0..w).zip(sides) {
                    let filled = level_of(f64::from(level)) * f64::from(h);
                    let lit = f64::from(h).min((filled - 0.06).ceil());
                    let off = h - whole(lit.max(0.0));
                    if off > 0 {
                        surface.fill(self.clip, Rect { x: x + column, y, w: 1, h: off }, Some(*v), styles("MeterOff"));
                    }
                    let held = f64::from(levels.hold);
                    let hold_row = (held > 1e-5).then(|| (h - 1).min(whole((level_of(held) * f64::from(h)).floor())));
                    for row in 0..h {
                        let from_bottom = h - 1 - row;
                        let amount = filled - f64::from(from_bottom);
                        let style = meter_style(f64::from(from_bottom + 1) / f64::from(h));
                        let (glyph, style) = if amount >= 1.0 {
                            (full.as_str(), style)
                        } else if amount > 0.06 {
                            let n = whole((amount * 8.0 + 0.5).floor()).max(1);
                            (eighths.get(usize::try_from(n - 1).unwrap_or(0)).map_or(" ", String::as_str), style)
                        } else if hold_row == Some(from_bottom) {
                            (peak.as_str(), "MeterPeak")
                        } else {
                            continue;
                        };
                        surface.text(self.clip, x + column, y + row, glyph, styles(style));
                    }
                }
                if levels.clipped {
                    let lights = usize::try_from(w.min(2)).unwrap_or(0);
                    surface.text(self.clip, x, y, &upper.repeat(lights), styles("MeterClip"));
                }
            }
            StripPiece::Peak => {
                let db = 20.0 * f64::from(levels.hold).max(1e-6).log10();
                let text = if db < -60.0 { "-inf".to_owned() } else { format!("{db:.1}") };
                let style = if levels.clipped {
                    "MeterClip"
                } else if db > -0.1 {
                    "MeterHigh"
                } else {
                    "PartIndex"
                };
                let at = x + w - i32::try_from(text.len()).unwrap_or(0);
                surface.text(self.clip, at, y, &text, styles(style));
            }
        }
    }
}

/// How far up a meter a linear peak reaches, from 0 to 1 over 60 dB
/// (`paw.draw.level`).
fn level_of(peak: f64) -> f64 {
    let db = 20.0 * peak.max(1e-6).log10();
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

/// The highlight group of a cell of a meter at `at` of its height.
fn meter_style(at: f64) -> &'static str {
    if at > 0.92 {
        "MeterHigh"
    } else if at > 0.75 {
        "MeterMid"
    } else {
        "MeterLow"
    }
}

/// A whole number of cells, far inside i32.
#[expect(clippy::cast_possible_truncation, reason = "a count of cells of the screen")]
fn whole(value: f64) -> i32 {
    value as i32
}
