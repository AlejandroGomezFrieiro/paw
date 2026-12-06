//! The calls of the kernel into the Lua runtime (`paw._kernel`): each goes
//! through [`call_kernel`], which counts it. `paw.api.kernel_calls` reads
//! the counts, and `paw.api.input_keys` types keys as the terminal sends
//! them. A test counts the Lua that a key or a frame runs with them, not
//! its time.

use std::cell::RefCell;

use mlua::{FromLuaMulti, Function, IntoLuaMulti, Lua, Table};
use serde::Serialize;

use crate::kernel::{InputEvent, KernelMsg, Reactor};

use super::Shared;

/// An entry point that the Lua runtime registers in `paw._kernel`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Entry {
    Startup,
    Exit,
    Seat,
    SeatOpen,
    SeatClose,
    Key,
    Paste,
    Mouse,
    Resize,
    Focus,
    Timer,
    CloseTurn,
    ModifierJobs,
    Render,
    RenderLive,
    RenderView,
    Rpc,
    RpcClosed,
}

impl Entry {
    /// The name of the entry point in `paw._kernel`.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Startup => "startup",
            Self::Exit => "exit",
            Self::Seat => "seat",
            Self::SeatOpen => "seat_open",
            Self::SeatClose => "seat_close",
            Self::Key => "key",
            Self::Paste => "paste",
            Self::Mouse => "mouse",
            Self::Resize => "resize",
            Self::Focus => "focus",
            Self::Timer => "timer",
            Self::CloseTurn => "close_turn",
            Self::ModifierJobs => "modifier_jobs",
            Self::Render => "render",
            Self::RenderLive => "render_live",
            Self::RenderView => "render_view",
            Self::Rpc => "rpc",
            Self::RpcClosed => "rpc_closed",
        }
    }
}

/// How many times the kernel called each entry point of `paw._kernel`
/// since paw started, and how many change events it gave to Lua. The
/// counts only go up: a test reads them before and after its keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
pub(crate) struct KernelCalls {
    /// The start of the runtime, after it loaded.
    pub startup: u64,
    /// The end of the program.
    pub exit: u64,
    /// A change of the seat whose turn it is.
    pub seat: u64,
    /// A terminal or a connection that gets a seat.
    pub seat_open: u64,
    /// A terminal or a connection that leaves its seat.
    pub seat_close: u64,
    /// A key that a terminal sent.
    pub key: u64,
    /// Text pasted into a terminal.
    pub paste: u64,
    /// A click, a drag or a scroll of the mouse.
    pub mouse: u64,
    /// A new size of a terminal.
    pub resize: u64,
    /// A terminal that got or lost the focus of the desktop.
    pub focus: u64,
    /// A timer of Lua that fired.
    pub timer: u64,
    /// The end of a turn: the events, the hooks and the scenes.
    pub close_turn: u64,
    /// The modifiers of extensions that a turn ran.
    pub modifier_jobs: u64,
    /// A whole frame of the screen.
    pub render: u64,
    /// A frame of only the live parts of the screen.
    pub render_live: u64,
    /// One view drawn by itself.
    pub render_view: u64,
    /// A request of a connection.
    pub rpc: u64,
    /// A connection that closed.
    pub rpc_closed: u64,
    /// The change events that Lua took (`events_take`).
    pub events: u64,
}

impl KernelCalls {
    fn count(&mut self, entry: Entry) {
        let slot = match entry {
            Entry::Startup => &mut self.startup,
            Entry::Exit => &mut self.exit,
            Entry::Seat => &mut self.seat,
            Entry::SeatOpen => &mut self.seat_open,
            Entry::SeatClose => &mut self.seat_close,
            Entry::Key => &mut self.key,
            Entry::Paste => &mut self.paste,
            Entry::Mouse => &mut self.mouse,
            Entry::Resize => &mut self.resize,
            Entry::Focus => &mut self.focus,
            Entry::Timer => &mut self.timer,
            Entry::CloseTurn => &mut self.close_turn,
            Entry::ModifierJobs => &mut self.modifier_jobs,
            Entry::Render => &mut self.render,
            Entry::RenderLive => &mut self.render_live,
            Entry::RenderView => &mut self.render_view,
            Entry::Rpc => &mut self.rpc,
            Entry::RpcClosed => &mut self.rpc_closed,
        };
        *slot += 1;
    }
}

/// The counts of [`KernelCalls`], kept for the life of the process: a
/// reload of the Lua state does not reset them.
#[derive(Default)]
pub(crate) struct CallCounts(RefCell<KernelCalls>);

impl CallCounts {
    /// Count the change events that Lua took.
    pub(crate) fn events(&self, taken: usize) {
        self.0.borrow_mut().events += u64::try_from(taken).unwrap_or(u64::MAX);
    }

    pub(crate) fn get(&self) -> KernelCalls {
        *self.0.borrow()
    }
}

/// Call the entry point `entry` of `paw._kernel`, and count the call.
pub(crate) fn call_kernel<R: FromLuaMulti>(lua: &Lua, shared: &Shared, entry: Entry, args: impl IntoLuaMulti) -> mlua::Result<R> {
    shared.calls.0.borrow_mut().count(entry);
    let paw: Table = lua.globals().get("paw")?;
    let kernel: Table = paw.get("_kernel")?;
    kernel.get::<Function>(entry.name())?.call(args)
}

functions! {
    /// How many times the kernel called each entry point of the Lua
    /// runtime (`paw._kernel`) since paw started, and how many change
    /// events Lua took. A test reads the counts before and after a key, to
    /// check how much Lua the key ran (`T.input`).
    fn kernel_calls(_, sh) -> KernelCalls { Ok(sh.calls.get()) }
    /// Type `keys` as the terminal sends them: each key goes into the
    /// input of the kernel, one key a turn. After each turn, the turns that
    /// are ready at once run, and the screen is drawn as the program draws
    /// it after a turn, also with no terminal. Not inside a turn: a timer
    /// or an event handler cannot call it.
    fn input_keys(lua, sh, keys: Vec<String>) -> () {
        if sh.turning.get() {
            return Err(mlua::Error::runtime("input_keys types keys between turns, not inside a turn"));
        }
        let reactor = Reactor::new(&sh, lua);
        for key in keys {
            sh.inbox.waiting.borrow_mut().push_back(KernelMsg::Input(InputEvent::Key(key)));
            reactor.turns_of_input();
        }
        Ok(())
    }
}
