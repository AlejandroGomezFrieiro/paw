//! The rows of a window of the arrange view under the row of a part: a
//! curve lane (`view:draw_lane_row` of `runtime/lua/paw/views/arrange.tl`),
//! with its head (`curve` of `runtime/lua/paw/heads/default.tl`) and its
//! curve (`paw.draw.curve`).

use std::rc::Rc;

use paw_scene::cells::{Cells, fit, text_width};
use schemars::JsonSchema;
use serde::Deserialize;

use super::body::{BodyCells, Timeline, ground, scope_edges};
use super::canvas::{Area, Canvas};
use super::head::HeadCells;
use super::{Decline, Look, Sources, hue};
use crate::model::{Id, Lane, LaneBase, Part, SendParam, Target};
use crate::session::Session;

/// How a curve is drawn in cells (`paw.draw.curve_glyphs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum CurveGlyphs {
    /// Sextants: a connected line, three steps a row.
    #[default]
    Sextant,
    /// Braille dots: a connected line, four steps a row.
    Braille,
    /// A line at one of three heights a row.
    Line,
}

/// The row of the curve lane `lane` of `part`: its lines, whether the
/// cursor is on it, and the beat of the cursor, where its head reads the
/// value of the lane.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct LaneRow {
    pub part: Id,
    pub lane: Id,
    pub height: u16,
    pub on: bool,
    pub beat: f64,
}

/// What the row of a curve lane shows of its target.
#[derive(Debug, PartialEq)]
pub(super) struct LaneFacts {
    /// What the lane moves, as its head names it.
    pub name: String,
    /// The value of the lane at the cursor, as its target shows it.
    pub value: String,
    /// The values at the bottom and the top of the row.
    pub range: (f64, f64),
}

/// What the row of the lane `lane` of `part` shows.
///
/// # Errors
///
/// The lane moves a target whose name or value only Lua knows: a
/// parameter or the states of a device, a macro, or the mute of a send.
pub(super) fn lane_facts(part: &Part, lane: &Lane, beat: f64) -> Result<LaneFacts, Decline> {
    if lane.base == LaneBase::State {
        return Err(Decline::LaneTarget);
    }
    let played = paw_types::automation::value_at(&lane.played(), beat);
    match part.lane_target(lane.id) {
        Some(Target::Volume) => {
            let value = played.unwrap_or_else(|| part.volume());
            Ok(LaneFacts { name: "Volume".into(), value: format!("{value:.1} dB"), range: (-60.0, 6.0) })
        }
        Some(Target::Pan) => {
            let value = played.unwrap_or_else(|| part.pan());
            Ok(LaneFacts { name: "Pan".into(), value: pan_text(value), range: (-1.0, 1.0) })
        }
        Some(Target::Send { node, param: SendParam::Level }) => {
            let level = part.send_nodes().find(|(id, _)| *id == node).map(|(_, send)| send.level_db);
            let value = played.or(level).ok_or(Decline::LaneTarget)?;
            Ok(LaneFacts { name: lane.name.clone(), value: format!("{value:.1} dB"), range: (-120.0, 24.0) })
        }
        _ => Err(Decline::LaneTarget),
    }
}

/// A pan as `paw.draw.pan_text` gives it: `C`, `L30`, `R100`.
#[expect(clippy::cast_possible_truncation, reason = "a pan is from -1 to 1")]
fn pan_text(pan: f64) -> String {
    let amount = (pan.abs() * 100.0 + 0.5).floor() as i64;
    match amount {
        0 => "C".into(),
        _ if pan < 0.0 => format!("L{amount}"),
        _ => format!("R{amount}"),
    }
}

/// The cells of the row of a curve lane: its head and its timeline.
///
/// # Errors
///
/// The lane or its part is one that the painter cannot draw.
pub(crate) fn lane_row(row: LaneRow, head_width: u16, timeline: &Timeline, session: &Session, sources: &Sources) -> Result<(Rc<HeadCells>, Rc<BodyCells>), Decline> {
    let project = &session.doc.project;
    let part = project.part(row.part).ok_or(Decline::NoPart)?;
    let lane = part.curve_lane(row.lane).ok_or(Decline::NoPart)?;
    let facts = lane_facts(part, lane, row.beat)?;
    let index = project.parts.iter().position(|p| p.id() == row.part).map_or(0, |i| i + 1);
    let colour = sources.look.colour(part.color.as_deref(), index);
    let head = lane_head(&facts, lane.enabled, row, head_width, &hue("fg", colour), sources);
    let body = lane_body(&facts, lane, row, timeline, colour, sources);
    Ok((Rc::new(head), Rc::new(body)))
}

/// The head of the row of a lane (`heads.draw_lane_row` and the head
/// `curve`): the stripe in the color `stripe`, `↳` and what the lane moves,
/// and under them its value at the cursor and whether it is read.
fn lane_head(facts: &LaneFacts, enabled: bool, row: LaneRow, width: u16, stripe: &str, sources: &Sources) -> HeadCells {
    let look = sources.look;
    let mut cells = Cells::new(width, row.height);
    let area = Area::of(&cells);
    let mut canvas = Canvas { cells: &mut cells, styles: sources.styles };
    let (w, h) = (i32::from(width), i32::from(row.height));
    canvas.fill(area, 0, 0, w, h, if row.on { "PartHeaderSel" } else { "PartHeader" });
    for y in 0..h {
        canvas.text(area, 0, y, "▏", stripe);
    }
    let room = w - 3;
    canvas.text(area, 2, 0, &fit(&format!("↳ {}", facts.name), room.max(1), &look.ellipsis), if row.on { "PartHeaderSel" } else { "PartHeader" });
    if h > 1 && room > 0 {
        let state = if enabled { "read" } else { "bypass" };
        let state_width = text_width(state);
        canvas.text(area, 2 + (room - state_width).max(0), 1, state, if enabled { "Automation" } else { "FlagOff" });
        canvas.text(area, 4, 1, &fit(&facts.value, (room - state_width - 2).max(1), &look.ellipsis), "PartInfo");
    }
    HeadCells { cells, hits: Vec::new(), meter: None }
}

/// The timeline of the row of a lane: its ground, its curve, and a mark
/// on each of its points.
fn lane_body(facts: &LaneFacts, lane: &Lane, row: LaneRow, timeline: &Timeline, colour: &str, sources: &Sources) -> BodyCells {
    let look = sources.look;
    let mut cells = Cells::new(timeline.width, row.height);
    let area = Area::of(&cells);
    let mut canvas = Canvas { cells: &mut cells, styles: sources.styles };
    let style = if lane.enabled { "Automation" } else { "Faint" };
    let ground_style = if row.on { hue("lane_sel", colour) } else { "Lane".to_owned() };
    ground(&mut canvas, area, timeline, None, look, &ground_style);
    let (lo, hi) = facts.range;
    let height = |value: f64| if (hi - lo).abs() > f64::EPSILON { ((value - lo) / (hi - lo)).clamp(0.0, 1.0) } else { 0.5 };
    if !lane.points.is_empty() {
        let played = lane.played();
        let values: Vec<Option<f64>> = (0..2 * i32::from(timeline.width))
            .map(|i| paw_types::automation::value_at(&played, timeline.axis.beat_of((f64::from(i) + 0.5) / 2.0)).map(height))
            .collect();
        curve(&mut canvas, area, i32::from(row.height), &values, timeline.curve, look, style);
    }
    let (w, h) = (i32::from(timeline.width), i32::from(row.height));
    for &(beat, value) in &lane.points {
        let x = timeline.axis.x_of(beat);
        if (0..w).contains(&x) {
            canvas.text(area, x, if height(value) >= 0.5 { 0 } else { h - 1 }, "◆", style);
        }
    }
    scope_edges(&mut canvas, area, timeline, look);
    BodyCells { cells, covered: Vec::new(), names: Vec::new() }
}

/// A curve over the rows of `area`, as `paw.draw.curve` draws it:
/// `values` holds its height (0 at the bottom, 1 at the top) at each half
/// column, none for no line.
fn curve(canvas: &mut Canvas, area: Area, rows: i32, values: &[Option<f64>], glyphs: CurveGlyphs, look: &Look, style: &str) {
    let glyphs = if look.ascii { CurveGlyphs::Line } else { glyphs };
    let width = area.w;
    let sub = match glyphs {
        CurveGlyphs::Line => {
            let set = if look.ascii { ["_", "-", "'"] } else { ["▁", "─", "▔"] };
            for column in 0..width {
                let Some(Some(value)) = usize::try_from(column * 2).ok().and_then(|i| values.get(i)) else {
                    continue;
                };
                let level = (rows * 3 - 1).min(steps_of(*value, rows * 3));
                canvas.text(area, column, rows - 1 - level / 3, set[usize::try_from(level % 3).unwrap_or(0)], style);
            }
            return;
        }
        CurveGlyphs::Braille => 4,
        CurveGlyphs::Sextant => 3,
    };
    let steps = rows * sub;
    let row_of = |value: f64| steps - 1 - (steps - 1).min(steps_of(value, steps));
    let mut cells: Vec<(i32, u32)> = Vec::new();
    let mut last: Option<i32> = None;
    for (sx, value) in (0..).zip(values) {
        let Some(row) = value.map(row_of) else {
            continue;
        };
        let (mut a, mut b) = (row, row);
        if let Some(last) = last {
            (a, b) = (row.min(last), row.max(last));
            if (row - last).abs() > 1 {
                if row > last {
                    a = last + 1;
                } else {
                    b = last - 1;
                }
            }
        }
        let side = sx % 2;
        for r in a..=b {
            let bit = match glyphs {
                CurveGlyphs::Braille => BRAILLE_DOTS[usize::try_from(side).unwrap_or(0)][usize::try_from(r % 4).unwrap_or(0)],
                _ => 1 << ((r % 3) * 2 + side),
            };
            let key = (r / sub) * width + sx / 2;
            match cells.iter_mut().find(|(at, _)| *at == key) {
                Some((_, bits)) => *bits += bit,
                None => cells.push((key, bit)),
            }
        }
        last = Some(row);
    }
    for (key, bits) in cells {
        let glyph = match glyphs {
            CurveGlyphs::Braille => char::from_u32(0x2800 + bits).unwrap_or(' '),
            _ => sextant(bits),
        };
        canvas.text(area, key % width, key / width, glyph.encode_utf8(&mut [0; 4]), style);
    }
}

/// The step of `value` (0 to 1, clamped) among `steps` steps.
#[expect(clippy::cast_possible_truncation, reason = "a value from 0 to 1 times the steps of a few rows")]
fn steps_of(value: f64, steps: i32) -> i32 {
    (value.clamp(0.0, 1.0) * f64::from(steps)).floor() as i32
}

/// The bit of each dot of a braille cell, by side and by row.
const BRAILLE_DOTS: [[u32; 4]; 2] = [[0x01, 0x02, 0x04, 0x40], [0x08, 0x10, 0x20, 0x80]];

/// The character of a set of sextants (`paw.draw.sextant`): bits 1 to 32
/// are top left, top right, middle left, middle right, bottom left and
/// bottom right.
fn sextant(bits: u32) -> char {
    match bits {
        0 => ' ',
        21 => '▌',
        42 => '▐',
        63 => '█',
        _ => {
            let skipped = u32::from(bits > 21) + u32::from(bits > 42);
            char::from_u32(0x1FB00 + bits - 1 - skipped).unwrap_or(' ')
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sextant_skips_the_halves_and_the_full_block() {
        let cases = [(0, ' '), (1, '\u{1FB00}'), (20, '\u{1FB13}'), (21, '▌'), (22, '\u{1FB14}'), (42, '▐'), (43, '\u{1FB28}'), (62, '\u{1FB3B}'), (63, '█')];
        for (bits, glyph) in cases {
            assert_eq!(sextant(bits), glyph, "the sextant of the bits {bits}");
        }
    }

    #[test]
    fn a_pan_is_centre_or_a_side_with_its_amount() {
        for (pan, text) in [(0.0, "C"), (0.004, "C"), (-0.3, "L30"), (1.0, "R100")] {
            assert_eq!(pan_text(pan), text, "the pan {pan}");
        }
    }
}

