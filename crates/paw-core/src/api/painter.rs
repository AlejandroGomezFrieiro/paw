//! `paw.api`: the painter of the rows of the arrange view
//! (`crate::painter`). Lua still draws each frame: the tests compare the
//! heads and the timelines that the painter draws with those of a whole
//! frame of Lua.

use std::collections::HashMap;

use mlua::{Lua, Table};
use serde::{Deserialize, Serialize};

use crate::grid::{Grid, Rect};
use crate::model::Id;
use crate::painter::{BodyRow, Decline, HeadRow, Look, Member, Sources, TimeAxis, Timeline};
use crate::view_state::WindowId;

use super::Shared;
use super::screen::snapshot_rows;
use super::typed::Data;

/// The heads of the rows of a window of the arrange view, in the columns
/// and lines of the screen.
#[derive(Deserialize, schemars::JsonSchema)]
pub(crate) struct PaintHeads {
    /// The first column of the headers: the stripe of each row.
    x: i32,
    /// The columns of the headers, without the rule.
    width: u16,
    /// The first line and the line after the last that the headers show.
    top: i32,
    bottom: i32,
    rows: Vec<PaintRow>,
    /// The timeline of the rows, which the painter draws too when it is
    /// given.
    #[serde(default)]
    timeline: Option<PaintTimeline>,
}

/// The timeline of the rows of a window of the arrange view, and what
/// Lua knows of the frame that the painter does not read yet.
#[derive(Deserialize, schemars::JsonSchema)]
#[expect(clippy::struct_excessive_bools, reason = "what Lua knows of the frame, as plain flags of the call")]
pub(crate) struct PaintTimeline {
    /// The first column of the timeline, and its columns.
    x: i32,
    width: u16,
    /// The window, whose scroll the kernel keeps.
    window: WindowId,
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
    /// The window has time folds or folded blocks.
    #[serde(default)]
    folds: bool,
    /// The window shows the time of a subproject.
    #[serde(default)]
    nested: bool,
    /// An extension paints a layer over the clips.
    #[serde(default)]
    layers: bool,
    /// The cells of the cursor, which Lua draws over its row: the painter
    /// leaves them.
    #[serde(default)]
    caret: Option<Area>,
}

/// A clip of the set of visual mode.
#[derive(Deserialize, schemars::JsonSchema)]
pub(crate) struct ChosenClip {
    clip: Id,
    /// The first of a set of more than one.
    #[serde(default)]
    primary: bool,
}

/// A stretch of beats.
#[derive(Clone, Copy, Deserialize, schemars::JsonSchema)]
pub(crate) struct Span {
    from: f64,
    to: f64,
}

/// A rectangle of cells of the screen.
#[derive(Clone, Copy, Deserialize, schemars::JsonSchema)]
pub(crate) struct Area {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

/// The row of a part, in the lines of the screen.
#[derive(Deserialize, schemars::JsonSchema)]
#[expect(clippy::struct_excessive_bools, reason = "the states of a row, as plain flags of the call")]
pub(crate) struct PaintRow {
    part: Id,
    y: i32,
    h: u16,
    /// The cursor is on the row of the part.
    selected: bool,
    /// The row stands for a closed fold of parts.
    #[serde(default)]
    fold: bool,
    /// The cursor is on a row of a lane, a take or a source of the part:
    /// its timeline is lit as on the part's own row.
    #[serde(default)]
    cursor_below: bool,
    /// A subproject shows the part in place, under its return row.
    #[serde(default)]
    in_place: bool,
}

/// The frame of `ui_frame_snapshot` with the heads and the timelines that
/// the painter drew, how many of them it drew again, and the rows that it
/// declined.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct PaintedSnapshot {
    text: Vec<String>,
    cells: Vec<String>,
    drawn: u64,
    declined: Vec<DeclinedRow>,
    bodies_drawn: u64,
    bodies_declined: Vec<DeclinedRow>,
}

/// A row that the painter did not draw, and why.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct DeclinedRow {
    part: Id,
    reason: String,
}

/// The time axis of the window `window` of the arrange view: the beat at
/// its left edge, which the kernel keeps, and the columns of a beat.
fn time_axis(lua: &Lua, sh: &Shared, window: WindowId) -> mlua::Result<TimeAxis> {
    let states = sh.view_state.borrow();
    let left = states.view_named("arrange").map_or(0.0, |view| states.scroll(window, view).left);
    let zoom = lua.globals().get::<Table>("paw")?.get::<Table>("opt")?.get::<f64>("zoom")?;
    Ok(TimeAxis { left, zoom })
}

/// Why the painter draws no timeline of the window of `timeline`, if it
/// does not.
fn window_decline(timeline: &PaintTimeline) -> Option<Decline> {
    if timeline.folds {
        Some(Decline::Folds)
    } else if timeline.nested {
        Some(Decline::Nested)
    } else if timeline.layers {
        Some(Decline::Layers)
    } else {
        None
    }
}

/// The cells of `area` of `grid`, to put back after a draw under them.
fn cells_of(grid: &Grid, area: Option<Area>) -> Vec<(usize, crate::grid::Cell)> {
    let Some(area) = area else {
        return Vec::new();
    };
    let width = i32::from(grid.width);
    (area.y..area.y + area.h)
        .flat_map(|y| (area.x..area.x + area.w).map(move |x| (x, y)))
        .filter(|&(x, y)| x >= 0 && x < width && y >= 0 && y < i32::from(grid.height))
        .filter_map(|(x, y)| usize::try_from(y * width + x).ok())
        .map(|at| (at, grid.cells[at]))
        .collect()
}

/// The frame of `ui_frame_snapshot` with the heads of `heads`, and their
/// timelines when it gives them, drawn over it: none before the first
/// frame.
fn painted_snapshot(lua: &Lua, sh: &Shared, heads: PaintHeads) -> mlua::Result<Option<PaintedSnapshot>> {
    let Some(mut grid) = sh.screen.snapshot.borrow().clone() else {
        return Ok(None);
    };
    let axis = heads.timeline.as_ref().map(|timeline| time_axis(lua, sh, timeline.window)).transpose()?;
    let views = sh.views.borrow();
    let (look, look_revision) = match views.get("arrange") {
        Some((description, revision)) => (Look::of(description), revision),
        None => (Err(Decline::NoLook), 0),
    };
    let mut session = sh.session.borrow_mut();
    let highlights = sh.screen.highlights.borrow();
    let pixels = sh.screen.caps.borrow().get(&sh.screen.seat.get()).copied().unwrap_or_default().pixels();
    let mut painter = sh.screen.painter.borrow_mut();
    let (before, bodies_before) = (painter.drawn, painter.bodies_drawn);
    let clip = Rect { x: heads.x, y: heads.top, w: i32::from(heads.width), h: heads.bottom - heads.top };
    let mut declined = Vec::new();
    let mut bodies_declined = Vec::new();
    let styles = |name: &str| highlights.get(name);
    let known = |name: &str| highlights.is_set(name);
    let sources = look.as_ref().map_err(|decline| *decline).map(|look| Sources { look, look_revision, full_colour: highlights.full_colour, styles: &styles, known: &known });
    for row in &heads.rows {
        let head = HeadRow { part: row.part, height: row.h, selected: row.selected, fold: row.fold };
        let painted = sources.as_ref().map_err(|decline| *decline).and_then(|sources| {
            painter.head(head, heads.width, &session, sources).map(|cells| grid.put_cells(cells, heads.x, row.y, clip))
        });
        if let Err(decline) = painted {
            declined.push(DeclinedRow { part: row.part, reason: decline.to_string() });
        }
    }
    if let (Some(timeline), Some(axis)) = (&heads.timeline, axis) {
        let kept = cells_of(&grid, timeline.caret);
        let map = session.doc.project.tempo_map().clone();
        let lines = axis.grid_lines(&map, i32::from(timeline.width));
        let transport = &session.transport;
        let looped = (transport.loop_enabled && transport.loop_end > transport.loop_start).then_some((transport.loop_start, transport.loop_end));
        let chosen: HashMap<Id, Member> =
            timeline.chosen.iter().map(|c| (c.clip, if c.primary { Member::Primary } else { Member::Member })).collect();
        let shared = Timeline {
            axis,
            width: timeline.width,
            lines: &lines,
            looped,
            scope: timeline.scope.map(|span| (span.from, span.to)),
            cursor_clip: timeline.cursor_clip,
            chosen: &chosen,
            recording: timeline.recording,
            pixels,
        };
        let area = Rect { x: timeline.x, y: heads.top, w: i32::from(timeline.width), h: heads.bottom - heads.top };
        for row in &heads.rows {
            let body = BodyRow { part: row.part, height: row.h, selected: row.selected || row.cursor_below, in_place: row.in_place };
            let painted = match (window_decline(timeline), &sources) {
                (Some(decline), _) => Err(decline),
                (None, Err(decline)) => Err(*decline),
                (None, Ok(_)) if row.fold => Err(Decline::Fold),
                (None, Ok(sources)) => painter.body(body, &shared, &mut session, sources).map(|cells| grid.put_cells(cells, timeline.x, row.y, area)),
            };
            if let Err(decline) = painted {
                bodies_declined.push(DeclinedRow { part: row.part, reason: decline.to_string() });
            }
        }
        for (at, cell) in kept {
            grid.cells[at] = cell;
        }
    }
    let (text, cells) = snapshot_rows(&grid);
    Ok(Some(PaintedSnapshot {
        text,
        cells,
        drawn: painter.drawn - before,
        declined,
        bodies_drawn: painter.bodies_drawn - bodies_before,
        bodies_declined,
    }))
}

functions! {
    /// Whether the meter of the part `part` holds a peak that the heads
    /// draw: the painter of the kernel does not draw the row of such a
    /// part. `paw.draw.part_peak` tells it when the hold comes and goes.
    fn ui_meter_held(_, sh, part: Id, held: bool) -> () {
        sh.screen.painter.borrow_mut().hold(part, held);
        Ok(())
    }
    /// For tests: the frame that `ui_frame_snapshot` drew last, with the
    /// heads of `heads.rows`, and their timelines with `heads.timeline`,
    /// drawn over it by the painter of the kernel from the description of
    /// the arrange view and the model. Nil before the first frame.
    fn ui_painted_snapshot(lua, sh, heads: Data<PaintHeads>) -> Option<PaintedSnapshot> {
        painted_snapshot(lua, &sh, heads.0)
    }
}
