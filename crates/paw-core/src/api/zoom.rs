//! `paw.api`: the vertical zoom of each window and the horizontal zoom of
//! each seat that the kernel keeps (`crate::view_state`). `paw.vzoom` and
//! `paw.opt.zoom` read and write them.

use crate::view_state::{BeatColumns, VZoom, WindowId};

use super::calls::ViewRead;
use super::typed::{Data, Many};

functions! {
    /// The vertical zoom of the window `window` in the seat: the rows of
    /// each part (`part_rows`), of some parts of their own (`parts`), of
    /// each automation lane (`lane_rows`) and of each key of the piano
    /// roll (`key_rows`). Nil when the rows are as the options say.
    fn view_zoom(_, sh, window: WindowId) -> Option<VZoom> {
        sh.calls.read(ViewRead::Zoom);
        Ok(sh.view_state.borrow().zoom(window).cloned())
    }
    /// Give the window `window` of the seat the vertical zoom `zoom`. A
    /// zoom with no field gives the window the rows that the options say.
    /// It is no undo step. Gives `view_revision` before and after.
    fn view_zoom_set(_, sh, window: WindowId, zoom: Data<VZoom>) -> Many<(u64, u64)> {
        let mut states = sh.view_state.borrow_mut();
        let before = states.view_revision();
        states.set_zoom(window, zoom.0);
        Ok(Many((before, states.view_revision())))
    }
    /// The columns of each beat of the arrange view in the seat: the
    /// horizontal zoom (`paw.opt.zoom`).
    fn beat_columns(_, sh) -> f64 {
        sh.calls.read(ViewRead::Zoom);
        Ok(sh.view_state.borrow().columns().per_beat())
    }
    /// Give the arrange view of the seat `per_beat` columns of each beat,
    /// within the range that `beat_columns_limits` gives. It is no undo
    /// step. Gives the columns after it, and `view_revision` before and
    /// after it.
    fn beat_columns_set(_, sh, per_beat: f64) -> Many<(f64, u64, u64)> {
        let mut states = sh.view_state.borrow_mut();
        let before = states.view_revision();
        states.set_columns_from_lua(BeatColumns::new(per_beat));
        Ok(Many((states.columns().per_beat(), before, states.view_revision())))
    }
    /// The columns of each beat before a change, and the fewest and the
    /// most that the horizontal zoom takes.
    fn beat_columns_limits(_, _sh) -> Many<(f64, f64, f64)> {
        Ok(Many((BeatColumns::DEFAULT, BeatColumns::MIN, BeatColumns::MAX)))
    }
}
