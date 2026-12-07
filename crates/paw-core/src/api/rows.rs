//! `paw.api`: the row map of each window of the arrange view
//! (`crate::rows`). The keys of the kernel read it here, and
//! `paw.groups.rows`, `paw.lanes.lines`, `paw.nest.windows` and
//! `paw.time.window` read it through `row_map`.

use std::rc::Rc;

use schemars::JsonSchema;
use serde::Serialize;

use crate::rows::{Inputs, Read, RowMap};
use crate::view_state::WindowId;

use super::Shared;

/// The row map of the window `window` of the seat whose turn it is, built
/// again when its inputs changed since the last read.
fn read(sh: &Shared, window: WindowId) -> Read {
    let states = sh.view_state.borrow();
    let session = sh.session.borrow();
    let inputs = Inputs { project: &session.doc.project, levels: states.scope(window), folds: states.folds(window), open: states.open_rows() };
    let read = sh.rows.borrow_mut().read(states.seat(), window, states.rows_revision(), &inputs);
    if read.built {
        sh.calls.built_rows();
    }
    read
}

/// The row map of the window `window` of the seat whose turn it is.
pub(crate) fn row_map(sh: &Shared, window: WindowId) -> Rc<RowMap> {
    read(sh, window).map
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
    /// in place) and `bounds_cursor`, with its `serial`. Nil when the
    /// serial is `known`: the map is the one that Lua has.
    fn row_map(_, sh, window: WindowId, known: Option<u64>) -> Option<RowMapRead> {
        let read = read(&sh, window);
        Ok((known != Some(read.serial)).then(|| RowMapRead { serial: read.serial, map: (*read.map).clone() }))
    }
    /// Forget the row maps of the window `window`, which closed.
    fn row_map_forget(_, sh, window: WindowId) -> () {
        sh.rows.borrow_mut().forget(window);
        Ok(())
    }
}
