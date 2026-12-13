//! `paw.api`: the row map of each window of the arrange view
//! (`crate::rows`). The keys of the kernel read it here, and
//! `paw.groups.rows`, `paw.lanes.lines`, `paw.nest.windows` and
//! `paw.time.window` read it through `row_map`.

use std::rc::Rc;

use schemars::JsonSchema;
use serde::Serialize;

use crate::keymap::{Mode, Over, off_master};
use crate::model::{Id, NestId};
use crate::rows::{Inputs, Read, RowMap, shows_place};
use crate::view_state::WindowId;

use super::Shared;

/// The row map of the window `window` of the seat whose turn it is, built
/// again when its inputs changed since the last read.
fn read(sh: &Shared, window: WindowId) -> Read {
    let states = sh.view_state.borrow();
    let session = sh.session.borrow();
    let shows_master = sh.rows.borrow().shows_master(states.seat(), window);
    let inputs = Inputs { project: &session.doc.project, levels: states.scope(window), folds: states.folds(window), open: states.open_rows(), shows_master };
    let read = sh.rows.borrow_mut().read(states.seat(), window, states.rows_revision(), &inputs);
    sh.calls.read_rows();
    if read.built {
        sh.calls.built_rows();
    }
    read
}

/// The row map of the window `window` of the seat whose turn it is.
pub(crate) fn row_map(sh: &Shared, window: WindowId) -> Rc<RowMap> {
    read(sh, window).map
}

/// Move the cursor of the seat whose turn it is off the master to the
/// nearest row of the window `window`, whose layout gives the master no
/// row.
fn leave_master(sh: &Shared, window: WindowId) {
    let cursor = sh.view_state.borrow().cursor();
    if cursor.part != Some(sh.session.borrow().doc.project.master.id()) {
        return;
    }
    let map = row_map(sh, window);
    let lanes = sh.view_state.borrow().mode() == Mode::Normal;
    let mut at = cursor;
    off_master(&mut at, Over { map: &map, lanes, stops: true, master: None });
    super::view_state::put_cursor(sh, at);
}

/// A row map as Lua reads it, with its serial.
#[derive(Serialize, JsonSchema)]
#[schemars(rename = "RowMapRead")]
pub(crate) struct RowMapRead {
    /// Another serial is another map.
    serial: u64,
    map: RowMap,
}

functions! {
    /// The rows of the arrange view in the window `window` of the seat:
    /// `rows` (each part drawn, then its lane rows), `parts` (the parts
    /// drawn), `scope_parts`, `master`, `nest`, `time` (as
    /// `paw.time.window` gives it), `places` (the blocks of the parts open
    /// in place), `time_folds`, `blocks`, `whole` (the folds open because
    /// they hold the whole scope) and `fold_rows`, with its `serial`. Nil
    /// when the serial is `known`: the map is the one that Lua has.
    fn row_map(_, sh, window: WindowId, known: Option<u64>) -> Option<RowMapRead> {
        let read = read(&sh, window);
        Ok((known != Some(read.serial)).then(|| RowMapRead { serial: read.serial, map: (*read.map).clone() }))
    }
    /// The subproject that the return row `part` plays whole in its first
    /// block, when a window that shows the subproject `nest` (nil: the
    /// song, as the `nest` of a row map gives it) shows the place of the
    /// row: what `za` shows under it. Nil for any other part. It reads no
    /// row map: a frame gives the `nest` of the map that it read.
    fn row_returns(_, sh, part: Id, nest: Option<Id>) -> Option<NestId> {
        let session = sh.session.borrow();
        let shown = session.doc.project.part(part).is_some_and(|row| shows_place(nest, row));
        Ok(if shown { session.doc.project.part(part).and_then(|part| part.returned_nest()) } else { None })
    }
    /// Tell whether the layout of the arrange view gives the master a row
    /// in the window `window` of the seat: `j` reaches the master only
    /// there. When it does not and the window is `focused`, the cursor on
    /// the master goes to the last row.
    fn row_map_master(_, sh, window: WindowId, shown: bool, focused: bool) -> () {
        let seat = sh.view_state.borrow().seat();
        sh.rows.borrow_mut().set_shows_master(seat, window, shown);
        if !shown && focused {
            leave_master(&sh, window);
        }
        Ok(())
    }
    /// Forget the row maps of the window `window`, which closed, what its
    /// layout told of the master, the scopes of the keys of its heads, the
    /// paint that the painter kept of it for a move of the cursor, the heads
    /// that the view drew in it, and its ruler.
    fn row_map_forget(_, sh, window: WindowId) -> () {
        sh.rows.borrow_mut().forget(window);
        sh.keymap.borrow_mut().heads.forget(window);
        sh.screen.kept_paint.borrow_mut().remove(&window);
        sh.screen.painter.borrow_mut().lua.forget_window(window);
        sh.screen.rulers.borrow_mut().forget_window(window);
        Ok(())
    }
}
