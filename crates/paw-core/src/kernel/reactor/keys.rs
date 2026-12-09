//! A key that a terminal sent: the kernel takes it when its keymap can
//! (`crate::keymap`), else Lua takes it (`K.key` in paw/init.lua).
//!
//! A macro (`@a`) and `.` type their keys again through the same path. A
//! key that the kernel cannot take gives it and the keys after it to Lua
//! (`K.replay`), which types them inside the command that runs.

use std::rc::Rc;

use mlua::{Function, Table};

use super::Reactor;
use super::reader::Prompted;
use crate::api::{self, Entry, Operation};
use crate::keymap::{Action, Binding, Done, Edit, Fed, Grammar, Level, Mode, RegisterCommand, Said, Target, Typed, Typing, Undo};
use crate::view_state::SeatId;

/// A key that a listener of `key.pre` must hear goes to Lua.
const KEY_PRE: &str = "key.pre";

/// How many macros and runs of `.` can run inside each other.
const MAX_DEPTH: u32 = 40;

/// How many keys one `@` with its count can type.
const MAX_PLAYED: usize = 100_000;

/// Where a key comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Source {
    /// The seat typed it.
    Typed,
    /// A macro or `.` types it again, `depth` runs deep.
    Replayed { depth: u32 },
}

/// Who takes a key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Taken {
    /// The kernel took it.
    Kernel,
    /// The kernel cannot take it: Lua does.
    Lua,
}

impl Reactor<'_> {
    /// Take the key `key` in the kernel, or give it to Lua. A key that the
    /// kernel takes while a macro records goes into the macro. While the
    /// Lua heap is full, each key goes to Lua, which runs the command line
    /// and refuses the others with a message (paw/limit.tl).
    pub(super) fn key(&self, key: String) -> mlua::Result<()> {
        self.shared.key_came();
        let seat = self.shared.view_state.borrow().seat();
        let full = crate::lua_heap::of(self.lua).is_some_and(|heap| heap.still_full());
        if full || self.shared.view_state.borrow().listens(KEY_PRE) {
            return self.to_lua(seat, key);
        }
        if self.picker_reads(seat, &key)? {
            return Ok(());
        }
        match self.prompt_reads(seat, &key)? {
            Prompted::Read => return Ok(()),
            Prompted::ToLua => return self.to_lua(seat, key),
            Prompted::NoPrompt => {}
        }
        let recording = self.shared.keymap.borrow_mut().seats.registers(seat).recording().is_some();
        match self.take(seat, &key, Source::Typed)? {
            Taken::Kernel if recording => {
                self.shared.keymap.borrow_mut().seats.registers(seat).typed(&key);
                Ok(())
            }
            Taken::Kernel => Ok(()),
            Taken::Lua => self.to_lua(seat, key),
        }
    }

    /// Take the key `key` of `seat` in the kernel, or say that Lua takes it.
    fn take(&self, seat: SeatId, key: &str, source: Source) -> mlua::Result<Taken> {
        let now = self.shared.clock.now().as_ms();
        let mode = self.shared.view_state.borrow().mode();
        let row = api::row_at(self.shared, seat);
        let waited = self.shared.keymap.borrow().seats.typing(seat).is_some();
        let fed = self.shared.keymap.borrow_mut().feed(seat, Typed { key, now, mode }, row);
        match fed {
            Fed::Lua => Ok(Taken::Lua),
            Fed::Escapes => {
                if !api::escape_visual(self.shared) {
                    return Ok(Taken::Lua);
                }
                api::ask_redraw(self.shared);
                Ok(Taken::Kernel)
            }
            Fed::Waits { hint, draws_all } => {
                if let Some(delay) = hint {
                    self.redraw_after(delay + 1.0)?;
                }
                self.frame_of_wait(draws_all);
                Ok(Taken::Kernel)
            }
            Fed::Dropped { draws_all } => {
                self.frame_of_wait(draws_all);
                Ok(Taken::Kernel)
            }
            Fed::Runs { action: Action::Box(action), binding } => {
                let window = self.shared.keymap.borrow().seats.native(seat).map(|native| native.window);
                let count = self.shared.keymap.borrow().seats.typing(seat).and_then(|typing| typing.count);
                let line = binding.command.as_deref().unwrap_or_default();
                if !window.is_some_and(|window| api::surface_key(self.shared, window, action, line, count)) {
                    return Ok(Taken::Lua);
                }
                let typed = self.shared.keymap.borrow_mut().seats.ran(seat);
                self.noted(&binding, &typed, key, source);
                self.no_keys_wait(seat);
                Ok(Taken::Kernel)
            }
            Fed::Runs { action, binding } => {
                let moves = action.moves_cursor_only() && mode == Mode::Normal;
                if !api::run_action(self.shared, action, binding.jump) {
                    return Ok(Taken::Lua);
                }
                let typed = self.shared.keymap.borrow_mut().seats.ran(seat);
                self.noted(&binding, &typed, key, source);
                if moves && waited {
                    api::ask_move_ending_wait(self.shared);
                } else if moves {
                    api::ask_move(self.shared);
                } else {
                    api::ask_redraw(self.shared);
                }
                Ok(Taken::Kernel)
            }
            Fed::Operates { operator, target } => self.operate(seat, &operator, &target, key, source),
            Fed::Register { command, binding, name } => self.register_command(seat, command, &binding, name.as_deref(), key, source),
            Fed::Edits { edit, binding } => self.edit(seat, edit, &binding, key, source),
        }
    }

    /// Run the built-in edit `edit` of `binding` (`x`, `p`, `P`) in the
    /// kernel, or give the key to Lua when the kernel cannot run it.
    fn edit(&self, seat: SeatId, edit: Edit, binding: &Rc<Binding>, key: &str, source: Source) -> mlua::Result<Taken> {
        let typing = self.shared.keymap.borrow().seats.typing(seat).cloned().unwrap_or_default();
        let Some(done) = api::edit(self.shared, edit, binding, &typing, key) else { return Ok(Taken::Lua) };
        let typed = self.shared.keymap.borrow_mut().seats.ran(seat);
        self.ran(binding, &typed, key, source);
        self.left(seat, done);
        Ok(Taken::Kernel)
    }

    /// Keep what the commands of the kernel left to Lua. A command that
    /// opens insert mode changes what the next keys mean: Lua takes them.
    fn left(&self, seat: SeatId, done: Vec<Done>) {
        let reshapes = done.iter().any(|done| done.insert.is_some());
        for done in done {
            self.shared.keymap.borrow_mut().seats.done(seat, done);
        }
        if reshapes {
            self.give_to_lua(seat);
        }
    }

    /// Run the operator `operator` on the region that `target` gives after
    /// the keys that wait and the last key `key`: in the kernel, or in Lua
    /// with the region. Lua takes the key when the kernel finds no region.
    fn operate(&self, seat: SeatId, operator: &Rc<Binding>, target: &Target, key: &str, source: Source) -> mlua::Result<Taken> {
        let typing = self.shared.keymap.borrow().seats.typing(seat).cloned().unwrap_or_default();
        let operation = api::operate(self.shared, operator, target, &typing, key);
        if operation == Operation::Key {
            return Ok(Taken::Lua);
        }
        let typed = self.shared.keymap.borrow_mut().seats.ran(seat);
        match operation {
            Operation::Done(done) => {
                self.ran(operator, &typed, key, source);
                self.left(seat, vec![done]);
            }
            Operation::Lua(operate) => {
                self.give_to_lua(seat);
                let request = api::to_lua(self.lua, &operate)?;
                self.call::<()>(Entry::Operator, request)?;
                if source == Source::Typed {
                    self.shared.session.borrow_mut().doc.undo_keys(typed.typed(key));
                }
            }
            Operation::Nothing | Operation::Key => api::ask_redraw(self.shared),
        }
        Ok(Taken::Kernel)
    }

    /// Run a command of the registers: `q` with the register `name`
    /// starts a recording and `q` alone ends it, `@` with `name` types the
    /// keys of a macro again, and `.` types the keys of the last change
    /// again. Lua takes the key when the kernel cannot run the command:
    /// `q:`, `@:`, a register with no macro, a change of a set.
    fn register_command(
        &self,
        seat: SeatId,
        command: RegisterCommand,
        binding: &Rc<Binding>,
        name: Option<&str>,
        key: &str,
        source: Source,
    ) -> mlua::Result<Taken> {
        match (command, name) {
            (RegisterCommand::Record, None) => {
                let stopped = self.shared.keymap.borrow_mut().seats.registers(seat).stop();
                self.shared.keymap.borrow_mut().seats.ran(seat);
                if let Some(name) = stopped {
                    self.said(seat, format!("recorded @{name}"), Level::Info);
                }
                api::ask_redraw(self.shared);
                Ok(Taken::Kernel)
            }
            (RegisterCommand::Record, Some(name)) => {
                if !self.shared.keymap.borrow_mut().seats.registers(seat).record(name) {
                    return Ok(Taken::Lua);
                }
                let typed = self.shared.keymap.borrow_mut().seats.ran(seat);
                self.ran(binding, &typed, key, source);
                Ok(Taken::Kernel)
            }
            (RegisterCommand::Play, Some(name)) => {
                let plays = name == "@" || name.bytes().all(|byte| byte.is_ascii_alphabetic());
                let found = if plays { self.shared.keymap.borrow_mut().seats.registers(seat).macro_keys(name) } else { None };
                let Some((text, _)) = found else { return Ok(Taken::Lua) };
                let typed = self.shared.keymap.borrow_mut().seats.ran(seat);
                let keys = self.shared.keymap.borrow().bindings.parse(&text);
                let times = usize::try_from(typed.count.unwrap_or(1)).unwrap_or(usize::MAX);
                if keys.len().saturating_mul(times) > MAX_PLAYED {
                    self.said(seat, format!("@{name} {times} times types more than {MAX_PLAYED} keys: give a smaller count"), Level::Error);
                    api::ask_redraw(self.shared);
                    return Ok(Taken::Kernel);
                }
                self.replay(seat, &keys, times, source)?;
                self.ran(binding, &typed, key, source);
                Ok(Taken::Kernel)
            }
            (RegisterCommand::Repeat, _) => {
                let count = self.shared.keymap.borrow().seats.typing(seat).and_then(|typing| typing.count);
                let keys = self.shared.keymap.borrow_mut().seats.registers(seat).repeat_keys(count);
                let Some(keys) = keys else { return Ok(Taken::Lua) };
                let typed = self.shared.keymap.borrow_mut().seats.ran(seat);
                self.shared.keymap.borrow_mut().seats.registers(seat).repeating(true);
                let replayed = self.replay(seat, &keys, 1, source);
                self.shared.keymap.borrow_mut().seats.registers(seat).repeating(false);
                replayed?;
                self.ran(binding, &typed, key, source);
                Ok(Taken::Kernel)
            }
            (RegisterCommand::Play, None) => Ok(Taken::Lua),
        }
    }

    /// Type `keys` again `times` times for `seat`, one run deeper than
    /// `source`. From the first key that the kernel cannot take, Lua types
    /// the keys that are left.
    fn replay(&self, seat: SeatId, keys: &[String], times: usize, source: Source) -> mlua::Result<()> {
        let depth = match source {
            Source::Typed => 1,
            Source::Replayed { depth } => depth + 1,
        };
        if depth > MAX_DEPTH {
            self.said(seat, "a macro is running itself without end".to_owned(), Level::Error);
            return Ok(());
        }
        for time in 0..times {
            for (index, key) in keys.iter().enumerate() {
                if self.take(seat, key, Source::Replayed { depth })? == Taken::Lua {
                    self.give_to_lua(seat);
                    let left = times - time - 1;
                    let rest: Vec<String> = keys[index..].iter().chain(keys.iter().cycle().take(keys.len() * left)).cloned().collect();
                    return self.call::<()>(Entry::Replay, rest);
                }
            }
        }
        Ok(())
    }

    /// A command of `seat` that the kernel ran says `text` at the end of
    /// the turn.
    fn said(&self, seat: SeatId, text: String, level: Level) {
        let done = Done { message: Some(Said { text, level }), ..Done::default() };
        self.shared.keymap.borrow_mut().seats.done(seat, done);
    }

    /// Give `key` to Lua (`K.key`): the seat takes no more input in the
    /// kernel until the turn closes.
    fn to_lua(&self, seat: SeatId, key: String) -> mlua::Result<()> {
        self.give_to_lua(seat);
        self.call::<()>(api::cmdline_entry(self.lua, self.shared, seat, Some(&key)), key)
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
    /// Lua runs. A key that a macro or `.` types again names the step only
    /// when no key before it in the run named it, and the step keeps the
    /// keys that the seat typed.
    fn ran(&self, binding: &Rc<Binding>, typed: &Typing, key: &str, source: Source) {
        self.noted(binding, typed, key, source);
        api::ask_redraw(self.shared);
    }

    /// Keep the keys of `binding` that ran for its undo step and the log.
    fn noted(&self, binding: &Rc<Binding>, typed: &Typing, key: &str, source: Source) {
        {
            let mut session = self.shared.session.borrow_mut();
            if binding.joins.undo == Undo::Own && binding.grammar != Grammar::Operator {
                if source == Source::Typed {
                    session.doc.undo_label(None);
                }
                session.doc.undo_label(binding.desc.clone());
            }
            if source == Source::Typed {
                session.doc.undo_keys(typed.typed(key));
            }
        }
        if let Some(line) = &binding.log {
            self.shared.log(tracing::Level::DEBUG, line.clone());
        }
    }

    /// No key of `seat` waits after an action that the kernel ran: the
    /// command row of its terminal shows none. Lua describes the row again
    /// at its next frame.
    fn no_keys_wait(&self, seat: SeatId) {
        if let Some(kept) = self.shared.desk.borrow().kept.get(&seat) {
            kept.bars.command.borrow_mut().pending.clear();
        }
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
        api::start_timer(self.shared, ms, api::Fire::Lua(func));
        Ok(())
    }
}
