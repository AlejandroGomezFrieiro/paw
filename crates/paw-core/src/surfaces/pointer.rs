//! The pointer over the windows of surfaces: which box is under it, the
//! hover, and who holds a press until its release.

use std::collections::HashMap;

use crate::view_state::SeatId;

use super::{Acted, SurfaceKey, Surfaces};

/// Who takes the mouse of a window of a surface.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SurfaceMouse {
    /// The kernel: the wheel scrolls, a move puts the hover on a box, and
    /// a press puts the cursor on a box.
    #[default]
    Kernel,
    /// The kernel, and a press on a box calls `on_box` of the view once,
    /// and each move of a drag after it once.
    Box,
    /// The view: each event goes to its `on_mouse`.
    View,
}

/// Who holds a press of a seat until its release.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Held {
    /// Lua took the press: Lua takes each event until the release.
    Lua,
    /// The kernel took the press on a box of the window `key`.
    Kernel { key: SurfaceKey, calls: bool },
}

/// What is under the pointer of a seat.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Under {
    pub key: SurfaceKey,
    /// The box under the pointer.
    pub id: Option<u64>,
    pub mouse: SurfaceMouse,
    /// The window has the keyboard.
    pub focused: bool,
}

/// The state of the pointer of each seat.
#[derive(Debug, Default)]
pub(crate) struct Pointers {
    pub(super) held: HashMap<SeatId, Held>,
    pub(super) hovered: HashMap<SeatId, SurfaceKey>,
}

impl Surfaces {
    /// The window of a surface under the cell `x`, `y` of the last whole
    /// frame of `seat`, and the box there. None when the top window there
    /// shows no good surface.
    pub(crate) fn under(&mut self, seat: SeatId, x: u16, y: u16) -> Option<Under> {
        let (x, y) = (i32::from(x), i32::from(y));
        let shown = self.shown.get(&seat)?.iter().rev().find(|shown| {
            let a = shown.area;
            x >= a.x && x < a.x + a.w && y >= a.y && y < a.y + a.h
        })?;
        let (window, area, mouse, focused) = (shown.surface?, shown.area, shown.mouse, shown.focused);
        let key = SurfaceKey { seat, window };
        let (good, state) = self.ready(key)?;
        let lowering = state.lowering.as_ref()?;
        let at = [f64::from(x - area.x) + 0.5, f64::from(y - area.y) + 0.5];
        let id = lowering.lowered.to_surface(at, state.scroll).and_then(|point| good.index.hit(&good.surface, point));
        Some(Under { key, id, mouse, focused })
    }

    /// Put the hover of `seat` on the box `id` of the window `key`, or
    /// take it away with none. The hover of another window of the seat
    /// goes.
    pub(crate) fn hover(&mut self, seat: SeatId, on: Option<(SurfaceKey, u64)>) -> Acted {
        let mut acted = Acted::Still;
        let before = self.pointers.hovered.get(&seat).copied();
        if let Some(key) = before.filter(|key| on.is_none_or(|(at, _)| at != *key)) {
            self.pointers.hovered.remove(&seat);
            if let Some(window) = self.windows.get_mut(&key).filter(|window| window.hover.is_some()) {
                window.hover = None;
                self.moved.insert(key);
                acted = Acted::Moved;
            }
        }
        let Some((key, id)) = on else { return acted };
        if self.ready(key).is_none() {
            return acted;
        }
        self.pointers.hovered.insert(seat, key);
        let Some(window) = self.windows.get_mut(&key) else { return acted };
        if window.hover == Some(id) {
            return acted;
        }
        window.hover = Some(id);
        self.moved.insert(key);
        Acted::Moved
    }

    /// Who holds the press of `seat`.
    pub(crate) fn held(&self, seat: SeatId) -> Option<Held> {
        self.pointers.held.get(&seat).copied()
    }

    /// `seat` pressed (with `held`) or released (with none) the button.
    pub(crate) fn hold(&mut self, seat: SeatId, held: Option<Held>) {
        match held {
            Some(held) => self.pointers.held.insert(seat, held),
            None => self.pointers.held.remove(&seat),
        };
    }

    /// True when a window of `seat` waits for a frame of a move.
    pub(crate) fn has_moved(&self, seat: SeatId) -> bool {
        self.moved.iter().any(|key| key.seat == seat)
    }
}

impl Pointers {
    /// A seat that closed takes its pointer away.
    pub(super) fn close_seat(&mut self, seat: SeatId) {
        self.held.remove(&seat);
        self.hovered.remove(&seat);
    }
}
