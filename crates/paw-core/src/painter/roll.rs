//! The painter of the piano roll (ADR 0153): the keys, the grid and the
//! notes of a window, in cells, from its rows of pitch, its time and the
//! notes of the clips that it edits. It keeps the cells of the grid and
//! the notes of each window by a stamp of all that they show, so that a
//! move of the cursor draws only the keys and the overlays again.
//!
//! The rules are those of `paw/views/pianoroll.tl` (`draw_rows`), of the
//! roles `note` and `keyboard` (`paw/roles/notes.lua`) and of
//! `paw.draw.piano_key`. The parity tests of the roll compare both, cell
//! for cell.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use paw_scene::cells::{Cells, Rect, Style, fit, text_width};
use paw_scene::description::{Rows, ViewDescription};
use paw_types::pitch;
use rustc_hash::FxHasher;

use crate::cast;
use crate::model::Id;
use crate::rows::pitch::PitchRow;
use crate::session::{Plays, RollContext};
use crate::closing::Closing;
use crate::view_state::{SeatId, WindowId};

use super::{Decline, eighths};
use super::time::{TimeAxis, cell};

mod lane;
pub(crate) use lane::{ControlMove, Controller, CurveCursor, LaneAlong, LaneBody, LaneHere, LaneNote, RollLaneCells};

/// The glyphs of the description of the piano roll.
#[derive(Clone, Debug, PartialEq, Hash)]
pub(crate) struct RollLook {
    pub bar: String,
    pub beat: String,
    pub step: String,
    pub gap: String,
    pub clip_start: String,
    pub late_start: String,
    /// The line under the E and the B of the keys.
    pub key_line: char,
    pub ellipsis: String,
    pub playhead: char,
    pub cap: char,
    /// The glyph of a note of another part behind the notes.
    pub context: char,
    /// The glyph of a note of what the stacks play behind the notes.
    pub ghost: char,
    /// The glyph of a note of the take that shows behind the notes, and of
    /// a note of a clip that plays a derived take.
    pub take: char,
    pub derived: char,
    /// The marks at the end of a note whose own bend ends up or down, and
    /// of a note that the stacks drop.
    pub bend_up: String,
    pub bend_down: String,
    pub dropped: String,
    /// The tick of the velocity that a note plays, in the velocity lane.
    pub tick: String,
    /// The glyph of a line of pitch over the rows (`PitchLine`).
    pub pitch_line: char,
    /// The eight glyphs of a bar from one eighth of a row to a whole row.
    pub eighths: Vec<String>,
}

impl RollLook {
    /// The look that `description` gives.
    ///
    /// # Errors
    ///
    /// The description is not of rows of pitch, or lacks a glyph.
    pub(crate) fn of(description: &ViewDescription) -> Result<Self, Decline> {
        if description.rows != Rows::Pitches {
            return Err(Decline::NoLook);
        }
        let glyph = |name: &str| description.glyphs.get(name).cloned().ok_or(Decline::NoLook);
        let one = |name: &str| glyph(name)?.chars().next().ok_or(Decline::NoLook);
        Ok(RollLook {
            bar: glyph("bar")?,
            beat: glyph("beat")?,
            step: glyph("step")?,
            gap: glyph("gap")?,
            clip_start: glyph("clip_start")?,
            late_start: glyph("late_start")?,
            key_line: one("key_line")?,
            ellipsis: glyph("ellipsis")?,
            playhead: one("playhead")?,
            cap: one("cap")?,
            context: one("context")?,
            ghost: one("ghost")?,
            take: one("take")?,
            derived: one("derived")?,
            bend_up: glyph("bend_up")?,
            bend_down: glyph("bend_down")?,
            dropped: glyph("dropped")?,
            tick: glyph("tick")?,
            pitch_line: one("pitch_line")?,
            eighths: eighths(&glyph("eighths")?)?,
        })
    }
}

/// True for the pitch of a black key.
fn is_black(pitch: u8) -> bool {
    matches!(pitch % 12, 1 | 3 | 6 | 8 | 10)
}

/// The cells of `width` columns on `lines` lines, or fewer: as many as
/// `rows` rows of `per` lines take. The lines under the last row stay as
/// the view filled them.
fn sized(width: i32, lines: i32, rows: &[PitchRow], per: i32) -> Cells {
    let size = |n: i32| u16::try_from(n.max(0)).unwrap_or(u16::MAX);
    let taken = cast::column(rows.len()).saturating_mul(per.max(1));
    Cells::new(size(width), size(lines.min(taken)))
}

/// The grid of a window: the rows of pitch that it shows from the top,
/// `per` lines each, `width` columns of time on `lines` lines, its time
/// axis from the beat at its left edge (beats of the active clip), the
/// columns of its bar and beat lines, the columns of its step lines when
/// it shows them, and the columns where the clips start and end.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RollGrid<'a> {
    pub rows: &'a [PitchRow],
    pub per: i32,
    pub width: i32,
    pub lines: i32,
    pub axis: TimeAxis<'static>,
    pub bars: &'a [(i32, bool)],
    pub steps: Option<&'a [i32]>,
    pub clips: (i32, i32),
}

/// A note placed on the grid: its first column, its first line and its
/// columns, its label, whether it starts in the second half of its first
/// cell, its highlight group, and its clip and place there (from 1).
/// `bend` is the way its own bend ends (true for up), and `dropped` is
/// true when the stacks of its clip drop it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PlacedNote {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub label: String,
    pub late: bool,
    pub style: String,
    pub clip: Id,
    pub place: usize,
    pub bend: Option<bool>,
    pub dropped: bool,
}

/// A note placed behind the notes of the grid (a note of another part, or
/// of what the stacks play): its first column, its first line, its
/// columns, its glyph, its highlight group, and the name written at its
/// start, if any.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct BehindNote {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub glyph: char,
    /// Shared by the notes of one part: a window shows thousands.
    pub style: Rc<str>,
    pub label: Option<String>,
}

/// Lines of words over the grid and under the notes: from the line `y`,
/// each from the second column in `Comment` on a line of `Normal`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollNotice")]
pub(crate) struct Notice {
    pub y: i32,
    pub lines: Vec<String>,
}

/// A line of pitch over the rows of the grid, for example the pitch that a
/// singer sang: its points `[beat, pitch]` in the order of their beats, in
/// the beats of the active clip, and its highlight group.
#[derive(Clone, Debug, Default, PartialEq, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollPitchLine")]
pub(crate) struct PitchLine {
    pub points: Vec<[f64; 2]>,
    pub style: String,
}

/// What a grid shows over its rows, from the back: the notes behind its
/// notes in their order, the notice, and its notes.
#[derive(Clone, Copy, Debug, Hash)]
pub(crate) struct GridShows<'a> {
    pub behind: &'a [BehindNote],
    pub notice: Option<&'a Notice>,
    pub notes: &'a [PlacedNote],
}

/// Where a note goes on the grid.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Spot {
    /// Its first column, its first line and its columns.
    On(i32, i32, i32),
    /// Off the rows that the grid shows.
    Off,
    /// In a gap row: the painter does not draw it.
    Folded,
}

impl RollGrid<'_> {
    /// Where the note at `start` beats for `length` beats on `pitch`
    /// goes: the cells of its edges along (one at least), on the lines of
    /// its row (`Plane:cells` of `paw/roles.tl`).
    pub(crate) fn spot(&self, start: f64, length: f64, pitch: u8) -> Spot {
        let at = self.rows.partition_point(|row| i32::from(pitch) <= i32::from(row.pitch) - i32::from(row.count));
        let row = self.rows.get(at).filter(|row| pitch <= row.pitch).map(|_| at);
        match row.map(|at| (at, self.rows[at].count)) {
            None => Spot::Off,
            Some((_, count)) if count > 1 => Spot::Folded,
            Some((at, _)) => {
                let (x, w) = self.axis.along(start, length);
                Spot::On(x, i32::try_from(at).unwrap_or(i32::MAX / 4) * self.per, w)
            }
        }
    }

    /// Draw `line` on `cells` of the grid: in each column from its first
    /// point to its last, on the row of the pitch of the point before the
    /// end of the column, nearest to a whole pitch.
    pub(crate) fn pitch_line(&self, cells: &mut Cells, line: &PitchLine, look: &RollLook, style: Style) {
        const EPS: f64 = 1e-9;
        let (Some(first), Some(last)) = (line.points.first(), line.points.last()) else { return };
        let all = cells.rect();
        let mut points = line.points.iter().peekable();
        let mut pitch = None;
        for x in self.axis.x_of(first[0]).max(0)..=self.axis.x_of(last[0]).min(self.width - 1) {
            let until = self.axis.beat_of(f64::from(x + 1));
            while let Some(point) = points.next_if(|point| point[0] < until - EPS) {
                pitch = Some(point[1]);
            }
            let Some(key) = pitch.and_then(|pitch| u8::try_from(lane::whole(pitch + 0.5)).ok()).filter(|key| *key <= 127) else { continue };
            if let Spot::On(_, y, _) = self.spot(self.axis.beat_of(f64::from(x)), 0.0, key) {
                cells.fill(all, Rect { x, y, w: 1, h: self.per.max(1) }, Some(look.pitch_line), style);
            }
        }
    }

    /// True when the note at `start` beats starts in the second half of
    /// its first cell.
    pub(crate) fn late(&self, start: f64) -> bool {
        let at = self.axis.exact(start);
        at - f64::from(cell(at)) >= 0.5
    }

    /// The cells of the grid and of what it `shows` over its rows.
    pub(crate) fn cells(&self, shows: GridShows<'_>, look: &RollLook, styles: &dyn Fn(&str) -> Style) -> Cells {
        let mut cells = sized(self.width, self.lines, self.rows, self.per);
        let all = cells.rect();
        let per = self.per.max(1);
        for line in 0..self.lines {
            let Some(row) = usize::try_from(line / per).ok().and_then(|at| self.rows.get(at)) else { break };
            self.row(&mut cells, all, line, *row, look, styles);
        }
        for note in shows.behind {
            let style = styles(&note.style);
            cells.fill(all, Rect { x: note.x, y: note.y, w: note.w, h: per }, Some(note.glyph), style);
            if let Some(label) = &note.label {
                cells.text(all, note.x, note.y, label, style);
            }
        }
        if let Some(notice) = shows.notice {
            for (y, line) in (notice.y..).zip(&notice.lines) {
                cells.fill(all, Rect { x: 0, y, w: self.width, h: 1 }, Some(' '), styles("Normal"));
                cells.text(all, 1, y, line, styles("Comment"));
            }
        }
        for note in shows.notes {
            draw_note(&mut cells, all, note, per, look, styles(&note.style));
        }
        cells
    }

    /// The line `line` of the row `row`: its ground, its steps or the dots
    /// of a gap row, its bar and beat lines, and the shade out of the
    /// clips.
    fn row(&self, cells: &mut Cells, all: Rect, line: i32, row: PitchRow, look: &RollLook, styles: &dyn Fn(&str) -> Style) {
        let black = is_black(row.pitch);
        let across = Rect { x: 0, y: line, w: self.width, h: 1 };
        cells.fill(all, across, Some(' '), styles(if black { "RollRowBlack" } else { "RollRow" }));
        if row.count > 1 {
            let outside = styles("RollOutside");
            cells.fill(all, across, Some(' '), outside);
            for x in (0..self.width).step_by(2) {
                cells.text(all, x, line, &look.gap, outside);
            }
        } else {
            if let Some(steps) = self.steps {
                let style = styles(if black { "RollStepBlack" } else { "RollStep" });
                cells.fill(all, across, Some(' '), style);
                for &x in steps {
                    cells.text(all, x, line, &look.step, style);
                }
            }
            for &(x, bar) in self.bars {
                let (glyph, style) = if bar { (&look.bar, "RollBar") } else { (&look.beat, "RollBeat") };
                cells.text(all, x, line, glyph, styles(style));
            }
        }
        let outside = styles(if black { "RollOutsideBlack" } else { "RollOutside" });
        let (start, end) = self.clips;
        if start > 0 {
            cells.fill(all, Rect { x: 0, y: line, w: start.min(self.width), h: 1 }, None, outside);
        }
        if end < self.width {
            cells.fill(all, Rect { x: end.max(0), y: line, w: self.width, h: 1 }, None, outside);
        }
    }
}

/// Draw `note` in `style`: a bar `per` lines tall, the mark of its start,
/// its label when it is four cells or longer, the arrow of its own bend
/// and the cross of a dropped note at its end (the role `note`). The label
/// is cut to the cells that the arrow or the cross leaves.
pub(crate) fn draw_note(cells: &mut Cells, all: Rect, note: &PlacedNote, per: i32, look: &RollLook, style: Style) {
    cells.fill(all, Rect { x: note.x, y: note.y, w: note.w, h: per }, Some(' '), style);
    let area = all.intersect(&Rect { x: note.x, y: note.y, w: note.w, h: per });
    let mark = if note.late { &look.late_start } else { &look.clip_start };
    cells.text(area, note.x, note.y, mark, Style::default());
    let bent = note.bend.filter(|_| note.w >= 2);
    if note.w >= 4 {
        let room = note.w - if bent.is_some() || note.dropped { 2 } else { 1 };
        let label_area = area.intersect(&Rect { x: note.x + 1, y: note.y, w: room, h: 1 });
        cells.text(label_area, note.x + 1, note.y, &note.label, Style::default());
    }
    let end = note.x + note.w - 1;
    if let Some(up) = bent {
        cells.text(area, end, note.y, if up { &look.bend_up } else { &look.bend_down }, Style::default());
    }
    if note.dropped {
        cells.text(area, end, note.y, &look.dropped, Style::default());
    }
}

/// One entry of the legend of the stacks under the lanes: a sample in the
/// highlight group that the roll draws it in, and what it is.
#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[schemars(rename = "RollLegendEntry")]
pub(crate) struct LegendEntry {
    pub sample: String,
    pub style: String,
    pub text: String,
}

/// The line of the legend, `width` columns: the entries from the second
/// column, two columns apart, as many as fit whole.
pub(crate) fn legend_cells(width: i32, entries: &[LegendEntry], styles: &dyn Fn(&str) -> Style) -> Cells {
    let mut cells = Cells::new(u16::try_from(width.max(0)).unwrap_or(u16::MAX), 1);
    let all = cells.rect();
    cells.fill(all, all, Some(' '), styles("Normal"));
    let mut x = 1;
    for entry in entries {
        let sample = text_width(&entry.sample);
        let need = sample + 1 + text_width(&entry.text);
        if x + need > width {
            break;
        }
        cells.text(all, x, 0, &entry.sample, styles(&entry.style));
        cells.text(all, x + sample + 1, 0, &entry.text, styles("Comment"));
        x += need + 2;
    }
    cells
}

/// The keys beside the rows of a window: `width` columns on `lines`
/// lines, the pitch of the cursor, what the instrument calls a key, and
/// the keys that sound at the cursor.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RollKeys<'a> {
    pub rows: &'a [PitchRow],
    pub per: i32,
    pub width: i32,
    pub lines: i32,
    pub cursor: i32,
    pub names: &'a HashMap<u8, String>,
    pub sounding: &'a [u8],
}

impl RollKeys<'_> {
    /// The cells of the keys (the role `keyboard`).
    pub(crate) fn cells(&self, look: &RollLook, styles: &dyn Fn(&str) -> Style) -> Cells {
        let mut cells = sized(self.width, self.lines, self.rows, self.per);
        let all = cells.rect();
        let per = self.per.max(1);
        for line in 0..self.lines {
            let Some(row) = usize::try_from(line / per).ok().and_then(|at| self.rows.get(at)) else { break };
            if row.count > 1 {
                cells.fill(all, Rect { x: 0, y: line, w: self.width, h: 1 }, Some(' '), styles("PianoBlack"));
                cells.text(all, 0, line, &format!("{}{}", look.gap, row.count), styles("PianoC"));
                continue;
            }
            let first = line % per == 0;
            self.key(&mut cells, all, KeyLine { line, key: row.pitch, first, last: line % per == per - 1 }, look, styles);
            if first && self.sounding.contains(&row.pitch) {
                cells.text(all, self.width - 1, line, "\u{2022}", styles("PianoCursor"));
            }
        }
        cells
    }

    /// A line of a key: its name and its marks on its first line, the line
    /// between E and F (B and C) under its last (`paw.draw.piano_key`).
    fn key(&self, cells: &mut Cells, all: Rect, at: KeyLine, look: &RollLook, styles: &dyn Fn(&str) -> Style) {
        let KeyLine { line, key, first, last } = at;
        let w = self.width;
        let name = self.names.get(&key);
        let across = |x: i32, w: i32| Rect { x, y: line, w, h: 1 };
        if is_black(key) {
            cells.fill(all, across(0, w - 2), Some(' '), styles("PianoBlack"));
            cells.fill(all, across(w - 2, 2), Some(' '), styles("PianoWhite"));
        } else {
            let step = key % 12;
            let glyph = if last && (step == 0 || step == 5) { look.key_line } else { ' ' };
            cells.fill(all, across(0, w), Some(glyph), styles("PianoWhite"));
            if first && step == 0 && name.is_none() {
                cells.text(all, 1, line, &pitch::name(i32::from(key)), styles("PianoC"));
            }
        }
        if let Some(name) = name.filter(|_| first) {
            cells.text(all, 0, line, &fit(name, w - 1, &look.ellipsis), styles("PianoC"));
        }
        if i32::from(key) == self.cursor {
            let text = if first { format!("{} ", fit(&pitch::name(i32::from(key)), w - 1, &look.ellipsis)) } else { " ".repeat(cast::count(w - 1)) };
            cells.text(all, 0, line, &text, styles("PianoCursor"));
        }
    }
}

/// A line of the keys: the line, the pitch of its key, and whether it is
/// the first and the last line of the key.
#[derive(Clone, Copy)]
struct KeyLine {
    line: i32,
    key: u8,
    first: bool,
    last: bool,
}

/// What the grid of a window shows, as a number: its look, its grid, and
/// what it `shows` over its rows. The cells kept for the window serve
/// while it is the same.
pub(crate) fn stamp(grid: &RollGrid<'_>, shows: GridShows<'_>, look: &RollLook, look_revision: u64, full_colour: bool) -> u64 {
    let mut hash = FxHasher::default();
    (look, look_revision, full_colour, grid.rows, grid.per, grid.width, grid.lines, shows).hash(&mut hash);
    (grid.axis.left().to_bits(), grid.axis.zoom().to_bits(), grid.bars, grid.steps, grid.clips).hash(&mut hash);
    hash.finish()
}

/// The cells of the grid of each window of the roll that the painter drew,
/// by the stamp of what they show, and the context of each window: the
/// notes of other parts behind its notes, by the key that the session
/// gives (`Session::roll_context`).
#[derive(Default)]
pub(crate) struct RollPainter {
    kept: HashMap<WindowId, (u64, Rc<Cells>)>,
    contexts: HashMap<WindowId, Rc<RollContext>>,
    plays: HashMap<(WindowId, Id), (u64, Rc<Plays>)>,
    /// How many times it made the cells of a grid, for tests.
    pub made: u64,
}

impl RollPainter {
    /// The cells of the grid of `window` with the stamp `stamp`: the kept
    /// ones when the stamp is the same, else those that `make` makes.
    pub(crate) fn grid(&mut self, window: WindowId, stamp: u64, make: impl FnOnce() -> Cells) -> Rc<Cells> {
        if let Some((_, cells)) = self.kept.get(&window).filter(|(kept, _)| *kept == stamp) {
            return Rc::clone(cells);
        }
        self.made += 1;
        let cells = Rc::new(make());
        self.kept.insert(window, (stamp, cells.clone()));
        cells
    }

    /// The context of `window` that the painter keeps, if any.
    pub(crate) fn context(&self, window: WindowId) -> Option<Rc<RollContext>> {
        self.contexts.get(&window).cloned()
    }

    /// Keep `context` as the context of `window`.
    pub(crate) fn keep_context(&mut self, window: WindowId, context: Rc<RollContext>) {
        self.contexts.insert(window, context);
    }

    /// What the clip `clip` plays in `window` with the key `key` that the
    /// session gives (`Session::plays_key`): the kept plays when the key
    /// is the same, else those that `make` makes, which the painter then
    /// keeps.
    pub(crate) fn plays<E>(&mut self, window: WindowId, clip: Id, key: u64, make: impl FnOnce() -> Result<Plays, E>) -> Result<Rc<Plays>, E> {
        if let Some((_, plays)) = self.plays.get(&(window, clip)).filter(|(kept, _)| *kept == key) {
            return Ok(Rc::clone(plays));
        }
        let plays = Rc::new(make()?);
        self.plays.insert((window, clip), (key, Rc::clone(&plays)));
        Ok(plays)
    }

    /// Forget the cells of each window: their colors changed.
    pub(crate) fn forget(&mut self) {
        self.kept.clear();
    }
}

impl Closing for RollPainter {
    fn forget_window(&mut self, _: SeatId, window: WindowId) {
        self.kept.remove(&window);
        self.contexts.remove(&window);
        self.plays.retain(|(kept, _), _| *kept != window);
    }
}

#[cfg(test)]
mod tests;
