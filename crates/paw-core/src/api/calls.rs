//! The calls of the kernel into the Lua runtime (`paw._kernel`): each goes
//! through [`call_kernel`], which counts it. `paw.api.kernel_calls` reads
//! the counts, and `paw.api.input_keys` types keys as the terminal sends
//! them. A test counts the Lua that a key or a frame runs with them, not
//! its time.

use std::cell::RefCell;

use mlua::{FromLuaMulti, Function, IntoLuaMulti, Lua, MultiValue, Table};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::admission::{Kind, admit};
use crate::kernel::{InputEvent, KernelMsg, Reactor};
use crate::view_state::SeatId;

use super::Shared;
use super::typed::{Data, Many};

/// One input that `input_keys` types: a key, or an event of the mouse, a
/// paste or a new size of the terminal.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
#[schemars(extend("x-teal" = "string | EventInput"))]
pub(crate) enum Typed {
    /// A key in Neovim notation.
    Key(String),
    /// An event of the mouse, in cells of the screen, or a paste.
    Event(EventInput),
}

/// An event that `input_keys` types, as the terminal sends it: an event
/// of the mouse, text pasted (`kind` "paste"), the focus of the desktop
/// that the terminal lost or got (`kind` "focus_lost" or "focus_gained"),
/// or a new size of the terminal (`kind` "resize", with `width` and
/// `height`).
#[derive(Debug, Deserialize, JsonSchema)]
pub(crate) struct EventInput {
    /// "down", "up", "drag", "move", "scroll_up", "scroll_down",
    /// "scroll_left", "scroll_right", "paste", "focus_lost", "focus_gained"
    /// or "resize".
    #[schemars(with = "String")]
    pub kind: EventKind,
    /// "left", "middle" or "right", or "" for a move or a scroll.
    #[serde(default)]
    pub button: String,
    /// The column of the cell.
    #[serde(default)]
    pub x: u16,
    /// The line of the cell.
    #[serde(default)]
    pub y: u16,
    /// The modifiers held: "C", "A" and "S", in that order.
    #[serde(default)]
    pub mods: String,
    /// The text of a paste.
    #[serde(default)]
    pub text: String,
    /// The new width of the terminal of a resize, in cells.
    #[serde(default)]
    pub width: u16,
    /// The new height of the terminal of a resize, in cells.
    #[serde(default)]
    pub height: u16,
}

/// The kind of an [`EventInput`]: a paste, a change of the focus, a
/// resize, or else the kind of an event of the mouse.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum EventKind {
    Paste,
    FocusLost,
    FocusGained,
    Resize,
    #[serde(untagged)]
    Mouse(crate::kernel::MouseKind),
}

impl From<Typed> for InputEvent {
    fn from(typed: Typed) -> Self {
        match typed {
            Typed::Key(key) => InputEvent::Key(key),
            Typed::Event(EventInput { kind, text, button, x, y, mods, width, height }) => match kind {
                EventKind::Paste => InputEvent::Paste(text),
                EventKind::FocusLost => InputEvent::Focus(false),
                EventKind::FocusGained => InputEvent::Focus(true),
                EventKind::Resize => InputEvent::Resize(width, height),
                EventKind::Mouse(kind) => InputEvent::Mouse { kind, button, x, y, mods, pixel: None },
            },
        }
    }
}

/// The one table of the entry points of `paw._kernel`: for each, its
/// variant of [`Entry`], its name in Lua (the field of [`KernelCalls`] that
/// counts it), its kind for the admission of a call ([`Kind`]), the name
/// of the callback that the time limit and its messages give, and what a
/// call of it is.
macro_rules! entries {
    ($($variant:ident $name:ident $kind:ident $label:literal $doc:literal;)*) => {
        /// An entry point that the Lua runtime registers in `paw._kernel`.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub(crate) enum Entry {
            $($variant,)*
        }

        impl Entry {
            /// Each entry point, in the order of the table.
            pub(crate) const ALL: &[Entry] = &[$(Self::$variant,)*];

            /// The name of the entry point in `paw._kernel`.
            pub(crate) const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => stringify!($name),)*
                }
            }

            /// What the entry point is for the cap of the Lua heap.
            pub(crate) const fn kind(self) -> Kind {
                match self {
                    $(Self::$variant => Kind::$kind,)*
                }
            }

            /// The callback as the messages of the time limit name it.
            const fn label(self) -> &'static str {
                match self {
                    $(Self::$variant => $label,)*
                }
            }

            /// True when a call can leave work for the part in Lua of
            /// the end of a turn (`crate::kernel::TurnEnd`). The end of a
            /// turn itself, a change of the seat and the calls that draw a
            /// frame leave none.
            const fn leaves_turn_work(self) -> bool {
                !matches!(self, Self::CloseTurn | Self::Seat | Self::Render | Self::RenderLive | Self::Moved | Self::RenderView | Self::Surface | Self::Animate | Self::Status)
            }
        }

        /// How many times the kernel called each entry point of
        /// `paw._kernel`, how many calls the cap of the Lua heap refused,
        /// and how many change events it gave to Lua.
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, schemars::JsonSchema)]
        pub(crate) struct KernelCalls {
            $(#[doc = $doc] pub $name: u64,)*
            /// The calls that the cap of the Lua heap did not let start: no
            /// Lua ran for them.
            pub refused: u64,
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
            /// The reads of a row map, built or kept: each checks the
            /// stamp of the map against the project.
            pub rows_read: u64,
            /// The styles of highlight groups that the kernel made from
            /// the groups: a group read again with no change between
            /// takes the style made before.
            pub styles_made: u64,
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
                    refused: self.refused.saturating_sub(before.refused),
                    events: self.events.saturating_sub(before.events),
                    cursor_reads: self.cursor_reads.saturating_sub(before.cursor_reads),
                    scroll_reads: self.scroll_reads.saturating_sub(before.scroll_reads),
                    zoom_reads: self.zoom_reads.saturating_sub(before.zoom_reads),
                    rows_built: self.rows_built.saturating_sub(before.rows_built),
                    rows_read: self.rows_read.saturating_sub(before.rows_read),
                    styles_made: self.styles_made.saturating_sub(before.styles_made),
                }
            }
        }
    };
}

entries! {
    Startup startup Free "the start of the runtime" "The start of the runtime, after it loaded.";
    Exit exit Free "the end of the program" "The end of the program.";
    Seat seat Free "a change of the seat" "A change of the seat whose turn it is.";
    SeatOpen seat_open Free "a new seat" "A terminal or a connection that gets a seat.";
    SeatClose seat_close Guarded "leaving a seat" "A terminal or a connection that leaves its seat.";
    Key key Input "a key" "A key that a terminal sent.";
    CmdlineKey cmdline_key Reserved "a key of the command line" "A key of a seat whose keys go to the command line, or `:`, while the Lua heap is over its cap.";
    Operator operator Input "the operator" "An operator of Lua, or one that the kernel cannot run, on the region that the kernel found.";
    Replay replay Input "the keys of a macro" "The keys of a macro or of `.` from the first one that the kernel cannot take.";
    CmdlineChanged cmdline_changed Input "a prompt" "A key that the kernel read in a prompt changed its text, and Lua hears the change: it finds the completions or shows what the line acts on.";
    CmdlineEnter cmdline_enter Input "running a prompt" "Enter in a prompt whose keys the kernel reads: the prompt runs its text.";
    PickMoved pick_moved Guarded "the picker" "The selection of a picker that hears its moves went to another line, on a key that the kernel read.";
    Paste paste Input "pasting" "Text pasted into a terminal.";
    CmdlinePaste cmdline_paste Reserved "pasting into the command line" "Text pasted into the command line while the Lua heap is over its cap.";
    Mouse mouse Input "the mouse" "A click, a drag or a scroll of the mouse.";
    BoxPress box_press Input "a box of a surface" "A press on a box of a surface that the kernel took, or a move of a drag after it: the window gets the keyboard, and the view hears the box.";
    Resize resize Free "a new size of the screen" "A new size of a terminal.";
    Focus focus Free "the focus of the desktop" "A terminal that got or lost the focus of the desktop.";
    Timer timer Guarded "a timer" "A timer of Lua that fired.";
    CloseTurn close_turn Guarded "the end of a turn" "The end of a turn: the events, the hooks, the scenes, and the keys of each seat in which Lua ran.";
    ModifierJobs modifier_jobs Free "the modifiers of extensions" "The modifiers of extensions that a turn ran.";
    Render render Guarded "drawing the screen" "A whole frame of the screen.";
    RenderLive render_live Guarded "drawing what moves" "A frame of only the live parts of the screen.";
    Moved moved Guarded "drawing a move of the cursor" "A frame of a move of the cursor alone: the window with the keyboard draws what shows the cursor again. True when it did, false for a whole frame.";
    RenderView render_view Guarded "drawing a view" "One view drawn by itself: a window of the screen that changed, or a window of a graphical frontend.";
    Animate animate Guarded "the animation of a view" "A frame of the animation of a view over a window of its surface.";
    Surface surface Guarded "the surface of a view" "The maker of a view that shows a surface, for a window that needs a new one.";
    Status status Guarded "the status line" "The segments of the status row that Lua gives again at an interval, when they are due in a frame.";
    HeapFull heap_full Reserved "the command row of a full Lua heap" "The Lua heap got full: Lua describes the command row, which the kernel draws from then on.";
    Rpc rpc Request "a request" "A request of a connection.";
    RpcClosed rpc_closed Free "a connection that closed" "A connection that closed.";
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
    /// Count a call that the cap of the Lua heap refused.
    fn refused(&self) {
        self.0.borrow_mut().refused += 1;
    }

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

    /// Count a read of a row map.
    pub(crate) fn read_rows(&self) {
        self.0.borrow_mut().rows_read += 1;
    }

    /// The counts now. The table of highlight groups counts the styles
    /// that it made ([`Shared::kernel_calls`]).
    pub(crate) fn get(&self) -> KernelCalls {
        *self.0.borrow()
    }
}

impl Shared {
    /// The counts of the calls into the runtime and of the work of the
    /// kernel so far (`paw.api.kernel_calls`).
    pub(crate) fn kernel_calls(&self) -> KernelCalls {
        KernelCalls { styles_made: self.screen.highlights.borrow().made_count(), ..self.calls.get() }
    }
}

/// The counts and the cap of the Lua heap of `lua`.
fn heap_of(lua: &Lua) -> mlua::Result<std::sync::Arc<crate::lua_heap::LuaHeap>> {
    crate::lua_heap::of(lua).ok_or_else(|| mlua::Error::runtime("this Lua state has no counts"))
}

/// The registry key of the function of `paw.limit` that runs each call
/// of a kind other than [`Kind::Free`] (`paw.api.limit_runner`).
pub(crate) const RUNNER_KEY: &str = "paw.limit.run";

/// The error of a request that the cap of the Lua heap did not let start.
pub(crate) const REFUSED_REQUEST: &str = "the Lua heap is full: the request did not start";

/// Call the entry point `entry` of `paw._kernel`, and count the call. A
/// call that the cap of the Lua heap refuses runs no Lua and gives nil.
pub(crate) fn call_kernel<R: FromLuaMulti>(lua: &Lua, shared: &Shared, entry: Entry, args: impl IntoLuaMulti) -> mlua::Result<R> {
    match try_call_kernel(lua, shared, entry, args)? {
        Some(result) => Ok(result),
        None => R::from_lua_multi(MultiValue::new(), lua),
    }
}

/// Call the entry point `entry` of `paw._kernel` as [`call_kernel`] does.
/// `None` when the cap of the Lua heap refused the call.
pub(crate) fn try_call_kernel<R: FromLuaMulti>(lua: &Lua, shared: &Shared, entry: Entry, args: impl IntoLuaMulti) -> mlua::Result<Option<R>> {
    if !admits(lua, shared, entry)? {
        shared.calls.refused();
        return Ok(None);
    }
    if matches!(entry, Entry::SeatOpen | Entry::SeatClose) {
        shared.seats.entered.set(None);
    }
    invoke(lua, shared, entry, args).map(Some)
}

/// The entry of a key or of a paste (`paste`) of `seat`. While the Lua
/// heap is over its cap, `:` and the input of a seat whose keys go to the
/// command line take the reserved entries.
pub(crate) fn cmdline_entry(lua: &Lua, shared: &Shared, seat: SeatId, key: Option<&str>) -> Entry {
    let over = crate::lua_heap::of(lua).is_some_and(|heap| heap.over_or_release());
    let to_cmdline = over && (key == Some(":") || shared.cmdline_seats.has(seat));
    match (key, to_cmdline) {
        (Some(_), true) => Entry::CmdlineKey,
        (Some(_), false) => Entry::Key,
        (None, true) => Entry::CmdlinePaste,
        (None, false) => Entry::Paste,
    }
}

/// Whether an outermost call of `entry` may run Lua now (the table of
/// [`Entry::kind`] and [`admit`]). A call inside a callback runs: its
/// callback started. The first time the heap is full, Lua describes the
/// command row (`paw._kernel.heap_full`) before the call.
fn admits(lua: &Lua, shared: &Shared, entry: Entry) -> mlua::Result<bool> {
    if shared.watchdog.deadline().is_some() {
        return Ok(true);
    }
    let Some(heap) = crate::lua_heap::of(lua) else { return Ok(true) };
    let verdict = admit(&heap, entry.kind(), || lua.gc_collect())?;
    if verdict.says_full {
        shared.show_again(full_text(heap.cap()), crate::messages::Level::Warn);
    }
    if verdict.first_full {
        invoke::<()>(lua, shared, Entry::HeapFull, ())?;
    }
    Ok(verdict.runs)
}

/// Call the handler of `entry`. A call of a kind other than
/// [`Kind::Free`] goes through `paw.limit` (`RUNNER_KEY`): the time limit,
/// the budget, and the report of an error.
fn invoke<R: FromLuaMulti>(lua: &Lua, shared: &Shared, entry: Entry, args: impl IntoLuaMulti) -> mlua::Result<R> {
    let paw: Table = lua.globals().get("paw")?;
    let kernel: Table = paw.get("_kernel")?;
    let handler = kernel.get::<Function>(entry.name())?;
    *shared.calls.0.borrow_mut().slot(entry) += 1;
    if entry.leaves_turn_work() {
        shared.turn_end.lua_ran_in(shared.view_state.borrow().seat());
    }
    let _scope = shared.watchdog.call_scope();
    let runner = match entry.kind() {
        Kind::Free => None,
        _ => lua.named_registry_value::<Option<Function>>(RUNNER_KEY)?,
    };
    let Some(runner) = runner else { return handler.call(args) };
    let mut values = args.into_lua_multi(lua)?;
    values.push_front(mlua::Value::Function(handler));
    values.push_front(mlua::Value::Boolean(entry.kind() == Kind::Request));
    values.push_front(mlua::Value::String(lua.create_string(entry.label())?));
    runner.call(values)
}

/// An entry point of `paw._kernel` and its kind (`kernel_entries`).
#[derive(Debug, Serialize, JsonSchema)]
pub(crate) struct KernelEntry {
    /// The name of the function in `paw._kernel`.
    name: &'static str,
    /// "input", "reserved", "guarded", "request" or "free".
    kind: &'static str,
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
    fn kernel_calls(_, sh) -> KernelCalls { Ok(sh.kernel_calls()) }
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
    /// Say again that the Lua heap is full: a command that the reserve
    /// does not hold did not start (`paw.limit.refused`).
    fn lua_heap_refused(lua, sh) -> () {
        sh.show_again(full_text(heap_of(lua)?.cap()), crate::messages::Level::Warn);
        Ok(())
    }
    /// The full cycles of the collector that the kernel ran before the
    /// starts of callbacks while the Lua heap was over its cap
    /// (`paw.limit.cycles`).
    fn lua_heap_cycles(lua, _) -> u64 { Ok(heap_of(lua)?.cycles()) }
    /// The entry points of `paw._kernel`, each with its kind for the cap of
    /// the Lua heap: "input", "reserved", "guarded", "request" or "free".
    fn kernel_entries(_, _) -> Vec<KernelEntry> {
        Ok(Entry::ALL.iter().map(|entry| KernelEntry { name: entry.name(), kind: entry.kind().name() }).collect())
    }
    /// Whether the keys of the seat go to a prompt of the command line.
    /// While the Lua heap is over its cap, the kernel gives them, and `:`,
    /// to `paw._kernel.cmdline_key`, which the reserve of the heap runs.
    fn keys_to_cmdline(_, sh, on: bool) -> () {
        sh.cmdline_seats.set(sh.view_state.borrow().seat(), on);
        Ok(())
    }
    /// Tell whether the module `name` of the runtime sends the screen to a
    /// connection (`frontend.watch`, `scene.watch`). While one does, paw
    /// runs the Lua part of the end of each turn that drew the screen
    /// again, so the connection gets the new screen. Only the runtime
    /// calls it; an extension that calls it can stop what a connection is
    /// sent.
    fn turn_on_redraw(_, sh, name: String, on: bool) -> () {
        sh.turn_end.on_redraw(&name, on);
        Ok(())
    }
    /// Tell the size of the Lua heap, in bytes, under `low` or over
    /// `high`, at which `paw.collector` has work at the end of a turn.
    /// Until the first call, paw runs the Lua part of the end of each
    /// turn. Only the runtime calls it (paw/collector.tl); an extension
    /// that calls it can stop the collector.
    fn turn_heap(_, sh, low: u64, high: u64) -> () {
        sh.turn_end.heap_bounds(low, high);
        Ok(())
    }
    /// The seats whose keys go to a prompt of the command line
    /// (`keys_to_cmdline`), in order.
    fn cmdline_seats(_, sh) -> Vec<SeatId> { Ok(sh.cmdline_seats.list()) }
    /// Whether the Lua heap is full and still over its cap: only the
    /// reserve runs, and Lua draws no frame.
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
    /// whole, as the program draws it after the turn before the key. The
    /// calls of that frame are not counted. Then each input goes into the input of the kernel,
    /// one a turn, or with `one_turn` all at once, as inputs that come
    /// together: they share a turn until one of them gives a message. After each turn, the turns that are ready at once run, and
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
        let before = sh.kernel_calls();
        let send = |typed: Typed| {
            let msg = KernelMsg::Input(typed.into());
            sh.inbox.tx.count(&msg);
            sh.inbox.push(msg);
        };
        if one_turn.unwrap_or(false) {
            keys.0.into_iter().for_each(send);
            reactor.turns_of_input().map_err(mlua::Error::runtime)?;
        } else {
            for typed in keys.0 {
                send(typed);
                reactor.turns_of_input().map_err(mlua::Error::runtime)?;
            }
        }
        Ok(sh.kernel_calls().since(before))
    }
    /// Send `keys` to the input of the kernel as the terminal sends them
    /// while a turn runs, for tests: the turn after this one takes them.
    fn input_send(_, sh, keys: Data<Vec<Typed>>) -> () {
        for typed in keys.0 {
            sh.inbox.tx.send(KernelMsg::Input(typed.into())).map_err(|_| mlua::Error::runtime("the input of the kernel is closed"))?;
        }
        Ok(())
    }
    /// Whether the user of the seat typed keys, clicks or a paste that no
    /// turn took yet, while Lua runs for no input: an event handler, a timer
    /// or the end of a turn. Such input came before what Lua shows now, so a
    /// question that Lua asks now waits for it (`paw.ui.input`). False while
    /// the code of a key runs: what a key opens takes the keys after it.
    fn typed_ahead(_, sh) -> bool {
        Ok(sh.inbox.typed_ahead(sh.view_state.borrow().seat()))
    }
    /// Whether the code that runs now is the code of a key, a click, a paste
    /// or a request, so that what it opens takes the keys after it. False in
    /// an event handler, a timer and the end of a turn, also when a key makes
    /// them run.
    fn asked_by_input(_, sh) -> bool { Ok(sh.inbox.asked_by_input()) }
    /// How many frames went out to the terminal of the seat. A window
    /// keeps the number when it opens, for `typed_unseen`.
    fn frames_shown(_, sh) -> u64 { Ok(sh.inbox.frames_shown(sh.view_state.borrow().seat())) }
    /// Whether the user typed the key that runs now before the terminal
    /// showed a window that opened when `frames_shown` gave `opened`. Such a
    /// key does not confirm what the window asks. False for the keys of a
    /// macro, of a mapping and of a script.
    fn typed_unseen(_, sh, opened: u64) -> bool { Ok(sh.inbox.typed_unseen(opened)) }
}
