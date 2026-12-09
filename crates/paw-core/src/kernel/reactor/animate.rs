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
            let frame = match api::try_call_kernel::<LuaValue>(self.lua, self.shared, Entry::Animate, args) {
                Ok(Some(frame)) => Ok(frame),
                Ok(None) => continue,
                Err(error) => Err(error),
            };
            api::animated(self.lua, self.shared, key, &view, area, frame, ms);
        }
        if in_seat != before {
            self.enter(before);
        }
    }
}
