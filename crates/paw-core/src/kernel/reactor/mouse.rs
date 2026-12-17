//! The mouse over the windows of surfaces (`paw.surface`), in the kernel:
//! the wheel scrolls a window, a move puts the hover on a box, and a press
//! on a box puts the cursor on it. A press on a box of a view with
//! `on_box`, or of a window without the keyboard, calls Lua once
//! (`paw._kernel.box_press`), and so does each move of a drag after it. Each
//! other event goes to Lua.

use crate::api::{self, Entry, MouseTaken};
use crate::events::{KernelEvent, MouseHeard};
use crate::kernel::MouseKind;
use crate::view_state::SeatId;

use super::Reactor;

/// An event of the mouse, as the terminal sent it.
pub(super) struct Mouse<'a> {
    pub kind: MouseKind,
    pub button: &'a str,
    pub x: u16,
    pub y: u16,
    pub mods: &'a str,
}

impl Reactor<'_> {
    /// Take the event `mouse` of `seat` in the kernel. True when the kernel
    /// took it, false when it goes to Lua. A listener of `mouse` hears
    /// each event.
    pub(super) fn kernel_mouse(&self, seat: SeatId, mouse: &Mouse<'_>) -> bool {
        self.hear_mouse(seat, mouse);
        let lua_turn = crate::lua_heap::of(self.lua).is_some_and(|heap| heap.still_full())
            || self.shared.screen.dirty.get()
            || self.shared.screen.grid.borrow().mouse_off
            || {
                let keymap = self.shared.keymap.borrow();
                keymap.seats.native(seat).is_none() || keymap.seats.typing(seat).is_some()
            };
        let event = api::SurfaceMouseIn { kind: mouse.kind, x: mouse.x, y: mouse.y, mods: mouse.mods };
        match api::surface_mouse(self.shared, seat, &event, lua_turn) {
            MouseTaken::Lua => false,
            MouseTaken::Kernel => true,
            MouseTaken::Box { window, id } => {
                self.give_to_lua(seat);
                let result = (|| {
                    let table = self.lua.create_table()?;
                    table.set("kind", mouse.kind.word())?;
                    table.set("button", mouse.button)?;
                    table.set("mods", mouse.mods)?;
                    table.set("x", mouse.x)?;
                    table.set("y", mouse.y)?;
                    self.call::<()>(Entry::BoxPress, (window, id, table))
                })();
                if let Err(err) = result {
                    self.shared.screen.dirty.set(true);
                    self.report("input", err);
                }
                true
            }
        }
    }

    fn hear_mouse(&self, seat: SeatId, mouse: &Mouse<'_>) {
        if !self.shared.view_state.borrow().listens(MouseHeard::NAME) {
            return;
        }
        let heard = MouseHeard { seat, kind: mouse.kind.word().to_owned(), button: mouse.button.to_owned(), x: u32::from(mouse.x), y: u32::from(mouse.y), mods: mouse.mods.to_owned() };
        self.shared.turn_end.tell(KernelEvent::Mouse(heard));
    }
}
