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
//!
//! The text of a mark shows whole or not at all: it shows only when the
//! columns of the thing under the mark hold it. A clip also keeps two
//! columns of its own beside the text.

use std::collections::HashMap;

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
    /// The line of the first row of the window, where the text of a mark
    /// on a stretch of time goes: `rows` can hold only some rows.
    pub top: i32,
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
        let pieces = self.pieces();
        for mark in layers.flat_map(|layer| &layer.marks) {
            match mark.target {
                Target::Clip(clip) => {
                    for &(y, first, after) in pieces.get(&clip).into_iter().flatten() {
                        self.in_timeline(first, after, y, 1).keeping(CLIP_MARGIN).draw(mark, target, styles);
                    }
                }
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
                    let Ok(lines @ 1..) = u16::try_from(self.height - self.top) else { continue };
                    self.in_timeline(first, after, self.top, lines).draw(mark, target, styles);
                }
            }
        }
    }

    /// The cells of the columns from `first` up to `after` of the timeline,
    /// `lines` lines from the line `y` of the window.
    fn in_timeline(&self, first: i32, after: i32, y: i32, lines: u16) -> Spot {
        let x = first.max(0);
        Spot { x: self.lanes_x + x, y: self.y + y, w: after.min(self.width) - x, lines, from: first - x, to: after - x, margin: 0 }
    }

    /// Each piece of a clip that the rows draw, by the clip: the line of
    /// its row, its first column and the column after it.
    fn pieces(&self) -> HashMap<u64, Vec<(i32, i32, i32)>> {
        let mut pieces: HashMap<u64, Vec<(i32, i32, i32)>> = HashMap::new();
        for row in self.rows {
            for &(clip, (first, after)) in row.body.iter().flat_map(|body| &body.clips) {
                pieces.entry(clip).or_default().push((row.row.y, first, after));
            }
        }
        pieces
    }

    fn on_part(&self, mark: &Mark, part: u64, target: &mut dyn FoldTarget, styles: &dyn Fn(&str) -> Style) {
        for row in self.rows.iter().filter(|row| row.row.part == part) {
            let Some(at) = row.head.name_at else { continue };
            let w = row.head.cells.rect().w - at;
            Spot { x: self.heads_x + at, y: self.y + row.row.y, w, lines: 1, from: 0, to: w, margin: 0 }.draw(mark, target, styles);
        }
    }
}

/// The columns that a clip keeps of its own beside the text of a mark.
const CLIP_MARGIN: i32 = 2;

/// The cells that a mark goes on: `w` columns and `lines` lines from
/// `(x, y)` of the screen, the columns from `from` up to `to` of them
/// that the thing under the mark takes, and the columns that the thing
/// keeps beside the text. The columns can be out of the cells, for a clip
/// that the edge of the view cuts: then the edge cuts the text too.
struct Spot {
    x: i32,
    y: i32,
    w: i32,
    lines: u16,
    from: i32,
    to: i32,
    margin: i32,
}

impl Spot {
    fn keeping(self, margin: i32) -> Spot {
        Spot { margin, ..self }
    }

    /// Whether the thing under the mark holds all of `text` and its margin.
    fn holds(&self, text: &str) -> bool {
        text_width(text) + self.margin <= self.to - self.from
    }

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
        if !mark.text.is_empty() && self.holds(&mark.text) {
            canvas.text(Area { clip: Rect { h: 1, ..area.clip }, ..area }, at, 0, &mark.text, mark.style.as_str());
        }
        target.put(self.x, self.y, &cells);
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use paw_scene::cells::{Cell, Cells};
    use paw_scene::marks::{Mark, MarkLayer, MarkPlace, Target};

    use super::MarksPlace;
    use crate::grid::Style;
    use crate::painter::folds::FoldTarget;
    use crate::painter::time::TimeAxis;
    use crate::painter::window::{Line, PaintedRow, PlacedRow};
    use crate::painter::{BodyCells, HeadCells};
    use crate::rows::RowKind;

    /// The cells of a screen of 40 columns and 3 lines: heads in the first
    /// 20 columns, the timeline in the last 20.
    struct Screen(Cells);

    impl FoldTarget for Screen {
        fn under(&self, x: i32, y: i32, w: i32, h: u16) -> Cells {
            let mut out = Cells::new(u16::try_from(w).unwrap_or(0), h);
            for (i, cell) in out.cells.iter_mut().enumerate() {
                let i = i32::try_from(i).unwrap_or(0);
                *cell = self.cell(x + i % w, y + i / w).unwrap_or_default();
            }
            out
        }

        fn put(&mut self, x: i32, y: i32, cells: &Cells) {
            let w = i32::from(cells.width);
            for (i, cell) in (0..).zip(&cells.cells) {
                if let Some(at) = self.index(x + i % w, y + i / w) {
                    self.0.cells[at] = *cell;
                }
            }
        }
    }

    impl Screen {
        fn index(&self, x: i32, y: i32) -> Option<usize> {
            let (w, h) = (i32::from(self.0.width), i32::from(self.0.height));
            ((0..w).contains(&x) && (0..h).contains(&y)).then(|| usize::try_from(y * w + x).unwrap_or(0))
        }

        fn cell(&self, x: i32, y: i32) -> Option<Cell> {
            self.index(x, y).map(|at| self.0.cells[at])
        }

        fn line(&self, y: i32) -> String {
            (0..i32::from(self.0.width)).filter_map(|x| self.cell(x, y)).map(|cell| cell.ch).filter(|ch| *ch != '\0').collect()
        }
    }

    const BLANK: &str = "                    ";

    fn mark(target: Target, text: &str, place: MarkPlace) -> Mark {
        Mark { target, text: text.into(), style: "Mark".into(), place }
    }

    /// The first line of the screen after the marks of `layers`, in their
    /// order, on one row of the part 1: its head names it from column 3,
    /// and its timeline draws the clip 7 from column 2 up to `after` and
    /// the clip 8 from column 14 up to 17 (the beats at one column each).
    fn first_line(layers: &[MarkLayer], after: i32) -> String {
        let blank = || Cells::new(20, 1);
        let head = HeadCells { cells: blank(), hits: Vec::new(), meter: None, input: None, name_at: Some(3) };
        let body = BodyCells { cells: blank(), covered: Vec::new(), names: Vec::new(), clips: vec![(7, (2, after)), (8, (14, 17))], pictures: Vec::new() };
        let row = PaintedRow { row: PlacedRow { part: 1, line: Line::Row(RowKind::Part), y: 0, h: 1 }, head: Rc::new(head), body: Some(Rc::new(body)) };
        let rows = [row];
        let place = MarksPlace { rows: &rows, top: 0, heads_x: 0, lanes_x: 20, y: 0, axis: TimeAxis::plain(0.0, 1.0), width: 20, height: 3 };
        let mut screen = Screen(Cells::new(40, 3));
        for cell in &mut screen.0.cells {
            cell.ch = ' ';
        }
        place.draw(layers.iter(), &mut screen, &|_| Style::default());
        place.draw_times(layers.iter(), &mut screen, &|_| Style::default());
        screen.line(0)
    }

    fn layer(marks: Vec<Mark>) -> MarkLayer {
        MarkLayer { priority: 0, marks }
    }

    #[test]
    fn a_mark_shows_its_whole_text_at_its_place_or_no_text() {
        use MarkPlace::{End, Over, Start};
        let rows: Vec<(&str, Vec<MarkLayer>, i32, String)> = vec![
            ("a count at the end of a clip", vec![layer(vec![mark(Target::Clip(7), "12", End)])], 12, format!("{BLANK}          12        ")),
            ("a word at the start of a clip", vec![layer(vec![mark(Target::Clip(7), "ab", Start)])], 12, format!("{BLANK}  ab                ")),
            ("a style over a clip, with its word", vec![layer(vec![mark(Target::Clip(8), "s", Over)])], 12, format!("{BLANK}              s     ")),
            ("a count that the clip holds with two cells more", vec![layer(vec![mark(Target::Clip(7), "112", End)])], 7, format!("{BLANK}    112             ")),
            ("a count too wide for its clip", vec![layer(vec![mark(Target::Clip(7), "112", End)])], 6, format!("{BLANK}{BLANK}")),
            ("a wide character at the end of a clip", vec![layer(vec![mark(Target::Clip(7), "音", End)])], 12, format!("{BLANK}          音        ")),
            (
                "a later layer over the count of an earlier one",
                vec![layer(vec![mark(Target::Clip(7), "3", End)]), layer(vec![mark(Target::Clip(7), "9", End)])],
                12,
                format!("{BLANK}           9        "),
            ),
            ("a mark at the start of the name of a part", vec![layer(vec![mark(Target::Part(1), "▌", Start)])], 12, format!("   ▌                {BLANK}")),
            ("a mark at the end of the head of a part", vec![layer(vec![mark(Target::Part(1), "◆", End)])], 12, format!("                   ◆{BLANK}")),
            ("a word on a beat of no length", vec![layer(vec![mark(Target::Time { from: 5.0, to: 5.0 }, "x", Start)])], 12, format!("{BLANK}     x              ")),
            ("two letters on a beat of no length", vec![layer(vec![mark(Target::Time { from: 5.0, to: 5.0 }, "xy", Start)])], 12, format!("{BLANK}{BLANK}")),
        ];
        for (what, layers, after, want) in rows {
            assert_eq!(first_line(&layers, after), want, "{what}");
        }
    }
}
