//! The lanes under the grid of the piano roll that the painter draws: the
//! velocity lane (`paw/editor/velocity.tl`, in the frame of
//! `paw/editor/lanes.tl` `paint`).

use std::collections::BTreeMap;

use paw_scene::cells::{Cells, Rect, Style, text_width};

use super::RollLook;

/// A note in the velocity lane: the column of its start, how hard it
/// plays, the highlight group of its part, whether it is chosen in visual
/// mode, and whether the cursor is on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LaneNote {
    pub x: i32,
    pub velocity: u8,
    pub style: String,
    pub chosen: bool,
    pub under: bool,
}

/// A lane of the velocity of the notes: `width` columns of time right of
/// its name, `rows` rows, the bar lines of the grid, its notes, the text
/// of its name (its button), whether it has the keys, and the text of the
/// velocities of the notes chosen in visual mode.
#[derive(Clone, Copy, Debug)]
pub(crate) struct VelocityLane<'a> {
    pub names: i32,
    pub width: i32,
    pub total: i32,
    pub rows: i32,
    pub bars: &'a [(i32, bool)],
    pub notes: &'a [LaneNote],
    pub name: &'a str,
    pub focused: bool,
    pub chosen: Option<&'a str>,
}

/// The tallest bar of a column: its level in eighths of a row and its
/// highlight group.
struct Tallest<'a> {
    level: f64,
    style: &'a str,
}

impl VelocityLane<'_> {
    /// The cells of the lane, `total` columns from the left edge of the
    /// window: its ground, its name, the bar lines, a bar for each note at
    /// the column of its start, and the velocity of the note at the
    /// cursor at its right.
    pub(crate) fn cells(&self, look: &RollLook, styles: &dyn Fn(&str) -> Style) -> Cells {
        let size = |n: i32| u16::try_from(n.max(0)).unwrap_or(u16::MAX);
        let mut cells = Cells::new(size(self.total), size(self.rows));
        let all = cells.rect();
        cells.fill(all, all, Some(' '), styles("VelocityLane"));
        let name = Rect { x: 0, y: 0, w: self.names, h: 1 };
        cells.text(all.intersect(&name), 0, 0, self.name, styles(if self.focused { "RollKeyCursor" } else { "VelocityLane" }));
        let time = all.intersect(&Rect { x: self.names, y: 0, w: self.width, h: self.rows });
        for &(x, bar) in self.bars {
            if bar {
                for row in 0..self.rows {
                    cells.text(time, self.names + x, row, &look.bar, styles("RollBar"));
                }
            }
        }
        let rows = f64::from(self.rows);
        let level = |note: &LaneNote| f64::from(note.velocity) / 127.0 * rows * 8.0;
        let mut tallest: BTreeMap<i32, Tallest<'_>> = BTreeMap::new();
        let mut front: BTreeMap<i32, f64> = BTreeMap::new();
        for note in self.notes {
            let at = level(note);
            if tallest.get(&note.x).is_none_or(|kept| kept.level < at) {
                tallest.insert(note.x, Tallest { level: at, style: &note.style });
            }
            if note.chosen {
                let kept = front.entry(note.x).or_insert(at);
                *kept = kept.max(at);
            }
        }
        for (x, bar) in &tallest {
            self.bar(&mut cells, time, *x, bar.level, look, styles(bar.style));
        }
        for (x, at) in &front {
            self.bar(&mut cells, time, *x, *at, look, styles("Visual"));
        }
        let under = self.notes.iter().find(|note| note.under);
        if let Some(note) = under {
            self.bar(&mut cells, time, note.x, level(note), look, styles("Bright"));
        }
        let here = under.map(|note| format!("v{}", note.velocity));
        if let Some(text) = self.chosen.map(str::to_owned).or(here) {
            let x = (self.width - text_width(&text)).max(0);
            cells.text(time, self.names + x, 0, &text, styles(if self.focused { "Bright" } else { "VelocityLane" }));
        }
        cells
    }

    /// A bar from the bottom of the lane in the column `x` of its time,
    /// `level` eighths of a row high (`paw.editor.velocity.bar`).
    fn bar(&self, cells: &mut Cells, time: Rect, x: i32, level: f64, look: &RollLook, style: Style) {
        for row in 0..self.rows {
            let amount = level - f64::from(self.rows - 1 - row) * 8.0;
            if let Some(eighth) = (1..=8u8).rev().find(|&n| amount >= f64::from(n)) {
                cells.text(time, self.names + x, row, &look.eighths[usize::from(eighth - 1)], style);
            }
        }
    }
}
