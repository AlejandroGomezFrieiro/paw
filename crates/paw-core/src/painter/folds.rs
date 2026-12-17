//! The time folds and the closed block folds over the rows of a window, as
//! `draw_time_folds` and `draw_block_folds` of
//! `runtime/lua/paw/views/arrange.tl` draw them: a narrow column for each
//! closed time fold with its label on the rows of the parts, and a frame
//! over the rows and the time of each closed block with its name, its
//! bars, its parts and a line of overview for each part. The cursor on a
//! fold marks it. They go over the rows each frame, also a frame of a
//! move of the cursor.

use paw_scene::cells::{Cells, Rect, fit, text_width};

use super::canvas::{Area, Canvas};
use super::group::clip_columns;
use super::time::TimeAxis;
use super::{Line, Look, PlacedRow};
use crate::cast;
use crate::model::{Id, Project};
use crate::rows::{BlockFold, RowKind, TimeFold};

/// How far a beat can be off the edge of a fold and still be on it.
const EPS: f64 = 1e-9;

/// The cells that the folds go over, in the columns and the lines of the
/// timeline of the window. A fold restyles them as a fill of a view does:
/// what it does not set, such as a bold letter under it, stays.
pub(crate) trait FoldTarget {
    /// The cells of `w` columns and `h` lines from `(x, y)` as they are
    /// now: blank where they are off the timeline.
    fn under(&self, x: i32, y: i32, w: i32, h: u16) -> Cells;
    /// Put `cells` with their first cell at `(x, y)`.
    fn put(&mut self, x: i32, y: i32, cells: &Cells);
}

/// The cursor that a fold marks: its part, its beat, and its highlight
/// group.
#[derive(Clone, Copy)]
pub(crate) struct FoldCursor<'a> {
    pub part: Id,
    pub beat: f64,
    pub style: &'a str,
}

/// The folds of a window over its rows: the rows of the parts in the lines
/// of the window (without the master), the axis and the columns of its
/// timeline, its closed time folds and closed blocks, and the cursor.
pub(crate) struct FoldPaint<'a> {
    pub rows: &'a [PlacedRow],
    pub axis: TimeAxis<'a>,
    pub width: i32,
    pub time_folds: &'a [TimeFold],
    pub blocks: &'a [BlockFold],
    pub cursor: Option<FoldCursor<'a>>,
}

impl FoldPaint<'_> {
    /// Draw the time folds, then the blocks, on `target`.
    pub(crate) fn draw(&self, target: &mut dyn FoldTarget, project: &Project, look: &Look, styles: &dyn Fn(&str) -> crate::grid::Style) {
        for fold in self.time_folds {
            self.time_fold(fold, look, styles, target);
        }
        for block in self.blocks {
            self.block(block, project, look, styles, target);
        }
    }

    /// Whether the cursor is on `part` at a beat from `from` up to `to`.
    fn cursor_in(&self, part: Option<Id>, from: f64, to: f64) -> Option<&str> {
        let cursor = self.cursor?;
        let on = part.is_none_or(|part| part == cursor.part) && cursor.beat >= from - EPS && cursor.beat < to - EPS;
        on.then_some(cursor.style)
    }

    /// The column of the time fold `fold` down each row, its label on the
    /// rows of the parts, and the cursor on the row of its part there.
    fn time_fold(&self, fold: &TimeFold, look: &Look, styles: &dyn Fn(&str) -> crate::grid::Style, target: &mut dyn FoldTarget) {
        let x0 = self.axis.x_of(fold.from);
        let w = i32::try_from(fold.cells).unwrap_or(i32::MAX);
        if x0 >= self.width || x0 + w <= 0 {
            return;
        }
        let label = fit(&fold.label, (w - 1).max(1), &look.ellipsis);
        let cursor = self.cursor_in(None, fold.from, fold.to);
        for row in self.rows {
            let mut cells = target.under(x0, row.y, w, row.h);
            let area = Area::of(&cells);
            let mut canvas = Canvas { cells: &mut cells, styles };
            canvas.fill(area, 0, 0, w, i32::from(row.h), "TimeFoldBody");
            if row.line == Line::Row(RowKind::Part) {
                canvas.text(area, 1, 0, &label, "TimeFold");
                if let Some(style) = cursor.filter(|_| self.cursor.is_some_and(|c| c.part == row.part)) {
                    canvas.paint(area, Rect { x: 0, y: 0, w, h: 1 }, None, style);
                }
            }
            target.put(x0, row.y, &cells);
        }
    }

    /// The frame of the closed block `block` over the rows of its parts.
    fn block(&self, block: &BlockFold, project: &Project, look: &Look, styles: &dyn Fn(&str) -> crate::grid::Style, target: &mut dyn FoldTarget) {
        let x0 = self.axis.x_of(block.from).max(0);
        let x1 = self.axis.x_of(block.to).min(self.width);
        if x1 <= x0 {
            return;
        }
        let members: Vec<&PlacedRow> = self.rows.iter().filter(|row| block.parts.contains(&row.part)).collect();
        let (Some(first), Some(last)) = (members.first(), members.last()) else { return };
        let (top, bottom) = (first.y, last.y + i32::from(last.h) - 1);
        let w = x1 - x0;
        let overview_line = |row: &PlacedRow| {
            let y = if row.y == top { row.y + 1 } else { row.y };
            (row.line == Line::Row(RowKind::Part) && y < row.y + i32::from(row.h)).then_some(y)
        };
        let lines: Vec<(i32, Id)> = members.iter().filter_map(|row| overview_line(row).map(|y| (y, row.part))).collect();
        let cursor = self.cursor_in(None, block.from, block.to).filter(|_| self.cursor.is_some_and(|c| block.parts.contains(&c.part)));
        let span = Some((block.from, block.to));
        for row in self.rows.iter().filter(|row| row.y + i32::from(row.h) > top && row.y <= bottom) {
            let member = block.parts.contains(&row.part);
            let mut cells = target.under(x0, row.y, if member { w } else { 1 }, row.h);
            let area = Area::of(&cells);
            let mut canvas = Canvas { cells: &mut cells, styles };
            if member {
                canvas.plain(area, Rect { x: 0, y: 0, w, h: i32::from(row.h) });
                canvas.fill(area, 0, 0, w, i32::from(row.h), "TimeFoldBody");
                for &(y, part) in lines.iter().filter(|(y, _)| *y >= row.y && *y < row.y + i32::from(row.h)) {
                    let Some(shown) = project.part(part) else { continue };
                    for (from, to) in clip_columns(shown, self.axis, x1, span) {
                        let from = from.max(x0 + 1);
                        let count = cast::count(to - from);
                        canvas.text(area, from - x0, y - row.y, &look.overview.repeat(count), "TimeFoldBody");
                    }
                }
            }
            for y in (top + 1).max(row.y)..=bottom.min(row.y + i32::from(row.h) - 1) {
                canvas.text(area, 0, y - row.y, &look.frame.down, "TimeFold");
            }
            if (row.y..row.y + i32::from(row.h)).contains(&top) && member {
                canvas.text(area, 0, top - row.y, &block_top(block, project, look, w), "TimeFold");
                if let Some(style) = cursor {
                    canvas.paint(area, Rect { x: 0, y: top - row.y, w, h: 1 }, None, style);
                }
            }
            if bottom > top && member && (row.y..row.y + i32::from(row.h)).contains(&bottom) && !lines.iter().any(|&(y, _)| y == bottom) {
                let hint = if block.parts.len() > 1 { format!(" za opens {} znn enters ", look.dot) } else { String::new() };
                let edge = format!("{}{}{hint}", look.frame.bottom_left, look.frame.across);
                let edge = if text_width(&edge) > w { format!("{}{}", look.frame.bottom_left, look.frame.across) } else { edge };
                let rest = usize::try_from((w - text_width(&edge)).max(0)).unwrap_or(0);
                canvas.text(area, 0, bottom - row.y, &format!("{edge}{}", look.frame.across.repeat(rest)), "TimeFold");
            }
            target.put(x0, row.y, &cells);
        }
    }
}

/// The names of the parts of a block fold that are still there: `Piano,
/// Pad`, or with more than three, the first and how many more: `Piano +4`.
fn part_names(project: &Project, parts: &[Id]) -> (String, usize) {
    let names: Vec<&str> = parts.iter().filter_map(|&id| project.part(id)).map(|part| part.name.as_str()).collect();
    let text = if names.len() > 3 { format!("{} +{}", names[0], names.len() - 1) } else { names.join(", ") };
    (text, names.len())
}

/// The top edge of a closed block fold, `width` cells wide: `╭▸`, its
/// name, its bars and its parts, then `─` to its end. Where it does not
/// fit, the parts go first (their names, then how many), then the bars;
/// the name stays. A name made of the parts does not name them again.
fn block_top(block: &BlockFold, project: &Project, look: &Look, width: i32) -> String {
    let head = format!("{}{} ", look.frame.top_left, look.closed);
    let sep = format!(" {} ", look.dot);
    let name = &block.name;
    let bars = format!("{}{}", block.bars, if block.bars == 1 { " bar" } else { " bars" });
    let (names, count) = part_names(project, &block.parts);
    let mut choices = Vec::with_capacity(3);
    if !name.as_bytes().starts_with(names.as_bytes()) {
        choices.push(format!("{name}{sep}{bars}{sep}{names}"));
        choices.push(format!("{name}{sep}{bars}{sep}{count}{}", if count == 1 { " part" } else { " parts" }));
    }
    choices.push(format!("{name}{sep}{bars}"));
    for text in choices {
        let line = format!("{head}{text} ");
        let used = text_width(&line);
        if used <= width {
            let rest = cast::count(width - used);
            return format!("{line}{}", look.frame.across.repeat(rest));
        }
    }
    fit(&format!("{head}{name}"), width, &look.ellipsis)
}
