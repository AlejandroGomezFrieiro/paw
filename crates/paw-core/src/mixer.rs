//! The painter of the mixer: the columns of its strips, drawn from the row
//! map of the window, the model and the description of the view
//! (`views/mixer_description.tl`), as `views/mixer.tl` and
//! `views/mixer_strip.tl` draw them in Lua. The view gives the painter its
//! body under the title bar, and draws the body itself when the painter
//! declines the window ([`Decline`]). The meters and the peaks are live
//! parts of the kernel ([`StripLive`]), and the rows of a strip that `j`
//! and `k` move along are the rows of [`rows`].

mod frame;
mod live;
pub(crate) mod rows;
mod strip;
#[cfg(test)]
mod tests;
pub(crate) mod title;

use paw_scene::cells::{Cells, Rect, Style};
use paw_scene::description::{Content, ViewDescription};
use serde::Serialize;
use thiserror::Error;

use crate::grid::Grid;
use crate::model::Id;

pub(crate) use frame::{Frame, Kept, Placed, paint, repaint};
pub(crate) use frame::Entry;
pub(crate) use live::{StripLevels, StripLive};
pub(crate) use strip::Facts;
pub(crate) use rows::{Here, RowMark};

/// Why the painter does not draw a window of the mixer: the view draws it.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub(crate) enum Decline {
    #[error("the description of the mixer has no strip, no meter or lacks a glyph")]
    NoLook,
    #[error("no palette of the colors of the parts yet")]
    NoPalette,
    #[error("a VCA")]
    Vca,
    #[error("a folder")]
    Folder,
    #[error("a strip of a lane")]
    LaneStrip,
    #[error("a frozen part")]
    Frozen,
    #[error("the return row of a subproject")]
    Return,
    #[error("the macros of a chain")]
    Macros,
    #[error("the columns scroll")]
    Scrolled,
}

/// The glyphs and the colors of the description of the mixer.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub h: String,
    pub tl: String,
    pub tr: String,
    pub more: String,
    pub strip_sep: char,
    pub closed: String,
    pub out: String,
    pub dot: String,
    pub send: String,
    pub send_in: String,
    pub bypass: String,
    pub mark: String,
    pub fader_rail: char,
    pub zero: String,
    pub fader: String,
    pub v: char,
    pub full: String,
    pub peak: String,
    pub upper: String,
    pub pan_rail: String,
    pub pan_mark: String,
    pub ellipsis: String,
    /// The eight blocks from the lowest.
    pub eighths: Vec<String>,
    pub hues: Vec<String>,
}

impl Look {
    /// The look that `description` gives: none when it has no column of
    /// the widgets `strip` and `meter`, no hues, or lacks a glyph.
    pub(crate) fn of(description: &ViewDescription) -> Result<Self, Decline> {
        let has = |content: Content| description.columns.iter().any(|column| column.content == content);
        if !has(Content::Strip) || !has(Content::Meter) || description.hues.is_empty() {
            return Err(Decline::NoLook);
        }
        let glyph = |name: &str| description.glyphs.get(name).cloned().ok_or(Decline::NoLook);
        let one = |name: &str| -> Result<char, Decline> {
            let text = glyph(name)?;
            let mut chars = text.chars();
            match (chars.next(), chars.next()) {
                (Some(c), None) => Ok(c),
                _ => Err(Decline::NoLook),
            }
        };
        let eighths: Vec<String> = glyph("eighths")?.chars().map(String::from).collect();
        if eighths.len() != 8 {
            return Err(Decline::NoLook);
        }
        Ok(Look {
            h: glyph("h")?,
            tl: glyph("tl")?,
            tr: glyph("tr")?,
            more: glyph("more")?,
            strip_sep: one("strip_sep")?,
            closed: glyph("closed")?,
            out: glyph("out")?,
            dot: glyph("dot")?,
            send: glyph("send")?,
            send_in: glyph("send_in")?,
            bypass: glyph("bypass")?,
            mark: glyph("mark")?,
            fader_rail: one("fader_rail")?,
            zero: glyph("zero")?,
            fader: glyph("fader")?,
            v: one("v")?,
            full: glyph("full")?,
            peak: glyph("peak")?,
            upper: glyph("upper")?,
            pan_rail: glyph("pan_rail")?,
            pan_mark: glyph("pan_mark")?,
            ellipsis: glyph("ellipsis")?,
            eighths,
            hues: description.hues.clone(),
        })
    }
}

/// What a press on cells of the mixer does: its kind (`strip`, `output`,
/// `insert`, `send`, `fader`, `volume`, `pan`, `flag`, `peak`), the part,
/// and the place of the insert or the send, or the switch.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "MixerHitAction")]
pub(crate) struct HitAction {
    pub kind: &'static str,
    pub part: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flag: Option<&'static str>,
}

/// Cells of the mixer that a press reaches, in the lines and columns of
/// its body.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "MixerHit")]
pub(crate) struct Hit {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub action: HitAction,
}

/// Cells that the painter draws on: the grid of the screen, or the cells
/// of a test.
pub(crate) trait Surface {
    fn text(&mut self, clip: Rect, x: i32, y: i32, text: &str, style: Style) -> i32;
    fn fill(&mut self, clip: Rect, area: Rect, ch: Option<char>, style: Style);
}

impl Surface for Grid {
    fn text(&mut self, clip: Rect, x: i32, y: i32, text: &str, style: Style) -> i32 {
        Grid::text(self, clip, x, y, text, style)
    }

    fn fill(&mut self, clip: Rect, area: Rect, ch: Option<char>, style: Style) {
        Grid::fill(self, clip, area, ch, style);
    }
}

impl Surface for Cells {
    fn text(&mut self, clip: Rect, x: i32, y: i32, text: &str, style: Style) -> i32 {
        Cells::text(self, clip, x, y, text, style)
    }

    fn fill(&mut self, clip: Rect, area: Rect, ch: Option<char>, style: Style) {
        Cells::fill(self, clip, area, ch, style);
    }
}

/// A rectangle of the surface as `buf:sub` makes it: where it starts, its
/// size, and the cells that a write in it can change.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub clip: Rect,
}

impl Area {
    /// The part of the area at `x, y`, `w` by `h`, clipped to it.
    fn sub(&self, x: i32, y: i32, w: i32, h: i32) -> Area {
        let (x, y, w, h) = (self.x + x, self.y + y, w.max(0), h.max(0));
        Area { x, y, w, h, clip: Rect { x, y, w, h }.intersect(&self.clip) }
    }
}

/// A surface with the styles of the highlight groups by name: it writes
/// as the Lua buffers do, and keeps the hit regions.
pub(crate) struct Pen<'a, S: Surface> {
    pub surface: &'a mut S,
    pub styles: &'a dyn Fn(&str) -> Style,
    /// The hits in the coordinates of `origin`.
    pub hits: Vec<Hit>,
    pub origin: (i32, i32),
}

impl<S: Surface> Pen<'_, S> {
    /// Write `text` at `x, y` of `area` in the style of `group`, or with
    /// the style of each cell kept with none. Gives the columns it takes.
    fn text(&mut self, area: Area, x: i32, y: i32, text: &str, group: Option<&str>) -> i32 {
        let style = group.map_or_else(Style::default, |group| (self.styles)(group));
        self.surface.text(area.clip, area.x + x, area.y + y, text, style)
    }

    /// Fill a rectangle of `area` with `glyph` in the style of `group`. A
    /// glyph of none keeps the characters.
    fn fill(&mut self, area: Area, rect: Rect, glyph: Option<char>, group: &str) {
        let style = (self.styles)(group);
        self.surface.fill(area.clip, Rect { x: area.x + rect.x, y: area.y + rect.y, ..rect }, glyph, style);
    }

    /// Take the attributes off the cells of `rect` of `area`, as the cells
    /// of a frame drawn whole have none. A frame that draws over the one
    /// before (a move of the cursor) must not keep them.
    fn plain(&mut self, area: Area, rect: Rect) {
        let style = Style { off: u8::MAX, ..Style::default() };
        self.surface.fill(area.clip, Rect { x: area.x + rect.x, y: area.y + rect.y, ..rect }, None, style);
    }

    /// A hit region at `x, y` of `area`.
    fn hit(&mut self, area: Area, rect: Rect, action: HitAction) {
        let (x, y) = (area.x + rect.x - self.origin.0, area.y + rect.y - self.origin.1);
        self.hits.push(Hit { x, y, w: rect.w, h: rect.h, action });
    }
}

/// The text of a level in dB in a few cells (`paw.draw.db_text`): `-inf`,
/// `-4.0`, `+2.5`.
pub(crate) fn db_text(db: f64) -> String {
    if db <= -100.0 {
        return "-inf".to_owned();
    }
    if db > 0.05 { format!("+{db:.1}") } else { format!("{db:.1}") }
}

/// Where the cap of a fader is for the level `volume` in dB, from 0 at the
/// bottom to 1 at the top: most of its travel is the top twenty dB.
pub(crate) fn fader_position(volume: f64) -> f64 {
    ((volume + 60.0) / 66.0).clamp(0.0, 1.0).powf(2.5)
}

/// Where a level meter reaches for the linear peak `peak`, from 0 to 1
/// (`paw.draw.meter_position`). The meter has its own law: the dB marks of
/// the mixer name its levels as they name the fader's, so a peak of -6 dB
/// reaches the mark `-6`.
pub(crate) fn meter_position(peak: f64) -> f64 {
    fader_position(20.0 * peak.max(1e-6).log10())
}

/// The row of a fader `rows` tall, from the bottom, of the level `volume`.
fn fader_row(volume: f64, rows: i32) -> i32 {
    row_of(fader_position(volume), rows)
}

/// The row from the bottom of the place `at` (0 to 1) of a travel `rows`
/// tall.
fn row_of(at: f64, rows: i32) -> i32 {
    round(at.clamp(0.0, 1.0) * f64::from(rows - 1))
}

/// `value` to the nearest whole number, the halves up, as Lua's
/// `math.floor(value + 0.5)`.
fn round(value: f64) -> i32 {
    whole(value + 0.5)
}

/// The whole number under `value`: a count of cells, far inside `i32`.
#[expect(clippy::cast_possible_truncation, reason = "a count of cells of the screen, far inside i32")]
fn whole(value: f64) -> i32 {
    value.floor() as i32
}
