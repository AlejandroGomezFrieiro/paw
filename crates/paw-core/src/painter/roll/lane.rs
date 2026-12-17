//! The lanes under the grid of the piano roll that the painter draws: the
//! velocity lane (`paw/editor/velocity.tl`), the lanes of a controller and
//! the program lane (`paw/views/pianoroll_strip.tl`), each in the frame of
//! `paw/editor/lanes.tl` `paint`.

use std::collections::BTreeMap;

use paw_scene::cells::{Cells, Rect, Style, text_width};

use super::RollLook;
use crate::painter::TimeAxis;

/// The slack of the comparisons of beats of the lanes, as the view has it.
const EPS: f64 = 1e-9;

/// `x` rounded down to a whole number, as the view rounds a row or an
/// amount of a lane.
#[expect(clippy::cast_possible_truncation, reason = "clamped to the range of i32")]
pub(super) fn whole(x: f64) -> i32 {
    x.floor().clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

/// A note in the velocity lane: the column of its start, how hard it
/// plays, the highlight group of its part, whether it is chosen in visual
/// mode, whether the cursor is on it, and the velocity that it plays at
/// its start when the stacks of its clip change it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LaneNote {
    pub x: i32,
    pub velocity: u8,
    pub style: String,
    pub chosen: bool,
    pub under: bool,
    pub plays: Option<u8>,
}

/// A controller that a lane shows: a control change by number, the pitch
/// wheel or the channel pressure.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Controller {
    Cc(u8),
    Bend,
    Pressure,
}

impl Controller {
    /// A value of the controller as a height in the lane, from 0 to 1
    /// (`paw.controls.fraction`).
    fn fraction(self, value: f64) -> f64 {
        if self == Self::Bend { (value + 1.0) / 2.0 } else { value }
    }

    /// The value of the controller before its first move: the wheel rests
    /// at the middle, the others have none.
    fn rest(self) -> Option<f64> {
        (self == Self::Bend).then_some(0.0)
    }

    /// The value in the words of the lane: "+50%", "cc1 64", "64".
    fn text(self, value: f64) -> String {
        let amount = whole(value * 127.0 + 0.5);
        match self {
            Self::Bend => format!("{:+}%", whole(value * 100.0 + if value < 0.0 { -0.5 } else { 0.5 })),
            Self::Cc(number) => format!("cc{number} {amount}"),
            Self::Pressure => format!("{amount}"),
        }
    }
}

/// A move of a controller: its start in beats of the clip, its value, and
/// whether it is chosen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ControlMove {
    pub start: f64,
    pub value: f64,
    pub chosen: bool,
}

/// The cursor of the curve of a lane that has the keys: its value and its
/// highlight group.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CurveCursor<'a> {
    pub value: f64,
    pub style: &'a str,
}

/// What a lane shows in its columns of time.
#[derive(Clone, Copy, Debug)]
pub(crate) enum LaneBody<'a> {
    /// A bar for each note at the column of its start, a tick at the
    /// velocity of each column of `ticks` (the velocity that a note plays
    /// where the stacks change it), and the text of the velocities of the
    /// notes chosen in visual mode.
    Velocity { notes: &'a [LaneNote], ticks: &'a [(i32, u8)], chosen: Option<&'a str> },
    /// The value of a controller in each column of the clip, the moves of
    /// the clip in order of their start. With `pictured`, the pixels of the
    /// view show the curve under the cells.
    Control { controller: Controller, moves: &'a [ControlMove], length: f64, style: &'a str, cursor: Option<CurveCursor<'a>>, pictured: bool },
    /// The number of each program change at its column, in order of their
    /// start.
    Program { changes: &'a [(f64, u8)], style: &'a str },
    /// What a kind of lane of Lua describes: its marks and levels along its
    /// time, and what it shows of the cursor.
    Described { along: Option<&'a LaneAlong>, here: Option<&'a LaneHere> },
}

/// What a lane of a kind of Lua shows along its time, which a move of the
/// cursor does not change: its marks, in order, and a level in each column.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollLaneAlong")]
pub(crate) struct LaneAlong {
    #[serde(default)]
    pub marks: Vec<LaneMark>,
    #[serde(default)]
    pub levels: Option<LaneLevels>,
}

/// A text at a beat of the clip, in its highlight group. A mark starts one
/// cell after the end of the mark before it, at least. `note` and `index`
/// name it for the lit mark of `LaneHere`: the id of its note and its place there.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollLaneMark")]
pub(crate) struct LaneMark {
    pub beat: f64,
    pub text: String,
    pub style: String,
    #[serde(default)]
    pub note: Option<u64>,
    #[serde(default)]
    pub index: Option<u32>,
}

/// A bar in each column of the time of a lane, from its left edge: the
/// height as a part of the lane from 0 to 1, or less than 0 for no bar, in
/// one highlight group.
#[derive(Clone, Debug, PartialEq, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollLaneLevels")]
pub(crate) struct LaneLevels {
    pub columns: Vec<f64>,
    pub style: String,
}

/// What a lane of a kind of Lua shows of the cursor: the text at the right
/// of its first row, a line of texts on its first row, the mark that is lit,
/// and a cell of the cursor.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollLaneHere")]
pub(crate) struct LaneHere {
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub line: Vec<LaneSpan>,
    #[serde(default)]
    pub lit: Option<LaneLit>,
    #[serde(default)]
    pub cell: Option<LaneCell>,
}

/// A text at the column `x` of the first row of a lane, in its highlight group.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollLaneSpan")]
pub(crate) struct LaneSpan {
    pub x: i32,
    pub text: String,
    pub style: String,
}

/// The mark of the note `note` at the place `index` there, drawn in `style`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollLaneLit")]
pub(crate) struct LaneLit {
    pub note: u64,
    pub index: u32,
    pub style: String,
}

/// The cell at the column `x` and the row `row` of a lane, in `style`.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollLaneCell")]
pub(crate) struct LaneCell {
    pub x: i32,
    pub row: i32,
    pub style: String,
}

/// A lane under the grid: `width` columns of time right of its name,
/// `total` columns in all, `rows` rows, the bar lines of the grid, the time
/// axis of the roll, the beat of the cursor, the text of its name (its
/// button), whether it has the keys, and what it shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RollLaneCells<'a> {
    pub names: i32,
    pub width: i32,
    pub total: i32,
    pub rows: i32,
    pub bars: &'a [(i32, bool)],
    pub axis: TimeAxis<'a>,
    pub cursor: f64,
    pub name: &'a str,
    pub focused: bool,
    pub body: LaneBody<'a>,
}

/// The tallest bar of a column: its level in eighths of a row and its
/// highlight group.
struct Tallest<'a> {
    level: f64,
    style: &'a str,
}

impl RollLaneCells<'_> {
    /// The cells of the lane, `total` columns from the left edge of the
    /// window: its ground, its name, the bar lines, what its body shows, and
    /// the text of its body at the right of its first row.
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
        let text = match self.body {
            LaneBody::Velocity { notes, ticks, chosen } => self.velocity(&mut cells, time, (notes, ticks), chosen, look, styles),
            LaneBody::Control { controller, moves, length, style, cursor, pictured } => {
                if !pictured {
                    self.control(&mut cells, time, (controller, moves, length), style, look, styles);
                }
                if let Some(cursor) = cursor {
                    self.curve_cursor(&mut cells, time, controller.fraction(cursor.value), styles(cursor.style));
                }
                let mut value = controller.rest();
                for shown in moves.iter().take_while(|shown| shown.start <= self.cursor + EPS) {
                    value = Some(shown.value);
                }
                value.map(|value| controller.text(value))
            }
            LaneBody::Program { changes, style } => self.program(&mut cells, time, changes, styles(style)),
            LaneBody::Described { along, here } => {
                if let Some(along) = along {
                    self.along(&mut cells, time, along, here.and_then(|here| here.lit.as_ref()), look, styles);
                }
                here.and_then(|here| self.here(&mut cells, time, here, styles))
            }
        };
        if let Some(text) = text {
            let x = (self.width - text_width(&text)).max(0);
            cells.text(time, self.names + x, 0, &text, styles(if self.focused { "Bright" } else { "VelocityLane" }));
        }
        cells
    }

    /// The bars of the velocity lane: the tallest bar of each column of a
    /// start, the chosen notes in front of it, the note at the cursor in
    /// front, brighter, and the highest tick of each column over them.
    /// Gives the velocities of the chosen notes, else the velocity of the
    /// note at the cursor and the one that it plays.
    fn velocity(&self, cells: &mut Cells, time: Rect, (notes, ticks): (&[LaneNote], &[(i32, u8)]), chosen: Option<&str>, look: &RollLook, styles: &dyn Fn(&str) -> Style) -> Option<String> {
        let rows = f64::from(self.rows);
        let level = |note: &LaneNote| f64::from(note.velocity) / 127.0 * rows * 8.0;
        let mut tallest: BTreeMap<i32, Tallest<'_>> = BTreeMap::new();
        let mut front: BTreeMap<i32, f64> = BTreeMap::new();
        for note in notes {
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
            self.bar(cells, time, *x, bar.level, look, styles(bar.style));
        }
        for (x, at) in &front {
            self.bar(cells, time, *x, *at, look, styles("Visual"));
        }
        let under = notes.iter().find(|note| note.under);
        if let Some(note) = under {
            self.bar(cells, time, note.x, level(note), look, styles("Bright"));
        }
        let mut highest: BTreeMap<i32, f64> = BTreeMap::new();
        for &(x, velocity) in ticks {
            let at = f64::from(velocity) / 127.0 * rows * 8.0;
            let kept = highest.entry(x).or_insert(at);
            *kept = kept.max(at);
        }
        for (x, at) in highest {
            let row = (self.rows - whole((at / 8.0).ceil()).max(1)).max(0);
            cells.text(time, self.names + x, row, &look.tick, styles("Bright"));
        }
        let plays = |note: &LaneNote| note.plays.map_or_else(String::new, |plays| format!("{}{plays}", look.tick));
        chosen.map(str::to_owned).or_else(|| under.map(|note| format!("v{}{}", note.velocity, plays(note))))
    }

    /// The columns of a controller lane up to the end of the clip: each as
    /// high as the value that holds there, lit where a move starts, the
    /// chosen brighter, `Faint` where no move starts.
    fn control(&self, cells: &mut Cells, time: Rect, (controller, moves, length): (Controller, &[ControlMove], f64), style: &str, look: &RollLook, styles: &dyn Fn(&str) -> Style) {
        let first = self.axis.beat_of(0.0) - EPS;
        let mut at = moves.partition_point(|shown| shown.start < first);
        let mut value = at.checked_sub(1).map(|before| moves[before].value).or_else(|| controller.rest());
        for x in 0..self.width {
            let (from, to) = (self.axis.beat_of(f64::from(x)), self.axis.beat_of(f64::from(x + 1)));
            if from >= length {
                break;
            }
            let mut here = None;
            while let Some(shown) = moves.get(at).filter(|shown| shown.start < to - EPS) {
                value = Some(shown.value);
                if shown.start >= from - EPS {
                    here = Some(shown);
                }
                at += 1;
            }
            let Some(value) = value else { continue };
            let group = here.map_or("Faint", |shown| if shown.chosen { "Bright" } else { style });
            self.bar(cells, time, x, controller.fraction(value) * f64::from(self.rows) * 8.0, look, styles(group));
        }
    }

    /// The cursor of the curve of a lane that has the keys: the cell at the
    /// column of the cursor and the row of the value `fraction`.
    fn curve_cursor(&self, cells: &mut Cells, time: Rect, fraction: f64, style: Style) {
        let x = self.axis.x_of(self.cursor);
        let row = (self.rows - 1 - whole(fraction * f64::from(self.rows) - EPS)).clamp(0, (self.rows - 1).max(0));
        if (0..self.width).contains(&x) {
            cells.fill(time, Rect { x: self.names + x, y: row, w: 1, h: 1 }, None, style);
        }
    }

    /// The number of each program change at its column on the last row.
    /// Gives the program at the cursor.
    fn program(&self, cells: &mut Cells, time: Rect, changes: &[(f64, u8)], style: Style) -> Option<String> {
        let mut now = None;
        for &(start, program) in changes {
            let x = self.axis.x_of(start);
            if (0..self.width).contains(&x) {
                cells.text(time, self.names + x, self.rows - 1, &program.to_string(), style);
            }
            if start <= self.cursor + EPS {
                now = Some(program);
            }
        }
        now.map(|program| format!("p{program}"))
    }

    /// The levels and the marks of a lane of a kind of Lua, the mark `lit`
    /// in its own group.
    fn along(&self, cells: &mut Cells, time: Rect, along: &LaneAlong, lit: Option<&LaneLit>, look: &RollLook, styles: &dyn Fn(&str) -> Style) {
        if let Some(levels) = &along.levels {
            let style = styles(&levels.style);
            for (x, level) in (0..self.width).zip(&levels.columns).filter(|(_, level)| **level >= 0.0) {
                self.bar(cells, time, x, level.clamp(0.0, 1.0) * f64::from(self.rows) * 8.0, look, style);
            }
        }
        let mut last = -1;
        for mark in &along.marks {
            let x = self.axis.x_of(mark.beat).max(last + 1);
            if x >= self.width {
                continue;
            }
            if x >= 0 {
                let lit = lit.filter(|lit| mark.note == Some(lit.note) && mark.index == Some(lit.index));
                cells.text(time, self.names + x, 0, &mark.text, styles(lit.map_or(mark.style.as_str(), |lit| lit.style.as_str())));
                last = x + text_width(&mark.text);
            }
        }
    }

    /// The line and the cell of the cursor of a lane of a kind of Lua.
    /// Gives its text.
    fn here(&self, cells: &mut Cells, time: Rect, here: &LaneHere, styles: &dyn Fn(&str) -> Style) -> Option<String> {
        for span in &here.line {
            cells.text(time, self.names + span.x, 0, &span.text, styles(&span.style));
        }
        if let Some(cell) = here.cell.as_ref().filter(|cell| (0..self.width).contains(&cell.x) && (0..self.rows).contains(&cell.row)) {
            cells.fill(time, Rect { x: self.names + cell.x, y: cell.row, w: 1, h: 1 }, None, styles(&cell.style));
        }
        here.text.clone()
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
