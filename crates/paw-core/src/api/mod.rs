//! `paw.api`: the flat, plain-data interface between the kernel and Lua.
//!
//! Every function here takes and returns numbers, strings and tables, never
//! live objects. The friendly objects in `require("paw")` are Lua wrappers over these, and the
//! RPC socket exposes the same functions to other processes.

#![expect(clippy::borrow_as_ptr, reason = "debt: pay down")]
#![expect(clippy::allow_attributes, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::float_cmp, reason = "debt: pay down"))]

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::marker::PhantomData;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use mlua::serde::SerializeOptions;
use mlua::{FromLuaMulti, Lua, LuaSerdeExt, MultiValue, Table, Value as LuaValue};
use paw_types::EventKind;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::clock::Clock;
use crate::io::Io;
use crate::model::NoteAttr;
use crate::session::Session;
use crate::watchdog::{self, Watchdog};

pub(crate) struct Env {
    pub config_dir: PathBuf,
    /// Load the Lua runtime from this directory instead of the built-in copy.
    pub runtime_dir: Option<PathBuf>,
    /// Skip the user's configuration and extensions.
    pub clean: bool,
    pub scripted: bool,
    pub terminal: bool,
    pub argv: Vec<String>,
    /// The `paw` program, which runs the tool processes (`paw lang`).
    pub program: Option<PathBuf>,
}

/// Everything the kernel and the Lua API functions both reach into.
pub(crate) struct Shared {
    pub session: RefCell<Session>,
    /// The screen and the terminals that show it.
    pub screen: Screen,
    pub timers: Timers,
    /// Values that outlive a reload of the Lua state.
    pub state: RefCell<HashMap<String, Value>>,
    pub quit: Cell<Option<i32>>,
    pub reload: Cell<bool>,
    pub log: RefCell<VecDeque<String>>,
    /// Helper processes and sockets that extensions opened.
    pub io: RefCell<Io>,
    /// When the kernel started, on the wall: `paw.api.real_ms` measures
    /// from it.
    pub started: Instant,
    /// The schedule clock of the process (`paw --clock`): each turn reads
    /// it and gives its time to the session; the timers and `paw.api.now`
    /// read it.
    pub clock: Clock,
    /// Gives the free pages of the global allocator back to the system
    /// (`KernelOpts::free_pages`).
    pub free_pages: fn(),
    /// What came in for the kernel and is not handled yet.
    pub inbox: Inbox,
    /// A turn runs: a turn that starts now is nested in it (a handler that
    /// waits).
    pub turning: Cell<bool>,
    /// The terminals that show the screen, and what the connections
    /// upload and listen to.
    pub(crate) desk: RefCell<crate::kernel::Desk>,
    /// The connections, and which of them the turn is for.
    pub seats: Seats,
    /// Interrupts Lua that has run past its time limit.
    pub watchdog: Watchdog,
    /// The measurements that run on threads of their own.
    pub measures: crate::measure::Running,
    /// The one wait of the loop, and the doorbell that the workers ring.
    pub(crate) waiter: crate::doorbell::Waiter,
    /// The kinds of news that a turn found with no ring before it, each
    /// told once in the log; and how many times that happened
    /// (`paw.api.pending().missed_wakes`). The suite fails on one.
    pub(crate) missed: Cell<crate::doorbell::Woken>,
    pub(crate) missed_wakes: Cell<u64>,
    /// The kinds of news that the last turn found after a safety tick with
    /// no ring yet. A worker sets its flag and then rings, so the ring can
    /// still be on its way. The next turn counts them as missed when it
    /// takes no ring of their kind.
    pub(crate) suspected: Cell<crate::doorbell::Woken>,
    /// What the log was last told of the counters of the audio thread.
    pub(crate) audio_watch: RefCell<crate::kernel::AudioWatch>,
    /// The last wait of the loop ended on the safety tick, with no ring:
    /// the next turn counts the news it finds with no ring as missed.
    pub(crate) looked_on_a_tick: Cell<bool>,
    /// The scenes graphical frontends are sent (`crate::scene`).
    pub scenes: RefCell<crate::scene::Scenes>,
    /// The descriptions of views and the marks of their layers that the
    /// Lua state gave (`paw.view`).
    pub(crate) views: RefCell<crate::views::Views>,
    /// The surfaces of views and of their windows that the Lua state gave
    /// (`paw.surface`).
    pub(crate) surfaces: RefCell<crate::surfaces::Surfaces>,
    /// The cursor and the scroll of the views of each seat (`paw.cursor`).
    pub(crate) view_state: RefCell<crate::view_state::ViewStates>,
    /// The bindings of the keys, and the keys that wait in the kernel (`paw.keymap`).
    pub(crate) keymap: RefCell<crate::keymap::Keymap>,
    /// What Lua last read of the moves of each clip, for
    /// `paw.api.clip_control_changes`.
    pub(crate) control_reads: RefCell<crate::session::controls::reads::Reads>,
    /// The picker of each seat, and the view that has its keys
    /// (`paw.pick`).
    pub(crate) pickers: RefCell<crate::pick::Pickers>,
    /// The names of the commands, for the reading of a command line
    /// (`paw.api.ex_name_put`, `paw.api.ex_name_remove`).
    pub(crate) ex_names: RefCell<crate::ex::Names>,
    /// The last folder that path completion read (`paw.api.path_candidates`).
    pub(crate) path_listing: RefCell<crate::path_complete::PathListing>,
    /// The prompt of the command line of each seat (`paw.ui.input`).
    pub(crate) prompts: RefCell<crate::cmdline::Prompts>,
    /// The text of each text buffer and the cursor of each window on one
    /// (`paw.api.textbuf_*`).
    pub(crate) texts: RefCell<crate::textbuf::Texts>,
    /// How many times the kernel called each entry point of `paw._kernel`.
    pub(crate) calls: calls::CallCounts,
    /// The row map of each window of the arrange view of each seat.
    pub(crate) rows: RefCell<crate::rows::RowMaps>,
    /// The seats whose keys go to a prompt of the command line, for the
    /// admission of a call while the Lua heap is over its cap.
    pub(crate) cmdline_seats: crate::admission::CmdlineSeats,
    /// The messages of the program, and the one on the command row.
    pub(crate) messages: RefCell<crate::messages::Messages>,
    /// When the end of a turn calls its part in Lua.
    pub(crate) turn_end: crate::kernel::TurnEnd,
    /// The state of the frontend that each connection that watches it has.
    pub(crate) frontend: RefCell<crate::frontend_state::FrontendState>,
    pub env: Env,
}

/// The connections on the control socket, and which of them the turn is
/// for.
pub(crate) struct Seats {
    /// The connections on the control socket, for pushing events to them.
    pub clients: crate::rpc::Clients,
    /// The connection whose terminal the input being handled came from, or
    /// whose call is being answered, or 0 for the program's own.
    pub input_from: Cell<u64>,
    /// The connections whose terminals asked to leave, for the kernel to
    /// let go after this turn.
    pub detach: RefCell<Vec<u64>>,
    /// The connection whose seat Lua entered last (`paw._kernel.seat`),
    /// while Lua is still in that seat: an entry of the same seat again
    /// changes nothing in Lua, and the kernel does not call it. None after
    /// Lua changes its seat itself (`paw.api.ui_seat`), after a seat opens
    /// or closes, and when a new Lua state starts.
    pub entered: Cell<Option<u64>>,
}

impl Seats {
    pub(crate) fn new(clients: crate::rpc::Clients) -> Self {
        Self { clients, input_from: Cell::new(0), detach: RefCell::default(), entered: Cell::new(None) }
    }
}

/// What came in for the kernel and is not handled yet.
pub(crate) struct Inbox {
    /// The kernel's messages: input, requests, MIDI and helper output.
    pub rx: std::sync::mpsc::Receiver<crate::kernel::KernelMsg>,
    /// Messages taken from `rx` and not handled yet, in the order they
    /// came: the one wait of the loop puts the message that woke it here,
    /// and a nested turn leaves the input and the requests here for the
    /// turn around it.
    pub waiting: RefCell<VecDeque<crate::kernel::KernelMsg>>,
}

impl Inbox {
    pub(crate) fn new(rx: std::sync::mpsc::Receiver<crate::kernel::KernelMsg>) -> Self {
        Self { rx, waiting: RefCell::default() }
    }

    /// Take what came on the channel into `waiting`, in its order.
    pub(crate) fn take(&self) {
        self.waiting.borrow_mut().extend(self.rx.try_iter());
    }

    /// How many MIDI messages wait to be made into `midi.in` events.
    pub(crate) fn midi_waiting(&self) -> usize {
        self.take();
        self.waiting.borrow().iter().filter(|msg| matches!(msg, crate::kernel::KernelMsg::Midi(..))).count()
    }
}

impl Shared {
    /// Make `midi.in` events of the MIDI that waits, in its order, and
    /// leave the other messages waiting: a nested turn hears MIDI, and
    /// leaves the input and the requests for the turn around it.
    pub(crate) fn hear_midi(&self) {
        let midi: Vec<(u32, EventKind)> = {
            let mut waiting = self.inbox.waiting.borrow_mut();
            let mut midi = Vec::new();
            waiting.retain(|msg| match msg {
                crate::kernel::KernelMsg::Midi(port, kind) => {
                    midi.push((*port, *kind));
                    false
                }
                _ => true,
            });
            midi
        };
        for (port, kind) in midi {
            self.session.borrow_mut().midi_event(port, kind);
        }
    }

    /// Make `proc.output` events of what helper processes have written.
    pub(crate) fn hear_output(&self) {
        let arrived = self.io.borrow_mut().arrived();
        let mut session = self.session.borrow_mut();
        for id in arrived {
            session.doc.emit(crate::events::KernelEvent::ProcOutput(crate::events::ProcOutput { id }));
        }
    }

    /// Keep `line` in the ring of `paw.api.log_get`, and give it to the log
    /// at `level` with the target `kernel`.
    pub(crate) fn log(&self, level: tracing::Level, line: String) {
        match level {
            tracing::Level::ERROR => tracing::error!(target: "kernel", "{line}"),
            tracing::Level::WARN => tracing::warn!(target: "kernel", "{line}"),
            tracing::Level::INFO => tracing::info!(target: "kernel", "{line}"),
            _ => {
                tracing::debug!(target: "kernel", "{line}");
                return;
            }
        }
        self.keep(line);
    }

    /// Keep `line` in the ring of `paw.api.log_get`, the last 1000 lines.
    pub(crate) fn keep(&self, line: String) {
        let mut log = self.log.borrow_mut();
        if log.len() >= 1000 {
            log.pop_front();
        }
        log.push_back(line);
    }
}

pub(crate) trait LuaResult<T> {
    /// Turn an error into a Lua error with the full chain of causes.
    fn lua(self) -> mlua::Result<T>;
}

impl<T> LuaResult<T> for anyhow::Result<T> {
    fn lua(self) -> mlua::Result<T> {
        self.map_err(|err| mlua::Error::runtime(format!("{err:#}")))
    }
}

pub(crate) fn to_lua<T: serde::Serialize>(lua: &Lua, value: &T) -> mlua::Result<LuaValue> {
    lua.to_value_with(value, lua_options())
}

/// How a value goes to Lua: JSON null becomes nil, so that `if part.output
/// then` reads naturally.
fn lua_options() -> SerializeOptions {
    SerializeOptions::new()
        .serialize_none_to_null(false)
        .serialize_unit_to_null(false)
}

/// One field of a view, by its key, as [`to_lua`] gives it: `write` is the
/// view's `field` method.
fn field_to_lua<'lua>(
    lua: &'lua Lua,
    write: impl FnOnce(mlua::serde::Serializer<'lua>) -> mlua::Result<LuaValue>,
) -> mlua::Result<LuaValue> {
    write(mlua::serde::Serializer::new_with_options(lua, lua_options()))
}

/// A text argument copied from the Lua stack into a buffer on the Rust
/// stack. `LuaString::to_str` and `as_bytes` allocate a shared counter for
/// each call: the screen API takes its text this way instead, with no
/// allocation for a text of up to `INLINE` bytes.
pub(crate) struct LuaText(smallvec::SmallVec<[u8; LuaText::INLINE]>);

impl LuaText {
    const INLINE: usize = 256;

    /// The text, an error when it is not UTF-8.
    pub(crate) fn to_str(&self) -> mlua::Result<&str> {
        std::str::from_utf8(&self.0).map_err(|e| mlua::Error::FromLuaConversionError {
            from: "string",
            to: "string".into(),
            message: Some(e.to_string()),
        })
    }
}

impl mlua::FromLua for LuaText {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        // A number is text too, as for `LuaString`.
        let text = mlua::LuaString::from_lua(value, lua)?;
        Ok(Self(smallvec::SmallVec::from_slice(&text.as_bytes())))
    }

    unsafe fn from_stack(idx: std::ffi::c_int, lua: &mlua::state::RawLua) -> mlua::Result<Self> {
        use mlua::ffi;
        let state = lua.state();
        // SAFETY: `idx` is a valid index of the stack of `state`, which mlua
        // gives. `lua_tolstring` turns a number there into its text, as Lua
        // does for a string argument. The bytes of a Lua string stay valid
        // while it is on the stack, and they are copied before this returns.
        unsafe {
            let kind = ffi::lua_type(state, idx);
            if kind != ffi::LUA_TSTRING && kind != ffi::LUA_TNUMBER {
                return Err(mlua::Error::FromLuaConversionError {
                    from: if kind == ffi::LUA_TNIL { "nil" } else { "a value that is not text" },
                    to: "string".into(),
                    message: None,
                });
            }
            let mut size = 0;
            let data = ffi::lua_tolstring(state, idx, &mut size);
            let bytes = std::slice::from_raw_parts(data.cast::<u8>(), size);
            Ok(Self(smallvec::SmallVec::from_slice(bytes)))
        }
    }
}

/// An integer as a Lua value: a Lua integer where it fits, else a number.
/// LuaJIT's integers have 64 bits; the PUC Lua of a BrowserPod pod has
/// 32 (`ptrdiff_t` in WebAssembly).
pub(crate) fn lua_integer(n: i64) -> LuaValue {
    mlua::Integer::try_from(n).map_or(LuaValue::Number(n as f64), LuaValue::Integer)
}

/// A Lua integer with 64 bits, on every Lua (see [`lua_integer`]).
#[allow(clippy::useless_conversion, reason = "mlua::Integer is i64 with LuaJIT, i32 in a pod")]
pub(crate) fn wide_integer(n: mlua::Integer) -> i64 {
    i64::from(n)
}

pub(crate) fn from_lua<T: DeserializeOwned>(lua: &Lua, value: LuaValue) -> mlua::Result<T> {
    lua.from_value(value)
}

/// The attribute of a live note from Lua: a table of `type` and `data`;
/// nil, false or type 0 for none.
pub(crate) struct LiveAttr(pub Option<NoteAttr>);

impl LiveAttr {
    /// The attribute for the engine: `Attr::NONE` for none.
    pub(crate) fn engine(self) -> paw_types::Attr {
        self.0.map_or(paw_types::Attr::NONE, Into::into)
    }
}

impl mlua::FromLua for LiveAttr {
    fn from_lua(value: LuaValue, lua: &Lua) -> mlua::Result<Self> {
        #[derive(Deserialize)]
        struct Given(#[serde(deserialize_with = "crate::model::de_attr")] Option<NoteAttr>);
        if value.is_nil() {
            return Ok(Self(None));
        }
        Ok(Self(from_lua::<Given>(lua, value)?.0))
    }
}

impl schemars::JsonSchema for LiveAttr {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "LiveAttr".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        generator.subschema_for::<Option<NoteAttr>>()
    }

    fn inline_schema() -> bool {
        true
    }
}

/// What a setter (`part_set`, `clip_set` ...) is given: one `key` and its
/// `value`, or a table of changes by key (a patch), in the order of their
/// names. A patch cannot clear a field: a table has no entry for nil.
fn changes(lua: &Lua, key: LuaValue, value: LuaValue) -> mlua::Result<Vec<(String, LuaValue)>> {
    match key {
        LuaValue::Table(patch) => {
            let mut out = patch.pairs::<String, LuaValue>().collect::<mlua::Result<Vec<_>>>()?;
            out.sort_by(|a, b| a.0.cmp(&b.0));
            Ok(out)
        }
        key => Ok(vec![(from_lua::<String>(lua, key)?, value)]),
    }
}

/// What a typed setter (`clip_set`, `part_set` ...) is given, as its patch
/// `T`: a table of the changes by key, or one `key` and its `value`. Only
/// the key form can give nil, which a field of `T` reads as `null`
/// (`Patch::Clear`). An unknown key gives `T::NO_FIELD` with the key and
/// the keys that `T` has. A value of the wrong type gives an error that
/// names its key.
fn patch<T: crate::session::Settable>(lua: &Lua, key: LuaValue, value: LuaValue) -> mlua::Result<T> {
    let table = match key {
        LuaValue::Table(table) => table,
        key => {
            let table = lua.create_table_with_capacity(0, 1)?;
            let value = if value.is_nil() { lua.null() } else { value };
            table.raw_set(key, value)?;
            table
        }
    };
    from_lua(lua, LuaValue::Table(table.clone())).map_err(|error| {
        // serde names an unknown key but not the key of a bad value: find
        // the key whose value alone fails.
        let bad = table.pairs::<LuaValue, LuaValue>().flatten().find_map(|(key, value)| {
            let one = lua.create_table_from([(key.clone(), value)]).ok()?;
            from_lua::<T>(lua, LuaValue::Table(one)).err().map(|error| (key, error))
        });
        let message = match bad {
            Some((LuaValue::String(key), error)) => {
                let error = cause(&error);
                // serde's "unknown field `x`, expected one of ..." names
                // the key and the keys of the patch, when `x` is the key
                // itself. An unknown field of a table in the value is a
                // bad value of the key.
                let key = key.display().to_string();
                match error.strip_prefix("unknown field ") {
                    Some(known) if known.starts_with(&format!("`{key}`")) => format!("{} {known}", T::NO_FIELD),
                    _ => format!("bad value for `{key}`: {error}"),
                }
            }
            _ => cause(&error),
        };
        mlua::Error::runtime(message)
    })
}

/// The message of a conversion error, without mlua's prefix.
fn cause(error: &mlua::Error) -> String {
    match error {
        mlua::Error::DeserializeError(message) => message.clone(),
        other => other.to_string(),
    }
}

/// Read an options table, where leaving the table out means all defaults.
fn options<T: DeserializeOwned + Default>(lua: &Lua, value: LuaValue) -> mlua::Result<T> {
    if value.is_nil() {
        Ok(T::default())
    } else {
        from_lua(lua, value)
    }
}

/// A cell coordinate or size from Lua. NaN is 0, and the value is at most a
/// quarter of `i32::MAX` either way, so that a sum of two never overflows.
/// A cell that far away is off every screen anyway.
fn cell(v: f64) -> i32 {
    const FAR: f64 = (i32::MAX / 4) as f64;
    v.floor().clamp(-FAR, FAR) as i32
}

/// A time in milliseconds from Lua as a `Duration`. A negative time or NaN
/// is none, and a time is at most a century, so that `Instant::now()` plus
/// it does not overflow.
///
/// It counts in whole nanoseconds, rounded: a whole number of milliseconds
/// gives exactly that many, so a wait of 300 ms on the manual clock lands on
/// a whole millisecond, and `as_ms` gives 300 back.
pub(crate) fn millis(ms: f64) -> Duration {
    const CENTURY_MS: f64 = 100.0 * 365.25 * 24.0 * 3600.0 * 1000.0;
    if ms.is_nan() || ms <= 0.0 {
        return Duration::ZERO;
    }
    // At most a century of nanoseconds is far below u64::MAX.
    Duration::from_nanos((ms.min(CENTURY_MS) * 1e6).round() as u64)
}

/// A `Duration` in milliseconds for Lua. The nanoseconds are divided once,
/// so a whole number of milliseconds is exact: a check such as
/// `now - last >= 50` holds at 50 ms, whatever the time since the start.
/// (`as_secs_f64() * 1000.0` rounds twice and gives 32500.999999999996 for
/// 32501 ms.)
pub(crate) fn as_ms(d: Duration) -> f64 {
    d.as_nanos() as f64 / 1e6
}

// --- The guard of each function -----------------------------------------------
//
// Each function of `paw.api` is made with `guarded!`. Then a wrong argument
// gives an error that names the function ("bad argument #1 to
// `paw.api.clip_get`"), and a panic in the function gives a Lua error and
// not the end of the program. tests/api_boundary.lua checks both for each
// function.

/// The name of a function of `paw.api`, as its errors give it. `guarded!`
/// makes one type for each function, so that the conversion of the
/// arguments knows the name and stays on the fast path of mlua.
pub(crate) trait Named {
    const NAME: &'static str;
    /// [`Named::NAME`] at a fixed place, for the stall report of the
    /// watchdog ([`watchdog::kernel_call`]).
    const PLACE: &'static &'static str;
}

/// The arguments of the function `N`: a conversion that fails names it.
pub(crate) struct Args<N, A>(A, PhantomData<N>);

impl<N: Named, A: FromLuaMulti> FromLuaMulti for Args<N, A> {
    fn from_lua_multi(values: MultiValue, lua: &Lua) -> mlua::Result<Self> {
        A::from_lua_args(values, 1, Some(N::NAME), lua).map(|args| Self(args, PhantomData))
    }

    fn from_lua_args(values: MultiValue, i: usize, _to: Option<&str>, lua: &Lua) -> mlua::Result<Self> {
        A::from_lua_args(values, i, Some(N::NAME), lua).map(|args| Self(args, PhantomData))
    }

    unsafe fn from_stack_args(
        nargs: std::ffi::c_int,
        i: usize,
        _to: Option<&str>,
        lua: &mlua::state::RawLua,
    ) -> mlua::Result<Self> {
        // SAFETY: the caller keeps the contract of `from_stack_args` (the
        // `nargs` values are on the stack of `lua`), and this passes it on
        // unchanged.
        unsafe { A::from_stack_args(nargs, i, Some(N::NAME), lua) }.map(|args| Self(args, PhantomData))
    }
}

thread_local! {
    /// How many functions of `paw.api` run now on this thread, one inside
    /// another. The panic hooks of the program read it (`in_call`).
    static CALLS: Cell<u32> = const { Cell::new(0) };
    /// Set by `end_program`: the guards let its panic go on.
    static ENDING: Cell<bool> = const { Cell::new(false) };
    /// Set by `lua_code`: the guard of the function that called it lets its
    /// panic go on, once.
    static PASSING: Cell<bool> = const { Cell::new(false) };
}

/// True while a function of `paw.api` runs on this thread. A panic there
/// becomes a Lua error and the program goes on, so a panic hook must not
/// restore the terminal or write a safety copy.
pub fn in_call() -> bool {
    CALLS.get() > 0
}

/// One count of `CALLS`, for as long as a function of `paw.api` runs, also
/// when it panics.
struct Call;

impl Call {
    fn enter() -> Self {
        CALLS.set(CALLS.get() + 1);
        Self
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        CALLS.set(CALLS.get().saturating_sub(1));
    }
}

/// The count of `CALLS` put aside while Lua code that a function of
/// `paw.api` calls runs, and put back at each exit.
struct Outside(u32);

impl Outside {
    fn enter() -> Self {
        Self(CALLS.replace(0))
    }
}

impl Drop for Outside {
    fn drop(&mut self) {
        CALLS.set(self.0);
    }
}

/// Run Lua code that a function of `paw.api` calls (`events_deliver`): a
/// bug in it is not one of that function. Its panic reaches the panic
/// hooks as one outside `paw.api` (paw writes a safety copy), and the
/// guard of the function lets it go on.
pub(crate) fn lua_code<R>(f: impl FnOnce() -> R) -> R {
    let outside = Outside::enter();
    let result = std::panic::catch_unwind(AssertUnwindSafe(f));
    drop(outside);
    result.unwrap_or_else(|panic| {
        PASSING.set(true);
        std::panic::resume_unwind(panic)
    })
}

/// Panic as a bug outside `paw.api` does: the guards do not catch it, and
/// the program ends with a safety copy (`paw.api.test_panic`).
fn end_program(why: &str) -> ! {
    ENDING.set(true);
    CALLS.set(0);
    panic!("{why}");
}

/// The error of a function of `paw.api` that panicked.
fn bug(name: &str, panic: &(dyn std::any::Any + Send)) -> mlua::Error {
    let why = panic
        .downcast_ref::<&str>()
        .copied()
        .or_else(|| panic.downcast_ref::<String>().map(String::as_str))
        .unwrap_or("no message");
    mlua::Error::runtime(format!("{name} stopped on a bug in paw: {why}"))
}

/// The body of the function `N` of `paw.api`, with its guard. Use it through
/// `guarded!`, which makes `N`.
pub(crate) fn guard<N, A, R, F>(f: F) -> impl Fn(&Lua, Args<N, A>) -> mlua::Result<R> + 'static
where
    N: Named + 'static,
    A: FromLuaMulti + 'static,
    F: Fn(&Lua, A) -> mlua::Result<R> + 'static,
{
    move |lua, Args(args, _)| {
        let call = Call::enter();
        let place = watchdog::kernel_call(N::PLACE);
        let result = std::panic::catch_unwind(AssertUnwindSafe(|| f(lua, args)));
        drop(place);
        drop(call);
        result.unwrap_or_else(|panic| {
            if ENDING.get() || PASSING.replace(false) {
                std::panic::resume_unwind(panic);
            }
            Err(bug(N::NAME, &*panic))
        })
    }
}

/// `named!(Name, "clip_get")`: the type `Name`, [`Named`] as
/// `paw.api.clip_get`.
macro_rules! named {
    ($type:ident, $name:expr) => {
        struct $type;
        impl $crate::api::Named for $type {
            const NAME: &'static str = concat!("paw.api.", $name);
            const PLACE: &'static &'static str = &concat!("paw.api.", $name);
        }
    };
}
pub(crate) use named;

/// `guarded!("clip_get", |lua, id: Id| ...)`: the function `paw.api.clip_get`
/// with its guard, for `lua.create_function`.
macro_rules! guarded {
    ($name:expr, $f:expr) => {{
        $crate::api::named!(Name, $name);
        $crate::api::guard::<Name, _, _, _>($f)
    }};
}
pub(crate) use guarded;

/// Defines `api.<name>` for each entry, with its guard. Inside a body, `$sh`
/// is the shared state.
macro_rules! define {
    ($lua:ident, $api:ident, $shared:ident; $(fn $name:ident($l:pat_param, $sh:ident, $args:pat_param => $ty:ty) $body:block)*) => {
        $({
            let $sh = $shared.clone();
            $api.set(
                stringify!($name),
                $lua.create_function(guarded!(stringify!($name), move |$l, $args: $ty| $body))?,
            )?;
        })*
    };
}

/// The typed functions of one area of `paw.api`. Each is
///
/// ```text
/// /// What it does, for the reference.
/// fn name(lua, sh, a: A, b: Option<B>) -> R { body }
/// fn name(lua, sh, a: A) -> R = expression;
/// fn name(lua, sh, a: A) -> R = { statements } expression;
/// ```
///
/// `lua` is the Lua state and `sh` the shared state (`_` when the body
/// does not use it). Each argument converts from Lua by its type: a
/// table that serde reads is [`typed::Data`]. The body gives
/// `mlua::Result<R>`, and serde gives `R` to Lua ([`typed::Returns`]; two
/// values are [`typed::Many`]). The form with `=` gives a value that
/// borrows from a temporary of the expression, such as a view of the
/// session: the conversion runs before the temporary goes. Its statements
/// in braces run first, as a flush of the session before a view of it.
///
/// It makes `install`, which defines each function with its guard, and
/// `signatures`, which describes each from its types and its doc comment
/// for tools/apidoc.lua (`paw.api.api_functions`).
macro_rules! functions {
    (@munch [$($done:tt)*]
        $(#[doc = $doc:literal])*
        fn $name:ident($l:pat_param, $sh:pat_param $(, $arg:ident: $aty:ty)* $(,)?) -> $ret:ty = { $($pre:tt)* } $body:expr;
        $($rest:tt)*
    ) => {
        $crate::api::functions!(@munch [$($done)* { $name [$($doc)*] ($l) ($sh) [$($arg: $aty),*] ($ret) [$($pre)*] ($body) }] $($rest)*);
    };
    (@munch [$($done:tt)*]
        $(#[doc = $doc:literal])*
        fn $name:ident($l:pat_param, $sh:pat_param $(, $arg:ident: $aty:ty)* $(,)?) -> $ret:ty = $body:expr;
        $($rest:tt)*
    ) => {
        $crate::api::functions!(@munch [$($done)* { $name [$($doc)*] ($l) ($sh) [$($arg: $aty),*] ($ret) [] ($body) }] $($rest)*);
    };
    (@munch [$($done:tt)*]
        $(#[doc = $doc:literal])*
        fn $name:ident($l:pat_param, $sh:pat_param $(, $arg:ident: $aty:ty)* $(,)?) -> $ret:ty $body:block
        $($rest:tt)*
    ) => {
        $crate::api::functions!(@munch [$($done)* { $name [$($doc)*] ($l) ($sh) [$($arg: $aty),*] ($ret) [] ($body) }] $($rest)*);
    };
    (@munch [$({ $name:ident [$($doc:literal)*] ($l:pat_param) ($sh:pat_param) [$($arg:ident: $aty:ty),*] ($ret:ty) [$($pre:tt)*] $body:tt })*]) => {
        pub(super) fn install(
            lua: &mlua::Lua,
            api: &mlua::Table,
            shared: &std::rc::Rc<$crate::api::Shared>,
        ) -> mlua::Result<()> {
            $({
                let $sh = shared.clone();
                api.set(
                    stringify!($name),
                    lua.create_function($crate::api::guarded!(
                        stringify!($name),
                        move |__lua: &mlua::Lua, ($($arg,)*): ($($aty,)*)| {
                            let $l = __lua;
                            $($pre)*
                            $crate::api::typed::give::<$ret>(__lua, $body)
                        }
                    ))?,
                )?;
            })*
            Ok(())
        }

        pub(super) fn signatures(generator: &mut schemars::SchemaGenerator) -> Vec<$crate::api::typed::Signature> {
            vec![$($crate::api::typed::Signature {
                name: stringify!($name),
                doc: $crate::api::typed::Signature::doc(&[$($doc),*]),
                params: vec![$($crate::api::typed::Param {
                    name: stringify!($arg),
                    rust: stringify!($aty),
                    schema: generator.subschema_for::<$aty>(),
                }),*],
                returns: <$ret as $crate::api::typed::Returns>::schemas(generator),
            }),*]
        }
    };
    (@munch [$($done:tt)*] $($bad:tt)*) => {
        compile_error!(concat!("functions!: not a typed function of paw.api: ", stringify!($($bad)*)));
    };
    ($($entries:tt)*) => {
        $crate::api::functions!(@munch [] $($entries)*);
    };
}
pub(crate) use functions;

/// The typed functions of `paw.api` (`functions!`), as tools/apidoc.lua
/// reads them, with each type that they name in `generator`.
pub(crate) fn signatures(generator: &mut schemars::SchemaGenerator) -> Vec<typed::Signature> {
    let areas: &[fn(&mut schemars::SchemaGenerator) -> Vec<typed::Signature>] = &[
        arrange::signatures,
        automation::signatures,
        bakes::signatures,
        bars::signatures,
        calls::signatures,
        clips::signatures,
        cmdline::signatures,
        devices::signatures,
        ex::signatures,
        folds::signatures,
        frame::signatures,
        graph::signatures,
        harmony::signatures,
        jumps::signatures,
        keymap::signatures,
        live::signatures,
        messages::signatures,
        frontend::signatures,
        midi::signatures,
        mixer::signatures,
        painter::signatures,
        parts::signatures,
        pick::signatures,
        project::signatures,
        registers::signatures,
        roll::signatures,
        roll_paint::signatures,
        rows::signatures,
        ruler::signatures,
        scope::signatures,
        text::signatures,
        textbuf::signatures,
        transport::signatures,
        undo::signatures,
        view_state::signatures,
        views::signatures,
        surface::signatures,
        zoom::signatures,
        lang::signatures,
    ];
    areas.iter().flat_map(|area| area(generator)).collect()
}

/// The version of the scripting interface, `paw.api.version`: the minor
/// number goes up with additions, the major with anything taken away or
/// changed, so that an extension can say which it needs (`requires`).
pub(crate) const API_VERSION: &str = "1.0.0";

// One file for each area of the API, each with an `install` that defines
// its functions with `define!`. tools/apidoc.lua and paw-mcp's reference
// read the comments over each `fn` of these files: keep the one-line form.
mod project;
mod graph;
mod parts;
mod devices;
mod clips;
mod harmony;
mod bakes;
mod kind_data;
mod automation;
mod transport;
mod midi;
mod engine;
mod undo;
mod views;
mod surface;
mod pointer;
mod animate;
mod painter;
mod mixer;
mod frame;
mod view_state;
mod pick;
mod cmdline;
mod ex;
mod textbuf;
mod scope;
mod zoom;
mod lang;
mod folds;
mod jumps;
mod keymap;
mod registers;
mod roll;
mod roll_paint;
mod rows;
mod ruler;
mod scroll;
mod arrange;
mod screen;
mod timers;
mod live;
mod processes;
mod formats;
mod calls;
mod bars;
mod messages;
mod frontend;
mod chain;
mod kinds;
mod system;
mod text;
mod typed;

pub(crate) use screen::{ask_move, ask_redraw, ask_redraw_line, render, render_live};
pub(crate) use screen::{draw_view, give_twins};
pub(crate) use rows::row_map as row_map_of;
pub(crate) use timers::{Fire, Timers, due_timers, held_timers_ready, hold_timer, release_held_timers, start_timer};
pub(crate) use keymap::{Operate, Operation, edit, escape_visual, operate, row_at, run_action};
pub(crate) use screen::Screen;
pub(crate) use typed::Signature;
pub(crate) use pointer::{MouseTaken, SurfaceMouseIn, surface_mouse};
pub(crate) use animate::animated;
pub(crate) use surface::tell_cursors as tell_surface_cursors;
pub(crate) use calls::{Entry, REFUSED_REQUEST, call_kernel, cmdline_entry, try_call_kernel};
pub(crate) use bars::{bars_frame, live_frame, move_frame};
pub(crate) use scroll::{ask_scroll, scroll_frame};
pub(crate) use surface::{move_frame as surface_move_frame, run_keyed as surface_key};

/// Build the `paw.api` table and make it available as `require("paw.api")`.
pub(crate) fn install(lua: &Lua, shared: &Rc<Shared>) -> mlua::Result<()> {
    let api = lua.create_table()?;
    api.set("limit_async", watchdog::ASYNC)?;
    api.set("version", API_VERSION)?;

    project::install(lua, &api, shared)?;
    parts::install(lua, &api, shared)?;
    graph::install(lua, &api, shared)?;
    devices::install(lua, &api, shared)?;
    chain::install(lua, &api, shared)?;
    clips::install(lua, &api, shared)?;
    harmony::install(lua, &api, shared)?;
    bakes::install(lua, &api, shared)?;
    automation::install(lua, &api, shared)?;
    transport::install(lua, &api, shared)?;
    live::install(lua, &api, shared)?;
    midi::install(lua, &api, shared)?;
    engine::install(lua, &api, shared)?;
    undo::install(lua, &api, shared)?;
    views::install(lua, &api, shared)?;
    surface::install(lua, &api, shared)?;
    painter::install(lua, &api, shared)?;
    roll_paint::install(lua, &api, shared)?;
    mixer::install(lua, &api, shared)?;
    frame::install(lua, &api, shared)?;
    view_state::install(lua, &api, shared)?;
    pick::install(lua, &api, shared)?;
    cmdline::install(lua, &api, shared)?;
    ex::install(lua, &api, shared)?;
    scope::install(lua, &api, shared)?;
    zoom::install(lua, &api, shared)?;
    lang::install(lua, &api, shared)?;
    folds::install(lua, &api, shared)?;
    jumps::install(lua, &api, shared)?;
    keymap::install(lua, &api, shared)?;
    registers::install(lua, &api, shared)?;
    roll::install(lua, &api, shared)?;
    rows::install(lua, &api, shared)?;
    ruler::install(lua, &api, shared)?;
    arrange::install(lua, &api, shared)?;
    screen::install(lua, &api, shared)?;
    timers::install(lua, &api, shared)?;
    processes::install(lua, &api, shared)?;
    formats::install(lua, &api, shared)?;
    kinds::install(lua, &api, shared)?;
    system::install(lua, &api, shared)?;
    text::install(lua, &api, shared)?;
    textbuf::install(lua, &api, shared)?;
    calls::install(lua, &api, shared)?;
    bars::install(lua, &api, shared)?;
    messages::install(lua, &api, shared)?;
    frontend::install(lua, &api, shared)?;

    crate::measure::install(lua, &api, shared)?;
    crate::tempo_api::install(lua, &api, shared)?;
    crate::luadev_api::install(lua, &api, shared)?;
    let files = {
        let session = shared.session.borrow();
        std::rc::Rc::new(crate::fs_api::Files::new(session.own_writes(), &session.places.dirs))
    };
    crate::fs_api::install(lua, &api, &files)?;
    crate::scene::install(lua, &api, shared)?;

    let loaded: Table = lua.globals().get::<Table>("package")?.get("loaded")?;
    loaded.set("paw.api", api)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_huge_time_or_cell_is_kept_in_range() {
        assert_eq!(millis(1e300), Duration::from_secs(3_155_760_000), "a century");
        assert_eq!(millis(f64::NAN), Duration::ZERO);
        assert_eq!(millis(-5.0), Duration::ZERO);
        assert_eq!(millis(1500.0), Duration::from_millis(1500));
        assert_eq!(cell(1e300), i32::MAX / 4);
        assert_eq!(cell(-1e300), -(i32::MAX / 4));
        assert_eq!(cell(f64::NAN), 0);
        assert_eq!(cell(2.7), 2);
    }

    #[test]
    fn whole_milliseconds_stay_whole_both_ways() {
        // A throttle of 50 ms checks `now - last < 50` at 32451 and 32501 ms:
        // both must be exact, or the second note is not heard.
        for ms in [300u64, 1001, 32_451, 32_501] {
            assert_eq!(millis(ms as f64), Duration::from_millis(ms), "{ms} ms to a duration");
            assert_eq!(as_ms(Duration::from_millis(ms)), ms as f64, "{ms} ms from a duration");
        }
        assert_eq!(as_ms(Duration::from_millis(32_501)) - as_ms(Duration::from_millis(32_451)), 50.0);
    }

    /// A panic in Lua code that a function of `paw.api` calls is outside
    /// `paw.api` for the panic hooks, and goes on past the function's guard.
    #[test]
    fn a_panic_in_lua_code_goes_on_past_the_guard() {
        let lua = Lua::new();
        let seen = Rc::new(Cell::new(None));
        let inside = seen.clone();
        let deliver = lua
            .create_function(guarded!("test_deliver", move |_, ()| {
                lua_code(|| -> mlua::Result<()> {
                    inside.set(Some(in_call()));
                    panic!("a bug in a handler")
                })
            }))
            .unwrap();
        let ended = std::panic::catch_unwind(AssertUnwindSafe(|| deliver.call::<()>(())));
        assert!(ended.is_err(), "the panic goes on");
        assert_eq!(seen.get(), Some(false), "the panic hooks see no function of paw.api");
        assert!(!in_call() && !PASSING.get());
    }
}
