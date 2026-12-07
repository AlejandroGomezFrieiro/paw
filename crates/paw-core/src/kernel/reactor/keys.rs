//! A key that a terminal sent: the kernel takes it when its keymap can
//! (`crate::keymap`), else Lua takes it (`K.key` in paw/init.lua).

use std::rc::Rc;

use mlua::{Function, Table};

use super::Reactor;
use crate::api::{self, Entry, Operation};
use crate::keymap::{Binding, Fed, Target, Typing};
use crate::view_state::SeatId;

/// A key that a listener of `key.pre` must hear goes to Lua.
const KEY_PRE: &str = "key.pre";

impl Reactor<'_> {
    /// Take the key `key` in the kernel, or give it to Lua.
    pub(super) fn key(&self, key: String) -> mlua::Result<()> {
        let seat = self.shared.view_state.borrow().seat();
        if self.shared.view_state.borrow().listens(KEY_PRE) {
            return self.to_lua(seat, key);
        }
        if self.picker_reads(seat, &key)? {
            return Ok(());
        }
        let now = self.shared.clock.now().as_ms();
        let fed = self.shared.keymap.borrow_mut().feed(seat, &key, now);
        match fed {
            Fed::Lua => self.to_lua(seat, key),
            Fed::Waits { hint, draws_all } => {
                if let Some(delay) = hint {
                    self.redraw_after(delay + 1.0)?;
                }
                self.frame_of_wait(draws_all);
                Ok(())
            }
            Fed::Dropped { draws_all } => {
                self.frame_of_wait(draws_all);
                Ok(())
            }
            Fed::Runs { action, binding } => {
                if api::run_action(self.shared, action, binding.jump) {
                    let typed = self.shared.keymap.borrow_mut().seats.ran(seat);
                    self.ran(&binding, &typed, &key);
                    Ok(())
                } else {
                    self.to_lua(seat, key)
                }
            }
            Fed::Operates { operator, target } => self.operate(seat, &operator, &target, key),
        }
    }

    /// Run the operator `operator` on the region that `target` gives after
    /// the keys that wait and the last key `key`: in the kernel, in Lua with
    /// the region, or as a key of Lua when the kernel finds no region.
    fn operate(&self, seat: SeatId, operator: &Rc<Binding>, target: &Target, key: String) -> mlua::Result<()> {
        let typing = self.shared.keymap.borrow().seats.typing(seat).cloned().unwrap_or_default();
        let operation = api::operate(self.shared, operator, target, &typing, &key);
        if operation == Operation::Key {
            return self.to_lua(seat, key);
        }
        let typed = self.shared.keymap.borrow_mut().seats.ran(seat);
        match operation {
            Operation::Done(done) => {
                self.ran(operator, &typed, &key);
                self.shared.keymap.borrow_mut().seats.done(seat, done);
                Ok(())
            }
            Operation::Lua(operate) => {
                self.give_to_lua(seat);
                let request = api::to_lua(self.lua, &operate)?;
                self.call::<()>(Entry::Operator, request)?;
                self.shared.session.borrow_mut().doc.undo_keys(typed.typed(&key));
                Ok(())
            }
            Operation::Nothing | Operation::Key => {
                api::ask_redraw(self.shared);
                Ok(())
            }
        }
    }

    /// Give `key` to Lua (`K.key`): the seat takes no more input in the
    /// kernel until the turn closes.
    fn to_lua(&self, seat: SeatId, key: String) -> mlua::Result<()> {
        self.give_to_lua(seat);
        self.call::<()>(Entry::Key, key)
    }

    /// An input of `seat` goes to Lua. Lua can change what the next input
    /// means (close a picker, move the focus, start an operator), so the
    /// kernel takes no key of the seat, in its keymap or in a picker,
    /// until Lua says again at the close of the turn what the kernel can
    /// do.
    pub(super) fn give_to_lua(&self, seat: SeatId) {
        self.shared.keymap.borrow_mut().seats.give_to_lua(seat);
        self.shared.pickers.borrow_mut().give_to_lua(seat);
    }

    /// The undo step, the log and the frame of a binding that the kernel
    /// ran after the keys `typed`, as `paw.keymap` gives them to a key that
    /// Lua runs.
    fn ran(&self, binding: &Rc<Binding>, typed: &Typing, key: &str) {
        {
            let mut session = self.shared.session.borrow_mut();
            if binding.joins.undo == crate::keymap::Undo::Own && binding.grammar != crate::keymap::Grammar::Operator {
                session.doc.undo_label(None);
                session.doc.undo_label(binding.desc.clone());
            }
            session.doc.undo_keys(typed.typed(key));
        }
        if let Some(line) = &binding.log {
            self.shared.log(tracing::Level::DEBUG, line.clone());
        }
        api::ask_redraw(self.shared);
    }

    /// The frame of a key that only waits: the lines that show the keys,
    /// or the whole screen when the list of the keys that can follow is
    /// up or a title bar shows them.
    fn frame_of_wait(&self, draws_all: bool) {
        if draws_all {
            api::ask_redraw(self.shared);
        } else {
            api::ask_redraw_line(self.shared);
        }
    }

    /// Draw the screen again after `ms` milliseconds: the list of the
    /// keys that can follow then shows. The timer runs `ui_redraw` of
    /// `paw.api`, as a timer of `paw.defer` would.
    fn redraw_after(&self, ms: f64) -> mlua::Result<()> {
        let loaded: Table = self.lua.globals().get::<Table>("package")?.get("loaded")?;
        let redraw: Function = loaded.get::<Table>("paw.api")?.get("ui_redraw")?;
        let func = Rc::new(self.lua.create_registry_value(redraw)?);
        api::start_timer(self.shared, ms, func);
        Ok(())
    }
}
