//! The cells of one row as the Lua buffers draw on them: an area that
//! starts at a place of the row and changes only the cells of its clip
//! (`buf:sub`), and writes in the styles of highlight groups by name.

use paw_scene::cells::{Cells, Rect, Style, fit};

use super::Look;

/// A rectangle of the cells of a row, as `buf:sub` makes it: where it
/// starts, its width, and the cells that a write in it can change.
#[derive(Clone, Copy)]
pub(super) struct Area {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub clip: Rect,
}

impl Area {
    /// The whole of `cells`.
    pub(super) fn of(cells: &Cells) -> Area {
        let clip = cells.rect();
        Area { x: 0, y: 0, w: clip.w, clip }
    }

    pub(super) fn sub(&self, x: i32, y: i32, w: i32, h: i32) -> Area {
        let (x, y, w, h) = (self.x + x, self.y + y, w.max(0), h.max(0));
        Area { x, y, w, clip: Rect { x, y, w, h }.intersect(&self.clip) }
    }

    /// The area with its clip cut to the columns from `a` up to `b` of
    /// the area, as a clip cut by a scope draws.
    pub(super) fn cut(&self, a: i32, b: i32) -> Area {
        let (left, right) = (self.clip.x.max(self.x + a), (self.clip.x + self.clip.w).min(self.x + b));
        Area { clip: Rect { x: left, w: (right - left).max(0), ..self.clip }, ..*self }
    }
}

/// The cells of one row and the styles of the highlight groups by name.
pub(super) struct Canvas<'a> {
    pub cells: &'a mut Cells,
    pub styles: &'a dyn Fn(&str) -> Style,
}

impl Canvas<'_> {
    /// Write `text` at `x, y` of `area`, in the style of `group`, or
    /// keeping the style of each cell with none.
    pub(super) fn text<'g>(&mut self, area: Area, x: i32, y: i32, text: &str, group: impl Into<Option<&'g str>>) {
        let style = group.into().map_or_else(Style::default, |group| (self.styles)(group));
        self.cells.text(area.clip, area.x + x, area.y + y, text, style);
    }

    /// Fill a rectangle of `area` with `glyph` in the style of `group`. A
    /// glyph of none keeps the characters (`buf:fill` with `nil`).
    pub(super) fn paint(&mut self, area: Area, rect: Rect, glyph: Option<char>, group: &str) {
        let style = (self.styles)(group);
        self.cells.fill(area.clip, Rect { x: area.x + rect.x, y: area.y + rect.y, ..rect }, glyph, style);
    }

    /// Fill a rectangle of `area` with blanks in the style of `group`.
    pub(super) fn fill(&mut self, area: Area, x: i32, y: i32, w: i32, h: i32, group: &str) {
        self.paint(area, Rect { x, y, w, h }, Some(' '), group);
    }

    /// The role `label`: `text` cut or filled to the width of the area.
    pub(super) fn label(&mut self, area: Area, text: &str, style: &str, look: &Look) {
        let text = fit(text, area.w, &look.ellipsis);
        self.text(area, 0, 0, &text, style);
    }
}
