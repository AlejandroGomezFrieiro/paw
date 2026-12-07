//! `paw.api`: the vertical zoom of each window that the kernel keeps
//! (`crate::view_state`). `paw.vzoom` reads and writes it.

use crate::view_state::{VZoom, WindowId};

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
}
