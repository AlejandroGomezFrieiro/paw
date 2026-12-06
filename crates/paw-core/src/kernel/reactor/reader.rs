//! The readers of keys in the kernel: a key that a terminal sent goes to
//! the picker of the seat while it has the keys, before the keymap
//! (ADR 0127, the order of the lookup).

use super::Reactor;
use crate::api::Entry;

/// A key that a listener of `key.pre` must hear goes to Lua.
const KEY_PRE: &str = "key.pre";

impl Reactor<'_> {
    /// Give `key` to the picker of the seat, when it has the keys and the
    /// key is one of its own: a move, a mark, or an edit of what is typed.
    /// The picker asks for a frame. True when the picker took the key, else
    /// the key goes to Lua and the seat gives its keys to Lua.
    pub(super) fn picker_reads(&self, key: &str) -> mlua::Result<bool> {
        let seat = self.shared.screen.seat.get();
        let read = if self.shared.view_state.borrow().listens(KEY_PRE) {
            None
        } else {
            self.shared.pickers.borrow_mut().reading(seat).and_then(|picker| picker.read(key))
        };
        let Some(moved) = read else {
            self.give_to_lua();
            return Ok(false);
        };
        let screen = &self.shared.screen;
        screen.dirty.set(true);
        screen.redraws.set(screen.redraws.get() + 1);
        if moved {
            self.call::<()>(Entry::PickMoved, ())?;
        }
        Ok(true)
    }

    /// An input of the seat whose turn it is goes to Lua: the kernel reads
    /// no key of the seat until the turn closes.
    pub(super) fn give_to_lua(&self) {
        let seat = self.shared.screen.seat.get();
        self.shared.pickers.borrow_mut().give_to_lua(seat);
    }
}
