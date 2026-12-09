//! The marks of the layers of the arrange view (`paw.view.set_marks`)
//! over the rows that the painter drew. The kernel keeps the marks and
//! draws them on each frame, also a frame of a move of the cursor, with no
//! call to the module that gave them.
//!
//! - A mark on a clip goes on the first line of each piece of the clip
//!   that a row of its part draws.
//! - A mark on a part goes on the first line of its head, from the column
//!   before its name.
//! - A mark on a stretch of time goes down the timeline from the first
//!   row to the master, from the column of its start to the column of its end (one
//!   column at least), with its text on the first line.

use paw_scene::cells::{Cells, Rect, text_width};
use paw_scene::marks::{Mark, MarkLayer, MarkPlace, Target};

use super::canvas::{Area, Canvas};
use super::folds::FoldTarget;
use super::time::TimeAxis;
use super::window::PaintedRow;
use crate::grid::Style;

/// Where the marks of a window go: the rows that the painter drew, the
/// first column of the heads and of the timeline, the first line of the
/// window, the axis and the width of the timeline, and the lines of the
/// timeline down to the master.
pub(crate) struct MarksPlace<'a> {
    pub rows: &'a [PaintedRow],
    pub heads_x: i32,
    pub lanes_x: i32,
    pub y: i32,
    pub axis: TimeAxis<'a>,
    pub width: i32,
    pub height: i32,
}

impl MarksPlace<'_> {
    /// Draw the marks on a clip or a part of each layer of `layers`, in
    /// their order, on `target` (cells of the screen, from the first line of the window).
    pub(crate) fn draw<'l>(&self, layers: impl Iterator<Item = &'l MarkLayer>, target: &mut dyn FoldTarget, styles: &dyn Fn(&str) -> Style) {
        for mark in layers.flat_map(|layer| &layer.marks) {
            match mark.target {
                Target::Clip(clip) => self.on_clip(mark, clip, target, styles),
                Target::Part(part) => self.on_part(mark, part, target, styles),
                Target::Time { .. } => {}
            }
        }
    }

    /// Draw the marks on a stretch of time of each layer of `layers`, over
    /// all else that the window shows: the cursor, the selection and the
    /// folds.
    pub(crate) fn draw_times<'l>(&self, layers: impl Iterator<Item = &'l MarkLayer>, target: &mut dyn FoldTarget, styles: &dyn Fn(&str) -> Style) {
        for mark in layers.flat_map(|layer| &layer.marks) {
            match mark.target {
                Target::Clip(_) | Target::Part(_) => {}
                Target::Time { from, to } => {
                    let first = self.axis.x_of(from);
                    let after = (first + 1).max(self.axis.x_of(to));
                    let top = self.rows.first().map_or(0, |row| row.row.y);
                    let Ok(lines @ 1..) = u16::try_from(self.height - top) else { continue };
                    self.in_timeline(first, after, top, lines).draw(mark, target, styles);
                }
            }
        }
    }

    /// The cells of the columns from `first` up to `after` of the timeline,
    /// `lines` lines from the line `y` of the window.
    fn in_timeline(&self, first: i32, after: i32, y: i32, lines: u16) -> Spot {
        let x = first.max(0);
        Spot { x: self.lanes_x + x, y: self.y + y, w: after.min(self.width) - x, lines, from: first - x, to: after - x }
    }

    fn on_clip(&self, mark: &Mark, clip: u64, target: &mut dyn FoldTarget, styles: &dyn Fn(&str) -> Style) {
        for row in self.rows {
            let Some(body) = &row.body else { continue };
            for &(_, (first, after)) in body.clips.iter().filter(|(id, _)| *id == clip) {
                self.in_timeline(first, after, row.row.y, 1).draw(mark, target, styles);
            }
        }
    }

    fn on_part(&self, mark: &Mark, part: u64, target: &mut dyn FoldTarget, styles: &dyn Fn(&str) -> Style) {
        for row in self.rows.iter().filter(|row| row.row.part == part) {
            let Some(at) = row.head.name_at else { continue };
            let w = row.head.cells.rect().w - at;
            Spot { x: self.heads_x + at, y: self.y + row.row.y, w, lines: 1, from: 0, to: w }.draw(mark, target, styles);
        }
    }
}

/// The cells that a mark goes on: `w` columns and `lines` lines from
/// `(x, y)` of the screen, and the columns from `from` up to `to` of them
/// that the thing under the mark takes. They can be out of the cells, for
/// a clip that the edge of the view cuts: then the text is cut too.
struct Spot {
    x: i32,
    y: i32,
    w: i32,
    lines: u16,
    from: i32,
    to: i32,
}

impl Spot {
    fn draw(&self, mark: &Mark, target: &mut dyn FoldTarget, styles: &dyn Fn(&str) -> Style) {
        if self.w <= 0 || self.lines == 0 {
            return;
        }
        let mut cells: Cells = target.under(self.x, self.y, self.w, self.lines);
        let mut canvas = Canvas { cells: &mut cells, styles };
        let area = Area::of(canvas.cells);
        let at = match mark.place {
            MarkPlace::Start => self.from,
            MarkPlace::Over => {
                canvas.paint(area, Rect { x: 0, y: 0, w: self.w, h: i32::from(self.lines) }, None, &mark.style);
                self.from
            }
            MarkPlace::End => self.to - text_width(&mark.text),
        };
        if !mark.text.is_empty() {
            canvas.text(Area { clip: Rect { h: 1, ..area.clip }, ..area }, at, 0, &mark.text, mark.style.as_str());
        }
        target.put(self.x, self.y, &cells);
    }
}
