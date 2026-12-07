//! The readers of keys in the kernel: a key that a terminal sent goes to
//! the picker of the seat while it has the keys, before the keymap
//! (ADR 0127, the order of the lookup).

use super::Reactor;
use crate::api::Entry;
use crate::view_state::SeatId;

impl Reactor<'_> {
    /// Give `key` to the picker of `seat`, when it has the keys and the
    /// key is one of its own: a move, a mark, or an edit of what is typed.
    /// The picker asks for a frame. True when the picker took the key.
    pub(super) fn picker_reads(&self, seat: SeatId, key: &str) -> mlua::Result<bool> {
        let read = self.shared.pickers.borrow_mut().reading(seat).and_then(|picker| picker.read(key));
        let Some(moved) = read else { return Ok(false) };
        let screen = &self.shared.screen;
        screen.dirty.set(true);
        screen.redraws.set(screen.redraws.get() + 1);
        if moved {
            self.call::<()>(Entry::PickMoved, ())?;
        }
        Ok(true)
    }
}
