//! The frames of the animations of views (`paw.surface.animate`): at a
//! frame of the ticker, each window of an animation that is due and that
//! shows a cell gets one call of Lua (`paw._kernel.animate`), in the seat
//! that shows it.

use mlua::Value as LuaValue;

use crate::api::{self, Entry};
use crate::clock::ScheduleTime;

use super::Reactor;

impl Reactor<'_> {
    /// Call the animations that are due at `now`, for the windows of the last
    /// whole frame of each seat. The turn of a seat is entered before its
    /// calls, and the seat of the turn comes back after them. A call that the
    /// cap of the Lua heap refuses is a skipped frame, not a failure.
    pub(super) fn animate(&self, now: ScheduleTime) {
        if !self.shared.surfaces.borrow().animating() {
            return;
        }
        let ms = now.as_ms();
        let due = self.shared.surfaces.borrow_mut().due_animations(ms);
        let before = self.shared.view_state.borrow().seat();
        let mut in_seat = before;
        for (key, view, area) in due {
            if !self.shared.surfaces.borrow().is_animated(&view) {
                continue;
            }
            if key.seat != in_seat {
                self.enter(key.seat);
                in_seat = key.seat;
            }
            let args = (view.as_str(), key.window, area.w, area.h, ms);
            let Some(frame) = taken(api::try_call_kernel::<LuaValue>(self.lua, self.shared, Entry::Animate, args)) else { continue };
            api::animated(self.lua, self.shared, key, &view, area, frame, ms);
        }
        if in_seat != before {
            self.enter(before);
        }
    }
}

/// The frame that a call gave, or None when the cap of the Lua heap
/// refused the call: that frame is skipped, and judged by no strike.
fn taken<T>(called: mlua::Result<Option<T>>) -> Option<mlua::Result<T>> {
    called.transpose()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_that_the_heap_refused_is_a_skipped_frame_and_an_error_is_a_failed_one() {
        assert!(taken::<u8>(Ok(None)).is_none(), "refused: skipped");
        assert_eq!(taken(Ok(Some(7))).and_then(Result::ok), Some(7), "a frame");
        assert!(taken::<u8>(Err(mlua::Error::runtime("x"))).is_some_and(|frame| frame.is_err()), "an error is judged");
    }
}
