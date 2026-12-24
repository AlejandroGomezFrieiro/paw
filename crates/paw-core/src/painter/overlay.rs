//! What the kernel draws over the rows of a window that the painter drew
//! (ADR 0140, decision 4): the cursor, the ranges of visual mode, the
//! meters and the playhead. The arrange view and the piano roll use the
//! same types (ADR 0153, decision 5).
//!
//! A [`Fill`] stays until the next whole frame. A [`LiveOverlay`] moves
//! on its own: it is a live part of the screen that the kernel draws again
//! in each frame of the live parts, with the values of now and no call
//! into Lua.

use std::collections::HashMap;
use std::sync::Arc;

use paw_scene::props::Jump;

use crate::grid::{Grid, Rect, Style};
use crate::model::InputChannels;
use crate::model::nest::Timing;
use crate::model::Id;

use super::time::cell;

/// Cells that take a style, and a glyph when it is given: the cursor, a
/// range of visual mode.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Fill {
    pub rect: Rect,
    pub glyph: Option<char>,
    pub style: String,
}

impl Fill {
    /// Draw the fill on `grid`, inside `clip`.
    pub(crate) fn draw(&self, grid: &mut Grid, clip: Rect, styles: &dyn Fn(&str) -> Style) {
        if self.rect.w > 0 && self.rect.h > 0 {
            grid.fill(clip, self.rect, self.glyph, styles(&self.style));
        }
    }
}

/// A piece of the line of the playhead: the lines `y` to `y + h` of its
/// column in `style`, with the glyph of the playhead or with the
/// characters under it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Piece {
    pub y: i32,
    pub h: i32,
    pub style: &'static str,
    pub glyph: bool,
}

/// A row that the playhead crosses: its lines, and the columns that its
/// clips take, where the playhead shades the column and keeps its
/// characters (below the name line of the clip). On the row of a curve
/// lane (`curve`), it shades each of its lines in each column.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Crossed {
    pub y: i32,
    pub h: i32,
    pub covered: Vec<(i32, i32)>,
    /// The columns of the names of the takes on a take lane: the playhead
    /// keeps their letters on the name line.
    pub names: Vec<(i32, i32)>,
    pub curve: bool,
}

/// The group that a piece of the playhead in `style` takes while paw
/// records: its red form (`paw.draw.playhead_style`).
pub(crate) fn recording_style(style: &str) -> &str {
    match style {
        "Playhead" => "PlayheadRec",
        "PlayheadClip" => "PlayheadRecClip",
        "PlayheadShade" => "PlayheadRecShade",
        "RulerPlayhead" => "RulerPlayheadRec",
        other => other,
    }
}

/// The playhead over the timeline of a window: a line in the column of
/// the beat of the song that plays, with a cap on the ruler.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Playhead {
    /// The cells of the timeline on the screen, from the top of the ruler
    /// down to the master row, and the cells that it may draw on.
    pub area: Rect,
    pub clip: Rect,
    /// The place of the left edge in the beats of the view, the columns
    /// of a beat, and the time folds that the playhead waits on.
    pub from: f64,
    pub per: f64,
    pub jumps: Vec<Jump>,
    pub rows: Vec<Crossed>,
    /// The columns of the ruler where a label is: the cap stays off them.
    pub labels: Vec<(i32, i32)>,
    pub glyph: char,
    pub cap: char,
    /// The window follows the playhead (`paw.opt.follow`): it scrolls when
    /// the playhead leaves its time.
    pub follow: bool,
    /// Where the beats of the window are in the song: a window of a
    /// subproject draws the beat of the song at the beat of the window.
    pub timing: Timing,
    /// The beats of the window where it shows, both included: the piano
    /// roll shows it over its clips alone. None: at each beat.
    pub bounds: Option<(f64, f64)>,
    /// The cells of the area that the line goes under: the notes of a
    /// piano roll, which draws its playhead before its notes.
    pub under: Vec<Rect>,
    /// The cells of the area where the line shows in another highlight
    /// group: the ranges and the cursor of a piano roll, which take the
    /// line into their color. The last rect that holds a cell wins.
    pub tint: Vec<(Rect, String)>,
}

impl Playhead {
    /// Whether the window must scroll to follow the playhead at the song's
    /// beat `at`: it follows, and `at` is out of the time that it shows.
    pub(crate) fn left_behind(&self, at: f64) -> bool {
        let at = Jump::view(&self.jumps, self.timing.nest_beat(at));
        self.follow && (at < self.from || (at - self.from) * self.per >= f64::from(self.area.w))
    }

    /// The column of the window that the song's beat `at` is in, or none
    /// when it is out of the window.
    pub(crate) fn column(&self, at: f64) -> Option<i32> {
        let here = self.timing.nest_beat(at);
        let x = cell((Jump::view(&self.jumps, here) - self.from) * self.per);
        let inside = self.bounds.is_none_or(|(lo, hi)| here >= lo && here <= hi);
        (x >= 0 && x < self.area.w && at >= 0.0 && inside).then_some(x)
    }

    /// The pieces of the line in the column `x`, as the arrange view
    /// draws them: the cap first, then a piece for each row.
    pub(crate) fn pieces(&self, x: i32) -> impl Iterator<Item = Piece> + '_ {
        let on_label = self.labels.iter().any(|&(from, to)| x >= from && x < to);
        let cap = Piece { y: 0, h: 1, style: "RulerPlayhead", glyph: !on_label };
        std::iter::once(cap).chain(self.rows.iter().map(move |row| {
            if row.names.iter().any(|&(from, to)| x >= from && x < to) {
                Piece { y: row.y, h: 1, style: "PlayheadClip", glyph: false }
            } else if row.curve {
                Piece { y: row.y, h: row.h, style: "PlayheadShade", glyph: false }
            } else if row.covered.iter().any(|&(from, to)| x >= from && x < to) {
                let skip = i32::from(row.h > 1);
                Piece { y: row.y + skip, h: row.h - skip, style: "PlayheadShade", glyph: false }
            } else {
                Piece { y: row.y, h: row.h, style: "Playhead", glyph: true }
            }
        }))
    }

    /// Draw the playhead at the song's beat `at` on `grid`.
    pub(crate) fn draw(&self, grid: &mut Grid, at: f64, styles: &dyn Fn(&str) -> Style) {
        let Some(x) = self.column(at) else { return };
        let under: Vec<&Rect> = self.under.iter().filter(|cell| cell.x <= x && x < cell.x + cell.w).collect();
        for piece in self.pieces(x) {
            let glyph = match (piece.glyph, piece.y) {
                (false, _) => None,
                (true, 0) => Some(self.cap),
                (true, _) => Some(self.glyph),
            };
            let shown = |y: &i32| !under.iter().any(|cell| cell.contains(x, *y));
            for y in (piece.y..piece.y + piece.h).filter(shown) {
                let tint = self.tint.iter().rev().find(|(cell, _)| cell.contains(x, y)).map(|(_, style)| style.as_str());
                grid.fill(self.clip, Rect { x: self.area.x + x, y: self.area.y + y, w: 1, h: 1 }, glyph, styles(tint.unwrap_or(piece.style)));
            }
        }
    }
}

/// The glyphs of a meter across a row.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct MeterGlyphs {
    pub full: char,
    pub half: char,
    pub off: char,
    pub upper: char,
    /// The meter of two sides is one level in plain text.
    pub ascii: bool,
}

/// The meter of a part across a row of its head: lit from the left, with
/// the peak held. The master's shows both sides in halves of cells.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Meter {
    pub rect: Rect,
    pub clip: Rect,
    pub part: Id,
    pub stereo: bool,
    pub glyphs: MeterGlyphs,
}

/// The levels that a meter shows: both sides, linear, and the peak held.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Levels {
    pub left: f32,
    pub right: f32,
    pub hold: f32,
}

/// How far up a meter a linear peak reaches, from 0 to 1 over 60 dB
/// (`paw.draw.level`).
pub(crate) fn level(peak: f64) -> f64 {
    let db = 20.0 * peak.max(1e-6).log10();
    ((db + 60.0) / 60.0).clamp(0.0, 1.0)
}

/// The style of the cell at `at` (0 to 1) of a meter.
pub(crate) fn meter_style(at: f64) -> &'static str {
    if at > 0.92 {
        "MeterHigh"
    } else if at > 0.75 {
        "MeterMid"
    } else {
        "MeterLow"
    }
}

/// The highlight group of a cell of a meter of two sides: the style of the
/// upper half (the left side) and of the lower half (the right side), or
/// `off` for each that is not lit.
pub(crate) fn stereo_group(up: &str, down: &str) -> String {
    format!("MeterLR_{up}_{down}")
}

impl Meter {
    /// Draw the meter with `levels` on `grid`.
    pub(crate) fn draw(&self, grid: &mut Grid, levels: Levels, styles: &dyn Fn(&str) -> Style) {
        let width = self.rect.w;
        let (x, y) = (self.rect.x, self.rect.y);
        let mut put = |cell: i32, glyph: char, style: &str| {
            grid.fill(self.clip, Rect { x: x + cell, y, w: 1, h: 1 }, Some(glyph), styles(style));
        };
        let w = f64::from(width);
        if self.stereo && !self.glyphs.ascii {
            let (left, right) = (level(f64::from(levels.left)) * w, level(f64::from(levels.right)) * w);
            for cell in 0..width {
                let style = meter_style(f64::from(cell + 1) / w);
                let up = if left - f64::from(cell) >= 0.5 { style } else { "off" };
                let down = if right - f64::from(cell) >= 0.5 { style } else { "off" };
                put(cell, self.glyphs.upper, &stereo_group(up, down));
            }
            return;
        }
        let peak = levels.left.max(levels.right);
        let filled = level(f64::from(peak)) * w;
        for cell in 0..width {
            let amount = filled - f64::from(cell);
            let style = meter_style(f64::from(cell + 1) / w);
            if amount >= 0.75 {
                put(cell, self.glyphs.full, style);
            } else if amount >= 0.25 {
                put(cell, self.glyphs.half, style);
            } else {
                put(cell, self.glyphs.off, "MeterOff");
            }
        }
        if !self.stereo && levels.hold > 1e-5 {
            let at = held_cell(levels.hold, width);
            if f64::from(at) >= filled.floor() {
                put(at, self.glyphs.half, "MeterPeak");
            }
        }
    }
}

/// The cell of a meter `width` cells wide that the peak `hold` marks.
#[expect(clippy::cast_possible_truncation, reason = "the level is from 0 to 1, times a width of cells")]
fn held_cell(hold: f32, width: i32) -> i32 {
    ((level(f64::from(hold)) * f64::from(width)).floor() as i32).min(width - 1)
}

/// The level at the audio input of a part, in one cell of its head: a dot
/// while it is under -60 dB, else a block of one to eight eighths of a
/// cell, an eighth for each 7.5 dB (`level_glyph` of `paw.heads.pieces`).
/// The level is that of the input whether or not the part hears it, so
/// that a guitar shows before anything is armed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InputLevel {
    pub rect: Rect,
    pub clip: Rect,
    pub channels: InputChannels,
    /// The dot of a quiet input, then the blocks of one to eight eighths.
    pub glyphs: Arc<[String]>,
}

impl InputLevel {
    /// Draw the cell with the linear `level` of now on `grid`.
    pub(crate) fn draw(&self, grid: &mut Grid, level: f32, styles: &dyn Fn(&str) -> Style) {
        let at = input_eighths(level);
        let glyph = self.glyphs.get(at).map_or(" ", String::as_str);
        grid.text(self.clip, self.rect.x, self.rect.y, glyph, styles(if at == 0 { "PartIndex" } else { "Input" }));
    }
}

/// How many eighths of a cell the linear level `level` fills: 0 at or
/// under -60 dB, else 1 to 8, one for each 7.5 dB over -60 dB.
fn input_eighths(level: f32) -> usize {
    if level <= FLOOR {
        return 0;
    }
    let over = (20.0 * f64::from(level).log10() + 60.0) / 7.5;
    1 + (1..8).filter(|&step| over >= f64::from(step)).count()
}

#[cfg(test)]
mod input_tests {
    use super::input_eighths;

    #[test]
    fn an_input_level_fills_an_eighth_of_a_cell_for_each_step_of_7_5_db() {
        let levels = [(0.0, 0), (0.001, 0), (0.001_01, 1), (0.0023, 1), (0.0024, 2), (0.42, 7), (0.5, 8), (1.0, 8), (4.0, 8)];
        for (level, eighths) in levels {
            assert_eq!(input_eighths(level), eighths, "the eighths of the level {level}");
        }
    }
}

/// What moves on its own over a window that the painter drew: a live part
/// of the screen that the kernel draws.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum LiveOverlay {
    Playhead(Playhead),
    Meter(Meter),
    /// A meter or a peak of a strip of the mixer.
    Strip(crate::mixer::StripLive),
    Input(InputLevel),
}

impl LiveOverlay {
    /// The cells that the part takes.
    pub(crate) fn area(&self) -> Rect {
        match self {
            Self::Playhead(playhead) => playhead.area.intersect(&playhead.clip),
            Self::Meter(meter) => meter.rect.intersect(&meter.clip),
            Self::Strip(part) => part.area(),
            Self::Input(input) => input.rect.intersect(&input.clip),
        }
    }
}

/// How long a meter holds its loudest peak, in milliseconds.
const HOLD_MS: f64 = 2000.0;

/// A level from which a meter shows a part lit: -60 dB.
const FLOOR: f32 = paw_engine::METER_FLOOR;

/// The loudest peak of late of each part, and the parts that reached full
/// scale since their light was put out: one state for the meters of the
/// arrange view and of the mixer (`paw.draw.part_peak`).
#[derive(Default)]
pub(crate) struct MeterHolds {
    held: HashMap<Id, (f32, f64)>,
    clipped: HashMap<Id, bool>,
}

impl MeterHolds {
    /// The peak that the meter of `part` holds after the levels `left` and
    /// `right` at `now` (milliseconds), and whether its light is on.
    pub(crate) fn read(&mut self, part: Id, left: f32, right: f32, now: f64) -> (f32, bool) {
        let loudest = left.max(right);
        if loudest >= 0.9999 {
            self.clipped.insert(part, true);
        }
        let held = self.held.entry(part).or_insert((loudest, now));
        if loudest >= held.0 || now - held.1 > HOLD_MS {
            *held = (loudest, now);
        }
        (held.0, self.clipped.get(&part).copied().unwrap_or(false))
    }

    /// Put out the light of `part` and let its peak fall, or do so for each part.
    pub(crate) fn clear(&mut self, part: Option<Id>) {
        match part {
            Some(part) => {
                self.clipped.remove(&part);
                self.held.remove(&part);
            }
            None => {
                self.clipped.clear();
                self.held.clear();
            }
        }
    }

    /// Drop the peaks and the lights of the parts that are gone (`exists`
    /// is false for them).
    pub(crate) fn forget_gone(&mut self, exists: impl Fn(Id) -> bool) {
        self.held.retain(|&part, _| exists(part));
        self.clipped.retain(|&part, _| exists(part));
    }

    /// Whether a part whose meter was read still shows a level, as
    /// `levels` gives it.
    pub(crate) fn falling(&self, levels: impl Fn(Id) -> (f32, f32)) -> bool {
        self.held.keys().any(|&part| {
            let (left, right) = levels(part);
            left.max(right) >= FLOOR
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playhead() -> Playhead {
        let area = Rect { x: 10, y: 0, w: 20, h: 8 };
        let rows = vec![Crossed { y: 2, h: 3, covered: vec![(4, 8)], names: Vec::new(), curve: false }, Crossed { y: 5, h: 1, covered: vec![(4, 8)], names: Vec::new(), curve: false }];
        Playhead { area, clip: area, from: 0.0, per: 2.0, jumps: Vec::new(), rows, labels: vec![(6, 9)], glyph: '|', cap: 'v', follow: true, timing: Timing::Shift(0.0), bounds: None, under: Vec::new(), tint: Vec::new() }
    }

    #[test]
    fn the_playhead_shades_a_clip_below_its_name_line_and_keeps_its_cap_off_a_label() {
        let cases: [(i32, &[Piece]); 3] = [
            (
                2,
                &[
                    Piece { y: 0, h: 1, style: "RulerPlayhead", glyph: true },
                    Piece { y: 2, h: 3, style: "Playhead", glyph: true },
                    Piece { y: 5, h: 1, style: "Playhead", glyph: true },
                ],
            ),
            (
                4,
                &[
                    Piece { y: 0, h: 1, style: "RulerPlayhead", glyph: true },
                    Piece { y: 3, h: 2, style: "PlayheadShade", glyph: false },
                    Piece { y: 5, h: 1, style: "PlayheadShade", glyph: false },
                ],
            ),
            (
                8,
                &[
                    Piece { y: 0, h: 1, style: "RulerPlayhead", glyph: false },
                    Piece { y: 2, h: 3, style: "Playhead", glyph: true },
                    Piece { y: 5, h: 1, style: "Playhead", glyph: true },
                ],
            ),
        ];
        let playhead = playhead();
        for (x, want) in cases {
            assert_eq!(playhead.pieces(x).collect::<Vec<_>>(), want, "the pieces at column {x}");
        }
    }

    #[test]
    fn the_playhead_shows_only_in_the_columns_of_its_window_and_a_window_that_follows_it_scrolls_after() {
        let playhead = playhead();
        let beats = [-0.5, 0.0, 2.2, 9.9, 10.0];
        let columns: Vec<_> = beats.into_iter().map(|at| playhead.column(at)).collect();
        assert_eq!(columns, [None, Some(0), Some(4), Some(19), None], "the columns of the beats");
        let behind: Vec<_> = beats.into_iter().map(|at| playhead.left_behind(at)).collect();
        assert_eq!(behind, [true, false, false, false, true], "where the window scrolls");
        let bounded = Playhead { bounds: Some((1.0, 3.0)), ..playhead };
        let columns: Vec<_> = [0.5, 1.0, 3.0, 3.5].into_iter().map(|at| bounded.column(at)).collect();
        assert_eq!(columns, [None, Some(2), Some(6), None], "a playhead over the beats of its clips alone");
        let shifted = Playhead { timing: Timing::Shift(8.0), ..bounded };
        let columns: Vec<_> = [1.0, 8.5, 9.0, 11.0, 11.5].into_iter().map(|at| shifted.column(at)).collect();
        assert_eq!(columns, [None, None, Some(2), Some(6), None], "the same clips in a subproject at beat 8");
    }

    #[test]
    fn a_frame_of_the_playhead_compares_only_the_columns_that_it_leaves_and_takes() {
        let playhead = playhead();
        let area = playhead.area;
        let styles = |_: &str| Style::default();
        let view = |at: Option<f64>| {
            let mut grid = Grid::new(32, 8);
            for y in 0..8 {
                grid.text(grid.rect(), 0, y, &"abcdefghijklmnopqrstuvwxyz012345"[..32], Style::default());
            }
            if let Some(at) = at {
                playhead.draw(&mut grid, at, &styles);
            }
            grid
        };
        let mut grid = view(None);
        let part = grid.live_begin(area).expect("on the screen");
        playhead.draw(&mut grid, 0.0, &styles);
        grid.live_end(part);
        grid.live_seal();
        let columns = 2 * usize::try_from(area.h).expect("a height");
        for at in [0.5, 0.5, 9.0, 12.0, 1.0] {
            grid.live_restore();
            let part = grid.live_begin(area).expect("on the screen");
            playhead.draw(&mut grid, at, &styles);
            grid.live_end(part);
            grid.live_seal();
            assert_eq!(grid.cells, view(Some(at)).cells, "the screen with the playhead at beat {at}");
            let work = grid.live_work();
            assert!(work.compared <= columns && work.copied <= columns, "the cells of a frame at beat {at}: {work:?}, two columns are {columns}");
        }
    }

    #[test]
    fn the_playhead_of_a_roll_goes_under_its_notes() {
        let area = Rect { x: 0, y: 0, w: 3, h: 5 };
        let rows = vec![Crossed { y: 1, h: 4, covered: Vec::new(), names: Vec::new(), curve: false }];
        let under = vec![Rect { x: 1, y: 2, w: 2, h: 2 }];
        let playhead = Playhead { area, clip: area, from: 0.0, per: 1.0, jumps: Vec::new(), rows, labels: Vec::new(), glyph: '|', cap: 'v', follow: false, timing: Timing::Shift(0.0), bounds: None, under, tint: vec![(Rect { x: 0, y: 3, w: 3, h: 2 }, "Visual".into()), (Rect { x: 1, y: 4, w: 1, h: 1 }, "RollCursor".into())] };
        let mut grid = Grid::new(3, 5);
        let styles = |name: &str| Style { fg: Some(paw_scene::cells::Color::Indexed(match name { "Visual" => 1, "RollCursor" => 2, _ => 0 })), ..Style::default() };
        playhead.draw(&mut grid, 1.0, &styles);
        let cells = grid.cells_at(1, 0, 1, 5);
        let column: String = cells.cells.iter().map(|cell| cell.ch).collect();
        assert_eq!(column, "v|  |", "the line stops on the lines of the note");
        let tints: Vec<_> = cells.cells.iter().map(|cell| cell.fg).collect();
        assert_eq!([tints[1], tints[4]], [paw_scene::cells::Color::Indexed(0), paw_scene::cells::Color::Indexed(2)], "the line takes the color of the last cell over it");
    }

    #[test]
    fn a_meter_holds_its_loudest_peak_for_two_seconds_and_lights_at_full_scale() {
        let mut holds = MeterHolds::default();
        let part: Id = 1;
        let reads = [(0.5, 0.0, (0.5, false)), (0.2, 1000.0, (0.5, false)), (0.2, 2500.0, (0.2, false)), (1.0, 2600.0, (1.0, true)), (0.1, 2700.0, (1.0, true))];
        for (level, now, want) in reads {
            assert_eq!(holds.read(part, level, 0.0, now), want, "the hold at {now} ms");
        }
        holds.clear(Some(part));
        assert_eq!(holds.read(part, 0.1, 0.0, 2800.0), (0.1, false), "a cleared meter");
    }

    #[test]
    fn a_part_that_is_gone_keeps_no_hold() {
        let mut holds = MeterHolds::default();
        let (kept, gone): (Id, Id) = (1, 2);
        holds.read(kept, 0.5, 0.0, 0.0);
        holds.read(gone, 1.0, 0.0, 0.0);
        holds.forget_gone(|part| part == kept);
        assert!(!holds.falling(|part| if part == gone { (1.0, 1.0) } else { (0.0, 0.0) }), "no peak of the part that is gone");
        assert_eq!(holds.read(gone, 0.1, 0.0, 100.0), (0.1, false), "a part that comes back starts with no peak and no light");
    }

    #[test]
    fn clearing_every_part_puts_out_each_light_and_peak() {
        let mut holds = MeterHolds::default();
        let parts: [Id; 2] = [1, 2];
        for part in parts {
            holds.read(part, 1.0, 0.0, 0.0);
        }
        holds.clear(None);
        for part in parts {
            assert_eq!(holds.read(part, 0.1, 0.0, 100.0), (0.1, false), "part {part} starts again");
        }
    }
}
