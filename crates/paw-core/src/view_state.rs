//! The state of the views of each seat that the kernel keeps: the edit
//! cursor of the seat, the scroll, the scope, the vertical zoom and the
//! folds of each window, the view state of each window of the piano roll,
//! the horizontal zoom of the seat, the selection,
//! the automatic marks and the jump list of each view, and the rows of the
//! arrange view that the instance opens. `paw.cursor`, `paw.selection`,
//! `paw.vzoom`, `paw.folds`, `paw.lanes`, `paw.takes`, `paw.nest`, the
//! keymap and the views read and write it through `paw.api`. It is view
//! state: no undo step. The project does not save it, but the project's
//! screen saves the zoom and the folds of each window through Lua. A
//! reload of the Lua state keeps the cursor, the selection, the marks, the
//! jump lists and the open lanes and take lanes, and forgets the scroll,
//! the scope, the zoom and the folds of each window and the rows open in
//! place, as the layout of Lua starts again, and the horizontal zoom, as
//! the options of Lua start again.
//!
//! A change reaches Lua as an event (`cursor.moved`, `view.scrolled`,
//! `scope.changed`, `selection.changed`) at the end of the turn, one for
//! each seat and window, and only when a Lua listener of the event exists.
//! With no listener, a move calls no Lua.

mod folds;
mod jumps;
mod marks;
mod open_rows;
mod roll;
mod scope;
mod selection;
mod visual;
mod zoom;

use std::collections::{BTreeMap, HashMap, HashSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::clipfile::TPQ;
use crate::closing::Closing;
use crate::events::{CursorMoved, KernelEvent, ModeChanged, OptionChanged, ViewScrolled};
use crate::keymap::Mode;
use crate::model::Id;

use folds::Folds;
pub(crate) use folds::{Fold, WindowFolds, group_folded};
pub(crate) use jumps::{JumpList, JumpPlace};
use jumps::Jumps;
pub(crate) use marks::{AutoMark, AutoMarks, AutoName, AutoPlace};
pub(crate) use open_rows::{OpenKind, OpenRows};
pub(crate) use roll::{FoldMode, Look, PitchFolds, RollCursor, RollWindow};
use roll::RollWindows;
pub(crate) use crate::model::scope::{GROUP_DEPTH, Levels, ScopeKind, ScopeLevel, group_of, is_group, parts_of, path_of};
use scope::Scopes;
pub(crate) use selection::{GridRegion, GrowShape, MemberShape, MemberSplice, RegionMade, SelectionMember, SelectionGrow, SelectionFamily, SelectionHead, SelectionPlace, SelectionSet, Selections, ViewCursor};
pub(crate) use visual::VisualAt;
pub(crate) use zoom::{BeatColumns, VZoom};
use zoom::Zooms;

/// A seat: 0 for the instance, else the connection that took it.
pub(crate) type SeatId = u64;

/// A window of the layout of a seat, by its id. 0 is the home state of a
/// view: the state that it keeps while no window shows it.
pub(crate) type WindowId = u64;

/// A view whose windows have a scroll, by the number that
/// [`ViewStates::view_id`] gave its name.
pub(crate) type ViewId = u32;

/// Where the edit cursor of a seat is: a part, a row of the part, and a
/// position in ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Cursor {
    /// The part, or none before the first move in a project.
    pub part: Option<Id>,
    /// The automation lane row of the part, if the cursor is on one.
    pub lane: Option<Id>,
    /// The take lane row of the part, from 1, if the cursor is on one.
    pub take: Option<u32>,
    /// The clip lane row of the part, by the id of the lane, if the cursor is on one.
    pub source: Option<Id>,
    /// The position in ticks.
    pub tick: i64,
    /// The tick that the last move of time asked for. A move by rows
    /// keeps it when a bound took the cursor off it.
    pub want: i64,
}

impl Cursor {
    fn moved(&self, seat: SeatId) -> CursorMoved {
        CursorMoved {
            seat,
            part: self.part,
            beat: beat_of(self.tick),
            lane: self.lane,
            take: self.take,
            source: self.source,
        }
    }
}

/// The beat of a tick.
#[expect(clippy::cast_precision_loss, reason = "a tick of a project is far under 2^52")]
pub(crate) fn beat_of(tick: i64) -> f64 {
    tick as f64 / f64::from(TPQ)
}

/// The nearest tick of a beat (`paw.timegrid.tick`).
#[expect(clippy::cast_possible_truncation, reason = "a beat of a project is far under 2^52 ticks")]
pub(crate) fn tick_of(beat: f64) -> i64 {
    (beat * f64::from(TPQ) + 0.5).floor() as i64
}

/// How far a window of a view is scrolled: `left` along the columns (a
/// beat, or a column of the view), `top` along the rows.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Scroll {
    pub left: f64,
    pub top: i64,
}

/// A value and the value that Lua was last told of.
#[derive(Clone, Copy, Debug)]
struct Told<T> {
    now: T,
    told: T,
}

impl<T: Copy + PartialEq> Told<T> {
    fn new(value: T) -> Self {
        Self { now: value, told: value }
    }

    /// The value that changed since Lua was last told, and Lua is told now.
    fn tell(&mut self) -> Option<T> {
        let changed = self.now != self.told;
        self.told = self.now;
        changed.then_some(self.now)
    }

    /// The value that Lua was told last and the value now, if they
    /// differ. Lua is told now.
    fn tell_change(&mut self) -> Option<(T, T)> {
        let told = self.told;
        self.tell().map(|now| (told, now))
    }
}

/// The scroll of a window of a view.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct ScrollKey {
    window: WindowId,
    view: ViewId,
}

/// A view whose windows have a scroll: its name, for the events, and the
/// scroll that a window starts with.
#[derive(Debug)]
struct ScrolledView {
    name: String,
    start: Scroll,
}

/// The state of the views of one seat.
#[derive(Debug)]
struct Seat {
    cursor: Told<Cursor>,
    scrolls: HashMap<ScrollKey, Told<Scroll>>,
    selections: Selections,
    marks: AutoMarks,
    scopes: Scopes,
    zooms: Zooms,
    folds: Folds,
    columns: Told<BeatColumns>,
    jumps: Jumps,
    rolls: RollWindows,
    /// The key of the row of the strip of the cursor in each window of
    /// the mixer (`crate::mixer::rows`).
    mixer_rows: HashMap<WindowId, String>,
    /// The mode of the keymap. A change that the kernel makes is told at
    /// the end of the turn; Lua tells its own changes itself.
    mode: Told<Mode>,
}

/// How many windows of the mixer keep a row at most in one seat.
const MIXER_ROWS_MAX: usize = 256;

impl Seat {
    /// A new seat: the cursor of `instance`, its scopes as told, its
    /// zooms and its folds, because the windows of the seat are copies of its windows.
    /// The selection, the marks and the jump lists start empty.
    fn starting_at(instance: Option<&Seat>) -> Self {
        Self {
            cursor: Told::new(instance.map_or_else(Cursor::default, |instance| instance.cursor.now)),
            scrolls: HashMap::new(),
            selections: Selections::default(),
            marks: AutoMarks::default(),
            scopes: instance.map(|instance| Scopes::started_from(&instance.scopes)).unwrap_or_default(),
            zooms: instance.map(|instance| instance.zooms.clone()).unwrap_or_default(),
            folds: instance.map(|instance| instance.folds.clone()).unwrap_or_default(),
            columns: Told::new(instance.map(|instance| instance.columns.now).unwrap_or_default()),
            jumps: Jumps::default(),
            rolls: RollWindows::default(),
            mixer_rows: HashMap::new(),
            mode: Told::new(Mode::Normal),
        }
    }
}

/// The names and the patterns of events (`cursor.moved`, `cursor.*`) that
/// a Lua listener listens for now. A listener of every event (`*`) does
/// not get the events of the state of the views, as it does not get
/// `edit.before`: a move calls no Lua for it.
#[derive(Debug, Default)]
struct Listened {
    patterns: HashSet<String>,
    /// For a name or a pattern of events, the payload names that a listener
    /// with a list of names hears (`zoom` of `option.changed`). A payload
    /// name can hold one `*`, which stands for any text (`*_width`).
    named: HashMap<String, HashSet<String>>,
}

impl Listened {
    /// The pattern of the family of `name` (`cursor.*` for `cursor.moved`).
    fn family(name: &str) -> Option<String> {
        name.rsplit_once('.').map(|(family, _)| format!("{family}.*"))
    }

    /// True if a listener of `name` or of its family hears every payload.
    fn hears(&self, name: &str) -> bool {
        if self.patterns.is_empty() {
            return false;
        }
        self.patterns.contains(name) || Self::family(name).is_some_and(|family| self.patterns.contains(&family))
    }

    /// True if a listener of `event` or of its family hears the payload
    /// whose `name` is `name`: a listener of every payload, or one that
    /// names it.
    fn hears_name(&self, event: &str, name: &str) -> bool {
        if self.hears(event) {
            return true;
        }
        let names_it = |pattern: &str| {
            self.named.get(pattern).is_some_and(|names| names.iter().any(|named| name_matches(named, name)))
        };
        !self.named.is_empty() && (names_it(event) || Self::family(event).is_some_and(|family| names_it(&family)))
    }

    fn listen(&mut self, pattern: &str, on: bool) {
        if on {
            self.patterns.insert(pattern.to_owned());
        } else {
            self.patterns.remove(pattern);
        }
    }

    fn listen_name(&mut self, pattern: &str, name: &str, on: bool) {
        if on {
            self.named.entry(pattern.to_owned()).or_default().insert(name.to_owned());
        } else if let Some(names) = self.named.get_mut(pattern) {
            names.remove(name);
            if names.is_empty() {
                self.named.remove(pattern);
            }
        }
    }
}

/// True if the name `named` that a listener gave stands for the payload
/// name `name`: the same text, or the same text around its one `*`.
fn name_matches(named: &str, name: &str) -> bool {
    match named.split_once('*') {
        Some((head, tail)) => name.len() >= head.len() + tail.len() && name.starts_with(head) && name.ends_with(tail),
        None => named == name,
    }
}

/// What the view state tells at the end of a turn ([`ViewStates::take_heard`]).
#[derive(Debug, Default)]
pub(crate) struct Heard {
    /// The events that a Lua listener hears.
    pub events: Vec<KernelEvent>,
    /// The kernel changed the mode of a seat or the scope of a window:
    /// what Lua gives the kernel for the next keys can be different.
    pub reshaped: bool,
}

/// The view state of each seat, the seat whose turn it is, and what Lua
/// listens for.
#[derive(Debug)]
pub(crate) struct ViewStates {
    seat: SeatId,
    seats: BTreeMap<SeatId, Seat>,
    /// The rows of the arrange view that the instance opens.
    open_rows: OpenRows,
    views: Vec<ScrolledView>,
    view_ids: HashMap<String, ViewId>,
    listened: Listened,
    /// The cursor of the instance before the last project opened.
    closed: Option<Cursor>,
    /// Goes up at each change of a cursor: a frontend that keeps the
    /// state of a seat asks again when it changed.
    revision: u64,
    /// The engine plays MIDI input on the part of the cursor of the instance.
    follows: bool,
    /// Goes up at each change of a set of a selection and at each change of
    /// seat: `paw.selection` keeps what it read until it changes.
    selection_revision: u64,
    /// Goes up at each change of the scope of a window of any seat: Lua
    /// keeps the scopes that it read until it changes.
    scope_revision: u64,
    /// Goes up at each change of what a read of a cursor, a scroll, a
    /// vertical zoom or a horizontal zoom gives: a change of their value
    /// in any seat, of the seat of the turn, another project and a new
    /// Lua state. Lua keeps
    /// the values that it read until it changes.
    view_revision: u64,
    /// Goes up at each place that goes on a jump list: a view scrolls to
    /// the place of a jump, and steps to the place of a step.
    jump_serial: u64,
    /// Goes up at each change of what the rows of a window of the arrange
    /// view are made from in the view state: a scope, the folds of a
    /// window, the open lanes and take lanes, a row open in place, another
    /// project and a new Lua state (`crate::rows`).
    rows_revision: u64,
}

impl Default for ViewStates {
    fn default() -> Self {
        Self {
            seat: 0,
            seats: BTreeMap::from([(0, Seat::starting_at(None))]),
            open_rows: OpenRows::default(),
            views: Vec::new(),
            view_ids: HashMap::new(),
            listened: Listened::default(),
            closed: None,
            revision: 0,
            follows: false,
            selection_revision: 0,
            scope_revision: 0,
            view_revision: 0,
            jump_serial: 0,
            rows_revision: 0,
        }
    }
}

/// The event names of [`KernelEvent::CursorMoved`], [`KernelEvent::ViewScrolled`],
/// [`KernelEvent::ScopeChanged`], [`KernelEvent::SelectionChanged`],
/// [`KernelEvent::OptionChanged`] and [`KernelEvent::ModeChanged`].
const CURSOR_MOVED: &str = "cursor.moved";
const VIEW_SCROLLED: &str = "view.scrolled";
const SCOPE_CHANGED: &str = "scope.changed";
const SELECTION_CHANGED: &str = "selection.changed";
const OPTION_CHANGED: &str = "option.changed";
const MODE_CHANGED: &str = "mode.changed";

impl Closing for ViewStates {
    /// Forget the scrolls of the window, its state of the piano roll and
    /// its row of the mixer.
    fn forget_window(&mut self, seat: SeatId, window: WindowId) {
        let Some(state) = self.seats.get_mut(&seat) else { return };
        let scrolls = state.scrolls.len();
        state.scrolls.retain(|key, _| key.window != window);
        let rolled = state.rolls.forget(window);
        let mixed = state.mixer_rows.remove(&window).is_some();
        if rolled || mixed || state.scrolls.len() != scrolls {
            self.view_revision += 1;
        }
    }

    /// Forget the state of the seat. The instance keeps its own.
    fn close_seat(&mut self, seat: SeatId) {
        if seat != 0 {
            self.seats.remove(&seat);
        }
        if self.seat == seat {
            self.enter(0);
        }
    }
}

impl ViewStates {
    /// Make it the turn of `seat`. A new seat starts with the cursor and
    /// the scopes of the instance, with no event.
    pub(crate) fn enter(&mut self, seat: SeatId) {
        if self.seat != seat {
            self.view_revision += 1;
            self.selection_revision += 1;
        }
        self.seat = seat;
        self.seat_mut();
    }

    fn seat_mut(&mut self) -> &mut Seat {
        if !self.seats.contains_key(&self.seat) {
            let seat = Seat::starting_at(self.seats.get(&0));
            self.seats.insert(self.seat, seat);
        }
        self.seats.get_mut(&self.seat).expect("the seat of the turn was made above")
    }

    /// The seat whose turn it is.
    pub(crate) fn seat(&self) -> SeatId {
        self.seat
    }

    /// The cursor of the instance: seat 0.
    pub(crate) fn instance_cursor(&self) -> Cursor {
        self.seats.get(&0).map_or_else(Cursor::default, |seat| seat.cursor.now)
    }

    /// The cursor of the seat whose turn it is.
    pub(crate) fn cursor(&self) -> Cursor {
        self.seats.get(&self.seat).map_or_else(Cursor::default, |seat| seat.cursor.now)
    }

    /// Put the cursor of the seat whose turn it is at `cursor`. Gives
    /// whether it moved.
    pub(crate) fn set_cursor(&mut self, cursor: Cursor) -> bool {
        let seat = self.seat_mut();
        if seat.cursor.now == cursor {
            return false;
        }
        seat.cursor.now = cursor;
        self.revision += 1;
        self.view_revision += 1;
        true
    }

    /// Another project opened: the cursor of each seat goes to its start,
    /// and each set of a selection goes, because its things are gone. The
    /// instance keeps where its cursor was, for `closed`. The automatic
    /// marks stay until the `shada` module writes them for the project that
    /// closed and puts in the marks of the new project.
    pub(crate) fn project_loaded(&mut self) {
        self.closed = self.seats.get(&0).map(|instance| instance.cursor.now);
        for seat in self.seats.values_mut() {
            seat.cursor.now = Cursor::default();
            seat.selections.forget();
            seat.scopes.clear();
            seat.zooms.clear();
            seat.folds.clear();
        }
        self.revision += 1;
        self.selection_revision += 1;
        self.scope_revision += 1;
        self.view_revision += 1;
        self.rows_revision += 1;
    }

    /// The cursor of the instance before the last project opened.
    pub(crate) fn closed(&self) -> Option<Cursor> {
        self.closed
    }

    /// True while the engine plays MIDI input on the part of the cursor of
    /// the instance.
    pub(crate) fn follows(&self) -> bool {
        self.follows
    }

    pub(crate) fn set_follows(&mut self, on: bool) {
        self.follows = on;
    }

    /// A number that goes up at each change of a cursor.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// A number that goes up at each change of what a read of a cursor, a
    /// scroll, a vertical zoom or a horizontal zoom gives.
    pub(crate) fn view_revision(&self) -> u64 {
        self.view_revision
    }

    /// The number of the view `name`, whose windows start at the scroll
    /// `start`. The calls with a scroll take the number, so that a read of a
    /// scroll makes no string.
    pub(crate) fn view_id(&mut self, name: &str, start: Scroll) -> ViewId {
        if let Some(&id) = self.view_ids.get(name) {
            if self.views[id as usize].start != start {
                self.views[id as usize].start = start;
                self.view_revision += 1;
            }
            return id;
        }
        let id = ViewId::try_from(self.views.len()).expect("fewer views than u32::MAX");
        self.views.push(ScrolledView { name: name.to_owned(), start });
        self.view_ids.insert(name.to_owned(), id);
        id
    }

    /// The number of the view `name`, if a window of it has a scroll.
    pub(crate) fn view_named(&self, name: &str) -> Option<ViewId> {
        self.view_ids.get(name).copied()
    }

    fn start_of(&self, view: ViewId) -> Scroll {
        self.views.get(view as usize).map_or_else(Scroll::default, |view| view.start)
    }

    /// The scroll of the window `window` of the view `view`, in the seat
    /// whose turn it is: the start of the view before the first scroll.
    pub(crate) fn scroll(&self, window: WindowId, view: ViewId) -> Scroll {
        let key = ScrollKey { window, view };
        self.seats.get(&self.seat).and_then(|seat| seat.scrolls.get(&key)).map_or_else(|| self.start_of(view), |scroll| scroll.now)
    }

    /// Scroll the window `window` of the view `view` to `left` and `top`. A
    /// side that is none keeps its value. The first scroll of a window is
    /// not a change that Lua hears of.
    pub(crate) fn set_scroll(&mut self, window: WindowId, view: ViewId, left: Option<f64>, top: Option<i64>) {
        let key = ScrollKey { window, view };
        let was = self.scroll(window, view);
        let scroll = Scroll { left: left.unwrap_or(was.left), top: top.unwrap_or(was.top) };
        self.seat_mut().scrolls.entry(key).and_modify(|kept| kept.now = scroll).or_insert_with(|| Told::new(scroll));
        if scroll != was {
            self.view_revision += 1;
        }
    }

    /// Give the window `to` of the view `view` the scroll of the window
    /// `from`, or no scroll when `from` has none: a split starts where its
    /// window is.
    pub(crate) fn copy_scroll(&mut self, view: ViewId, from: WindowId, to: WindowId) {
        let kept = self.seats.get(&self.seat).and_then(|seat| seat.scrolls.get(&ScrollKey { window: from, view })).map(|scroll| scroll.now);
        match kept {
            Some(scroll) => {
                self.seat_mut().scrolls.insert(ScrollKey { window: to, view }, Told::new(scroll));
                self.view_revision += 1;
            }
            None => self.forget_scroll(to, view),
        }
    }

    /// Forget the scroll of a window that closed.
    pub(crate) fn forget_scroll(&mut self, window: WindowId, view: ViewId) {
        self.seat_mut().scrolls.remove(&ScrollKey { window, view });
        self.view_revision += 1;
    }

    /// The view state of the window `window` of the piano roll in the seat
    /// whose turn it is.
    pub(crate) fn roll(&self, window: WindowId) -> &RollWindow {
        self.seats.get(&self.seat).map_or(&roll::START, |seat| seat.rolls.get(window))
    }

    /// Give the window `window` of the piano roll the state `roll`.
    pub(crate) fn set_roll(&mut self, window: WindowId, roll: RollWindow) {
        if self.seat_mut().rolls.set(window, roll) {
            self.view_revision += 1;
        }
    }

    /// Put the cursor of the window `window` of the piano roll at `cursor`.
    pub(crate) fn set_roll_cursor(&mut self, window: WindowId, cursor: RollCursor) {
        if self.seat_mut().rolls.set_cursor(window, cursor) {
            self.view_revision += 1;
        }
    }

    /// Give the window `to` of the piano roll the state of the window
    /// `from`: a split starts where its window is.
    pub(crate) fn copy_roll(&mut self, from: WindowId, to: WindowId) {
        if self.seat_mut().rolls.copy(from, to) {
            self.view_revision += 1;
        }
    }

    /// Forget the state of a window of the piano roll that closed.
    pub(crate) fn forget_roll(&mut self, window: WindowId) {
        if self.seat_mut().rolls.forget(window) {
            self.view_revision += 1;
        }
    }

    /// The key of the row of the strip of the cursor in the window
    /// `window` of the mixer: `volume` until a key moves it.
    pub(crate) fn mixer_row(&self, window: WindowId) -> &str {
        self.seats.get(&self.seat).and_then(|seat| seat.mixer_rows.get(&window)).map_or("volume", String::as_str)
    }

    /// Put the cursor of the window `window` of the mixer on the row of
    /// `key`.
    /// False when the seat keeps a row for [`MIXER_ROWS_MAX`] windows
    /// already and `window` is not one of them.
    pub(crate) fn set_mixer_row(&mut self, window: WindowId, key: String) -> bool {
        if self.mixer_row(window) == key {
            return true;
        }
        let rows = &mut self.seat_mut().mixer_rows;
        if rows.len() >= MIXER_ROWS_MAX && !rows.contains_key(&window) {
            return false;
        }
        rows.insert(window, key);
        self.view_revision += 1;
        true
    }

    /// Give the window `to` of the mixer the row of the window `from`.
    pub(crate) fn copy_mixer_row(&mut self, from: WindowId, to: WindowId) -> bool {
        let key = self.mixer_row(from).to_owned();
        self.set_mixer_row(to, key)
    }

    /// Forget the row of a window of the mixer that closed.
    pub(crate) fn forget_mixer_row(&mut self, window: WindowId) {
        if self.seat_mut().mixer_rows.remove(&window).is_some() {
            self.view_revision += 1;
        }
    }

    /// The vertical zoom of the window `window` in the seat whose turn it
    /// is, or none when its rows are as the options say.
    pub(crate) fn zoom(&self, window: WindowId) -> Option<&VZoom> {
        self.seats.get(&self.seat).and_then(|seat| seat.zooms.get(window))
    }

    /// Give the window `window` the vertical zoom `zoom`. A zoom with no
    /// field forgets the window.
    pub(crate) fn set_zoom(&mut self, window: WindowId, zoom: VZoom) {
        if self.seat_mut().zooms.set(window, zoom) {
            self.view_revision += 1;
        }
    }

    /// The folds of the window `window` in the seat whose turn it is.
    pub(crate) fn folds(&self, window: WindowId) -> Option<&WindowFolds> {
        self.seats.get(&self.seat).and_then(|seat| seat.folds.get(window))
    }

    /// Give the window `window` the folds `folds`. Folds with no fold and
    /// no level forget the window.
    pub(crate) fn set_folds(&mut self, window: WindowId, folds: WindowFolds) {
        if self.seat_mut().folds.set(window, folds) {
            self.view_revision += 1;
            self.rows_revision += 1;
        }
    }

    /// The rows of the arrange view that the instance opens.
    pub(crate) fn open_rows(&self) -> &OpenRows {
        &self.open_rows
    }

    /// Open the rows of `kind` under the part `part`, or close them.
    pub(crate) fn set_open(&mut self, kind: OpenKind, part: Id, on: bool) {
        if self.open_rows.set(kind, part, on) {
            self.view_revision += 1;
            self.rows_revision += 1;
        }
    }

    /// Show the subproject `nest` in place under the return row `row`, or
    /// close the row (none).
    pub(crate) fn set_in_place(&mut self, row: Id, nest: Option<Id>) {
        if self.open_rows.set_in_place(row, nest) {
            self.view_revision += 1;
            self.rows_revision += 1;
        }
    }

    /// The horizontal zoom of the seat whose turn it is.
    pub(crate) fn columns(&self) -> BeatColumns {
        self.seats.get(&self.seat).map_or_else(BeatColumns::default, |seat| seat.columns.now)
    }

    /// Give the seat whose turn it is the horizontal zoom `columns`. At
    /// the end of the turn, a listener of `option.changed` hears it.
    pub(crate) fn set_columns(&mut self, columns: BeatColumns) {
        let seat = self.seat_mut();
        if seat.columns.now != columns {
            seat.columns.now = columns;
            self.view_revision += 1;
        }
    }

    /// `set_columns` from Lua: Lua sends `option.changed` itself, so the
    /// kernel does not send it again.
    pub(crate) fn set_columns_from_lua(&mut self, columns: BeatColumns) {
        self.set_columns(columns);
        self.seat_mut().columns.tell();
    }

    /// The mode of the keymap of the seat whose turn it is.
    pub(crate) fn mode(&self) -> Mode {
        self.seats.get(&self.seat).map_or(Mode::Normal, |seat| seat.mode.now)
    }

    /// Put the seat whose turn it is in `mode`. At the end of the turn, a
    /// listener of `mode.changed` hears it.
    pub(crate) fn set_mode(&mut self, mode: Mode) {
        let seat = self.seat_mut();
        if seat.mode.now != mode {
            seat.mode.now = mode;
            self.view_revision += 1;
        }
    }

    /// `set_mode` from Lua: Lua sends `mode.changed` itself, so the kernel
    /// does not send it again.
    pub(crate) fn set_mode_from_lua(&mut self, mode: Mode) {
        self.set_mode(mode);
        self.seat_mut().mode.tell();
    }

    /// The sets of the selection of the seat whose turn it is.
    pub(crate) fn selections(&self) -> Option<&Selections> {
        self.seats.get(&self.seat).map(|seat| &seat.selections)
    }

    /// Change the sets of the selection of the seat whose turn it is with
    /// `change`. Gives what `change` gives, and the revision of the sets
    /// after it.
    pub(crate) fn change_selections<R>(&mut self, change: impl FnOnce(&mut Selections) -> R) -> (R, u64) {
        let result = change(&mut self.seat_mut().selections);
        self.selection_revision += 1;
        (result, self.selection_revision)
    }

    /// A number that goes up at each change of the sets of a selection, and
    /// at each change of seat.
    pub(crate) fn selection_revision(&self) -> u64 {
        self.selection_revision
    }

    /// The automatic marks of the seat whose turn it is.
    pub(crate) fn marks(&self) -> Option<&AutoMarks> {
        self.seats.get(&self.seat).map(|seat| &seat.marks)
    }

    /// The automatic marks of the seat whose turn it is, to change.
    pub(crate) fn marks_mut(&mut self) -> &mut AutoMarks {
        &mut self.seat_mut().marks
    }

    /// The jump list of the view `view` of the seat whose turn it is.
    pub(crate) fn jumps(&self, view: &str) -> Option<&JumpList> {
        self.seats.get(&self.seat).and_then(|seat| seat.jumps.get(view))
    }

    /// The jump list of the view `view` of the seat whose turn it is, to
    /// walk.
    pub(crate) fn jumps_mut(&mut self, view: &str) -> &mut JumpList {
        self.seat_mut().jumps.get_mut(view)
    }

    /// The cursor of the seat whose turn it is jumps from `place` in the
    /// view `view`: the place goes on the jump list of the view.
    pub(crate) fn push_jump(&mut self, view: &str, place: JumpPlace) {
        self.jumps_mut(view).push(place);
        self.jump_serial += 1;
    }

    /// A number that goes up at each place that goes on a jump list.
    pub(crate) fn jump_serial(&self) -> u64 {
        self.jump_serial
    }

    /// The places of each jump list of the seat whose turn it is, by view.
    pub(crate) fn all_jumps(&self) -> HashMap<String, Vec<JumpPlace>> {
        self.seats.get(&self.seat).map(|seat| seat.jumps.all()).unwrap_or_default()
    }

    /// Put `lists` in place of each jump list of the seat whose turn it is.
    pub(crate) fn replace_jumps(&mut self, lists: HashMap<String, Vec<JumpPlace>>) {
        self.seat_mut().jumps.replace(lists);
    }

    /// The scope stack of the window `window` in the seat whose turn it is,
    /// outermost first. Empty: the whole song.
    pub(crate) fn scope(&self, window: WindowId) -> &[ScopeLevel] {
        self.seats.get(&self.seat).map_or(&[], |seat| seat.scopes.get(window))
    }

    /// Show the scope `levels` in the window `window`. The event
    /// `scope.changed` tells a listener at the end of the turn.
    pub(crate) fn set_scope(&mut self, window: WindowId, levels: Levels) {
        if self.seat_mut().scopes.set(window, levels) {
            self.scope_revision += 1;
            self.rows_revision += 1;
        }
    }

    /// Give a window that starts now (a split, a window of a saved screen)
    /// the scope `levels`, with no event. Empty levels forget the window.
    pub(crate) fn start_scope(&mut self, window: WindowId, levels: Levels) {
        self.seat_mut().scopes.start(window, levels);
        self.scope_revision += 1;
        self.rows_revision += 1;
    }

    /// A number that goes up at each change of the scope of a window.
    pub(crate) fn scope_revision(&self) -> u64 {
        self.scope_revision
    }

    /// A number that goes up at each change of the view state that the
    /// rows of a window of the arrange view are made from.
    pub(crate) fn rows_revision(&self) -> u64 {
        self.rows_revision
    }

    /// A Lua listener of the event or pattern `pattern` came (`on`), or the
    /// last one went.
    pub(crate) fn listen(&mut self, pattern: &str, on: bool) {
        self.listened.listen(pattern, on);
    }

    /// A Lua listener of `pattern` that hears only the payloads whose
    /// `name` is `name` came (`on`), or the last one went.
    pub(crate) fn listen_name(&mut self, pattern: &str, name: &str, on: bool) {
        self.listened.listen_name(pattern, name, on);
    }

    /// True if a Lua listener of the event `name` or of its family exists.
    pub(crate) fn listens(&self, name: &str) -> bool {
        self.listened.hears(name)
    }

    /// True if a Lua listener of the event `name`, of its family or of
    /// every event (`*`) exists: a key that Lua runs sends `name`, and a
    /// listener of `*` hears it too.
    pub(crate) fn listens_or_every(&self, name: &str) -> bool {
        self.listened.hears(name) || self.listened.patterns.contains("*")
    }

    /// A new Lua state has no listener, no window and no seat but the
    /// instance: the layout and the seats of Lua start again, and the ids
    /// of their windows too, and the options with the horizontal zoom.
    /// The cursor of the instance stays.
    pub(crate) fn lua_started(&mut self) {
        self.listened = Listened::default();
        self.seat = 0;
        self.seats.retain(|&id, _| id == 0);
        for seat in self.seats.values_mut() {
            seat.scrolls.clear();
            seat.rolls.clear();
            seat.selections.forget_windows();
            seat.scopes.clear();
            seat.zooms.clear();
            seat.folds.clear();
            seat.columns = Told::new(BeatColumns::default());
            seat.mode = Told::new(Mode::Normal);
        }
        self.open_rows.in_place.clear();
        self.selection_revision += 1;
        self.scope_revision += 1;
        self.view_revision += 1;
        self.rows_revision += 1;
    }

    /// The events of the changes since the last call, for the events that
    /// a Lua listener listens for: one for each seat whose cursor moved,
    /// one for each window that scrolled, one for each window that shows
    /// another scope, one for each seat whose open selection changed
    /// (`selection.changed`), and one for each seat whose mode the kernel
    /// changed (`mode.changed`). Lua is told of each change once, also of the
    /// changes that no listener hears.
    pub(crate) fn take_events(&mut self) -> Vec<KernelEvent> {
        self.take_heard().events
    }

    /// The events of [`Self::take_events`], and whether the kernel changed
    /// the mode of a seat or the scope of a window, which a listener hears
    /// or not.
    pub(crate) fn take_heard(&mut self) -> Heard {
        let moves = self.listened.hears(CURSOR_MOVED);
        let scrolls = self.listened.hears(VIEW_SCROLLED);
        let scopes = self.listened.hears(SCOPE_CHANGED);
        let selections = self.listened.hears(SELECTION_CHANGED);
        let zooms = self.listened.hears_name(OPTION_CHANGED, OptionChanged::ZOOM);
        let modes = self.listened.hears(MODE_CHANGED);
        let mut events = Vec::new();
        let mut reshaped = false;
        for (&id, seat) in &mut self.seats {
            if let Some((old, mode)) = seat.mode.tell_change() {
                reshaped = true;
                if modes {
                    events.push(KernelEvent::ModeChanged(ModeChanged { seat: id, mode, old, insert: None }));
                }
            }
            if let Some(changed) = seat.selections.tell(id)
                && selections
            {
                events.push(KernelEvent::SelectionChanged(changed));
            }
            if let Some((old, now)) = seat.columns.tell_change()
                && zooms
            {
                events.push(KernelEvent::OptionChanged(OptionChanged::zoom(now.per_beat(), old.per_beat())));
            }
            if let Some(cursor) = seat.cursor.tell()
                && moves
            {
                events.push(KernelEvent::CursorMoved(cursor.moved(id)));
            }
            let mut scrolled: Vec<_> = seat
                .scrolls
                .iter_mut()
                .filter_map(|(&key, scroll)| scroll.tell().map(|scroll| (key, scroll)))
                .filter(|_| scrolls)
                .collect();
            scrolled.sort_by_key(|&(key, _)| key);
            events.extend(scrolled.into_iter().map(|(key, scroll)| {
                KernelEvent::ViewScrolled(ViewScrolled {
                    seat: id,
                    window: key.window,
                    view: self.views.get(key.view as usize).map(|view| view.name.clone()).unwrap_or_default(),
                    left: scroll.left,
                    top: scroll.top,
                })
            }));
            let shown = seat.scopes.tell(id);
            reshaped |= !shown.is_empty();
            if scopes {
                events.extend(shown.into_iter().map(KernelEvent::ScopeChanged));
            }
        }
        Heard { events, reshaped }
    }
}

#[cfg(test)]
mod tests;
