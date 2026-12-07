//! `paw.api`: the painter of the rows of the arrange view
//! (`crate::painter`). Lua still draws each frame: the tests compare the
//! heads that the painter draws with the heads of a whole frame of Lua.

use serde::{Deserialize, Serialize};

use crate::grid::Rect;
use crate::model::Id;
use crate::painter::{HeadRow, Look, Sources};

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
}

/// The row of a part, in the lines of the screen.
#[derive(Deserialize, schemars::JsonSchema)]
pub(crate) struct PaintRow {
    part: Id,
    y: i32,
    h: u16,
    /// The cursor is on the row of the part.
    selected: bool,
    /// The row stands for a closed fold of parts.
    #[serde(default)]
    fold: bool,
}

/// The frame of `ui_frame_snapshot` with the heads that the painter drew,
/// how many of them it drew again, and the rows that it declined.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct PaintedSnapshot {
    text: Vec<String>,
    cells: Vec<String>,
    drawn: u64,
    declined: Vec<DeclinedRow>,
}

/// A row that the painter did not draw, and why.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct DeclinedRow {
    part: Id,
    reason: String,
}

/// The frame of `ui_frame_snapshot` with the heads of `heads` drawn over
/// it: none before the first frame.
fn painted_snapshot(sh: &Shared, heads: PaintHeads) -> Option<PaintedSnapshot> {
    let mut grid = sh.screen.snapshot.borrow().clone()?;
    let views = sh.views.borrow();
    let (look, look_revision) = match views.get("arrange") {
        Some((description, revision)) => (Look::of(description), revision),
        None => (Err(crate::painter::Decline::NoLook), 0),
    };
    let session = sh.session.borrow();
    let highlights = sh.screen.highlights.borrow();
    let mut painter = sh.screen.painter.borrow_mut();
    let before = painter.drawn;
    let clip = Rect { x: heads.x, y: heads.top, w: i32::from(heads.width), h: heads.bottom - heads.top };
    let mut declined = Vec::new();
    for row in &heads.rows {
        let head = HeadRow { part: row.part, height: row.h, selected: row.selected, fold: row.fold };
        let painted = look.as_ref().map_err(|decline| *decline).and_then(|look| {
            let sources = Sources {
                session: &session,
                look,
                look_revision,
                full_colour: highlights.full_colour,
                styles: &|name| highlights.get(name),
                known: &|name| highlights.is_set(name),
            };
            painter.head(head, heads.width, &sources).map(|cells| grid.put_cells(cells, heads.x, row.y, clip))
        });
        if let Err(decline) = painted {
            declined.push(DeclinedRow { part: row.part, reason: decline.to_string() });
        }
    }
    let (text, cells) = snapshot_rows(&grid);
    Some(PaintedSnapshot { text, cells, drawn: painter.drawn - before, declined })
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
    /// heads of `heads.rows` drawn over it by the painter of the kernel
    /// from the description of the arrange view and the model. Nil before
    /// the first frame.
    fn ui_painted_snapshot(_, sh, heads: Data<PaintHeads>) -> Option<PaintedSnapshot> {
        Ok(painted_snapshot(&sh, heads.0))
    }
}
