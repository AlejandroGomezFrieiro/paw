//! `paw.api`: the painter of the rows of the arrange view
//! (`crate::painter`). The arrange view asks it for the rows of a whole
//! window, and draws the window itself when the painter declines it.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use paw_scene::props::Jump;

use crate::grid::{KernelPart, Rect, Style};
use crate::model::graph::Routes;
use crate::model::nest::Timing;
use crate::model::{Id, Project};
use crate::session::{Session, short_device_name};
use crate::painter::{LuaDrawn, LuaHeadAsk, LuaRow, CurveGlyphs, Crossed, Decline, Fill, FoldCursor, InputLevel, FoldPaint, FoldTarget, Gesture, KindShown, MarksPlace, HuePalette, Look, hue_groups, LiveOverlay, Meter, MeterGlyphs, Playhead, Line, Member, PaintedRow, Places, PlacedRow, Sources, TimeAxis, Timeline, WindowFacts, WindowPaint, row_colours, shown_names, window_decline};
use crate::rows::{RowKind, RowMap};
use crate::view_state::{WindowId, group_folded};

use super::Shared;
use super::typed::{Data, Many};

/// A window of the arrange view, as the view lays it out: where its
/// buffer is on the screen, its columns, and its rows.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct PaintWindow {
    window: WindowId,
    /// The buffer of the window on the screen, and the cells that it may
    /// draw on.
    buffer: PaintRect,
    clip: PaintRect,
    /// The columns of the part column, at the left of the heads.
    column: i32,
    /// The columns of the heads, from the stripe up to the rule.
    heads: u16,
    /// The first column of the timeline, and its columns.
    timeline_x: i32,
    timeline_width: u16,
    /// The lines of the ruler, over the rows.
    #[serde(default)]
    ruler_rows: i32,
    /// The kernel may draw a scroll or a zoom of the window again from
    /// this paint and the ruler that it keeps, with no call into Lua
    /// (`scroll_frame`).
    #[serde(default)]
    scrolls: bool,
    /// The rows of the parts in order, in the lines of the window.
    rows: Vec<WindowRow>,
    /// The row of the master.
    #[serde(default)]
    master: Option<WindowRow>,
    /// The part that the cursor is on.
    #[serde(default)]
    cursor_part: Option<Id>,
    /// The clip that the cursor is on.
    #[serde(default)]
    cursor_clip: Option<Id>,
    /// The clips of the set of visual mode.
    #[serde(default)]
    chosen: Vec<ChosenClip>,
    /// The beats of the scope of the window.
    #[serde(default)]
    scope: Option<Span>,
    /// A take is being made.
    #[serde(default)]
    recording: bool,
    #[serde(flatten)]
    facts: WindowFacts,
    /// The color of the master in the theme (`#rrggbb`).
    master_colour: String,
    /// The cell of the cursor, on the row of the part of the cursor.
    #[serde(default)]
    cursor: Option<CursorCell>,
    /// The ranges of visual mode.
    #[serde(default)]
    ranges: Vec<Range>,
    /// The curve lane, the clip lane or the take lane (from 1) of the
    /// part of the cursor that the cursor is on, if any.
    #[serde(default)]
    cursor_lane: Option<Id>,
    #[serde(default)]
    cursor_source: Option<Id>,
    #[serde(default)]
    cursor_take: Option<u32>,
    /// The beat of the cursor in the song, where the head of a curve lane
    /// reads its value.
    #[serde(default)]
    cursor_beat: f64,
    /// How the curves of the window are drawn (`paw.draw.curve_glyphs`).
    #[serde(default)]
    curve: CurveGlyphs,
    /// The screen shows pixels under the cells (`paw.ui.can_picture`): the
    /// view draws the waveforms in pixels, and their cells stay blank.
    #[serde(default)]
    pixels: bool,
    /// The letter of each kind of subproject that an extension defines,
    /// by the name of the kind.
    #[serde(default)]
    nest_letters: HashMap<String, String>,
    /// The kind of each part of a row that has one (`paw.part_kinds.of`).
    #[serde(default)]
    part_kinds: Vec<PartOfKind>,
    /// Each kind of part that an extension defines, by the name of the
    /// kind.
    #[serde(default)]
    kinds: HashMap<String, KindLook>,
    /// The number of the whole frame of the grid that the paint drew on
    /// last ([`crate::grid::WholeFrame`]). A move of the cursor draws only
    /// the rows that it changes on that grid.
    #[serde(skip)]
    whole: u64,
}

/// A part and the name of its kind.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct PartOfKind {
    part: Id,
    kind: String,
}

/// What the head of a part shows of a kind that an extension defines: its
/// letter.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct KindLook {
    letter: String,
}

impl PaintWindow {
    /// What the head of each part of a kind shows of its kind.
    fn kinds_shown(&self) -> HashMap<Id, KindShown> {
        self.part_kinds
            .iter()
            .map(|of| match self.kinds.get(&of.kind) {
                Some(look) => (of.part, KindShown::Letter(look.letter.clone())),
                None => (of.part, KindShown::Absent(of.kind.clone())),
            })
            .collect()
    }
}

impl PaintWindow {
    /// What the row of the cursor shows of the part of the cursor.
    fn cursor_row(&self) -> RowKind {
        row_kind(self.cursor_lane, self.cursor_source, self.cursor_take)
    }
}

/// What a row shows of its part: the curve lane `lane`, the clip lane
/// `source`, the take lane `take`, or with none the part itself.
fn row_kind(lane: Option<Id>, source: Option<Id>, take: Option<u32>) -> RowKind {
    match (lane, source, take) {
        (Some(lane), _, _) => RowKind::Lane { lane },
        (_, Some(lane), _) => RowKind::Source { lane },
        (_, _, Some(n)) => RowKind::Take { n },
        _ => RowKind::Part,
    }
}

/// Where the cursor is after a move of the cursor alone
/// (`paw.api.arrange_moved`): its cell, its part, its clip, its lane and
/// its beat, as the fields of the same names of [`PaintWindow`].
#[derive(Deserialize, JsonSchema)]
pub(crate) struct MovedCursor {
    #[serde(default)]
    cursor: Option<CursorCell>,
    #[serde(default)]
    cursor_part: Option<Id>,
    #[serde(default)]
    cursor_clip: Option<Id>,
    #[serde(default)]
    cursor_lane: Option<Id>,
    #[serde(default)]
    cursor_source: Option<Id>,
    #[serde(default)]
    cursor_take: Option<u32>,
    #[serde(default)]
    cursor_beat: f64,
}

/// What a paint does with the meters and the playhead, the overlays of
/// the kernel over a window.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Overlays {
    /// Live parts of the screen: the screen lists its live parts.
    Live,
    /// Cells of the frame.
    Cells,
    /// None: they are the live parts of the frame before, which the
    /// kernel draws again over the window after (a move of the cursor).
    Kept,
    /// The meters are the live parts of the frame before, and the
    /// playhead is made again for the axis of now (a scroll or a zoom).
    Scrolled,
}

/// The cell of the cursor in the columns of the timeline: its first
/// column, its columns, and its highlight group. `from` and `to` are the
/// beats of the window that the cell shows, for a scroll or a zoom in the
/// kernel: from the point up to the next line of the grid. A cell with no
/// `to` takes one column.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct CursorCell {
    x: i32,
    w: i32,
    style: String,
    #[serde(default)]
    from: Option<f64>,
    #[serde(default)]
    to: Option<f64>,
}

impl CursorCell {
    /// True when the block of the cursor is wider than its point, in a
    /// style that fills it: the painter draws its left edge, the point
    /// where each action at the cursor acts, in `CursorEdge`.
    fn shows_point(&self) -> bool {
        self.w > 1 && matches!(self.style.as_str(), "Cursor" | "CursorOff" | "InsertCursor")
    }

    /// Put the cell on the columns of its beats on `axis`, as
    /// `paw.axis` puts it (`Axis:range`).
    fn place(&mut self, axis: &TimeAxis<'_>) {
        let Some(from) = self.from else { return };
        let x0 = axis.x_of(from);
        let x1 = self.to.map_or(x0 + 1, |to| axis.x_of(to).max(x0 + 1));
        (self.x, self.w) = (x0, x1 - x0);
    }
}

/// A range of visual mode: the rows from `r0` to `r1` (their numbers in
/// the scope), whole rows (`line`) or the beats from `c0` to `c1`.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct Range {
    r0: u32,
    r1: u32,
    #[serde(default)]
    c0: f64,
    #[serde(default)]
    c1: f64,
    #[serde(default)]
    line: bool,
    #[serde(default)]
    primary: bool,
}

/// A row of a window: its part, its number in the scope, its first line,
/// its lines, and the lane of the part that it shows.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
pub(crate) struct WindowRow {
    part: Id,
    #[serde(default)]
    index: u32,
    y: i32,
    h: u16,
    /// The curve lane, the clip lane or the take lane (from 1) of the part
    /// that the row shows: none for the row of the part itself.
    #[serde(default)]
    lane: Option<Id>,
    #[serde(default)]
    source: Option<Id>,
    #[serde(default)]
    take: Option<u32>,
    /// The row is the closing line under the parts that the return row
    /// `part` shows in place.
    #[serde(default)]
    closing: bool,
}

/// A clip of the set of visual mode.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ChosenClip {
    clip: Id,
    /// The first of a set of more than one.
    #[serde(default)]
    primary: bool,
}

/// A stretch of beats.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
pub(crate) struct Span {
    from: f64,
    to: f64,
}

/// A rectangle of cells.
#[derive(Clone, Copy, Serialize, Deserialize, JsonSchema)]
pub(crate) struct PaintRect {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl From<PaintRect> for Rect {
    fn from(area: PaintRect) -> Self {
        Rect { x: area.x, y: area.y, w: area.w, h: area.h }
    }
}

/// A head that the view draws itself on a row of a window of the arrange
/// view (`paw.api.arrange_heads`): the part of the row, the curve lane
/// that the row shows (none for the row of the part or of the master), the
/// key of all that the head reads, and the place of the head on the
/// screen, from its stripe up to the rule.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ArrangeHead {
    part: Id,
    #[serde(default)]
    lane: Option<Id>,
    key: String,
    at: PaintRect,
}

/// What the view drew of a head of [`ArrangeHead`] in one state of its row
/// (`paw.api.arrange_head_keep`): the row, whether the cursor is on it,
/// the place of the meter and of the level at the input in the cells of
/// the head after its stripe, the column of the marks on the part in the
/// cells of the head, whether the head shows pixels, and whether its draw
/// read the cursor or a level.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct ArrangeHeadDrawn {
    part: Id,
    #[serde(default)]
    lane: Option<Id>,
    selected: bool,
    #[serde(default)]
    meter: Option<PaintRect>,
    #[serde(default)]
    input: Option<PaintRect>,
    #[serde(default)]
    name_at: Option<i32>,
    #[serde(default)]
    pictured: bool,
    #[serde(default)]
    moving: bool,
}

/// A length of the screen as a count of cells.
fn size(n: i32) -> u16 {
    u16::try_from(n.max(0)).unwrap_or(u16::MAX)
}

impl ArrangeHead {
    /// What the painter asks of the head, with the cells of the window
    /// `clip` on the screen `screen`.
    fn ask(self, clip: Rect, screen: Rect) -> LuaHeadAsk {
        let at = Rect::from(self.at);
        let seen = at.intersect(&clip).intersect(&screen);
        let shown = Rect { x: seen.x - at.x, y: seen.y - at.y, ..seen };
        LuaHeadAsk { row: LuaRow { part: self.part, lane: self.lane }, key: self.key, width: size(at.w), height: size(at.h), at, shown }
    }
}

/// Keep the cells of the head that `drawn` names in `window`, as the
/// screen shows them now.
fn keep_head(sh: &Shared, window: WindowId, drawn: ArrangeHeadDrawn) -> bool {
    let row = LuaRow { part: drawn.part, lane: drawn.lane };
    let mut painter = sh.screen.painter.borrow_mut();
    let Some(at) = painter.lua.place(window, row) else { return false };
    let cells = sh.screen.grid.borrow().cells_at(at.x, at.y, size(at.w), size(at.h));
    let facts = LuaDrawn { meter: drawn.meter.map(Rect::from), input: drawn.input.map(Rect::from), name_at: drawn.name_at, pictured: drawn.pictured, moving: drawn.moving };
    painter.lua.keep(window, row, drawn.selected, cells, facts)
}

/// The rows of a window that the painter drew, or why it drew none.
#[derive(Serialize, JsonSchema)]
pub(crate) struct PaintedWindow {
    /// Why the painter did not draw the window: the view draws it.
    #[serde(skip_serializing_if = "Option::is_none")]
    declined: Option<String>,
    /// The rows in the order of the call, the master last.
    rows: Vec<PaintedRowOut>,
    /// The cell of the cursor on the screen.
    #[serde(skip_serializing_if = "Option::is_none")]
    caret: Option<PaintRect>,
    /// How many live parts of the screen paw added: the meters.
    live: u32,
}

impl PaintedWindow {
    /// No rows: the painter declined the window for `reason`.
    fn declined(reason: String) -> Self {
        Self { declined: Some(reason), rows: Vec::new(), caret: None, live: 0 }
    }
}

/// What a row drawn by the painter gives the view, in the lines and the
/// columns of the window: the cells of its head that a press reaches, and
/// the waveforms that the view draws in pixels under its timeline.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "PaintedRow")]
pub(crate) struct PaintedRowOut {
    hits: Vec<HitOut>,
    pictures: Vec<PictureOut>,
}

/// A waveform that the view draws in pixels under the body of a box on a
/// row, where the terminal shows pixels: the clip, the take of a take
/// lane, the first column of the box on the timeline and its width in
/// cells, how far into its first cell the clip begins, the color of its
/// part, and whether it is faint (a muted clip, a take that does not play).
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "PaintedPicture")]
pub(crate) struct PictureOut {
    clip: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    take: Option<usize>,
    x: i32,
    w: i32,
    phase: f64,
    colour: String,
    faint: bool,
}

/// The cells of a head that a press reaches, and what the press does.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "HeadHit")]
pub(crate) struct HitOut {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    gesture: Gesture,
}

impl PaintedRowOut {
    /// What `row` gives the view, with the heads from the column `heads_x`.
    fn of(row: &PaintedRow, heads_x: i32) -> Self {
        let (x, y) = (heads_x + 1, row.row.y);
        let hits = row.head.hits.iter().map(|hit| HitOut { x: x + hit.rect.x, y: y + hit.rect.y, w: hit.rect.w, h: hit.rect.h, gesture: hit.gesture }).collect();
        let pictures = row.body.iter().flat_map(|body| &body.pictures).map(|picture| PictureOut {
            clip: picture.clip,
            take: picture.take,
            x: picture.x,
            w: picture.w,
            phase: picture.phase,
            colour: picture.colour.clone(),
            faint: picture.faint,
        });
        PaintedRowOut { hits, pictures: pictures.collect() }
    }
}

/// The beat at the left edge of the window `window` of the arrange view,
/// which the kernel keeps, and the columns of a beat.
fn left_and_zoom(sh: &Shared, window: WindowId) -> (f64, f64) {
    let states = sh.view_state.borrow();
    let left = states.view_named("arrange").map_or(0.0, |view| states.scroll(window, view).left);
    (left, states.columns().per_beat())
}

/// The closed time folds of `map` at `zoom` columns a beat, each with its
/// width in the beats of the view.
fn jumps(map: &RowMap, zoom: f64) -> Vec<Jump> {
    map.time_folds.iter().map(|fold| Jump(fold.from, fold.to, f64::from(fold.cells) / zoom)).collect()
}

impl WindowRow {
    fn kind(self) -> RowKind {
        row_kind(self.lane, self.source, self.take)
    }

    /// What the row shows: a closing line shows no row of the map.
    fn line(self) -> Line {
        if self.closing { Line::Closing } else { Line::Row(self.kind()) }
    }

    fn placed(self) -> PlacedRow {
        PlacedRow { part: self.part, line: self.line(), y: self.y, h: self.h }
    }

    fn lines(self) -> (i32, i32) {
        (self.y, i32::from(self.h))
    }
}

/// What the folds of the window `window` change on its rows: the names
/// that heads show in place of the names of their parts, and the groups
/// that are folded into their rows.
fn folds_shown(sh: &Shared, window: WindowId, map: &RowMap, project: &Project, look: &Look, places: &Places) -> (HashMap<Id, String>, Vec<Id>) {
    let states = sh.view_state.borrow();
    let folds = states.folds(window);
    let list = folds.map_or(&[][..], |folds| &folds.folds[..]);
    let folded = map.parts.iter().copied().filter(|&part| group_folded(list, part)).collect();
    (shown_names(map, folds, project, look, places), folded)
}

impl PaintWindow {
    /// The rows of the window in the lines of the view, with what the
    /// painter needs to know of them: `rows` placed, the parts with open
    /// lanes, the names of the heads, the folded groups and the blocks of
    /// `map`.
    fn window_paint<'a>(&'a self, map: &'a RowMap, rows: &'a [PlacedRow], open_lanes: &'a [Id], names: &'a HashMap<Id, String>, folded: &'a [Id]) -> WindowPaint<'a> {
        WindowPaint {
            window: self.window,
            rows,
            master: self.master.map(WindowRow::placed),
            head_width: self.heads,
            cursor_part: self.cursor_part,
            cursor_row: self.cursor_row(),
            cursor_beat: self.cursor_beat,
            open_lanes,
            names,
            folded,
            places: &map.places,
            place: map.nest,
        }
    }
}

/// Put the heads and the timelines of `rows` on `grid`, from the columns
/// of the heads and of the timelines and the first line of the window
/// `at`, each in its area of `areas`.
fn put_rows(grid: &mut crate::grid::Grid, rows: &[PaintedRow], at: (i32, i32, i32), areas: (Rect, Rect)) {
    let (heads_x, lanes_x, y) = at;
    for row in rows {
        grid.put_cells(&row.head.cells, heads_x, y + row.row.y, areas.0);
        if let Some(body) = &row.body {
            grid.put_cells(&body.cells, lanes_x, y + row.row.y, areas.1);
        }
    }
}

/// Where the cursor of a window was before a move of the cursor alone:
/// what of it the rows of the window show.
struct CursorPlace {
    part: Option<Id>,
    clip: Option<Id>,
    beat: f64,
}

impl CursorPlace {
    fn of(paint: &PaintWindow) -> Self {
        Self { part: paint.cursor_part, clip: paint.cursor_clip, beat: paint.cursor_beat }
    }
}

/// The rows of a window that a paint draws.
enum RowsAgain {
    /// Each row, and all that goes over the rows.
    All,
    /// The rows that the move of the cursor from this place changes, on
    /// the grid that holds the paint of the window from before the move.
    Moved(CursorPlace),
}

impl RowsAgain {
    /// Which of the placed `rows` of `paint` to draw. A move of the
    /// cursor changes the rows of the part that it leaves and of the part
    /// that it enters, and the rows of the curve lanes when its beat
    /// changes: their heads read the value at the cursor. A window whose
    /// rows show more of the cursor is drawn whole: the cursor on the
    /// master, a clip of the cursor on another part, folds of time, blocks
    /// and parts in place, ranges of visual mode, and pictures under the
    /// cells.
    fn drawn(&self, paint: &PaintWindow, map: &RowMap, project: &Project, rows: &[PlacedRow]) -> Drawn {
        let all = Drawn { rows: rows.to_vec(), some: false };
        let RowsAgain::Moved(before) = self else { return all };
        let parts = [before.part, paint.cursor_part];
        let shows_more = !paint.ranges.is_empty() || paint.pixels || !map.time_folds.is_empty() || !map.blocks.is_empty() || !map.places.is_empty();
        let on_master = paint.master.is_some_and(|master| parts.contains(&Some(master.part)));
        let owner_of = |clip: Option<Id>| clip.map(|clip| project.parts.iter().find(|part| part.clips.iter().any(|c| c.id == clip)).map(|part| part.id()));
        let clip_moved = before.clip != paint.cursor_clip;
        let clip_elsewhere = clip_moved && [before.clip, paint.cursor_clip].into_iter().map(owner_of).any(|owner| owner.is_some_and(|owner| !parts.contains(&owner)));
        if shows_more || on_master || clip_elsewhere {
            return all;
        }
        let beat_moved = before.beat.to_bits() != paint.cursor_beat.to_bits();
        let changed = |row: &&PlacedRow| parts.contains(&Some(row.part)) || (beat_moved && matches!(row.line, Line::Row(RowKind::Lane { .. })));
        Drawn { rows: rows.iter().filter(changed).copied().collect(), some: true }
    }
}

/// The rows that a paint draws.
struct Drawn {
    rows: Vec<PlacedRow>,
    /// Only some rows: the master and the other rows stay as the grid
    /// holds them.
    some: bool,
}

impl Drawn {
    /// The bands of the screen in `clip` that the drawn rows cover, for a
    /// window whose rows start at line `y`.
    fn bands(&self, clip: Rect, y: i32) -> Vec<Rect> {
        if !self.some {
            return vec![clip];
        }
        self.rows.iter().map(|row| clip.intersect(&Rect { x: clip.x, y: y + row.y, w: clip.w, h: i32::from(row.h) })).collect()
    }
}

/// Make the hues of the rows of `parts` and of the master, so that their
/// highlight groups are set before a paint.
fn make_hues(sh: &Shared, session: &Session, look: &Look, parts: &[Id], master_colour: &str) {
    let (mut hues, mut highlights) = (sh.screen.hues.borrow_mut(), sh.screen.highlights.borrow_mut());
    for colour in row_colours(session, look, parts, master_colour) {
        hues.make(colour, &mut highlights);
    }
}

/// Draw the rows of `paint` on the grid, or nothing when the painter
/// declines the window. `redraw` tells which rows: the other rows and
/// what goes over them stay as the grid holds them.
fn paint_window(sh: &Shared, paint: &PaintWindow, overlays: Overlays, redraw: RowsAgain) -> PaintedWindow {
    let declined = |decline: Decline| PaintedWindow::declined(decline.to_string());
    let map = super::rows::row_map(sh, paint.window);
    if let Some(decline) = window_decline(&map, &sh.session.borrow().doc.project, paint.facts) {
        return declined(decline);
    }
    let (left, zoom) = left_and_zoom(sh, paint.window);
    let folds = jumps(&map, zoom);
    let axis = TimeAxis::new(left, zoom, &folds);
    let views = sh.views.borrow();
    let Some((description, look_revision)) = views.get("arrange") else {
        return declined(Decline::NoLook);
    };
    let look = match Look::of(description) {
        Ok(look) => look,
        Err(decline) => return declined(decline),
    };
    let mut session = sh.session.borrow_mut();
    let places = Places::default();
    let (names, folded) = folds_shown(sh, paint.window, &map, &session.doc.project, &look, &places);
    let members = session.doc.project.parts.iter().filter(|part| part.parent.is_some_and(|group| folded.contains(&group))).map(|part| part.id());
    let parts: Vec<Id> = paint.rows.iter().map(|row| row.part).chain(members).collect();
    make_hues(sh, &session, &look, &parts, &paint.master_colour);
    let highlights = sh.screen.highlights.borrow();
    let styles = |name: &str| highlights.get(name);
    let known = |name: &str| highlights.is_set(name);
    let routes = Routes::of(&session.doc.project);
    let kinds = paint.kinds_shown();
    let sources = Sources {
        look: &look, look_revision, master_colour: &paint.master_colour, full_colour: highlights.full_colour, styles: &styles, known: &known, routes: &routes, places: &places, kinds: &kinds,
    };
    let clock = map.time.clock(&session.doc.project);
    let timing = clock.timing();
    let lines = axis.grid_lines(clock.bars(session.doc.project.tempo_map()), i32::from(paint.timeline_width));
    let transport = &session.transport;
    let looped = (transport.loop_enabled && transport.loop_end > transport.loop_start).then(|| (timing.nest_beat(transport.loop_start), timing.nest_beat(transport.loop_end)));
    let chosen: HashMap<Id, Member> = paint.chosen.iter().map(|c| (c.clip, if c.primary { Member::Primary } else { Member::Member })).collect();
    let timeline = Timeline {
        axis,
        width: paint.timeline_width,
        lines: &lines,
        looped,
        scope: paint.scope.map(|span| (span.from, span.to)),
        cursor_clip: paint.cursor_clip,
        chosen: &chosen,
        recording: paint.recording,
        pixels: paint.pixels,
        time: map.time,
        curve: paint.curve,
        letters: &paint.nest_letters,
    };
    let rows: Vec<PlacedRow> = paint.rows.iter().map(|row| row.placed()).collect();
    let drawn = redraw.drawn(paint, &map, &session.doc.project, &rows);
    let open_lanes: Vec<Id> = map.rows.iter().filter(|row| matches!(row.kind, RowKind::Lane { .. })).map(|row| row.part).collect();
    let mut window = paint.window_paint(&map, &drawn.rows, &open_lanes, &names, &folded);
    window.master = window.master.filter(|_| !drawn.some);
    let painted = sh.screen.painter.borrow_mut().window(&window, &timeline, &mut session, &sources);
    let painted = match painted {
        Ok(painted) => painted,
        Err(decline) => return declined(decline),
    };
    let (x, y, clip) = (paint.buffer.x, paint.buffer.y, Rect::from(paint.clip));
    let heads_x = x + paint.column;
    let heads = clip.intersect(&Rect { x: heads_x, y, w: i32::from(paint.heads), h: paint.buffer.h });
    let lanes_x = x + paint.timeline_x;
    let lanes = clip.intersect(&Rect { x: lanes_x, y, w: i32::from(paint.timeline_width), h: paint.buffer.h });
    let bands = drawn.bands(clip, y);
    let mut grid = sh.screen.grid.borrow_mut();
    put_rows(&mut grid, &painted, (heads_x, lanes_x, y), (heads, lanes));
    let top = rows.first().map_or(0, |row| row.y);
    let marks = MarksPlace { rows: &painted, top, heads_x, lanes_x, y, axis, width: i32::from(paint.timeline_width), height: paint.master.map_or(paint.buffer.h, |master| master.y) };
    let place = Place { x, y, lanes_x, timeline_width: i32::from(paint.timeline_width), heads_width: paint.timeline_x - 1, axis, scope_end: first(&look.scope_end) };
    let (mut caret, mut heads_over) = (None, Vec::new());
    for band in bands {
        marks.draw(views.mark_layers("arrange"), &mut OnGrid { grid: &mut grid, at: (0, 0), area: band }, &styles);
        (caret, heads_over) = draw_fills(&mut grid, paint, place, band, &styles);
        let folds_over = FoldsOver { paint, rows: &rows, map: &map, axis, at: (lanes_x, y), area: lanes.intersect(&band) };
        folds_over.draw(&mut grid, &session.doc.project, &look, &styles);
        marks.draw_times(views.mark_layers("arrange"), &mut OnGrid { grid: &mut grid, at: (0, 0), area: band }, &styles);
    }
    let glyphs = MeterGlyphs { full: look.meter_full, half: look.meter_half, off: first(&look.meter_off), upper: first(&look.upper), ascii: look.ascii };
    let mut meters: Vec<LiveOverlay> = meters_of(&painted, paint, (heads_x, y), clip, &glyphs).into_iter().map(LiveOverlay::Meter).collect();
    meters.extend(inputs_of(&painted, &session.doc.project, (heads_x, y), clip, &look).map(LiveOverlay::Input));
    drop(grid);
    drop(highlights);
    drop(session);
    let live = show_meters(sh, meters, overlays);
    let crossed = crossed(&painted);
    let timeline = Rect { x: lanes_x, y, w: i32::from(paint.timeline_width), h: paint.master.map_or(paint.buffer.h, |master| master.y) };
    let playhead = PlayheadBase { area: timeline, clip, from: axis.origin(), per: axis.zoom(), jumps: folds.clone(), rows: crossed, glyph: look.playhead, cap: look.cap, timing };
    if overlays != Overlays::Kept {
        sh.screen.last_over.borrow_mut().insert(paint.window, LastOver { heads: heads_over, playhead });
    }
    PaintedWindow {
        declined: None,
        rows: painted.iter().map(|row| PaintedRowOut::of(row, paint.column)).collect(),
        caret,
        live: u32::try_from(live).unwrap_or(u32::MAX),
    }
}

/// The time folds and the closed blocks of a window over its rows: the
/// window, its placed rows, its row map and axis, the place of its
/// timeline on the screen and the cells that the folds may draw on.
struct FoldsOver<'a> {
    paint: &'a PaintWindow,
    rows: &'a [PlacedRow],
    map: &'a RowMap,
    axis: TimeAxis<'a>,
    at: (i32, i32),
    area: Rect,
}

impl FoldsOver<'_> {
    /// Draw the folds on `grid`, with the cursor of the window on them.
    fn draw(&self, grid: &mut crate::grid::Grid, project: &Project, look: &Look, styles: &dyn Fn(&str) -> Style) {
        let paint = self.paint;
        let style = paint.cursor.as_ref().map(|cursor| cursor.style.as_str()).filter(|style| matches!(*style, "CursorVisual" | "CursorHollow")).unwrap_or("Cursor");
        let folds = FoldPaint {
            rows: self.rows,
            axis: self.axis,
            width: i32::from(paint.timeline_width),
            time_folds: &self.map.time_folds,
            blocks: &self.map.blocks,
            cursor: paint.cursor_part.map(|part| FoldCursor { part, beat: paint.cursor_beat, style }),
        };
        folds.draw(&mut OnGrid { grid, at: self.at, area: self.area }, project, look, styles);
    }
}

/// The timeline of a window on the grid of the screen, from `at`, drawn
/// only inside `area`.
struct OnGrid<'a> {
    grid: &'a mut crate::grid::Grid,
    at: (i32, i32),
    area: Rect,
}

impl FoldTarget for OnGrid<'_> {
    fn under(&self, x: i32, y: i32, w: i32, h: u16) -> paw_scene::cells::Cells {
        self.grid.cells_at(self.at.0 + x, self.at.1 + y, u16::try_from(w.max(0)).unwrap_or(u16::MAX), h)
    }

    fn put(&mut self, x: i32, y: i32, cells: &paw_scene::cells::Cells) {
        self.grid.put_cells(cells, self.at.0 + x, self.at.1 + y, self.area);
    }
}

/// What the playhead crosses on each row of `painted` that has a
/// timeline.
fn crossed(painted: &[PaintedRow]) -> Vec<Crossed> {
    painted
        .iter()
        .filter_map(|row| {
            let body = row.body.as_ref()?;
            let (covered, names) = (body.covered.clone(), body.names.clone());
            Some(Crossed { y: row.row.y, h: i32::from(row.row.h), covered, names, curve: matches!(row.row.line, Line::Row(RowKind::Lane { .. })) })
        })
        .collect()
}

/// Where a window is on the screen: its buffer, the first column of its
/// timeline, the columns of the timeline and of the heads that a range of
/// whole rows lights, its time axis, and the glyph of the end of a scope.
#[derive(Clone, Copy)]
struct Place<'a> {
    x: i32,
    y: i32,
    lanes_x: i32,
    timeline_width: i32,
    heads_width: i32,
    axis: TimeAxis<'a>,
    scope_end: char,
}

/// The first character of `glyph`, or a space.
fn first(glyph: &str) -> char {
    glyph.chars().next().unwrap_or(' ')
}

/// Draw the cursor and the ranges of visual mode of `paint` over its
/// timelines, then the time out of the scope again over them, then the
/// cursor on the master. The row of a clip lane shows no cursor, as in
/// Lua. Gives the cell of the cursor on a row of a part or a curve lane,
/// on the screen, and the ranges of whole rows over the heads, which go
/// over what the view draws on the heads after.
fn draw_fills(grid: &mut crate::grid::Grid, paint: &PaintWindow, place: Place<'_>, clip: Rect, styles: &dyn Fn(&str) -> Style) -> (Option<PaintRect>, Vec<Fill>) {
    let mut fills = Vec::new();
    let mut heads = Vec::new();
    let mut boxes = Vec::new();
    let lanes = Rect { x: place.lanes_x, y: place.y, w: place.timeline_width, h: i32::MAX / 4 };
    let lane = |x: i32, row: (i32, i32), w: i32| Rect { x: place.lanes_x + x, y: place.y + row.0, w, h: row.1 }.intersect(&lanes);
    let mut caret = None;
    if let Some(cursor) = &paint.cursor {
        let cursor_row = paint.cursor_row();
        let shows_cursor = !matches!(cursor_row, RowKind::Source { .. });
        let on_row = paint.rows.iter().find(|row| shows_cursor && Some(row.part) == paint.cursor_part && row.line() == Line::Row(cursor_row));
        if let Some(row) = on_row {
            let (y, h) = row.lines();
            fills.push(Fill { rect: lane(cursor.x, (y, 1), cursor.w), glyph: None, style: cursor.style.clone() });
            if cursor.shows_point() {
                fills.push(Fill { rect: lane(cursor.x, (y, 1), 1), glyph: None, style: "CursorEdge".into() });
            }
            if h > 1 && cursor.style != "CursorHollow" {
                fills.push(Fill { rect: lane(cursor.x, (y + 1, h - 1), cursor.w), glyph: None, style: "CursorTail".into() });
            }
            boxes.push(Rect { x: cursor.x, y, w: cursor.w, h });
            caret = Some(PaintRect { x: place.lanes_x + cursor.x.max(0), y: place.y + y, w: cursor.w, h: 1 });
        }
    }
    for range in &paint.ranges {
        let style = if range.primary { "VisualPrimary" } else { "Visual" };
        for row in paint.rows.iter().filter(|row| row.line() == Line::Row(RowKind::Part) && row.index >= range.r0 && row.index <= range.r1) {
            let (y, h) = row.lines();
            if range.line {
                heads.push(Fill { rect: Rect { x: place.x, y: place.y + y, w: place.heads_width, h }, glyph: None, style: style.into() });
                fills.push(Fill { rect: lane(0, (y, h), place.timeline_width), glyph: None, style: style.into() });
                boxes.push(Rect { x: 0, y, w: place.timeline_width, h });
            } else {
                let from = place.axis.x_of(range.c0).max(0);
                let to = place.axis.x_of(range.c1).min(place.timeline_width);
                if to > from {
                    fills.push(Fill { rect: lane(from, (y, h), to - from), glyph: None, style: style.into() });
                    boxes.push(Rect { x: from, y, w: to - from, h });
                }
            }
        }
    }
    if let Some(scope) = paint.scope {
        fills.extend(scope_fills(scope, &boxes, place));
    }
    for fill in &fills {
        fill.draw(grid, clip, styles);
    }
    let master_cursor = paint.master.filter(|master| Some(master.part) == paint.cursor_part);
    if let (Some(cursor), Some(master)) = (&paint.cursor, master_cursor) {
        Fill { rect: lane(cursor.x, (master.y, 1), cursor.w), glyph: None, style: cursor.style.clone() }.draw(grid, clip, styles);
    }
    (caret, heads)
}

/// The meters of the heads of `painted`, with the heads from the column
/// and the line `at` of the screen.
fn meters_of(painted: &[PaintedRow], paint: &PaintWindow, at: (i32, i32), clip: Rect, glyphs: &MeterGlyphs) -> Vec<Meter> {
    let (heads_x, y) = at;
    painted
        .iter()
        .filter_map(|row| {
            let meter = row.head.meter?;
            let rect = Rect { x: heads_x + 1 + meter.x, y: y + row.row.y + meter.y, w: meter.w, h: meter.h };
            let stereo = paint.master.is_some_and(|master| master.part == row.row.part);
            Some(Meter { rect, clip, part: row.row.part, stereo, glyphs: glyphs.clone() })
        })
        .collect()
}

/// The levels at the audio inputs of the heads of `painted`, with the
/// heads from the column and the line `at` of the screen.
fn inputs_of<'a>(painted: &'a [PaintedRow], project: &'a Project, at: (i32, i32), clip: Rect, look: &'a Look) -> impl Iterator<Item = InputLevel> + 'a {
    let (heads_x, y) = at;
    let glyphs: Arc<[String]> = std::iter::once(look.dot.clone()).chain(look.eighths.iter().cloned()).collect();
    painted.iter().filter_map(move |row| {
        let cell = row.head.input?;
        let channels = project.part(row.row.part)?.input()?;
        let rect = Rect { x: heads_x + 1 + cell.x, y: y + row.row.y + cell.y, w: cell.w, h: cell.h };
        Some(InputLevel { rect, clip, channels, glyphs: Arc::clone(&glyphs) })
    })
}

/// The time out of the scope `scope` over the cells of `boxes` (in the
/// columns of the timeline and the lines of the window), as the view draws
/// it over what it puts over the rows: dimmed before the scope, blank
/// after it, and its hard edge at its end.
fn scope_fills(scope: Span, boxes: &[Rect], place: Place<'_>) -> Vec<Fill> {
    let width = place.timeline_width;
    let before = place.axis.x_of(scope.from).max(0);
    let end = place.axis.x_of(scope.to);
    let mut bands = Vec::new();
    if before > 0 {
        bands.push((0, before, None, "ScopeOutside"));
    }
    if end < width {
        let end = end.max(0);
        bands.push((end, width - end, Some(' '), "ScopeOutside"));
        bands.push((end, 1, Some(place.scope_end), "ScopeEnd"));
    }
    let mut fills = Vec::new();
    for (x, w, glyph, style) in bands {
        for area in boxes {
            let cut = area.intersect(&Rect { x, y: area.y, w, h: area.h });
            if cut.w > 0 && cut.h > 0 {
                fills.push(Fill { rect: Rect { x: place.lanes_x + cut.x, y: place.y + cut.y, ..cut }, glyph, style: style.into() });
            }
        }
    }
    fills
}

/// Draw the meters and the input levels of a window as `overlays` says,
/// and give how many are live parts of the screen.
fn show_meters(sh: &Shared, meters: Vec<LiveOverlay>, overlays: Overlays) -> usize {
    match overlays {
        Overlays::Kept | Overlays::Scrolled => 0,
        Overlays::Live | Overlays::Cells => meters.into_iter().map(|meter| show_live(sh, meter, overlays == Overlays::Live)).filter(|&live| live).count(),
    }
}

/// Draw `overlay` as a live part of the screen when the screen lists its
/// live parts (`live`), else as cells. True when it is a live part.
pub(super) fn show_live(sh: &Shared, overlay: LiveOverlay, live: bool) -> bool {
    let area = overlay.area();
    if live {
        return sh.draw_kernel_part(KernelPart::Overlay(Arc::new(overlay)), area);
    }
    let mut grid = sh.screen.grid.borrow_mut();
    let highlights = sh.screen.highlights.borrow();
    sh.draw_overlay(&mut grid, &highlights, &overlay);
    false
}

/// What goes over a window that the painter drew in this frame after the
/// view drew the rest of it (`paw.api.arrange_over`): the ranges of whole
/// rows over the heads, and the playhead.
pub(crate) struct LastOver {
    heads: Vec<Fill>,
    playhead: PlayheadBase,
}

/// The playhead of a window that the painter drew in this frame, but the
/// columns of the labels of the ruler, which the view gives after.
struct PlayheadBase {
    area: Rect,
    clip: Rect,
    from: f64,
    per: f64,
    jumps: Vec<Jump>,
    rows: Vec<Crossed>,
    glyph: char,
    cap: char,
    timing: Timing,
}

impl PlayheadBase {
    /// The playhead, with the columns of the labels of the ruler.
    fn with_labels(self, labels: Vec<[i32; 2]>, follow: bool) -> Playhead {
        let PlayheadBase { area, clip, from, per, jumps, rows, glyph, cap, timing } = self;
        Playhead { area, clip, from, per, jumps, rows, labels: labels.into_iter().map(|[from, to]| (from, to)).collect(), glyph, cap, follow, timing, bounds: None, under: Vec::new(), tint: Vec::new() }
    }
}

/// Draw what goes last over the window `window` (`paw.api.arrange_over`), and
/// give how many live parts paw added.
fn draw_last_over(sh: &Shared, window: WindowId, labels: Vec<[i32; 2]>, follow: bool, live: bool) -> u32 {
    let Some(over) = sh.screen.last_over.borrow_mut().remove(&window) else { return 0 };
    {
        let mut grid = sh.screen.grid.borrow_mut();
        let highlights = sh.screen.highlights.borrow();
        for fill in &over.heads {
            fill.draw(&mut grid, over.playhead.clip, &|name| highlights.get(name));
        }
    }
    u32::from(show_live(sh, LiveOverlay::Playhead(over.playhead.with_labels(labels, follow)), live))
}

/// The time folds `list` of `paw.api.fold_view`.
fn as_jumps(list: &[[f64; 3]]) -> Vec<Jump> {
    list.iter().map(|&[from, to, width]| Jump(from, to, width)).collect()
}

/// Draw the window `window` kept from the last whole frame again with the
/// cursor `moved` (`paw.api.arrange_moved`).
fn paint_moved(sh: &Shared, window: WindowId, moved: MovedCursor) -> PaintedWindow {
    let Some(mut paint) = sh.screen.kept_paint.borrow_mut().remove(&window) else {
        return PaintedWindow::declined("the last whole frame did not paint the window".to_owned());
    };
    if sh.screen.painter.borrow().lua.reads_moving(window) {
        return PaintedWindow::declined("a head that Lua drew reads the cursor or a level".to_owned());
    }
    let before = CursorPlace::of(&paint);
    let MovedCursor { cursor, cursor_part, cursor_clip, cursor_lane, cursor_source, cursor_take, cursor_beat } = moved;
    (paint.cursor, paint.cursor_part, paint.cursor_clip) = (cursor, cursor_part, cursor_clip);
    (paint.cursor_lane, paint.cursor_source, paint.cursor_take, paint.cursor_beat) = (cursor_lane, cursor_source, cursor_take, cursor_beat);
    let on_grid = paint.whole == sh.screen.grid.borrow().whole.0;
    let rows = if on_grid { RowsAgain::Moved(before) } else { RowsAgain::All };
    let painted = paint_window(sh, &paint, Overlays::Kept, rows);
    if painted.declined.is_none() {
        sh.screen.kept_paint.borrow_mut().insert(window, paint);
    }
    painted
}

/// The playhead of a window that a scroll or a zoom draws again: where it
/// is on the screen, to find the live part of the frame before.
fn playhead_area(paint: &PaintWindow) -> Rect {
    Rect { x: paint.buffer.x + paint.timeline_x, y: paint.buffer.y, w: i32::from(paint.timeline_width), h: paint.master.map_or(paint.buffer.h, |master| master.y) }
}

/// Whether the kernel can draw a scroll or a zoom of the window `window`
/// of the arrange view on the frame drawn last: the last whole frame
/// painted it with its live parts, the view allowed it, and the ruler that
/// the kernel keeps for it holds the marks of Lua for the time in sight
/// now. Gives the area of its playhead.
pub(super) fn can_scroll(sh: &Shared, window: WindowId) -> Option<Rect> {
    let kept = sh.screen.kept_paint.borrow();
    let paint = kept.get(&window).filter(|paint| paint.scrolls)?;
    let (left, zoom) = left_and_zoom(sh, window);
    let map = super::rows::row_map(sh, window);
    let folds = jumps(&map, zoom);
    let axis = TimeAxis::new(left, zoom, &folds);
    super::ruler::can_scroll(sh, window, &axis, i32::from(paint.timeline_width)).then(|| playhead_area(paint))
}

/// Draw the window `window` that `can_scroll` allowed again at its scroll
/// and zoom of now: its ruler, its rows, the cursor and the ranges over
/// them, and the marks of time down to the master on the timeline that
/// no row covers. Gives the playhead of the window on the new axis, which the
/// window follows when `follow`. None when the painter declines.
pub(super) fn paint_scrolled(sh: &Shared, window: WindowId, follow: bool) -> Option<Playhead> {
    let mut paint = sh.screen.kept_paint.borrow_mut().remove(&window)?;
    let (left, zoom) = left_and_zoom(sh, window);
    let map = super::rows::row_map(sh, window);
    let folds = jumps(&map, zoom);
    let axis = TimeAxis::new(left, zoom, &folds);
    let ruler = Rect { x: paint.buffer.x + paint.timeline_x, y: paint.buffer.y, w: i32::from(paint.timeline_width), h: paint.ruler_rows.max(1) };
    let clip = Rect::from(paint.clip).intersect(&ruler);
    blank(sh, ruler, clip, "Ruler");
    let labels = super::ruler::scrolled(sh, window, &axis, ruler, clip)?;
    if let Some(cursor) = paint.cursor.as_mut() {
        cursor.place(&axis);
    }
    let below = paint.rows.last().map_or(paint.ruler_rows, |row| row.y + i32::from(row.h));
    let bottom = paint.master.map_or(paint.buffer.h, |master| master.y);
    let gap = Rect { x: ruler.x, y: paint.buffer.y + below, w: ruler.w, h: bottom - below };
    blank(sh, gap, Rect::from(paint.clip).intersect(&gap), "Normal");
    let painted = paint_window(sh, &paint, Overlays::Scrolled, RowsAgain::All);
    if painted.declined.is_some() {
        return None;
    }
    sh.screen.kept_paint.borrow_mut().insert(window, paint);
    let over = sh.screen.last_over.borrow_mut().remove(&window)?;
    {
        let mut grid = sh.screen.grid.borrow_mut();
        let highlights = sh.screen.highlights.borrow();
        for fill in &over.heads {
            fill.draw(&mut grid, over.playhead.clip, &|name| highlights.get(name));
        }
    }
    Some(over.playhead.with_labels(labels, follow))
}

/// Fill `area` in the highlight group `style` as on the cells of a new
/// frame, cut to `clip`: as the view fills an area that it draws again on
/// the frame before (`blank` of the arrange view).
fn blank(sh: &Shared, area: Rect, clip: Rect, style: &str) {
    let mut grid = sh.screen.grid.borrow_mut();
    let highlights = sh.screen.highlights.borrow();
    let plain = Style { off: crate::grid::BOLD | crate::grid::DIM | crate::grid::ITALIC | crate::grid::UNDERLINE | crate::grid::REVERSE | crate::grid::STRIKE, ..Style::default() };
    grid.fill(clip, area, Some(' '), highlights.get("Normal"));
    grid.fill(clip, area, None, plain);
    grid.fill(clip, area, Some(' '), highlights.get(style));
}

functions! {
    /// Draw the heads and the timelines of the rows of a window of the
    /// arrange view, and the head of the master, from the row map of the
    /// window, its description and the model, with the cursor and the
    /// ranges of visual mode over the timelines, and the meters. The meters
    /// are live parts of the screen when `live`. Gives the cells of the
    /// heads that a press reaches, the cell of the cursor, and how many
    /// live parts paw added. When the window shows a row that the painter
    /// does not draw, it draws nothing and says why (`declined`): then the
    /// view draws the whole window.
    fn arrange_paint(_, sh, window: Data<PaintWindow>, live: bool) -> PaintedWindow {
        let mut paint = window.0;
        paint.whole = sh.screen.grid.borrow().whole.0;
        let painted = paint_window(&sh, &paint, if live { Overlays::Live } else { Overlays::Cells }, RowsAgain::All);
        let mut kept = sh.screen.kept_paint.borrow_mut();
        if live && painted.declined.is_none() {
            kept.insert(paint.window, paint);
        } else {
            kept.remove(&paint.window);
        }
        Ok(painted)
    }
    /// Tell the painter the heads that the view draws itself in the window
    /// `window` now, whose buffer shows the cells `clip` of the screen: a
    /// head of an extension or of the user, or a head with a piece that is
    /// not of paw. Each other row has a head of paw. The painter draws a
    /// head of `heads` from the cells that the view drew for the state of
    /// its row, and keeps them while the key and the place stay the same.
    /// Gives the place in `heads` (from 1) of each head whose cells it does
    /// not keep for both states: the view draws those with
    /// `arrange_head_keep`.
    fn arrange_heads(_, sh, window: WindowId, clip: Data<PaintRect>, heads: Data<Vec<ArrangeHead>>) -> Vec<usize> {
        let screen = sh.screen.grid.borrow().rect();
        let asks = heads.0.into_iter().map(|head| head.ask(Rect::from(clip.0), screen)).collect();
        let missing = sh.screen.painter.borrow_mut().lua.tell(window, asks);
        Ok(missing.into_iter().map(|index| index + 1).collect())
    }
    /// Keep the cells that the view drew now at the place of a head of
    /// `arrange_heads`, in one state of its row, with where the levels of
    /// its meter and of its input go. False when the view does not draw
    /// that head now.
    fn arrange_head_keep(_, sh, window: WindowId, drawn: Data<ArrangeHeadDrawn>) -> bool {
        Ok(keep_head(&sh, window, drawn.0))
    }
    /// The color of the part `part` (`#rrggbb`): its own color, else the
    /// color of the master for the master, else the color of its group,
    /// else the color of its place in the part list, from the colors of
    /// the theme that `hue_palette` gave. Nil for no such part, and before
    /// the palette.
    fn part_colour(_, sh, part: Id) -> Option<String> {
        let session = sh.session.borrow();
        let hues = sh.screen.hues.borrow();
        let project = &session.doc.project;
        let colour = hues.theme().zip(project.part(part)).and_then(|((theme, master), part)| crate::painter::part_colour(project, part, theme, Some(master)));
        Ok(colour.map(str::to_owned))
    }
    /// What the part `part` takes in, in a few words, as its head names
    /// it: `UR22mkII · 1/2` for audio, `MIDI · Keystation · ch 1` for MIDI
    /// from one port. Nil for a part that takes nothing in particular: no
    /// audio, and MIDI from every port.
    fn part_input_label(_, sh, part: Id) -> Option<String> {
        let session = sh.session.borrow();
        let shown = session.doc.project.part(part);
        Ok(shown.and_then(|shown| session.input_label(shown.input().map(|input| input.to_string()).as_deref(), shown.midi_input())))
    }
    /// The name of a device, made short enough for a part head: the name
    /// of the maker goes when a model number follows it, and a number at
    /// the end goes too (`Steinberg UR22mkII 0` gives `UR22mkII`). Nil for
    /// no name or `none`.
    fn device_short(_, _, name: Option<String>) -> Option<String> {
        Ok(name.as_deref().and_then(short_device_name))
    }
    /// The short name of the input device, `input` for a device with no
    /// name, nil when the engine has no input channel.
    fn input_device_short(_, sh) -> Option<String> {
        Ok(sh.session.borrow().input_device_short())
    }
    /// The level at the audio input channels `input` (`"1"` or `"1/2"`),
    /// 0 to 1: the loudest of them. 0 for a spec that names no channel.
    fn input_level(_, sh, input: String) -> f32 {
        Ok(input.parse().map_or(0.0, |channels| sh.session.borrow().input_level(channels)))
    }
    /// Where the beat `beat` is in the beats of a view with the time folds
    /// `jumps` (`{ from, to, width }` each, in order of time, `width` in
    /// the beats of the view): each fold before it takes only its width,
    /// and a beat inside a fold is at the start of its column.
    fn fold_view(_, _, jumps: Vec<[f64; 3]>, beat: f64) -> f64 {
        Ok(Jump::view(&as_jumps(&jumps), beat))
    }
    /// The beat at the place `v` in the beats of a view with the time
    /// folds `jumps`, as `fold_view` has them: on the column of a fold,
    /// the start of what it folds.
    fn fold_unview(_, _, jumps: Vec<[f64; 3]>, v: f64) -> f64 {
        Ok(Jump::unview(&as_jumps(&jumps), v))
    }
    /// Draw the window `window` that `arrange_paint` drew with its live
    /// parts in the last whole frame again, with the cursor at `moved`: the
    /// frame of a move of the cursor alone (`paw._kernel.moved`). The
    /// meters and the playhead stay the live parts of the frame before.
    /// Declines when the last whole frame did not paint the window so.
    fn arrange_moved(_, sh, window: WindowId, moved: Data<MovedCursor>) -> PaintedWindow {
        Ok(paint_moved(&sh, window, moved.0))
    }
    /// Draw what goes last over the window `window` that the painter drew
    /// in this frame: the ranges of whole rows of visual mode over the
    /// heads, then the playhead, off the columns `labels` of the top row
    /// of its ruler (each from its first column, up to its last, not
    /// included). The playhead is a live part of the screen when `live`,
    /// and with `follow`, paw draws the screen whole when the playhead
    /// leaves the time of the window, so that the window follows it.
    /// Gives how many live parts paw added.
    fn arrange_over(_, sh, window: WindowId, labels: Vec<[i32; 2]>, follow: bool, live: bool) -> u32 {
        Ok(draw_last_over(&sh, window, labels, follow, live))
    }
    /// The peak that the meter of `part` holds after the peaks `left` and
    /// `right` now (`part_peak`), and whether its light of full scale is on. The meters
    /// of the arrange view that paw draws read the same state.
    fn meter_hold(_, sh, part: Id, left: f32, right: f32) -> Many<(f32, bool)> {
        let now = sh.clock.now().as_ms();
        Ok(Many(sh.screen.holds.borrow_mut().read(part, left, right, now)))
    }
    /// Put out the light of full scale of `part` and let the peak that its
    /// meter holds fall, or do so for each part.
    fn meter_clear(_, sh, part: Option<Id>) -> () {
        sh.screen.holds.borrow_mut().clear(part);
        Ok(())
    }
    /// Whether a meter that was read still shows a level: its held peak
    /// outlasts each other reading.
    fn meters_falling(_, sh) -> bool {
        let session = sh.session.borrow();
        Ok(sh.screen.holds.borrow().falling(|part| session.peak(part)))
    }
    /// Take the colors of the palette that the shades of the colors of
    /// the parts read, and how the terminal shows a color. The shades made
    /// before are made again with them.
    fn hue_palette(_, sh, palette: Data<HuePalette>) -> () {
        let changed = sh.screen.hues.borrow_mut().set_palette(palette.0, &mut sh.screen.highlights.borrow_mut());
        if changed {
            sh.screen.forget_drawn();
            super::ask_redraw(&sh, super::Redraw::Whole);
        }
        Ok(())
    }
    /// The highlight groups of the shades of `colour` (`#rrggbb`), by the
    /// name of each shade: `Hue_<shade>_<rrggbb>`. paw makes them now when
    /// they are not made yet and the palette is given. Nil when `colour`
    /// is not a color.
    fn hue_make(_, sh, colour: String) -> Option<BTreeMap<String, String>> {
        sh.screen.hues.borrow_mut().make(&colour, &mut sh.screen.highlights.borrow_mut());
        Ok(hue_groups(&colour))
    }
}
