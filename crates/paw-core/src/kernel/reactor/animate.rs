//! The frames of the animations of views (`paw.surface.animate`): at a
//! frame of the ticker, each window of an animation that is due and that
//! shows a cell gets one call of Lua (`paw._kernel.animate`).

use mlua::Value as LuaValue;

use crate::api::{self, Entry};
use crate::clock::ScheduleTime;

use super::Reactor;

impl Reactor<'_> {
    /// Call the animations of the seat whose turn it is that are due at
    /// `now`, for the windows of its last whole frame.
    pub(super) fn animate(&self, now: ScheduleTime) {
        if !self.shared.surfaces.borrow().animating() {
            return;
        }
        let seat = self.shared.view_state.borrow().seat();
        let due = self.shared.surfaces.borrow_mut().due_animations(seat, now.as_ms());
        for (key, view, area) in due {
            let frame = self.call::<LuaValue>(Entry::Animate, (view.as_str(), key.window, area.w, area.h, now.as_ms()));
            api::animated(self.lua, self.shared, key, &view, area, frame);
        }
    }
}
