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

/// The one table of the entry points of `paw._kernel`: for each, its
/// variant of [`Entry`], its name in Lua (the field of [`KernelCalls`] that
/// counts it) and what a call of it is.
macro_rules! entries {
    ($($variant:ident $name:ident $doc:literal;)*) => {
        /// An entry point that the Lua runtime registers in `paw._kernel`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Entry {
            $($variant,)*
        }

        impl Entry {
            /// The name of the entry point in `paw._kernel`.
            pub(crate) const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($name),)*
                }
            }
        }

        /// How many times the kernel called each entry point of
        /// `paw._kernel`, and how many change events it gave to Lua.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
        pub(crate) struct KernelCalls {
            $(#[doc = $doc] pub $name: u64,)*
            /// The change events that Lua took (`events_take`).
            pub events: u64,
            /// The reads of the cursor that Lua made (`cursor_get`).
            pub cursor_reads: u64,
            /// The reads of the scroll of a window that Lua made (`view_scroll`).
            pub scroll_reads: u64,
            /// The reads of the vertical zoom of a window that Lua made (`view_zoom`).
            pub zoom_reads: u64,
        }

        impl KernelCalls {
            fn slot(&mut self, entry: Entry) -> &mut u64 {
                match entry {
                    $(Entry::$variant => &mut self.$name,)*
                }
            }

            /// The calls and events of the time after `before`.
            fn since(self, before: Self) -> Self {
                Self {
                    $($name: self.$name.saturating_sub(before.$name),)*
                    events: self.events.saturating_sub(before.events),
                    cursor_reads: self.cursor_reads.saturating_sub(before.cursor_reads),
                    scroll_reads: self.scroll_reads.saturating_sub(before.scroll_reads),
                    zoom_reads: self.zoom_reads.saturating_sub(before.zoom_reads),
                }
            }
        }
    };
}

entries! {
    Startup startup "The start of the runtime, after it loaded.";
    Exit exit "The end of the program.";
    Seat seat "A change of the seat whose turn it is.";
    SeatOpen seat_open "A terminal or a connection that gets a seat.";
    SeatClose seat_close "A terminal or a connection that leaves its seat.";
    Key key "A key that a terminal sent.";
    Paste paste "Text pasted into a terminal.";
    Mouse mouse "A click, a drag or a scroll of the mouse.";
    Resize resize "A new size of a terminal.";
    Focus focus "A terminal that got or lost the focus of the desktop.";
    Timer timer "A timer of Lua that fired.";
    CloseTurn close_turn "The end of a turn: the events, the hooks and the scenes.";
    ModifierJobs modifier_jobs "The modifiers of extensions that a turn ran.";
    Render render "A whole frame of the screen.";
    RenderLive render_live "A frame of only the live parts of the screen.";
    RenderView render_view "One view drawn by itself: a window of the screen that changed, or a window of a graphical frontend.";
    Rpc rpc "A request of a connection.";
    RpcClosed rpc_closed "A connection that closed.";
}

/// A read of the state of a view that [`KernelCalls`] counts.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ViewRead {
    Cursor,
    Scroll,
    Zoom,
}

/// The counts of [`KernelCalls`] since paw started. They only go up, and a
/// reload of the Lua state does not reset them.
#[derive(Default)]
pub(crate) struct CallCounts(RefCell<KernelCalls>);

impl CallCounts {
    /// Count the change events that Lua took.
    pub(crate) fn events(&self, taken: usize) {
        self.0.borrow_mut().events += u64::try_from(taken).unwrap_or(u64::MAX);
    }

    /// Count a read of the state of a view that Lua made.
    pub(crate) fn read(&self, what: ViewRead) {
        let mut calls = self.0.borrow_mut();
        let count = match what {
            ViewRead::Cursor => &mut calls.cursor_reads,
            ViewRead::Scroll => &mut calls.scroll_reads,
            ViewRead::Zoom => &mut calls.zoom_reads,
        };
        *count += 1;
    }

    /// The counts now.
    pub(crate) fn get(&self) -> KernelCalls {
        *self.0.borrow()
    }
}

/// Call the entry point `entry` of `paw._kernel`, and count the call.
pub(crate) fn call_kernel<R: FromLuaMulti>(lua: &Lua, shared: &Shared, entry: Entry, args: impl IntoLuaMulti) -> mlua::Result<R> {
    let paw: Table = lua.globals().get("paw")?;
    let kernel: Table = paw.get("_kernel")?;
    let function = kernel.get::<Function>(entry.name())?;
    *shared.calls.0.borrow_mut().slot(entry) += 1;
    function.call(args)
}

functions! {
    /// How many times the kernel called each entry point of the Lua
    /// runtime (`paw._kernel`) since paw started, how many change events
    /// Lua took, and how many reads of a cursor, a scroll and a vertical
    /// zoom Lua made. The counts only go up.
    fn kernel_calls(_, sh) -> KernelCalls { Ok(sh.calls.get()) }
    /// Type `keys` as the terminal sends them, for tests (`T.input`).
    /// First the frame that waits is drawn whole, as the program draws it
    /// after the turn before the key, and it is not counted. Then each key
    /// goes into the input of the kernel, one key a turn. After each turn,
    /// the turns that are ready at once run, and the screen is drawn as the
    /// program draws it after a turn, also with no terminal. Gives the
    /// calls into the runtime and the change events of those turns. A
    /// reload or a quit that a key asks for is not done. Not inside a turn:
    /// a key, a timer or an event handler cannot call it.
    fn input_keys(lua, sh, keys: Vec<String>) -> KernelCalls {
        if sh.turning.get() {
            return Err(mlua::Error::runtime("input_keys types keys between turns, not inside a turn"));
        }
        let reactor = Reactor::new(&sh, lua);
        reactor.whole_frame();
        let before = sh.calls.get();
        for key in keys {
            sh.inbox.waiting.borrow_mut().push_back(KernelMsg::Input(InputEvent::Key(key)));
            reactor.turns_of_input().map_err(mlua::Error::runtime)?;
        }
        Ok(sh.calls.get().since(before))
    }
}
