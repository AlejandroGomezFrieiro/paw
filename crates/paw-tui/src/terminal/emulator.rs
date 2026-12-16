//! A terminal for the tests: what is written replayed onto a screen of
//! cells, as a terminal shows it. It knows what paw writes: the cursor's
//! moves, SGR, clearing. It passes over the other sequences.
//!
//! A move of the cursor stops at the edges of the screen, and text wraps
//! at the right edge, as in a terminal. It is stricter than a terminal where paw must not trust one. A control
//! character outside a sequence is a failure: paw sends a mark in place of
//! it. A character of no width is a failure too, except a combining mark that
//! a cell keeps (`Combining::keeps`) right after the character of its cell.
//! After a
//! character that is not ASCII the cursor is not known, because a terminal
//! can count its width in another way: the next character must come after a
//! move of the cursor.

use paw_core::grid::{self, Color, Grid};
use paw_scene::cells::Combining;

use super::Pen;

pub(super) const PLAIN: Pen = (Color::Default, Color::Default, 0);

fn wide(c: char) -> bool {
    matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFF00..=0xFF60)
}

fn zero_width(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x200B..=0x200F | 0xFE00..=0xFE0F)
}

pub(super) struct Screen {
    width: usize,
    pub(super) cells: Vec<(char, Combining, Pen)>,
    /// The cell of the character written last, while a combining mark can
    /// still join it.
    last: Option<usize>,
    /// Where the cursor is, or `None` after a character that a terminal
    /// can count in another way.
    at: Option<(usize, usize)>,
    pen: Pen,
}

impl Screen {
    pub(super) fn new(width: usize, height: usize) -> Screen {
        Screen { width, cells: vec![(' ', Combining::NONE, PLAIN); width * height], last: None, at: Some((0, 0)), pen: PLAIN }
    }

    /// A screen of that size that shows something else than paw's frames,
    /// as a terminal does after it took a new size.
    pub(super) fn left_over(width: usize, height: usize) -> Screen {
        Screen { cells: vec![('?', Combining::NONE, PLAIN); width * height], ..Screen::new(width, height) }
    }

    pub(super) fn feed(&mut self, bytes: &[u8]) {
        let text = std::str::from_utf8(bytes).expect("UTF-8");
        let mut chars = text.chars().peekable();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                self.last = None;
                if chars.next() != Some('[') {
                    continue;
                }
                let mut params = String::new();
                let mut last = ' ';
                for n in chars.by_ref() {
                    if ('@'..='~').contains(&n) {
                        last = n;
                        break;
                    }
                    params.push(n);
                }
                self.csi(&params, last);
                continue;
            }
            assert!(grid::visible(c) == c, "the control character {c:?} reached the terminal");
            if let Some(last) = self.last
                && Combining::keeps(c)
            {
                self.cells[last].1 = self.cells[last].1.with(c);
                continue;
            }
            assert!(!zero_width(c), "the character of no width {c:?} reached the terminal");
            let at = self.at.unwrap_or_else(|| panic!("{c:?} written where the terminal can count the cursor in another way"));
            let (x, y) = self.wrap(at, 1 + usize::from(wide(c)));
            self.cells[y * self.width + x] = (c, Combining::NONE, self.pen);
            self.last = Some(y * self.width + x);
            if wide(c) {
                self.cells[y * self.width + x + 1] = ('\0', Combining::NONE, self.pen);
            }
            self.at = c.is_ascii().then_some((x + 1, y));
        }
    }

    /// Where a character `width` cells wide that comes at `at` goes: on the
    /// next row when it does not fit before the right edge, and the screen
    /// goes up a row when that row is under the last.
    fn wrap(&mut self, (x, y): (usize, usize), width: usize) -> (usize, usize) {
        if x + width <= self.width {
            return (x, y);
        }
        let height = self.cells.len() / self.width;
        if y + 1 < height {
            return (0, y + 1);
        }
        self.cells.drain(..self.width);
        self.cells.extend(std::iter::repeat_n((' ', Combining::NONE, PLAIN), self.width));
        (0, y)
    }

    fn csi(&mut self, params: &str, last: char) {
        match last {
            'H' => {
                let mut it = params.split(';').map(|p| p.parse::<usize>().unwrap_or(1));
                let (row, col) = (it.next().unwrap_or(1), it.next().unwrap_or(1));
                let height = self.cells.len() / self.width;
                self.at = Some((col.clamp(1, self.width) - 1, row.clamp(1, height) - 1));
            }
            'J' if params == "2" => self.cells.fill((' ', Combining::NONE, PLAIN)),
            'm' => {
                let numbers: Vec<u32> = params.split(';').map(|p| p.parse().unwrap_or(0)).collect();
                let mut it = numbers.into_iter();
                while let Some(n) = it.next() {
                    let colour = |it: &mut std::vec::IntoIter<u32>| match it.next() {
                        Some(5) => Color::Indexed(byte(it.next())),
                        Some(2) => Color::Rgb(byte(it.next()), byte(it.next()), byte(it.next())),
                        other => panic!("a colour of kind {other:?}"),
                    };
                    let pen = &mut self.pen;
                    match n {
                        0 => *pen = PLAIN,
                        1 => pen.2 |= grid::BOLD,
                        2 => pen.2 |= grid::DIM,
                        3 => pen.2 |= grid::ITALIC,
                        4 => pen.2 |= grid::UNDERLINE,
                        7 => pen.2 |= grid::REVERSE,
                        9 => pen.2 |= grid::STRIKE,
                        22 => pen.2 &= !(grid::BOLD | grid::DIM),
                        23 => pen.2 &= !grid::ITALIC,
                        24 => pen.2 &= !grid::UNDERLINE,
                        27 => pen.2 &= !grid::REVERSE,
                        29 => pen.2 &= !grid::STRIKE,
                        39 => pen.0 = Color::Default,
                        49 => pen.1 = Color::Default,
                        38 => pen.0 = colour(&mut it),
                        48 => pen.1 = colour(&mut it),
                        30..=37 => pen.0 = Color::Indexed(byte(Some(n - 30))),
                        40..=47 => pen.1 = Color::Indexed(byte(Some(n - 40))),
                        90..=97 => pen.0 = Color::Indexed(byte(Some(n - 90 + 8))),
                        100..=107 => pen.1 = Color::Indexed(byte(Some(n - 100 + 8))),
                        other => panic!("SGR {other}"),
                    }
                }
            }
            _ => {}
        }
    }

    /// Whether it shows `grid`, each cell with its style.
    pub(super) fn shows(&self, grid: &Grid) -> Result<(), String> {
        for (i, cell) in grid.cells.iter().enumerate() {
            if cell.ch == '\0' {
                continue;
            }
            let shown = self.cells[i];
            if shown != (grid::visible(cell.ch), cell.combining, (cell.fg, cell.bg, cell.attrs)) {
                return Err(format!("cell {i}: {cell:?} shown as {shown:?}"));
            }
        }
        Ok(())
    }
}

/// A byte of an SGR sequence that the writer wrote: a colour or a number
/// of a colour.
fn byte(value: Option<u32>) -> u8 {
    u8::try_from(value.expect("the sequence has the byte")).expect("the writer writes a byte")
}
