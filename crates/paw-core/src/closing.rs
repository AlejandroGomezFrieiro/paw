//! The close of a window or of a seat: each store of state for a window
//! or for a seat forgets it in one pass ([`crate::api::Shared::window_closed`],
//! [`crate::api::Shared::seat_closed`]).

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::BuildHasher;

use crate::view_state::{SeatId, WindowId};

/// A store that keeps state for the windows or the seats of a frontend.
/// Window ids are per seat: a new seat starts with copies of the windows
/// of seat 0, with the same ids. A store that keys by the window alone
/// keeps what was drawn last, and forgets the window of each seat.
pub(crate) trait Closing {
    /// The window `window` of `seat` closed for good.
    fn forget_window(&mut self, _seat: SeatId, _window: WindowId) {}

    /// The seat `seat` closed.
    fn close_seat(&mut self, _seat: SeatId) {}
}

impl<V, S: BuildHasher> Closing for HashMap<WindowId, V, S> {
    fn forget_window(&mut self, _: SeatId, window: WindowId) {
        self.remove(&window);
    }
}

/// A store behind a shared reference: a field of `Shared` or of `Screen`.
pub(crate) trait Closes {
    fn window_closed(&self, seat: SeatId, window: WindowId);
    fn seat_closed(&self, seat: SeatId);
}

impl<T: Closing> Closes for RefCell<T> {
    fn window_closed(&self, seat: SeatId, window: WindowId) {
        self.borrow_mut().forget_window(seat, window);
    }

    fn seat_closed(&self, seat: SeatId) {
        self.borrow_mut().close_seat(seat);
    }
}

impl Closes for crate::api::Screen {
    fn window_closed(&self, seat: SeatId, window: WindowId) {
        for store in self.window_stores() {
            store.window_closed(seat, window);
        }
    }

    fn seat_closed(&self, _: SeatId) {}
}

impl crate::api::Screen {
    /// Each store of the screen that keeps state for a window.
    fn window_stores(&self) -> [&dyn Closes; 6] {
        [&self.kept_paint, &self.last_over, &self.painter, &self.rulers, &self.roll, &self.kept_roll]
    }
}

impl crate::api::Shared {
    /// Each store that keeps state for a window or a seat. A new store of
    /// that kind goes in this list.
    fn stores(&self) -> [&dyn Closes; 8] {
        [
            &self.screen,
            &self.rows,
            &self.keymap,
            &self.view_state,
            &self.surfaces,
            &self.pickers,
            &self.prompts,
            &self.cmdline_seats,
        ]
    }

    /// The window `window` of the seat whose turn it is closed for good:
    /// each store forgets it.
    pub(crate) fn window_closed(&self, window: WindowId) {
        let seat = self.view_state.borrow().seat();
        for store in self.stores() {
            store.window_closed(seat, window);
        }
    }

    /// The seat `seat` closed: each store forgets it.
    pub(crate) fn seat_closed(&self, seat: SeatId) {
        for store in self.stores() {
            store.seat_closed(seat);
        }
    }
}
