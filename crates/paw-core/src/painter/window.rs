//! A whole window of the arrange view: whether the painter can draw all
//! of its rows, and the cells of each row. The view draws a window that
//! the painter declines whole, so a window never shows rows of both.

use std::collections::HashMap;
use std::rc::Rc;

use schemars::JsonSchema;
use serde::Deserialize;

use super::clip_lanes::{self, ClipRow};
use super::nest;
use super::rows::LaneRow;
use super::{BodyCells, BodyRow, Decline, HeadCells, HeadRow, LuaRow, RowPainter, Sources, Timeline};
use crate::model::{Id, Project, Target};
use crate::rows::{InPlace, RowKind, RowMap};
use crate::session::Session;
use crate::view_state::WindowId;

/// What only the view knows of a window: whether an extension draws a
/// layer, and whether the part column leaves out its folds (then a head
/// marks the groups and the folds before their names).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(default)]
pub(crate) struct WindowFacts {
    /// An extension draws a layer over the window.
    pub layers: bool,
    /// The part column leaves out its folds (`paw.partcolumn`).
    pub bare_names: bool,
}

/// Why the painter does not draw the window that `map` tells, if it
/// does not: it shows a row of a kind that the painter does not draw
/// yet. The rows themselves can still decline (`RowPainter::window`).
pub(crate) fn window_decline(map: &RowMap, project: &Project, facts: WindowFacts) -> Option<Decline> {
    let grouped = |part: &Id| project.part(*part).is_some_and(|p| p.parent.is_some() || super::is_group(p));
    if facts.layers {
        Some(Decline::Layers)
    } else if facts.bare_names && (!map.fold_rows.is_empty() || map.parts.iter().any(grouped)) {
        Some(Decline::BareNames)
    } else {
        None
    }
}

/// What a line of a window shows: a row of the row map, or the closing
/// line under the parts that a return row shows in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Line {
    Row(RowKind),
    Closing,
}

/// A row of a window in the lines of the view: its part (the return row
/// for a closing line), what it shows, its first line and how many lines
/// it has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PlacedRow {
    pub part: Id,
    pub line: Line,
    pub y: i32,
    pub h: u16,
}

/// The rows of a window to draw: the window, its rows, the row of the
/// master, the columns of the heads, the row of the cursor (its part and
/// what it shows of the part), the beat of the cursor, the parts whose
/// curve lanes are rows, the names that heads show in place of the names
/// of their parts, the groups that the window folds, and the blocks of the
/// return rows that show parts in place.
pub(crate) struct WindowPaint<'a> {
    pub window: WindowId,
    pub rows: &'a [PlacedRow],
    pub master: Option<PlacedRow>,
    pub head_width: u16,
    pub cursor_part: Option<Id>,
    pub cursor_row: RowKind,
    pub cursor_beat: f64,
    pub open_lanes: &'a [Id],
    pub names: &'a HashMap<Id, String>,
    pub folded: &'a [Id],
    pub places: &'a [InPlace],
    /// The subproject that the window shows, none for the song.
    pub place: Option<Id>,
}

/// The cells of a row of a window: its head, and its timeline (none on the
/// row of the master, whose timeline stays empty).
#[derive(Debug)]
pub(crate) struct PaintedRow {
    pub row: PlacedRow,
    pub head: Rc<HeadCells>,
    pub body: Option<Rc<BodyCells>>,
}

/// The blocks of `places` that show `part` in place, in order of time:
/// none for a part in its own place.
fn in_place(places: &[InPlace], part: Id) -> &[InPlace] {
    let Some(first) = places.iter().position(|place| place.part == part) else { return &[] };
    let count = places[first..].iter().take_while(|place| place.part == part).count();
    &places[first..first + count]
}

/// Whether the master draws a curve of its volume beside its head.
fn master_curve(session: &Session, master: Id) -> bool {
    let Some(part) = session.doc.project.part(master) else {
        return false;
    };
    part.curve_lanes().any(|lane| !lane.points.is_empty() && part.lane_target(lane.id) == Some(Target::Volume))
}

impl RowPainter {
    /// The cells of the head of `row`: the cells that Lua drew when Lua
    /// draws its head, else the cells of the head of the core.
    ///
    /// # Errors
    ///
    /// The row shows what the painter cannot draw, or Lua draws its head
    /// and its cells are not kept.
    fn head_of(&mut self, row: HeadRow, width: u16, session: &Session, sources: &Sources) -> Result<Rc<HeadCells>, Decline> {
        match self.lua.cells(row.window, LuaRow { part: row.part, lane: None }, width, row.height, row.selected) {
            Some(drawn) => drawn,
            None => self.head(row, width, session, sources),
        }
    }

    /// The cells of each row of `paint`, the rows of the parts first and
    /// then the master, or why the painter does not draw the window.
    ///
    /// # Errors
    ///
    /// A row shows what the painter cannot draw.
    pub(crate) fn window(&mut self, paint: &WindowPaint, timeline: &Timeline, session: &mut Session, sources: &Sources) -> Result<Vec<PaintedRow>, Decline> {
        let mut painted = Vec::with_capacity(paint.rows.len() + 1);
        for &row in paint.rows {
            let on_part = paint.cursor_part == Some(row.part);
            let kind = match row.line {
                Line::Row(kind) => kind,
                Line::Closing => {
                    let (head, body) = nest::closing_line(&session.doc.project, row.part, paint.places, paint.head_width, timeline, sources);
                    painted.push(PaintedRow { row, head: Rc::new(head), body: Some(Rc::new(body)) });
                    continue;
                }
            };
            let (head, body) = match kind {
                RowKind::Part => {
                    let selected = on_part && paint.cursor_row == RowKind::Part;
                    let name = paint.names.get(&row.part).map(String::as_str);
                    let head_row = HeadRow { window: paint.window, part: row.part, height: row.h, selected, name, place: paint.place };
                    let head = self.head_of(head_row, paint.head_width, session, sources)?;
                    let lanes_open = paint.open_lanes.contains(&row.part);
                    let folded = paint.folded.contains(&row.part);
                    let blocks = in_place(paint.places, row.part);
                    let body_row = BodyRow { window: paint.window, part: row.part, height: row.h, selected: on_part, lanes_open, folded, blocks };
                    (head, self.body(body_row, timeline, session, sources)?)
                }
                RowKind::Lane { lane } => {
                    let lane_row = LaneRow { part: row.part, lane, height: row.h, on: on_part && paint.cursor_row == kind, beat: paint.cursor_beat };
                    let (head, body) = super::rows::lane_row(lane_row, paint.head_width, timeline, session, sources)?;
                    let drawn = self.lua.cells(paint.window, LuaRow { part: row.part, lane: Some(lane) }, paint.head_width, row.h, lane_row.on);
                    (drawn.transpose()?.unwrap_or(head), body)
                }
                RowKind::Source { lane } => {
                    let clip_row = ClipRow { part: row.part, height: row.h, on: on_part && paint.cursor_row == kind };
                    clip_lanes::source_row(clip_row, lane, paint.head_width, timeline, session, sources)?
                }
                RowKind::Take { n } => {
                    let clip_row = ClipRow { part: row.part, height: row.h, on: on_part && paint.cursor_row == kind };
                    let beat = on_part.then_some(paint.cursor_beat);
                    clip_lanes::take_row(clip_row, n, beat, paint.head_width, timeline, session, sources)?
                }
            };
            painted.push(PaintedRow { row, head, body: Some(body) });
        }
        if let Some(row) = paint.master {
            if master_curve(session, row.part) {
                return Err(Decline::MasterCurve);
            }
            let selected = paint.cursor_part == Some(row.part);
            let head_row = HeadRow { window: paint.window, part: row.part, height: row.h, selected, name: None, place: paint.place };
            let head = self.head_of(head_row, paint.head_width, session, sources)?;
            painted.push(PaintedRow { row, head, body: None });
        }
        self.rows_given += u64::try_from(painted.len()).unwrap_or(u64::MAX);
        Ok(painted)
    }
}
