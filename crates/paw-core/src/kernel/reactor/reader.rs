//! The readers of keys in the kernel: a key that a terminal sent goes to
//! the picker or to the prompt of the command line of the seat while it
//! has the keys, before the keymap (ADR 0127, the order of the lookup).

use super::Reactor;
use crate::api::{self, Entry};
use crate::cmdline::Read;
use crate::view_state::SeatId;

/// Who takes a key that a prompt has.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Prompted {
    /// No prompt of the seat has the keys.
    NoPrompt,
    /// The prompt took the key in the kernel.
    Read,
    /// The prompt has the keys, and Lua takes this one.
    ToLua,
}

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

    /// Give `key` to the prompt of `seat`, when it has the keys: an edit
    /// of the text, a move, a candidate of the list, or Enter, which runs
    /// the prompt in Lua (`K.cmdline_enter`). After a change, Lua hears it
    /// only when the prompt says so (`Prompt::settle`).
    pub(super) fn prompt_reads(&self, seat: SeatId, key: &str) -> mlua::Result<Prompted> {
        if !self.shared.pickers.borrow().prompt_reads(seat) {
            return Ok(Prompted::NoPrompt);
        }
        let names = self.shared.ex_names.borrow();
        let mut prompts = self.shared.prompts.borrow_mut();
        let Some(prompt) = prompts.get_mut(seat).filter(|prompt| prompt.reads()) else { return Ok(Prompted::NoPrompt) };
        let read = match prompt.read(key, &names) {
            None | Some(Read::Closes) => return Ok(Prompted::ToLua),
            Some(Read::Enter) => {
                drop((prompts, names));
                self.give_to_lua(seat);
                self.call::<()>(Entry::CmdlineEnter, ())?;
                return Ok(Prompted::Read);
            }
            Some(read) => read,
        };
        prompt.keep_read_key(key);
        let heard = prompt.settle(read, &names);
        let line_only = prompt.draws_line();
        drop((prompts, names));
        if heard.lua {
            self.give_to_lua(seat);
            self.call::<()>(Entry::CmdlineChanged, heard.refresh)?;
        } else if line_only {
            api::ask_redraw_line(self.shared);
        } else {
            api::ask_redraw(self.shared);
        }
        Ok(Prompted::Read)
    }
}
