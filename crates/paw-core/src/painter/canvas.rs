//! The cells that the painter and the mixer draw on, as the Lua buffers
//! draw on them: an area that starts at a place and changes only the
//! cells of its clip (`buf:sub`), and writes in the styles of highlight
//! groups by name.

use paw_scene::cells::{Cells, Rect, Style, fit};

use super::Look;
use crate::grid::Grid;

/// Cells that the painter draws on: the grid of the screen, or the cells
/// of a row or of a test.
pub(crate) trait Surface {
    /// Write `text` at `x, y`, inside `clip`. Gives the columns it takes.
    fn text(&mut self, clip: Rect, x: i32, y: i32, text: &str, style: Style) -> i32;
    /// Fill `area` inside `clip` with `ch` in `style`. A `ch` of none
    /// keeps the characters.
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

/// A rectangle of the cells, as `buf:sub` makes it: where it starts, its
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
    /// The whole of `cells`.
    pub(crate) fn of(cells: &Cells) -> Area {
        let clip = cells.rect();
        Area { x: 0, y: 0, w: clip.w, h: clip.h, clip }
    }

    /// The whole of `rect`.
    pub(crate) fn whole(rect: Rect) -> Area {
        Area { x: rect.x, y: rect.y, w: rect.w, h: rect.h, clip: rect }
    }

    /// The part of the area at `x, y`, `w` by `h`, clipped to it.
    pub(crate) fn sub(&self, x: i32, y: i32, w: i32, h: i32) -> Area {
        let (x, y, w, h) = (self.x + x, self.y + y, w.max(0), h.max(0));
        Area { x, y, w, h, clip: Rect { x, y, w, h }.intersect(&self.clip) }
    }

    /// The area with its clip cut to the columns from `a` up to `b` of
    /// the area, as a clip cut by a scope draws.
    pub(crate) fn cut(&self, a: i32, b: i32) -> Area {
        let (left, right) = (self.clip.x.max(self.x + a), (self.clip.x + self.clip.w).min(self.x + b));
        Area { clip: Rect { x: left, w: (right - left).max(0), ..self.clip }, ..*self }
    }
}

/// The cells of a surface and the styles of the highlight groups by name.
pub(crate) struct Canvas<'a, S: Surface = Cells> {
    pub cells: &'a mut S,
    pub styles: &'a dyn Fn(&str) -> Style,
}

impl<S: Surface> Canvas<'_, S> {
    /// Write `text` at `x, y` of `area`, in the style of `group`, or
    /// keeping the style of each cell with none.
    pub(crate) fn text<'g>(&mut self, area: Area, x: i32, y: i32, text: &str, group: impl Into<Option<&'g str>>) {
        let style = group.into().map_or_else(Style::default, |group| (self.styles)(group));
        self.cells.text(area.clip, area.x + x, area.y + y, text, style);
    }

    /// Fill a rectangle of `area` with `glyph` in the style of `group`. A
    /// glyph of none keeps the characters (`buf:fill` with `nil`).
    pub(crate) fn paint(&mut self, area: Area, rect: Rect, glyph: Option<char>, group: &str) {
        let style = (self.styles)(group);
        self.cells.fill(area.clip, Rect { x: area.x + rect.x, y: area.y + rect.y, ..rect }, glyph, style);
    }

    /// Fill a rectangle of `area` with blanks in the style of `group`.
    pub(crate) fn fill(&mut self, area: Area, x: i32, y: i32, w: i32, h: i32, group: &str) {
        self.paint(area, Rect { x, y, w, h }, Some(' '), group);
    }

    /// Take the attributes off the cells of `rect` of `area`, as the cells
    /// of a frame drawn whole have none. A frame that draws over the one
    /// before (a move of the cursor) must not keep them.
    pub(crate) fn plain(&mut self, area: Area, rect: Rect) {
        let style = Style { off: u8::MAX, ..Style::default() };
        self.cells.fill(area.clip, Rect { x: area.x + rect.x, y: area.y + rect.y, ..rect }, None, style);
    }

    /// The role `label`: `text` cut or filled to the width of the area.
    pub(crate) fn label(&mut self, area: Area, text: &str, style: &str, look: &Look) {
        let text = fit(text, area.w, &look.ellipsis);
        self.text(area, 0, 0, &text, style);
    }
}
