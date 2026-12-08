//! `paw.api`: the painter of the rows of the arrange view
//! (`crate::painter`). The arrange view asks it for the rows of a whole
//! window, and draws the window itself when the painter declines it.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::grid::Rect;
use crate::model::Id;
use crate::painter::{Decline, Gesture, HuePalette, Look, Member, PaintedRow, PlacedRow, Sources, TimeAxis, Timeline, WindowFacts, WindowPaint, row_colours, window_decline};
use crate::view_state::WindowId;

use super::Shared;
use super::typed::Data;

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
    /// A head of an extension or of the user draws a row of the window.
    #[serde(default)]
    other_heads: bool,
    /// An extension draws a layer over the window.
    #[serde(default)]
    layers: bool,
    /// The color of the master in the theme (`#rrggbb`).
    master_colour: String,
}

/// A row of a window: its part, its first line and its lines.
#[derive(Clone, Copy, Deserialize, JsonSchema)]
pub(crate) struct WindowRow {
    part: Id,
    y: i32,
    h: u16,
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

/// The rows of a window that the painter drew, or why it drew none.
#[derive(Serialize, JsonSchema)]
pub(crate) struct PaintedWindow {
    /// Why the painter did not draw the window: the view draws it.
    #[serde(skip_serializing_if = "Option::is_none")]
    declined: Option<String>,
    /// The rows in the order of the call, the master last.
    rows: Vec<PaintedRowOut>,
}

/// What a row drawn by the painter gives the view, in the lines and the
/// columns of the window: the cells of its head that a press reaches, the
/// place of its meter, and the columns of the timeline that its clips
/// take.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "PaintedRow")]
pub(crate) struct PaintedRowOut {
    hits: Vec<HitOut>,
    #[serde(skip_serializing_if = "Option::is_none")]
    meter: Option<PaintRect>,
    covered: Vec<[i32; 2]>,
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
        let meter = row.head.meter.map(|meter| PaintRect { x: x + meter.x, y: y + meter.y, w: meter.w, h: meter.h });
        let covered = row.body.as_ref().map_or_else(Vec::new, |body| body.covered.iter().map(|&(a, b)| [a, b]).collect());
        PaintedRowOut { hits, meter, covered }
    }
}

/// The time axis of the window `window` of the arrange view: the beat at
/// its left edge, which the kernel keeps, and the columns of a beat.
fn time_axis(sh: &Shared, window: WindowId) -> TimeAxis {
    let states = sh.view_state.borrow();
    let left = states.view_named("arrange").map_or(0.0, |view| states.scroll(window, view).left);
    TimeAxis { left, zoom: states.columns().per_beat() }
}

impl WindowRow {
    fn placed(self) -> PlacedRow {
        PlacedRow { part: self.part, y: self.y, h: self.h }
    }
}

/// Draw the rows of `paint` on the grid, or nothing when the painter
/// declines the window.
fn paint_window(sh: &Shared, paint: &PaintWindow) -> PaintedWindow {
    let declined = |decline: Decline| PaintedWindow { declined: Some(decline.to_string()), rows: Vec::new() };
    let map = super::rows::row_map(sh, paint.window);
    let facts = WindowFacts { other_heads: paint.other_heads, layers: paint.layers };
    if let Some(decline) = window_decline(&map, &sh.session.borrow().doc.project, facts) {
        return declined(decline);
    }
    let axis = time_axis(sh, paint.window);
    let views = sh.views.borrow();
    let Some((description, look_revision)) = views.get("arrange") else {
        return declined(Decline::NoLook);
    };
    let look = match Look::of(description) {
        Ok(look) => look,
        Err(decline) => return declined(decline),
    };
    let mut session = sh.session.borrow_mut();
    let parts: Vec<Id> = paint.rows.iter().map(|row| row.part).collect();
    {
        let (mut hues, mut highlights) = (sh.screen.hues.borrow_mut(), sh.screen.highlights.borrow_mut());
        for colour in row_colours(&session, &look, &parts, &paint.master_colour) {
            hues.make(colour, &mut highlights);
        }
    }
    let highlights = sh.screen.highlights.borrow();
    let pixels = sh.screen.caps.borrow().get(&sh.screen.seat.get()).copied().unwrap_or_default().pixels();
    let styles = |name: &str| highlights.get(name);
    let known = |name: &str| highlights.is_set(name);
    let sources =
        Sources { look: &look, look_revision, master_colour: &paint.master_colour, full_colour: highlights.full_colour, styles: &styles, known: &known };
    let lines = axis.grid_lines(session.doc.project.tempo_map(), i32::from(paint.timeline_width));
    let transport = &session.transport;
    let looped = (transport.loop_enabled && transport.loop_end > transport.loop_start).then_some((transport.loop_start, transport.loop_end));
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
        pixels,
    };
    let rows: Vec<PlacedRow> = paint.rows.iter().map(|row| row.placed()).collect();
    let window = WindowPaint {
        window: paint.window,
        rows: &rows,
        master: paint.master.map(WindowRow::placed),
        head_width: paint.heads,
        cursor_part: paint.cursor_part,
    };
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
    let mut grid = sh.screen.grid.borrow_mut();
    for row in &painted {
        grid.put_cells(&row.head.cells, heads_x, y + row.row.y, heads);
        if let Some(body) = &row.body {
            grid.put_cells(&body.cells, lanes_x, y + row.row.y, lanes);
        }
    }
    PaintedWindow { declined: None, rows: painted.iter().map(|row| PaintedRowOut::of(row, paint.column)).collect() }
}

functions! {
    /// Draw the heads and the timelines of the rows of a window of the
    /// arrange view, and the head of the master, from the row map of the
    /// window, its description and the model. Gives what each row gives
    /// the view: the cells of its head that a press reaches, the place of
    /// its meter and the columns of its clips. When the window shows a row
    /// that the painter does not draw, it draws nothing and says why
    /// (`declined`): then the view draws the whole window.
    fn arrange_paint(_, sh, window: Data<PaintWindow>) -> PaintedWindow {
        Ok(paint_window(&sh, &window.0))
    }
    /// Take the colors of the palette that the shades of the colors of
    /// the parts read, and how the terminal shows a color. The shades made
    /// before are made again with them.
    fn hue_palette(_, sh, palette: Data<HuePalette>) -> () {
        let changed = sh.screen.hues.borrow_mut().set_palette(palette.0, &mut sh.screen.highlights.borrow_mut());
        if changed {
            sh.screen.kept_cells.borrow_mut().clear();
            sh.screen.painter.borrow_mut().forget();
            sh.screen.kept_windows.borrow_mut().clear();
            super::ask_redraw(&sh);
        }
        Ok(())
    }
    /// Make the highlight groups of the shades of `colour` (`#rrggbb`),
    /// `Hue_<shade>_<rrggbb>`, when they are not made yet. False when the
    /// palette is not given yet or `colour` is not a color.
    fn hue_make(_, sh, colour: String) -> bool {
        Ok(sh.screen.hues.borrow_mut().make(&colour, &mut sh.screen.highlights.borrow_mut()))
    }
}
