//! The kernel: one thread that owns the session and the Lua state and takes
//! turns handling input, RPC calls and timers.
//!
//! Almost everything a user sees is Lua. The kernel only calls a handful of
//! entry points in `paw._kernel` (`key`, `mouse`, `close_turn`, `render`,
//! `rpc`, …, each an [`api::Entry`], counted) and exposes `paw.api` for Lua
//! to call back into. One turn of its loop
//! is [`reactor::Reactor::turn`].

mod audio_watch;
mod key_count;
pub(crate) use audio_watch::{AudioWatch, COUNTERS as AUDIO_COUNTERS};
pub use key_count::{KeyCount, Keys};
mod reactor;
mod turn_end;
pub(crate) use turn_end::{TurnEnd, Work};
#[cfg(test)]
mod turn_tests;
#[cfg(test)]
mod window_tests;
#[cfg(test)]
mod golden_tests;
#[cfg(all(test, not(feature = "native")))]
mod not_native_tests;

pub(crate) use reactor::{Desk, Reactor};

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{SendError, Sender, channel};
use std::sync::Arc;
use std::time::Instant;

use anyhow::{Context, Result, anyhow};
use paw_engine::backend::BackendOptions;
use paw_engine::Registry;
use include_dir::{Dir, include_dir};
use mlua::{Function, Lua, Table, Value as LuaValue};
use serde_json::Value;

use crate::api::{self, Entry, Env, Inbox, Screen, Seats, Shared, Timers};
use crate::clock::{Agenda, Clock, ScheduleTime};
use crate::doorbell::{Waiter, Woken};
use crate::grid::{Caps, Grid};
use crate::rpc::{ClientId, Clients};
use crate::session::Session;
use crate::startuptime;
use crate::watchdog::Watchdog;

static RUNTIME: Dir = include_dir!("$CARGO_MANIFEST_DIR/../../runtime/lua");

/// The same modules as bytecode (made by build.rs).
mod bytecode {
    include!(concat!(env!("OUT_DIR"), "/bytecode.rs"));
}

/// The text of a file of the runtime built into the program, by its path
/// under `runtime`: `lua/paw/util.tl`, or a declaration of Teal,
/// `types/paw.d.tl`.
pub(crate) fn runtime_file(path: &str) -> Option<&'static str> {
    if let Some(rel) = path.strip_prefix("types/") {
        let i = bytecode::DECLARATIONS.binary_search_by_key(&rel, |(p, _)| p).ok()?;
        return Some(bytecode::DECLARATIONS[i].1);
    }
    RUNTIME.get_file(path.strip_prefix("lua/")?)?.contents_utf8()
}

/// A hash of the Teal declarations and modules built into the program.
pub(crate) fn teal_types() -> &'static str {
    bytecode::TEAL_TYPES
}

/// The kind of an event of the mouse, as the terminal, the window and
/// the remote protocol name it: `down`, `scroll_up`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MouseKind {
    Down,
    Up,
    Drag,
    Move,
    ScrollUp,
    ScrollDown,
    ScrollLeft,
    ScrollRight,
}

impl MouseKind {
    /// The name of the kind, as Lua gets it in `event.kind`.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Down => "down",
            Self::Up => "up",
            Self::Drag => "drag",
            Self::Move => "move",
            Self::ScrollUp => "scroll_up",
            Self::ScrollDown => "scroll_down",
            Self::ScrollLeft => "scroll_left",
            Self::ScrollRight => "scroll_right",
        }
    }
}

#[derive(Clone, Debug)]
pub enum InputEvent {
    /// A key in Neovim notation: `a`, `<C-s>`, `<Space>`, `<S-Tab>`.
    Key(String),
    Mouse {
        kind: MouseKind,
        button: String,
        x: u16,
        y: u16,
        mods: String,
        /// Where the pointer is in pixels, from the screen's corner, when
        /// the terminal says so (mode 1016).
        pixel: Option<(u16, u16)>,
    },
    Resize(u16, u16),
    /// A cell has another size in pixels (the terminal's font changed).
    CellSize(u16, u16),
    Paste(String),
    /// The terminal or the window got the focus of the desktop (true) or
    /// lost it (false): mode 1004, or the window's focus event.
    Focus(bool),
}

pub enum KernelMsg {
    Input(InputEvent),
    /// A message that arrived at a MIDI port, with the
    /// [`port_key`](paw_engine::midi::port_key) of its port.
    Midi(u32, paw_types::EventKind),
    /// A helper process started with pipes wrote something or ended.
    Output,
    Rpc {
        /// The connection the call came over, or 0 for none.
        client: ClientId,
        method: String,
        params: Value,
        reply: crate::rpc::Reply,
    },
    /// A connection closed: whatever it had asked to be sent stops.
    Gone(ClientId),
}

impl KernelMsg {
    /// The seat whose user typed this message: a key, a click or a paste
    /// of the program's terminal (seat 0), or the input of an attached
    /// terminal (`ui.input`). None for other messages.
    pub(crate) fn typed_in(&self) -> Option<crate::view_state::SeatId> {
        match self {
            Self::Input(InputEvent::Key(_) | InputEvent::Mouse { .. } | InputEvent::Paste(_)) => Some(0),
            Self::Rpc { client, method, .. } if method == "ui.input" => Some(*client),
            _ => None,
        }
    }

    /// Whether this message is a key of the program's terminal, which
    /// [`KeyCount`] counts.
    pub(crate) fn is_key(&self) -> bool {
        matches!(self, Self::Input(InputEvent::Key(_)))
    }
}

/// The sending end of the kernel's channel, for other threads: a message
/// sent wakes the loop. Cheap to clone.
#[derive(Clone)]
pub struct KernelSender {
    tx: Sender<KernelMsg>,
    bell: paw_engine::Bell,
    keys: Arc<KeyCount>,
}

impl KernelSender {
    /// Send a message to the kernel and wake its loop. An error gives the
    /// message back when the kernel is gone.
    pub fn send(&self, msg: KernelMsg) -> Result<(), SendError<KernelMsg>> {
        self.count(&msg);
        self.tx.send(msg)?;
        self.bell.ring();
        Ok(())
    }

    /// The keys sent to the kernel and taken by it.
    pub fn keys(&self) -> Arc<KeyCount> {
        Arc::clone(&self.keys)
    }

    pub(crate) fn key_count(&self) -> &KeyCount {
        &self.keys
    }

    /// Count `msg` as sent, when it is a key. A message that does not go
    /// through [`KernelSender::send`] counts here before the kernel takes it.
    pub(crate) fn count(&self, msg: &KernelMsg) {
        if msg.is_key() {
            self.keys.sent();
        }
    }
}

#[cfg(all(test, feature = "native"))]
impl KernelSender {
    /// A sender to no kernel: for a test of a connection that asks the
    /// kernel nothing.
    pub(crate) fn to_nowhere() -> Self {
        Self { tx: channel().0, bell: paw_engine::Bell::none(), keys: Arc::default() }
    }
}

/// Something that shows the grid to a person.
pub trait Frontend {
    fn present(&mut self, grid: &Grid, cursor: Option<(u16, u16)>) -> Result<()>;

    /// Forget what the screen shows: the next [`present`](Self::present)
    /// writes every cell again, over text that another program wrote on
    /// the terminal (`paw.api.ui_repaint`). A frontend that keeps no copy
    /// of the screen has nothing to forget.
    fn repaint(&mut self) {}
}

pub struct KernelOpts {
    pub backend: BackendOptions,
    /// Every kind of device that can be created: the built-in ones and plugins.
    pub registry: Registry,
    pub config_dir: PathBuf,
    pub runtime_dir: Option<PathBuf>,
    /// The user's home folder, which `~/` names in a project's files: the
    /// program reads it once at its start (`HOME`). `None` keeps every path
    /// outside a project absolute.
    pub home: Option<PathBuf>,
    /// The user's base directories (data, state, cache, runtime): the
    /// program resolves them once at its start, and the kernel keeps its
    /// files in them.
    pub dirs: paw_proto::dirs::Dirs,
    pub clean: bool,
    /// Running a script (`-l`), not a session somebody works in.
    pub scripted: bool,
    /// paw draws in the terminal that started it, for a person who works
    /// there: not a script, and not `--headless` (the window, `--keys`).
    pub terminal: bool,
    pub argv: Vec<String>,
    /// The schedule clock of the process (`paw --clock`).
    pub clock: Clock,
    /// Give the free pages of the global allocator back to the system
    /// (`mi_collect` for mimalloc). The kernel calls it when the job
    /// `collector` has shrunk the Lua heap (ADR 0123, point 3).
    pub free_pages: fn(),
    /// The threads of the machine: the program counts them once at its
    /// start ([`Threads::of_the_machine`](crate::Threads::of_the_machine)).
    pub threads: crate::Threads,
    /// The `paw` program, which runs the tool processes (`paw lang`). With
    /// none, a load that needs the Teal compiler fails with a message.
    pub program: Option<PathBuf>,
    /// The folder with the extensions, the examples and the manual that
    /// come with paw: `$PAW_HOME`, the `share/paw` of the package, or the
    /// source tree of the program. `None` when the program found none.
    pub bundle_dir: Option<PathBuf>,
}

pub struct Kernel {
    shared: Rc<Shared>,
    lua: Lua,
}

impl Drop for Kernel {
    fn drop(&mut self) {
        self.shared.watchdog.detach();
        #[cfg(target_os = "linux")]
        crate::jit_profile::release();
    }
}

impl Kernel {
    pub fn new(opts: KernelOpts) -> Result<Self> {
        // The devices chosen on this machine before, unless the command line
        // names others.
        let device_file = crate::audio::file(&opts.dirs);
        let mut backend = opts.backend.clone();
        crate::audio::apply(&mut backend, &crate::audio::load(&device_file));
        let mut session = Session::new(&backend, opts.registry, opts.threads)?;
        session.places.device_file = Some(device_file);
        session.places.home = crate::session::folder::Home::new(opts.home);
        session.set_bakes(Some(crate::bake::Store::user(&opts.dirs)));
        session.sounds.sources.keep_index_in(crate::media::index::LocalIndex::default_file(&opts.dirs));
        session.places.dirs = opts.dirs;
        session.set_now(opts.clock.now());
        let waiter = Waiter::new().context("the wait of the kernel's loop")?;
        let mode = if opts.clock.is_manual() { crate::jobs::Mode::Stepped } else { crate::jobs::Mode::Threads };
        session.set_doorbell(waiter.doorbell().clone(), mode);
        let (tx, rx) = channel();
        let tx = KernelSender { tx, bell: waiter.doorbell().bell(Woken::MESSAGES), keys: Arc::default() };
        let clients = Clients::default();
        // MIDI input goes straight to the engine; scripts hear of it here,
        // also in a turn of a script that waits (`paw.wait`).
        let midi_tx = tx.clone();
        session.set_midi_tap(Box::new(move |port, kind| {
            let _ = midi_tx.send(KernelMsg::Midi(port, kind));
        }));
        #[expect(clippy::disallowed_methods, reason = "paw.api.real_ms and the time limit of Lua measure work from the start")]
        let started = Instant::now();
        let shared = Rc::new(Shared {
            session: RefCell::new(session),
            screen: Screen::default(),
            timers: Timers::default(),
            state: RefCell::new(HashMap::new()),
            quit: Cell::new(None),
            reload: Cell::new(false),
            log: RefCell::new(VecDeque::new()),
            io: RefCell::new(Default::default()),
            started,
            clock: opts.clock,
            free_pages: opts.free_pages,
            inbox: Inbox::new(rx, tx.clone()),
            turning: Cell::new(false),
            nested_turn: Cell::new(false),
            desk: RefCell::new(reactor::Desk::new(clients.clone())),
            seats: Seats::new(clients),
            watchdog: Watchdog::new(),
            measures: crate::measure::Running::default(),
            waiter,
            audio_watch: RefCell::default(),
            scenes: Default::default(),
            views: RefCell::default(),
            surfaces: RefCell::default(),
            view_state: RefCell::default(),
            keymap: RefCell::default(),
            control_reads: RefCell::default(),
            pickers: RefCell::default(),
            ex_names: RefCell::default(),
            path_listing: RefCell::default(),
            prompts: RefCell::default(),
            texts: RefCell::default(),
            calls: Default::default(),
            rows: RefCell::default(),
            cmdline_seats: Default::default(),
            test_mark: RefCell::default(),
            messages: Default::default(),
            turn_end: Default::default(),
            frontend: RefCell::default(),
            env: Env {
                config_dir: opts.config_dir,
                runtime_dir: opts.runtime_dir,
                clean: opts.clean,
                scripted: opts.scripted,
                terminal: opts.terminal,
                argv: opts.argv,
                program: opts.program,
                bundle_dir: opts.bundle_dir,
            },
        });
        // What a helper writes waits with it; the message only wakes the loop.
        let output_tx = tx;
        shared.io.borrow_mut().on_output(Arc::new(move || {
            let _ = output_tx.send(KernelMsg::Output);
        }));
        Ok(Self { shared, lua: Lua::new() })
    }

    /// A handle for other threads to send input and RPC calls to the kernel.
    pub fn sender(&self) -> KernelSender {
        self.shared.inbox.tx.clone()
    }

    /// Show the screen on a frontend of the given size.
    pub fn attach(&mut self, frontend: Box<dyn Frontend>, width: u16, height: u16) {
        self.shared.screen.grid.borrow_mut().resize(width, height);
        self.shared.screen.sizes.borrow_mut().insert(0, (width, height));
        self.shared.screen.attached.set(true);
        self.shared.desk.borrow_mut().frontends.push((0, frontend));
    }

    /// Say what the program's own terminal can show besides cells.
    pub fn set_caps(&mut self, caps: Caps) {
        self.shared.screen.caps.borrow_mut().insert(0, caps);
    }

    /// The connections open on the control socket, to serve them with and
    /// to push events to.
    pub fn clients(&self) -> Clients {
        self.shared.seats.clients.clone()
    }

    /// Start a fresh Lua state and run the runtime, the user's configuration
    /// and their extensions in it. The session is untouched.
    pub fn boot(&mut self) -> Result<()> {
        self.shared.timers.queue.borrow_mut().clear();
        self.shared.timers.held.borrow_mut().clear();
        *self.shared.views.borrow_mut() = crate::views::Views::default();
        *self.shared.surfaces.borrow_mut() = crate::surfaces::Surfaces::default();
        self.shared.view_state.borrow_mut().lua_started();
        self.shared.seats.entered.set(None);
        self.shared.screen.mixer_move.replace(None);
        self.shared.texts.borrow_mut().clear();
        *self.shared.pickers.borrow_mut() = crate::pick::Pickers::default();
        *self.shared.keymap.borrow_mut() = crate::keymap::Keymap::default();
        // Extensions get the whole standard library, including `ffi` and `debug`.
        // SAFETY: the kernel's own Lua, as trusted as a user's extension; it is used only on
        // this thread, and the watchdog is detached from the old state before the new one
        // takes over.
        let lua = unsafe { Lua::unsafe_new() };
        crate::lua_heap::install(&lua).map_err(lua_error)?;
        #[cfg(target_os = "linux")]
        crate::jit_profile::install(&lua).map_err(lua_error)?;
        // In a BrowserPod pod the Lua is PUC Lua 5.2: LuaJIT's globals first.
        #[cfg(target_vendor = "browserpod")]
        lua.load(include_str!("../../../runtime/lua/paw/portable.lua"))
            .set_name("@runtime/lua/paw/portable.lua")
            .exec()
            .map_err(lua_error)?;
        api::install(&lua, &self.shared).map_err(lua_error)?;
        install_loader(&lua, &self.shared.env).map_err(lua_error)?;
        // The Lua 5.3 library that Teal declares and its compiled code calls
        // (`math.type`, `table.unpack`, `utf8`, `bit32`...), before the
        // runtime and the extensions: runtime/lua/paw/compat.tl.
        lua.load("require('paw.compat')")
            .set_name("=compat")
            .exec()
            .map_err(lua_error)?;
        // The old state must not be interrupted once it is gone.
        self.shared.watchdog.detach();
        #[cfg(target_os = "linux")]
        crate::jit_profile::release();
        self.lua = lua;
        self.shared.watchdog.attach(&self.lua).map_err(lua_error)?;
        if startuptime::is_on() {
            startuptime::event("Lua state, paw.api");
            // Each module that `require` loads gets a line of its own.
            self.lua
                .load("require('paw.startuptime').wrap()")
                .set_name("=startuptime")
                .exec()
                .map_err(lua_error)?;
        }
        self.lua
            .load("require('paw')")
            .set_name("=boot")
            .exec()
            .map_err(lua_error)?;
        self.reactor().call::<()>(Entry::Startup, ()).map_err(lua_error)?;
        startuptime::event("startup: views, extensions, configuration");
        // A reload keeps the terminals attached, each in a seat of its own.
        let clients: Vec<ClientId> = self.shared.desk.borrow().frontends.iter().map(|(id, _)| *id).collect();
        for client in clients {
            if client != 0 {
                self.reactor().call::<()>(Entry::SeatOpen, (client, "terminal")).map_err(lua_error)?;
            }
        }
        self.close_turn();
        self.shared.screen.dirty.set(true);
        startuptime::event("runtime ready");
        // Loading the runtime frees many megabytes that the C library keeps
        // for later: give them back to the system.
        #[cfg(target_env = "gnu")]
        // SAFETY: malloc_trim takes an integer and only returns free memory to the system.
        unsafe {
            libc::malloc_trim(0);
        }
        Ok(())
    }

    /// paw's schema of the chain language, as JSON: each kind of device
    /// that the registry has now (with the plugins and the Lua devices of
    /// the extensions), and the kinds of split and modulator.
    pub fn chain_schema(&self) -> String {
        crate::chain_schema::json(&self.shared.session.borrow())
    }

    /// Run a verb of `paw chain` that needs the kernel (`print`, `lint`,
    /// `apply`, ...) for `request`, the JSON that `paw.chain_cli` reads.
    /// Gives the text to print and the exit code.
    pub fn chain_tool(&mut self, request: &str) -> Result<(String, i32)> {
        self.reactor().begin(self.shared.clock.now());
        let result = self
            .lua
            .load("return require('paw.chain_cli').run(...)")
            .set_name("=paw chain")
            .call::<(String, i32)>(request.to_owned());
        self.close_turn();
        result.map_err(lua_error)
    }

    /// Run a Lua file with `...` set to `args`.
    pub fn run_file(&mut self, path: &Path, args: Vec<String>) -> Result<()> {
        let code =
            std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
        self.run_source(&format!("@{}", path.display()), &code, args)
    }

    /// Run the Lua script `code` with `...` set to `args`. `name` is the
    /// chunk name of Lua: `@` and a path for a file, `=` and a name for
    /// a script that is not a file.
    pub fn run_source(&mut self, name: &str, code: &str, args: Vec<String>) -> Result<()> {
        // As Neovim's `-l` and the `lua` program do: `arg[0]` is the
        // script, `arg[1]` on its arguments, besides `...`.
        let set_arg = || -> mlua::Result<()> {
            let arg = self.lua.create_table()?;
            arg.raw_set(0, name.strip_prefix(['@', '=']).unwrap_or(name))?;
            for (i, a) in args.iter().enumerate() {
                arg.raw_set(i + 1, a.as_str())?;
            }
            self.lua.globals().set("arg", arg)
        };
        set_arg().map_err(lua_error)?;
        self.reactor().begin(self.shared.clock.now());
        let result = self
            .lua
            .load(code)
            .set_name(name)
            .call::<()>(mlua::Variadic::from_iter(args));
        self.close_turn();
        result.map_err(lua_error)
    }

    /// The kernel's state and Lua state, for one piece of work.
    fn reactor(&self) -> Reactor<'_> {
        Reactor::of_kernel(&self.shared, &self.lua)
    }

    /// One turn of the loop at `now` ([`Reactor::turn`]): the one turn that
    /// `run`, `paw.api.step` and `paw.api.wait` take.
    pub fn turn(&mut self, now: ScheduleTime) -> Agenda {
        self.reactor().turn(now)
    }

    /// Finish a turn that ran Lua outside the loop (the start, `-e`, a
    /// script): push the edits, deliver the events, close the undo step.
    fn close_turn(&mut self) {
        self.reactor().close_turn();
    }

    /// Take turns until something asks to quit. Returns the exit code.
    pub fn run(&mut self) -> Result<i32> {
        // What the start made (the runtime, the project opened, the
        // expressions run) is shown now, not after the first message or
        // timer, which can be a second away.
        if self.shared.screen.dirty.get() {
            self.reactor().render();
        }
        let shown = if self.shared.desk.borrow().frontends.is_empty() { "ready, no screen" } else { "first frame" };
        self.startup_done(shown);
        let mut agenda = self.reactor().agenda(self.shared.clock.now());
        loop {
            // Sleep until a message, a due time or the tick of the upkeep.
            // A manual clock moves only in a script's wait: here a timer in
            // its future comes back to this loop with nothing due, which
            // costs one turn.
            self.reactor().wait(&agenda, self.shared.clock.now(), None)?;
            agenda = self.turn(self.shared.clock.now());
            if self.shared.reload.replace(false)
                && let Err(err) = self.boot()
            {
                self.shared.log(tracing::Level::ERROR, format!("reload failed: {err:#}"));
            }
            if let Some(code) = self.shared.quit.get() {
                // Scripts get to tidy up: an `exit` event.
                if let Err(err) = self.reactor().call::<()>(Entry::Exit, ()) {
                    self.reactor().report("exit", err);
                }
                return Ok(code);
            }
            self.reactor().frame();
        }
    }

    /// The end of the start that `paw --startuptime` times: its last line,
    /// the file written, and `require` as it was. Nothing when the start
    /// was not timed, or after the first time.
    pub fn startup_done(&mut self, label: &str) {
        let own = self.shared.session.borrow().own_writes();
        match startuptime::finish(label, &own) {
            Ok(false) => {}
            Ok(true) => {
                let unwrap = self.lua.load("require('paw.startuptime').unwrap()").set_name("=startuptime").exec();
                if let Err(err) = unwrap {
                    self.reactor().report("startuptime", err);
                }
            }
            Err(err) => {
                self.shared.log(tracing::Level::WARN, format!("--startuptime: cannot write the file: {err}"));
            }
        }
    }

    /// Run Lua code with `...` set to `args`, as its own turn.
    pub fn eval(&mut self, code: &str, args: &[&str]) -> Result<()> {
        let args = mlua::Variadic::from_iter(args.iter().map(|a| a.to_string()));
        self.reactor().begin(self.shared.clock.now());
        let result = self.lua.load(code).set_name("=eval").call::<()>(args);
        self.close_turn();
        result.map_err(lua_error)
    }

    pub fn exit_code(&self) -> Option<i32> {
        self.shared.quit.get()
    }
}

fn lua_error(err: mlua::Error) -> anyhow::Error {
    anyhow!("{err}")
}

/// Let `require` find the runtime modules built into the binary, and the
/// user's own modules ahead of them.
fn install_loader(lua: &Lua, env: &Env) -> mlua::Result<()> {
    let package: Table = lua.globals().get("package")?;
    let mut paths = Vec::new();
    let mut add = |dir: &Path| {
        paths.push(format!("{}/?.lua", dir.display()));
        paths.push(format!("{}/?/init.lua", dir.display()));
    };
    if !env.clean {
        add(&env.config_dir.join("lua"));
    }
    if let Some(runtime) = &env.runtime_dir {
        add(&runtime.join("lua"));
    }
    paths.push(package.get::<String>("path")?);
    package.set("path", paths.join(";"))?;
    let loaders: Table = package.get("loaders")?;
    loaders.raw_insert(1, lua.create_function(refuse_teal_compiler)?)?;
    // After the path searcher, so files on disk can replace built-in modules.
    loaders.push(embedded_searcher(lua)?)
}

/// The searcher of `require` that refuses the Teal compiler in the Lua state
/// of the kernel: the compiler runs in its tool process (ADR 0125).
fn refuse_teal_compiler(_: &Lua, name: String) -> mlua::Result<LuaValue> {
    if name == "tl" {
        return Err(mlua::Error::runtime(
            "the Teal compiler runs in its tool process (`paw lang`), not in the Lua state of paw",
        ));
    }
    Ok(LuaValue::Nil)
}

/// The searcher of `require` that finds the runtime modules built into the
/// binary: their bytecode, the Lua that the build made of a Teal module, or
/// the source.
pub(crate) fn embedded_searcher(lua: &Lua) -> mlua::Result<Function> {
    // Lua's own `loadstring`, taken before anything can replace it: `mlua`
    // loads no bytecode in its safe mode, and this bytecode is the program's.
    let loadstring: Function = lua.globals().get("loadstring")?;
    lua.create_function(move |lua, name: String| {
        let path = name.replace('.', "/");
        let candidates = [
            format!("{path}.lua"),
            format!("{path}/init.lua"),
            format!("{path}.tl"),
            format!("{path}/init.tl"),
        ];
        for candidate in candidates {
            // The module compiled when the program was built (build.rs): it
            // loads many times quicker than its source is parsed.
            if let Ok(i) = bytecode::BYTECODE.binary_search_by_key(&candidate.as_str(), |(p, _)| p) {
                let code = lua.create_string(bytecode::BYTECODE[i].1)?;
                if let Ok(LuaValue::Function(chunk)) = loadstring.call::<LuaValue>(code) {
                    return Ok(LuaValue::Function(chunk));
                }
            }
            // A Teal module: the Lua the build made of it.
            if candidate.ends_with(".tl") {
                if let Ok(i) = bytecode::TEAL.binary_search_by_key(&candidate.as_str(), |(p, _)| p) {
                    let chunk = lua
                        .load(bytecode::TEAL[i].1)
                        .set_name(format!("@runtime/lua/{candidate}"));
                    return Ok(LuaValue::Function(chunk.into_function()?));
                }
                continue;
            }
            if let Some(file) = RUNTIME.get_file(&candidate) {
                let chunk = lua
                    .load(file.contents())
                    .set_name(format!("@runtime/lua/{candidate}"));
                return Ok(LuaValue::Function(chunk.into_function()?));
            }
        }
        Ok(LuaValue::String(lua.create_string(format!(
            "\n\tno built-in module '{name}'"
        ))?))
    })
}

/// What went wrong in a call on the control socket, as its caller is told
/// it (docs/reference/protocol.md): the message alone, without the way it came
/// through Lua and Rust.
pub(crate) fn told(err: &mlua::Error) -> String {
    let whole = match err {
        mlua::Error::CallbackError { cause, .. } => return told(cause),
        mlua::Error::RuntimeError(message) => message.clone(),
        other => other.to_string(),
    };
    whole.split("\nstack traceback:").next().unwrap_or_default().trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU32, Ordering};

    use super::*;

    /// The calls of [`count_free_pages`].
    static FREE_PAGES: AtomicU32 = AtomicU32::new(0);

    fn count_free_pages() {
        FREE_PAGES.fetch_add(1, Ordering::Relaxed);
    }

    /// The end of the job `collector` gives the free pages of the global
    /// allocator back to the system, once for each job.
    #[test]
    fn the_end_of_the_job_collector_gives_the_free_pages_back() {
        let home = tempfile::tempdir().unwrap();
        let opts = KernelOpts { free_pages: count_free_pages, ..turn_tests::scratch_opts(&home) };
        let mut kernel = Kernel::new(opts).unwrap();
        kernel.boot().unwrap();
        let before = FREE_PAGES.load(Ordering::Relaxed);
        let job = "local collector = require('paw.collector')
            collector.soft_kb, collector.kept_kb = 0, 0
            collector.turn()
            collector.settle()";
        kernel.eval(job, &[]).unwrap();
        assert_eq!(FREE_PAGES.load(Ordering::Relaxed) - before, 1);
    }

    /// What a frame of the old runtime kept of the mixer is of a Lua state
    /// that is gone: a reload drops it.
    #[test]
    fn a_reload_drops_the_move_of_the_mixer_that_the_old_runtime_kept() {
        let home = tempfile::tempdir().unwrap();
        let mut kernel = Kernel::new(turn_tests::scratch_opts(&home)).unwrap();
        kernel.boot().unwrap();
        let show = "paw.add_part({ name = 'A' })
            paw.ui.show('mixer') paw.ui.focus('mixer') paw.cmd('view.only')
            paw.api.ui_frame_snapshot(80, 24)";
        kernel.eval(show, &[]).unwrap();
        assert!(kernel.shared.screen.mixer_move.borrow().is_some(), "a whole frame kept the move");
        kernel.boot().unwrap();
        assert!(kernel.shared.screen.mixer_move.borrow().is_none(), "the reload dropped it");
    }

    /// The Lua that tools/dev-runtime.lua makes of each Teal module is the Lua
    /// that build.rs put in the program, so a dev runtime and a build agree.
    #[test]
    #[ignore = "release tier: compiles the whole Teal runtime; runs nightly and before a release"]
    fn the_dev_runtime_compiles_teal_as_the_build_does() {
        let top = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
        let script = std::fs::read(top.join("tools/dev-runtime.lua")).unwrap();
        let lua = Lua::new();
        let tool: mlua::Table = lua.load(&script[..]).call("module").unwrap();
        let compile: Function = tool.get("compile").unwrap();
        let root = top.join("runtime/lua").display().to_string();
        let types = top.join("runtime/types").display().to_string();
        let (compiled, errors): (mlua::Table, mlua::Table) = compile.call((root, types)).unwrap();
        assert_eq!(errors.raw_len(), 0, "the runtime's Teal has no errors");
        let made: Vec<String> = compiled.pairs::<String, String>().map(|p| p.unwrap().0).collect();
        assert_eq!(made.len(), bytecode::TEAL.len(), "one Lua module for each Teal module");
        for (rel, built) in bytecode::TEAL {
            let code: String = compiled.get(*rel).unwrap();
            assert!(code == *built, "{rel}: the dev runtime makes other Lua than the build");
        }
    }

    /// Every module of the runtime is in the program as bytecode too, and
    /// the bytecode loads: otherwise each start parses its source again.
    #[test]
    fn the_runtime_is_built_in_as_bytecode() {
        fn walk(dir: &Dir<'_>, out: &mut Vec<String>) {
            for file in dir.files() {
                if file.path().extension().is_some_and(|e| e == "lua" || e == "tl") {
                    out.push(file.path().to_string_lossy().into_owned());
                }
            }
            for sub in dir.dirs() {
                walk(sub, out);
            }
        }
        let mut sources = Vec::new();
        walk(&RUNTIME, &mut sources);
        sources.sort();
        let compiled: Vec<&str> = bytecode::BYTECODE.iter().map(|(p, _)| *p).collect();
        assert_eq!(compiled, sources);
        let teal: Vec<&str> = bytecode::TEAL.iter().map(|(p, _)| *p).collect();
        let tl_sources: Vec<&str> = sources.iter().map(String::as_str).filter(|p| p.ends_with(".tl")).collect();
        assert_eq!(teal, tl_sources, "every Teal module is in the program as Lua");
    }

    /// A script that `paw -l` runs finds its path in `arg[0]` and its
    /// arguments in `arg[1]` on and in `...`, as Neovim's `-l` gives them.
    #[test]
    fn a_script_finds_its_arguments_in_arg_and_in_its_varargs() {
        let home = tempfile::tempdir().unwrap();
        let script = home.path().join("script.lua");
        std::fs::write(&script, "seen = table.concat({ arg[0], arg[1], arg[2], ... }, '|')").unwrap();
        let mut kernel = Kernel::new(turn_tests::scratch_opts(&home)).unwrap();
        kernel.run_file(&script, vec!["one".into(), "two".into()]).unwrap();
        let seen: String = kernel.lua.globals().get("seen").unwrap();
        assert_eq!(seen, format!("{}|one|two|one|two", script.display()));
    }
}
