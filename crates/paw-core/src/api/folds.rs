//! `paw.api`: the folds of each window and the rows of the arrange view
//! that the instance opens, which the kernel keeps (`crate::view_state`).
//! `paw.folds`, `paw.lanes`, `paw.takes` and `paw.nest` read and write
//! them.

use crate::model::Id;
use crate::view_state::{OpenKind, OpenRows, WindowFolds, WindowId};

use super::typed::{Data, Many};

functions! {
    /// The folds of the window `window` in the seat, in the order that
    /// they were made, and its fold level: how many levels of regions stay
    /// open. Nil when the window has no fold and all levels open.
    fn folds_get(_, sh, window: WindowId) -> Option<WindowFolds> {
        Ok(sh.view_state.borrow().folds(window).cloned())
    }
    /// Give the window `window` of the seat the folds `folds`. Folds with
    /// no fold and no level forget the window. It is no undo step. Gives
    /// `view_revision` before and after.
    fn folds_set(_, sh, window: WindowId, folds: Data<WindowFolds>) -> Many<(u64, u64)> {
        let mut states = sh.view_state.borrow_mut();
        let before = states.view_revision();
        states.set_folds(window, folds.0);
        Ok(Many((before, states.view_revision())))
    }
    /// The rows of the arrange view that the instance opens: the parts
    /// with their lanes open (`lanes`), the parts with their take lanes
    /// open (`takes`), and the return rows that show their subprojects in
    /// place (`in_place`, each `row` with its `nest`).
    fn open_rows(_, sh) -> OpenRows {
        Ok(sh.view_state.borrow().open_rows().clone())
    }
    /// Open the rows of `kind` ("lanes" or "takes") under the part `part`,
    /// or close them (`on` false). It is no undo step. Gives
    /// `view_revision` before and after.
    fn open_rows_set(_, sh, kind: Data<OpenKind>, part: Id, on: bool) -> Many<(u64, u64)> {
        let mut states = sh.view_state.borrow_mut();
        let before = states.view_revision();
        states.set_open(kind.0, part, on);
        Ok(Many((before, states.view_revision())))
    }
    /// Show the subproject `nest` in place under the return row `row`, or
    /// close the row (`nest` nil). It is no undo step. Gives
    /// `view_revision` before and after.
    fn in_place_set(_, sh, row: Id, nest: Option<Id>) -> Many<(u64, u64)> {
        let mut states = sh.view_state.borrow_mut();
        let before = states.view_revision();
        states.set_in_place(row, nest);
        Ok(Many((before, states.view_revision())))
    }
}
