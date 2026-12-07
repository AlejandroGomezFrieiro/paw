//! The calls of the kernel into the Lua runtime (`paw._kernel`): each goes
//! through [`call_kernel`], which counts it. `paw.api.kernel_calls` reads
//! the counts, and `paw.api.input_keys` types keys as the terminal sends
//! them. A test counts the Lua that a key or a frame runs with them, not
//! its time.

use std::cell::RefCell;

use mlua::{FromLuaMulti, Function, IntoLuaMulti, Lua, Table};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::kernel::{InputEvent, KernelMsg, Reactor};

use super::Shared;
use super::typed::{Data, Many};

/// One input that `input_keys` types: a key, or an event of the mouse.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(extend("x-teal" = "string | MouseInput"))]
pub(crate) enum Typed {
    /// A key in Neovim notation.
    Key(String),
    /// An event of the mouse, in cells of the screen.
    Mouse(MouseInput),
}

/// An event of the mouse that `input_keys` types, as the terminal sends it.
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct MouseInput {
    /// "down", "up", "drag", "move", "scroll_up", "scroll_down",
    /// "scroll_left" or "scroll_right".
    pub kind: String,
    /// "left", "middle" or "right", or "" for a move or a scroll.
    #[serde(default)]
    pub button: String,
    /// The column of the cell.
    pub x: u16,
    /// The line of the cell.
    pub y: u16,
    /// The modifiers held: "C", "A" and "S", in that order.
    #[serde(default)]
    pub mods: String,
}

impl From<Typed> for InputEvent {
    fn from(typed: Typed) -> Self {
        match typed {
            Typed::Key(key) => InputEvent::Key(key),
            Typed::Mouse(MouseInput { kind, button, x, y, mods }) => InputEvent::Mouse { kind, button, x, y, mods, pixel: None },
        }
    }
}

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
            /// The row maps of the arrange view that the kernel built (`crate::rows`).
            pub rows_built: u64,
        }

        impl KernelCalls {
            fn slot(&mut self, entry: Entry) -> &mut u64 {
                match entry {
                    $(Entry::$variant => &mut self.$name,)*
                }
            }

            /// The calls and events of the time after `before`.
            pub(crate) fn since(self, before: Self) -> Self {
                Self {
                    $($name: self.$name.saturating_sub(before.$name),)*
                    events: self.events.saturating_sub(before.events),
                    cursor_reads: self.cursor_reads.saturating_sub(before.cursor_reads),
                    scroll_reads: self.scroll_reads.saturating_sub(before.scroll_reads),
                    zoom_reads: self.zoom_reads.saturating_sub(before.zoom_reads),
                    rows_built: self.rows_built.saturating_sub(before.rows_built),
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
    Operator operator "An operator of Lua, or one that the kernel cannot run, on the region that the kernel found.";
    Replay replay "The keys of a macro or of `.` from the first one that the kernel cannot take.";
    PickMoved pick_moved "The selection of a picker that hears its moves went to another line, on a key that the kernel read.";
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
    Status status "The segments of the status row that Lua gives again at an interval, when they are due in a frame.";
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

    /// Count a row map that the kernel built.
    pub(crate) fn built_rows(&self) {
        self.0.borrow_mut().rows_built += 1;
    }

    /// The counts now.
    pub(crate) fn get(&self) -> KernelCalls {
        *self.0.borrow()
    }
}

/// The counts and the cap of the Lua heap of `lua`.
fn heap_of(lua: &Lua) -> mlua::Result<std::sync::Arc<crate::lua_heap::LuaHeap>> {
    crate::lua_heap::of(lua).ok_or_else(|| mlua::Error::runtime("this Lua state has no counts"))
}

/// Call the entry point `entry` of `paw._kernel`, and count the call.
pub(crate) fn call_kernel<R: FromLuaMulti>(lua: &Lua, shared: &Shared, entry: Entry, args: impl IntoLuaMulti) -> mlua::Result<R> {
    let paw: Table = lua.globals().get("paw")?;
    let kernel: Table = paw.get("_kernel")?;
    let function = kernel.get::<Function>(entry.name())?;
    *shared.calls.0.borrow_mut().slot(entry) += 1;
    let _scope = shared.watchdog.call_scope();
    function.call(args)
}

/// A size of the cap of the Lua heap as a message gives it: "1 GiB",
/// "40 MiB".
fn size_text(bytes: u64) -> String {
    if bytes >= 1 << 30 && bytes.is_multiple_of(1 << 30) {
        format!("{} GiB", bytes >> 30)
    } else if bytes.is_multiple_of(1 << 20) {
        format!("{} MiB", bytes >> 20)
    } else {
        format!("{} KiB", bytes >> 10)
    }
}

/// The message of a full Lua heap, with its cap.
fn full_text(cap: u64) -> String {
    format!("the Lua heap is full, over the {} of paw.opt.lua_memory: only :w and :q run, save the project and quit", size_text(cap))
}

functions! {
    /// How many times the kernel called each entry point of the Lua
    /// runtime (`paw._kernel`) since paw started, how many change events
    /// Lua took, and how many reads of a cursor, a scroll and a vertical
    /// zoom Lua made. The counts only go up.
    fn kernel_calls(_, sh) -> KernelCalls { Ok(sh.calls.get()) }
    /// The bytes that Lua has in use now, and all the bytes that Lua
    /// allocated since the Lua state started, also those that the
    /// collector freed later. A reload of the Lua state starts both counts
    /// again. Between two reads in one state, the second count only goes
    /// up: the difference is what the code between them allocated, with
    /// the collector on.
    fn lua_heap(lua, _) -> Many<(u64, u64)> {
        let heap = heap_of(lua)?;
        Ok(Many((heap.in_use(), heap.allocated())))
    }
    /// Set the cap of the Lua heap in bytes (`paw.opt.lua_memory`), 0 for
    /// no cap. A callback that takes the heap past the cap is stopped at its
    /// next instruction of Lua (`lua_heap_stop`). A reserve ends.
    fn lua_heap_cap(lua, _, bytes: u64) -> () {
        heap_of(lua)?.set_cap((bytes > 0).then_some(bytes));
        Ok(())
    }
    /// Whether the Lua heap is over its cap. `paw.limit` reads it at the
    /// start of each callback. A heap under its cap releases the reserve
    /// and is not full.
    fn lua_heap_over(lua, _) -> bool { Ok(heap_of(lua)?.over_or_release()) }
    /// The Lua heap stayed over its cap after the collector ran: it is
    /// full. Only `paw.limit.reserve` runs, and the kernel draws the screen
    /// with no Lua. The message row shows that the heap is full the first
    /// time, and again for each callback that is `refused`. True the
    /// first time.
    fn lua_heap_full(lua, sh, refused: bool) -> bool {
        let (cap, first) = heap_of(lua)?.set_full();
        if first || refused {
            sh.show_again(full_text(cap), crate::messages::Level::Warn);
        }
        Ok(first)
    }
    /// Whether the Lua heap is full (`lua_heap_full`) and still over its
    /// cap. Lua draws no frame then.
    fn lua_heap_is_full(lua, _) -> bool { Ok(heap_of(lua)?.still_full()) }
    /// The hook stops the callback that runs, when an allocation took the
    /// Lua heap past its limit and the heap is still over its cap. The heap
    /// gets its reserve, and the message row names the callback and the
    /// cap, once for each callback. Gives true when the callback must
    /// stop.
    fn lua_heap_stop(lua, sh) -> bool {
        let cap = heap_of(lua)?.stop();
        if let Some(cap) = cap {
            let (name, first) = sh.watchdog.first_stop();
            if first {
                let name = if name.is_empty() { "a callback" } else { name.as_str() };
                let text = format!("{name} took the Lua heap past {}, and was stopped", size_text(cap));
                sh.notify(text, crate::messages::Level::Error);
            }
        }
        Ok(cap.is_some())
    }
    /// Give the memory that the allocator keeps free back to the system.
    /// The job `collector` of `paw.collector` calls it when it has shrunk
    /// the Lua heap.
    fn free_pages(_, sh) -> () {
        (sh.free_pages)();
        Ok(())
    }
    /// Type `keys` as the terminal sends them, for tests (`T.input`): each
    /// a key, or an event of the mouse (`{ kind, button, x, y, mods }`).
    /// First the turn of the caller ends, and the frame that waits is drawn
    /// whole, as the program draws it after the turn before the key. These
    /// are not counted. Then each input goes into the input of the kernel,
    /// one a turn, or with `one_turn` all in one turn, as inputs that come
    /// at once. After each turn, the turns that are ready at once run, and
    /// the screen is drawn as the program draws it after a turn, also with
    /// no terminal. Gives the calls into the runtime and the change events
    /// of those turns. A reload or a quit that a key asks for is not done.
    /// Not inside a turn: a key, a timer or an event handler cannot call it.
    fn input_keys(lua, sh, keys: Data<Vec<Typed>>, one_turn: Option<bool>) -> KernelCalls {
        if sh.turning.get() {
            return Err(mlua::Error::runtime("input_keys types keys between turns, not inside a turn"));
        }
        let reactor = Reactor::new(&sh, lua);
        reactor.close_turn();
        reactor.whole_frame();
        let before = sh.calls.get();
        let send = |typed: Typed| sh.inbox.waiting.borrow_mut().push_back(KernelMsg::Input(typed.into()));
        if one_turn.unwrap_or(false) {
            keys.0.into_iter().for_each(send);
            reactor.turns_of_input().map_err(mlua::Error::runtime)?;
        } else {
            for typed in keys.0 {
                send(typed);
                reactor.turns_of_input().map_err(mlua::Error::runtime)?;
            }
        }
        Ok(sh.calls.get().since(before))
    }
}
