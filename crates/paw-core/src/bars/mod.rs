//! The rows that the kernel draws: the status row ([`status`]) and the
//! command row while no prompt is on it ([`command`]) along the bottom of
//! the screen, and the tab line ([`tabs`]) along its top. Lua describes
//! them at a whole frame (`paw.api.status_set`, `paw.api.cmdrow_set`,
//! `paw.api.tabrow_set`). The kernel draws each as a live part of the
//! screen, so a frame of what moves draws them again with the values of
//! now and no call into Lua.

pub(crate) mod command;
pub(crate) mod status;
pub(crate) mod tabs;
pub(crate) mod title;

use std::cell::{Cell, RefCell};

use paw_types::TempoMap;
use schemars::JsonSchema;
use serde::Deserialize;

use crate::clock::ScheduleTime;
use crate::grid::{Grid, Highlights, Rect};
use crate::messages::Messages;
use crate::api::tempo::NestTime;
use paw_scene::cells::text_width;

use command::{CommandRow, Row};
pub(crate) use status::CursorShown;
use status::{Bound, Line, Moving, Piece, StatusRow, Values, WindowTime};
use tabs::TabRow;

/// A row that the kernel draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Bar {
    Status,
    Command,
    Tabs,
}

/// The rows of one seat as Lua described them last, and whether a frame of
/// the live parts of that seat must call Lua. Each terminal keeps its own:
/// each seat has its own mode, view, keys that wait and window time.
pub(crate) struct Bars {
    pub status: RefCell<StatusRow>,
    pub command: RefCell<CommandRow>,
    pub tabs: RefCell<TabRow>,
    /// A view on the screen must be asked in each frame of the live parts
    /// whether it moves, or it draws what moves outside its live parts:
    /// each such frame calls Lua (`paw.api.ui_live_lua`).
    pub live_lua: Cell<bool>,
    /// The keys that wait in Lua when the kernel holds none (a binding of
    /// Lua that waits for more keys), as the rows show them. The keys that
    /// wait in the kernel are its own state (`keymap::Typing`).
    pub held: RefCell<String>,
}

impl Default for Bars {
    fn default() -> Self {
        Self {
            status: RefCell::default(),
            command: RefCell::default(),
            tabs: RefCell::default(),
            live_lua: Cell::new(true),
            held: RefCell::default(),
        }
    }
}

impl Bars {
    /// Exchange the rows with those of `other`: the screen takes the rows
    /// of the seat that it draws now.
    pub(crate) fn swap(&self, other: &Bars) {
        self.status.swap(&other.status);
        self.command.swap(&other.command);
        self.tabs.swap(&other.tabs);
        self.live_lua.swap(&other.live_lua);
        self.held.swap(&other.held);
    }

    /// The numbers of the segments that Lua must give again at `now`, in
    /// the status row and, while the screen shows the tab line
    /// (`tabs_shown`), in its sections. Lua describes the tab line only
    /// while it shows it, so the sections kept from the last time are not
    /// asked for.
    pub(crate) fn due(&self, now: ScheduleTime, tabs_shown: bool) -> Vec<u32> {
        let mut due = self.status.borrow().due(now);
        if tabs_shown && let Some(right) = self.tabs.borrow().right() {
            due.extend(right.due(now));
        }
        due.sort_unstable();
        due.dedup();
        due
    }
}

/// The song's map, from the window's beat 0 at `origin`.
struct SongTime<'a> {
    map: &'a TempoMap,
    origin: f64,
}

impl WindowTime for SongTime<'_> {
    fn local_beat(&self, song: f64) -> f64 {
        song - self.origin
    }
    fn bbt(&self, local: f64) -> (i64, u32, f64) {
        self.map.bbt(local + self.origin)
    }
    fn song_bbt(&self, song: f64) -> (i64, u32, f64) {
        self.map.bbt(song)
    }
    fn song_seconds(&self, song: f64) -> f64 {
        self.map.seconds(song)
    }
    fn tempo(&self, local: f64) -> f64 {
        self.map.tempo(local + self.origin)
    }
    fn signature(&self, local: f64) -> (u32, u32) {
        self.map.signature(local + self.origin)
    }
}

/// The own map of a subproject, in the song's map.
struct OwnTime<'a> {
    song: &'a TempoMap,
    nest: &'a NestTime,
}

impl WindowTime for OwnTime<'_> {
    fn local_beat(&self, song: f64) -> f64 {
        self.nest.timing.nest_beat(song)
    }
    fn bbt(&self, local: f64) -> (i64, u32, f64) {
        self.nest.map.bbt(local)
    }
    fn song_bbt(&self, song: f64) -> (i64, u32, f64) {
        self.song.bbt(song)
    }
    fn song_seconds(&self, song: f64) -> f64 {
        self.song.seconds(song)
    }
    fn tempo(&self, local: f64) -> f64 {
        self.nest.map.tempo(local)
    }
    fn signature(&self, local: f64) -> (u32, u32) {
        self.nest.map.signature(local)
    }
}

/// The values that a frame reads: what moves, and the maps of the time.
pub(crate) struct Now<'a> {
    pub moving: Moving,
    pub song: &'a TempoMap,
    pub project: &'a crate::model::Project,
    pub now_ms: f64,
    pub cursor: CursorShown,
    /// The keys that wait for the seat that draws.
    pub keys: String,
}

impl Now<'_> {
    /// Give `with` the values of now in the time of `row`.
    fn values<R>(&self, row: &mut StatusRow, with: impl FnOnce(&StatusRow, &Values<'_>) -> R) -> R {
        let load = row.load(f64::from(self.moving.cpu), self.now_ms);
        let own = row.time().own.and_then(|clip| NestTime::of(self.project, clip));
        let song = SongTime { map: self.song, origin: row.time().origin };
        let own_time = own.as_deref().map(|nest| OwnTime { song: self.song, nest });
        let time: &dyn WindowTime = match &own_time {
            Some(own) => own,
            None => &song,
        };
        let values = Values { moving: self.moving, time, frame: row.time(), glyphs: row.glyphs(), load, cursor: &self.cursor, keys: &self.keys };
        with(row, &values)
    }

    /// The line of `row` in `width` columns with the values of now.
    pub(crate) fn status_line(&self, row: &mut StatusRow, width: i32) -> Line {
        self.values(row, |row, values| row.line(width, values))
    }

    /// The pieces of `bound` now, in the time of `row`.
    pub(crate) fn format(&self, row: &mut StatusRow, bound: &Bound) -> Vec<Piece> {
        self.values(row, |_, values| values.format(bound))
    }
}

/// A row of the grid, clipped to an area of one row.
struct GridRow<'a> {
    grid: &'a mut Grid,
    highlights: &'a Highlights,
    area: Rect,
}

impl Row for GridRow<'_> {
    fn width(&self) -> i32 {
        self.area.w
    }

    fn text(&mut self, x: i32, text: &str, style: &str) -> i32 {
        self.grid.text(self.area, self.area.x + x, self.area.y, text, self.highlights.get(style))
    }
}

/// Draw the status row `line` along `area`: the left side from its start,
/// the right side to one column before its end.
pub(crate) fn paint_status(grid: &mut Grid, highlights: &Highlights, area: Rect, line: &Line) {
    grid.fill(area, area, Some(' '), highlights.get("StatusLine"));
    let mut row = GridRow { grid, highlights, area };
    let mut x = 0;
    for (text, style) in &line.left {
        x += row.text(x, text, style);
    }
    let right: i32 = line.right.iter().map(|(text, _)| text_width(text)).sum();
    let mut x = (x + 1).max(area.w - right - 1);
    for (text, style) in &line.right {
        x += row.text(x, text, style);
    }
}

/// A line of progress of a long callback, such as the write of a file
/// (`paw.api.progress`): what runs, and the share of it that is done, from
/// 0 to 1, when it is known.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Progress {
    pub text: String,
    pub share: Option<f64>,
}

impl Progress {
    /// The row that shows it: the text at the left, the share as a percent
    /// at the right.
    fn line(&self) -> Line {
        let percent = self.share.filter(|share| share.is_finite()).map(|share| format!("{:.0}%", share.clamp(0.0, 1.0) * 100.0));
        Line {
            left: vec![(format!(" {}", self.text), "StatusLine".to_owned())],
            right: percent.into_iter().map(|percent| (percent, "StatusLine".to_owned())).collect(),
        }
    }
}

/// Draw `progress` along `area` in place of the status row.
pub(crate) fn paint_progress(grid: &mut Grid, highlights: &Highlights, area: Rect, progress: &Progress) {
    paint_status(grid, highlights, area, &progress.line());
}

/// Draw the tab line `tabs` along `area`, with `right`, its sections
/// fitted with the values of now.
pub(crate) fn paint_tabs(grid: &mut Grid, highlights: &Highlights, area: Rect, tabs: &TabRow, right: Option<&Line>) {
    grid.fill(area, area, Some(' '), highlights.get("TitleBar"));
    tabs.draw(&mut GridRow { grid, highlights, area }, right);
}

/// Draw the command row `row` along `area`, with the messages of now.
pub(crate) fn paint_command(grid: &mut Grid, highlights: &Highlights, area: Rect, row: &CommandRow, messages: &Messages, now: crate::clock::ScheduleTime) {
    let unread = messages.unread_error(now).is_some();
    row.draw(&mut GridRow { grid, highlights, area }, messages.shown(), messages.shown_report(), unread);
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::status::{SegmentIn, Separators, StatusGlyphs, StatusRowIn, StatusTime};
    use super::tabs::TabRowIn;
    use super::*;

    fn asked_row(id: u32) -> StatusRowIn {
        let asked = SegmentIn {
            rank: 3,
            pill: false,
            name: false,
            section: "c".into(),
            pieces: Vec::new(),
            bind: None,
            every: Some(250.0),
            id: Some(id),
        };
        StatusRowIn { left: vec![asked], right: Vec::new(), separators: Separators::default(), glyphs: StatusGlyphs::default(), time: StatusTime::default() }
    }

    #[test]
    fn the_sections_of_a_tab_line_that_is_not_shown_are_not_asked_for() {
        let bars = Bars::default();
        bars.status.borrow_mut().set(asked_row(1)).unwrap();
        let tabs = TabRowIn { tabs: vec!["a".into()], current: 1, mark: "*".into(), right: Some(asked_row(2)) };
        bars.tabs.borrow_mut().set(tabs).unwrap();
        let now = ScheduleTime::from_start(Duration::ZERO);
        assert_eq!(bars.due(now, true), [1, 2], "the tab line is on the screen");
        assert_eq!(bars.due(now, false), [1], "the tab line is not: its old sections wait");
    }
}
