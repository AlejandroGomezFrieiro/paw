//! The `paw` command: start the kernel with a terminal UI, without one, to run
//! a script, or to talk to an instance that is already running.
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

mod args;
mod graphics;
mod plugins;
mod stdio;
mod terminal;

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;

use anyhow::{Context, Result, bail};
use args::{Attach, ChainCommand, Cli, ClipCommand, ClockChoice, Command, Connect, Ctl};
use clap::Parser;
use paw_core::clock::Clock;
use paw_core::{Kernel, KernelOpts, logging, rpc, startuptime};
use paw_proto::dirs::Dirs;
use paw_engine::backend::{BackendChoice, BackendOptions};
// The terminal's keys; terminal.rs reads them as `crate::keys`.
use paw_tui::keys;
use serde_json::Value;

/// The allocator of the native binary. Lua's collector frees many small
/// blocks (mlua gives LuaJIT the global allocator), and glibc's malloc
/// then merges its free lists when a large block comes: a slice of the
/// help index spent half of its time in `malloc_consolidate`
/// (bench/RESULTS.md). The audio thread allocates nothing, so this changes
/// the kernel thread and the workers only. A BrowserPod pod and a
/// WebAssembly build keep the system allocator.
#[cfg(not(any(target_family = "wasm", target_vendor = "browserpod")))]
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(not(any(target_family = "wasm", target_vendor = "browserpod")))]
unsafe extern "C" {
    /// mimalloc's own collection: with `force`, it gives the free pages of
    /// the thread's heap back to the system at once, not after its purge
    /// delay. The crate `mimalloc` links it; only its feature `extended`
    /// declares it.
    safe fn mi_collect(force: bool);
}

/// Give the free pages of the global allocator back to the system, after
/// the kernel shrank the Lua heap: mimalloc keeps them for its purge delay.
#[cfg(not(any(target_family = "wasm", target_vendor = "browserpod")))]
fn free_pages() {
    mi_collect(true);
}

/// A BrowserPod pod and a WebAssembly build keep the system allocator:
/// paw has no step for it.
#[cfg(any(target_family = "wasm", target_vendor = "browserpod"))]
fn free_pages() {}

/// The user's home folder (`HOME`). The program reads it here only, and
/// gives it to the parts that name files from it (`~/`).
fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// The user's base directories (`XDG_*`, else folders in `HOME`). The
/// program reads them here only, once, and gives them to the kernel and the
/// parts that keep files in them.
fn dirs() -> &'static Dirs {
    static DIRS: OnceLock<Dirs> = OnceLock::new();
    DIRS.get_or_init(|| Dirs::from_vars(|name| std::env::var_os(name)))
}

/// Tell the user of the command line `text` on the standard error, as
/// `paw: text`. It is for what the user reads before the terminal shows
/// paw or after it gives the terminal back. The log has its own lines.
fn say(text: &str) {
    // A standard error that cannot be written cannot say so.
    let _ = writeln!(std::io::stderr().lock(), "paw: {text}");
}

/// Start the log (paw-core's logging.rs): `paw.log` in the state folder for
/// a session, else warnings to the standard error. Returns a note for the
/// user when a part of it did not start.
fn start_log(session: bool) -> Option<String> {
    let run = if session {
        logging::Run::Session { state: dirs().paw_state(), cache: cache_dir() }
    } else {
        logging::Run::Script
    };
    let note = logging::init(logging::Options {
        run,
        env_filter: std::env::var("PAW_LOG").ok(),
        home: home_dir(),
    });
    if session {
        tracing::info!(
            target: "start",
            "paw {} ({}) on {} {}, process {}, TERM {}",
            env!("CARGO_PKG_VERSION"),
            option_env!("PAW_COMMIT").unwrap_or("commit unknown"),
            std::env::consts::OS,
            std::env::consts::ARCH,
            std::process::id(),
            std::env::var("TERM").unwrap_or_else(|_| "unset".to_string())
        );
    }
    note
}

fn config_dir() -> PathBuf {
    let base = dirs().config.clone().unwrap_or_else(|| PathBuf::from("."));
    base.join("paw")
}

/// How [`output_log`] opens the log.
enum LogStart {
    /// Empty: an instance starts its log again.
    Empty,
    /// At its end: a terminal of `paw attach`, while an instance on this
    /// machine can have the log open.
    Append,
}

/// The log that takes the standard output and error of the process while
/// the terminal shows paw: what plugins, libraries and child processes
/// print (see `stdio.rs`).
fn output_log(start: LogStart) -> Result<std::fs::File> {
    // A session writes the file of its slot of the log (paw-core's
    // logging/file.rs), so that two sessions do not mix their output.
    // A session with no slot (each one taken) adds to `stderr.log` and
    // does not empty it: a session that runs writes it.
    let (path, start) = match (start, logging::files().stderr) {
        (LogStart::Empty, Some(path)) => (path, LogStart::Empty),
        _ => (cache_dir().join("stderr.log"), LogStart::Append),
    };
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("making {}", dir.display()))?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .with_context(|| format!("opening {}", path.display()))?;
    if matches!(start, LogStart::Empty) {
        file.set_len(0).with_context(|| format!("emptying {}", path.display()))?;
    }
    Ok(file)
}

/// Point the output of the process at the log, before the terminal shows
/// paw. When that fails (a cache folder that cannot be written), paw runs
/// on without it: the result is the message that tells the user so.
fn capture_output(start: LogStart) -> Option<String> {
    let captured = output_log(start).and_then(|log| Ok(stdio::capture(&log)?));
    captured.err().map(|err| {
        format!("no log for the output of plugins, so it can come on the screen ({err:#}); <C-l> draws the screen again")
    })
}

fn cache_dir() -> PathBuf {
    dirs().paw_cache()
}

/// Connect to the instance `ctl` and `attach` are pointed at.
fn connect(options: &Connect) -> Result<rpc::Connection> {
    let socket = options.socket.clone().unwrap_or_else(|| rpc::default_path(dirs()));
    let address = options.connect.clone();
    let mut token = std::env::var("PAW_TOKEN").ok();
    let mut wire = if options.no_tls { rpc::Wire::Plain } else { rpc::Wire::tls(dirs()) };
    let accept_new = options.accept_certificate;
    if let Some(path) = &options.token_file {
        let text = std::fs::read_to_string(path)
            .with_context(|| format!("reading the token in {}", path.display()))?;
        token = Some(text.trim().to_string());
    }
    if let Some(given) = &options.token {
        token = Some(given.clone());
    }
    match address {
        Some(address) => {
            // On the machine the instance runs on, its token is at hand.
            let token = match token {
                Some(token) => token,
                None => std::fs::read_to_string(rpc::token_path(dirs()))
                    .map(|text| text.trim().to_string())
                    .context("--connect needs the token: --token, --token-file or $PAW_TOKEN")?,
            };
            if let rpc::Wire::Tls { accept_new: accept, .. } = &mut wire {
                *accept = accept_new;
            }
            let connection = rpc::Connection::tcp_with(&address, &token, &wire)?;
            if let Some(print) = &connection.trusted_now {
                say(&format!(
                    "{address} is trusted from now on: its certificate is {print} (remembered in {})",
                    rpc::known_file(dirs()).display()
                ));
            }
            Ok(connection)
        }
        None => rpc::Connection::unix(&socket),
    }
}

/// `paw ctl [--json] <method> [params...]`: each parameter is JSON, or a plain
/// string when it does not parse as JSON. With `--json` the answer is one line
/// of JSON on stdout, `{"ok": true, "result": ...}` or `{"ok": false,
/// "error": "..."}` (and the exit status 1), whatever went wrong.
fn ctl(call: Ctl) -> Result<()> {
    let outcome = ctl_call(&call);
    if !call.json {
        match outcome? {
            Value::Null => {}
            Value::String(text) => println!("{text}"),
            other => println!("{}", serde_json::to_string_pretty(&other)?),
        }
        return Ok(());
    }
    match outcome {
        Ok(result) => println!("{}", serde_json::json!({ "ok": true, "result": result })),
        Err(err) => {
            println!("{}", serde_json::json!({ "ok": false, "error": format!("{err:#}") }));
            std::process::exit(1);
        }
    }
    Ok(())
}

fn ctl_call(call: &Ctl) -> Result<Value> {
    let mut connection = connect(&call.connect)?;
    let params: Vec<Value> = call
        .params
        .iter()
        .map(|p| serde_json::from_str(p).unwrap_or_else(|_| Value::String(p.clone())))
        .collect();
    connection.call(&call.method, Value::Array(params))
}

/// Where an attached terminal plays the instance's sound.
#[derive(Clone)]
enum Hear {
    Device,
    File(PathBuf),
}

/// Start hearing the instance here, or stop. What went wrong is said on
/// the instance's screen.
fn listen(connection: &mut rpc::Connection, player: &mut Option<paw_listen::Player>, hear: Option<&Hear>) {
    let started = match hear {
        None => {
            *player = None;
            connection.notify("monitor.unlisten", serde_json::json!([])).map(|_| ())
        }
        Some(hear) => (|| {
            let opened = match hear {
                Hear::Device => paw_listen::Player::device()?,
                Hear::File(path) => paw_listen::Player::file(path, 48000)?,
            };
            connection.call("monitor.listen", serde_json::json!([]))?;
            *player = Some(opened);
            Ok(())
        })(),
    };
    if let Err(err) = started {
        let message = format!("cannot play the instance's sound here: {err:#}");
        let _ = connection.notify("eval", serde_json::json!(["paw.notify(..., 'error')", message]));
    }
}

/// `paw attach`: this terminal becomes a terminal of a running instance,
/// which may be on another machine, with a seat of its own there: its own
/// cursor, mode and selection in the one project. `:detach` leaves, and so
/// does the instance ending. With `--listen-audio` it plays what the
/// instance plays (`--listen-audio-to <file.wav>` writes it to a file).
fn attach(options: &Attach) -> Result<()> {
    let hear = match (&options.listen_audio_to, options.listen_audio) {
        (Some(file), _) => Some(Hear::File(file.clone())),
        (None, true) => Some(Hear::Device),
        (None, false) => None,
    };
    let mut connection = connect(&options.connect)?;
    // `~/` in a file that the instance asks for is the home folder of this
    // machine, resolved once here.
    let home = home_dir();
    // What was typed and what the instance sends come in on one channel,
    // so that the loop sleeps until there is one or the other.
    let (incoming, arrived) = std::sync::mpsc::channel();
    let typed = incoming.clone();
    let no_log = capture_output(LogStart::Append);
    let (mut screen, width, height) =
        terminal::Terminal::start(move |event| typed.send(Incoming::Typed(event)).is_ok())?;
    give_back_on_panic();
    let events = std::mem::replace(&mut connection.events, std::sync::mpsc::channel().1);
    // Ends when the connection does (its reader drops the sender) or when
    // this function returns (the channel's receiver is gone).
    std::thread::Builder::new()
        .name("paw-attach".into())
        .spawn(move || {
            for (name, payload) in events {
                if incoming.send(Incoming::Sent(name, payload)).is_err() {
                    return;
                }
            }
            let _ = incoming.send(Incoming::Ended);
        })
        .context("starting the thread that waits for the instance")?;
    connection.call("ui.attach", serde_json::json!([width, height, screen.caps().to_json()]))?;
    if let Some(message) = no_log {
        let _ = connection.notify("eval", serde_json::json!(["paw.notify(..., 'warn')", message]));
    }
    let mut player = None;
    if hear.is_some() {
        listen(&mut connection, &mut player, hear.as_ref());
    }
    let mut grid = paw_core::grid::Grid::new(width, height);
    use paw_core::Frontend;
    // What was typed goes out; what the instance shows comes in.
    for arrival in arrived {
        match arrival {
            Incoming::Typed(event) => {
                connection.notify("ui.input", serde_json::json!([paw_core::remote::input_json(&event)]))?;
            }
            Incoming::Sent(name, payload) => match name.as_str() {
                "ui.grid" => {
                    let cursor = paw_core::remote::apply(&mut grid, &payload)?;
                    fetch_pixels(&mut connection, &grid);
                    // A whole screen (`<C-l>`, or a new size): every cell
                    // is written again, over what else is on the terminal.
                    if payload["full"].as_bool() == Some(true) {
                        screen.repaint();
                    }
                    screen.present(&grid, cursor)?;
                }
                "ui.detached" => return Ok(()),
                "test.panic" => panic!("{}", payload["why"].as_str().unwrap_or("test.panic")),
                // `:upload`: a file on this machine, for the instance.
                "file.wanted" => send_wanted(&mut connection, &payload, home.as_deref()),
                "audio.frame" => {
                    if let Some(player) = &player {
                        let _ = player.push(&payload);
                    }
                }
                // `:listen`: start or stop hearing the instance here.
                "monitor.toggle" => {
                    let wanted = player.is_none().then(|| hear.clone().unwrap_or(Hear::Device));
                    listen(&mut connection, &mut player, wanted.as_ref());
                }
                _ => {}
            },
            // The instance ended, or the connection did.
            Incoming::Ended => return Ok(()),
        }
    }
    Ok(())
}

/// What an attached terminal waits for: a key or the mouse here, an event
/// from the instance, or the end of the connection.
enum Incoming {
    Typed(paw_core::InputEvent),
    Sent(String, Value),
    Ended,
}

/// Ask the instance once for each picture of pixels (`paw.canvas.image`)
/// that the strips name and this side does not keep: the pixels are made
/// there, the drawing names them by key.
fn fetch_pixels(connection: &mut rpc::Connection, grid: &paw_core::grid::Grid) {
    use paw_raster::pixels;
    for surface in &grid.strips {
        for key in pixels::keys_in(&surface.ops) {
            if pixels::get(key).is_none()
                && let Some(pixmap) = connection.call("scene.pixels", serde_json::json!([key])).ok().as_ref().and_then(pixels::from_blob)
            {
                pixels::keep_as(key, pixmap);
            }
        }
    }
}

/// Send the file a `file.wanted` event names, from this machine, and import
/// it; what went wrong is said on the instance's screen. A name that starts
/// with `~/` is in `home`.
fn send_wanted(connection: &mut rpc::Connection, payload: &Value, home: Option<&Path>) {
    let Some(asked) = payload["path"].as_str() else { return };
    let path = match (asked.strip_prefix("~/"), home) {
        (Some(rest), Some(home)) => home.join(rest),
        _ => PathBuf::from(asked),
    };
    let sent = if payload["import"].as_bool().unwrap_or(false) {
        connection.send_and_import(&path)
    } else {
        connection.send_file(&path)
    };
    if let Err(err) = sent {
        let message = format!("could not send {asked}: {err:#}");
        let _ = connection.notify("eval", serde_json::json!(["paw.notify(..., 'error')", message]));
    }
}

/// Where `extensions/doctor/shell.lua` is: under `$PAW_HOME`, or beside the
/// binary in a source tree (the binary is in `target/release`), or here.
fn doctor_script() -> Result<PathBuf> {
    let mut roots: Vec<PathBuf> = std::env::var_os("PAW_HOME").map(PathBuf::from).into_iter().collect();
    if let Ok(exe) = std::env::current_exe() {
        roots.extend(exe.ancestors().skip(1).take(4).map(PathBuf::from));
    }
    roots.extend(std::env::current_dir());
    roots
        .iter()
        .map(|root| root.join("extensions/doctor/shell.lua"))
        .find(|path| path.is_file())
        .context("cannot find extensions/doctor/shell.lua: set PAW_HOME to the source tree")
}

/// The file a project path names: a folder's `project.toml`, or itself.
fn project_file_of(path: &std::path::Path) -> Option<PathBuf> {
    let path = if path.is_dir() {
        path.join("project.toml")
    } else {
        path.to_path_buf()
    };
    path.canonicalize().ok()
}

/// Whether the paw on this machine's socket has this project open.
fn running_has(project: &std::path::Path) -> bool {
    let Some(wanted) = project_file_of(project) else {
        return false;
    };
    let socket = rpc::default_path(dirs());
    if !socket.exists() {
        return false;
    }
    let Ok(mut connection) = rpc::Connection::unix(&socket) else {
        return false;
    };
    let Ok(Value::String(open)) =
        connection.call("eval", serde_json::json!(["return paw.api.project_get().path"]))
    else {
        return false;
    };
    project_file_of(std::path::Path::new(&open)).is_some_and(|open| open == wanted)
}

/// `paw clip cat <file.midi2>`: a MIDI 2.0 clip file as text, one note or
/// controller move to a line, for `git diff` (as its textconv) and reading.
fn clip_cat(file: &std::path::Path) -> Result<()> {
    let bytes = std::fs::read(file).with_context(|| format!("reading {}", file.display()))?;
    let clip = paw_core::clipfile::decode(&bytes).with_context(|| file.display().to_string())?;
    print!("{}", paw_core::clipfile::text(&clip));
    Ok(())
}

/// What the command line asks for after the subcommands that finish at once.
enum Start {
    /// A subcommand ran; this is the exit code.
    Done(i32),
    /// Start the kernel for what [`Purpose`] says.
    Kernel(Box<args::Run>, Purpose),
}

/// Why the kernel starts.
#[derive(Clone, PartialEq, Eq)]
enum Purpose {
    /// A session, or a script (`-l`).
    Session,
    /// `paw doctor`: its script, with the audio device of the machine.
    Doctor,
    /// `paw chain schema`: the kinds of device after the start, then exit.
    ChainSchema,
    /// A verb of `paw chain` that `paw.chain_cli` runs after the start,
    /// with the project open: the JSON of its request.
    ChainTool(String),
}

/// Run the subcommands that need no kernel, or pick the options to start one.
fn dispatch(cli: Cli) -> Result<Start> {
    // A client process logs its warnings to the standard error: for a
    // plugin host, that is the pipe that paw reads into its log. A kernel
    // starts its log in `run`.
    if !matches!(cli.command, None | Some(Command::Chain { .. } | Command::Doctor(_)))
        && let Some(note) = start_log(false)
    {
        say(&note);
    }
    Ok(match cli.command {
        None => Start::Kernel(Box::new(cli.run), Purpose::Session),
        Some(Command::Clip { command: ClipCommand::Cat { file } }) => {
            clip_cat(&file)?;
            Start::Done(0)
        }
        Some(Command::Chain { command: ChainCommand::Schema(schema) }) => {
            Start::Kernel(Box::new(schema.run), Purpose::ChainSchema)
        }
        Some(Command::Chain { command }) => chain_tool(command)?,
        Some(Command::Ctl(call)) => {
            ctl(call)?;
            Start::Done(0)
        }
        Some(Command::Attach(options)) => {
            let result = attach(&options);
            terminal::restore();
            result?;
            Start::Done(0)
        }
        // Started by a running instance to hold one plugin, or to look into
        // one plugin file, in a process of its own.
        Some(Command::PluginHost(raw)) => {
            // SAFETY: This process is the helper that the DAW's sandbox started: the socket and the
            // memory named in `args` are descriptors it inherited and that only these calls take,
            // and no thread has started yet (`main` has only parsed its arguments).
            Start::Done(unsafe { plugins::host(&raw.args) })
        }
        Some(Command::PluginScan(raw)) => {
            let args = raw.args;
            if args.first().map(String::as_str) == Some("lua") {
                return Ok(Start::Done(paw_luadev::scan_main(&args[1..])));
            }
            Start::Done(plugins::scan(&args))
        }
        Some(Command::Doctor(doctor)) => {
            let own = doctor.script_args();
            let mut run = doctor.run;
            run.script = std::iter::once(doctor_script()?.to_string_lossy().into_owned())
                .chain(own)
                .collect();
            Start::Kernel(Box::new(run), Purpose::Doctor)
        }
    })
}

/// A project that a running paw has open: this terminal joins it as a
/// new seat, so that two people edit the one project, not two copies.
fn join_running(args: &args::Run, scripted: bool) -> Result<bool> {
    if !scripted
        && !args.headless
        && args.listen.is_none()
        && let Some(project) = &args.project
        && running_has(project)
    {
        say(&format!("{} is open in a running paw: joining it as a new seat (`:detach` leaves)", project.display()));
        let result = attach(&Attach::default());
        terminal::restore();
        result?;
        return Ok(true);
    }
    Ok(false)
}

/// A panic anywhere but inside a device (which the engine catches, bypasses
/// and reports) or a function of `paw.api` (which gives a Lua error) writes a
/// safety copy of the project before the program ends.
fn install_safety_copy_hook() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if paw_engine::guard::in_device() {
            return;
        }
        // The program goes on: the message goes to stderr, which is the log
        // while the terminal shows paw.
        if paw_core::api::in_call() {
            hook(info);
            return;
        }
        let copy = paw_core::session::panic::write_copy(&info.to_string());
        hook(info);
        if let Some(copy) = copy {
            tracing::warn!("the unsaved project was kept in {}", copy.display());
            say(&format!("the unsaved project was kept in {}; `:recover` opens it at the next start", copy.display()));
        }
    }));
}

/// The outer panic hook: a panic that no part of paw catches goes to the
/// log with its backtrace and the flight recorder, before the hooks under
/// it give the terminal back and print the message. Then the user learns
/// where the log is.
fn install_log_hook() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        // A device's panic is the engine's to report, and one in a function
        // of `paw.api` is a Lua error: both reach the log as reports.
        let caught = paw_engine::guard::in_device() || paw_core::api::in_call();
        if !caught {
            logging::panic(&info.to_string());
        }
        hook(info);
        if !caught && let Some(log) = logging::files().current {
            say(&format!("the log of this run is {}", log.display()));
        }
    }));
}

/// What the terminal said about itself, for the log, and the message to
/// show when the output of the process has no log.
struct Attached {
    described: String,
    no_log: Option<String>,
}

/// A panic message printed into the alternate screen would be lost: a
/// panic that ends the program gives the terminal and the standard output
/// back first. Only one on the main thread ends it; a device's and one in
/// a function of `paw.api` are caught.
fn give_back_on_panic() {
    let hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let caught = paw_engine::guard::in_device() || paw_core::api::in_call();
        if !caught && std::thread::current().name() == Some("main") {
            terminal::restore();
            stdio::release();
        }
        hook(info);
    }));
}

/// Start the terminal and attach it to the kernel.
fn attach_terminal(kernel: &mut Kernel) -> Result<Attached> {
    let no_log = capture_output(LogStart::Empty);
    // Descriptor 2 is stderr.log now, or the screen: the log goes only to
    // its file.
    logging::set_echo(logging::Echo::Off);
    let sender = kernel.sender();
    let (terminal, width, height) = terminal::Terminal::start(move |event| {
        sender.send(paw_core::KernelMsg::Input(event)).is_ok()
    })?;
    give_back_on_panic();
    kernel.set_caps(terminal.caps());
    let described = terminal.describe();
    kernel.attach(Box::new(terminal), width, height);
    Ok(Attached { described, no_log })
}

/// Tell the log, the notifications and the quickfix list what the plugin
/// scan said. `scanned` notes come from the scan, the rest from elsewhere.
fn report_plugin_notes(kernel: &mut Kernel, plugin_notes: &[String], scanned: usize) -> Result<()> {
    for note in plugin_notes {
        kernel.eval("paw.api.log('plugin scan: ' .. ...)", &[note])?;
        // Plugin files passed over because they failed before, in one line.
        if note.starts_with("skipped ") {
            kernel.eval("paw.notify(..., 'warn')", &[note])?;
        }
    }
    // The same notes, for the quickfix list's Problems (paw/qf.tl).
    if scanned > 0 {
        let notes: Vec<&str> = plugin_notes[..scanned].iter().map(String::as_str).collect();
        kernel.eval("paw.emit('plugins.scanned', { notes = { ... } })", &notes)?;
    }
    Ok(())
}

/// The control socket, and the TCP listener if asked for. The returned
/// server must live as long as the kernel runs.
fn serve_listeners(args: &args::Run, scripted: bool, kernel: &mut Kernel) -> Result<Option<rpc::Server>> {
    let server = if scripted || args.no_listen {
        None
    } else {
        let path = args.listen.clone().unwrap_or_else(|| rpc::default_path(dirs()));
        match rpc::serve(&path, kernel.sender(), kernel.clients()) {
            Ok(server) => Some(server),
            // The socket is a convenience: carry on without it when it is taken.
            Err(err) if args.listen.is_none() => {
                kernel.eval(
                    "paw.notify(..., 'warn')",
                    &[&format!("no control socket: {err:#}")],
                )?;
                None
            }
            Err(err) => return Err(err),
        }
    };
    if let Some(address) = &args.listen_tcp {
        listen_tcp(args, address, kernel)?;
    }
    Ok(server)
}

/// Other machines may connect to `address`, if they know the token.
fn listen_tcp(args: &args::Run, address: &str, kernel: &mut Kernel) -> Result<()> {
    let token_file = args.token_file.clone().unwrap_or_else(|| rpc::token_path(dirs()));
    let token = rpc::token_at(&token_file)?;
    let identity = if args.no_tls {
        None
    } else {
        Some(paw_core::tls::identity(&paw_core::tls::default_dir(dirs()))?)
    };
    let config = identity.as_ref().map(|identity| identity.config.clone());
    let bound = rpc::serve_tcp(address, token, config, kernel.sender(), kernel.clients())?;
    let how = match &identity {
        Some(identity) => format!("in TLS, certificate {}", identity.fingerprint),
        None => "in the clear (--no-tls)".to_string(),
    };
    let note = format!(
        "listening on {bound} for connections that know the token in {}, {how}",
        token_file.display()
    );
    // Without a terminal attached this goes to stderr as well.
    kernel.eval("paw.notify(...)", &[&note])?;
    Ok(())
}

/// Open the project named on the command line, or the last one, then run the
/// expressions and keys that were passed.
fn open_and_feed(args: &args::Run, kernel: &mut Kernel) -> Result<()> {
    if let Some(project) = &args.project {
        // A project, or a sound file to start a project from.
        let open = if args.plugins_offline {
            "paw.open(..., { plugins_offline = true })"
        } else {
            "paw.open(...)"
        };
        // One that will not open but has a backup or safety copy starts the
        // program anyway, with those offered (`:recover`).
        kernel.eval(
            &format!(
                "local ok, err = pcall(function(...) {open} end, ...)
                 if not ok and not (paw.autosave and paw.autosave.offered) then error(err, 0) end"
            ),
            &[&project.to_string_lossy()],
        )?;
    } else {
        // Nothing named: `paw.opt.reopen_last` may ask for the last project.
        kernel.eval("paw.recent.reopen_last()", &[])?;
    }
    startuptime::event(if args.project.is_some() { "open the project" } else { "reopen the last project" });
    for expr in &args.exprs {
        kernel.eval(expr, &[])?;
    }
    for keys in &args.keys {
        kernel.eval("paw.keymap.feed(...)", &[keys])?;
    }
    if !args.exprs.is_empty() || !args.keys.is_empty() {
        startuptime::event("-e and --keys");
    }
    Ok(())
}

/// What a verb of `paw chain` that needs the kernel works on.
#[derive(Default)]
struct Tool {
    verb: &'static str,
    file: Option<PathBuf>,
    project: Option<PathBuf>,
    part: Option<String>,
    check: bool,
    force: bool,
    dry_run: bool,
}

impl args::ChainFile {
    /// The verb `verb` on this file, in the part of a project if it names one.
    fn tool(self, verb: &'static str) -> (Tool, args::ChainKernel) {
        (Tool { verb, file: Some(self.file), project: self.project, part: self.part, ..Tool::default() }, self.kernel)
    }
}

/// The start of a verb of `paw chain` that needs the kernel: the options
/// of the kernel, and the request that `paw.chain_cli` reads.
fn chain_tool(command: ChainCommand) -> Result<Start> {
    let read = |file: &Path| -> Result<String> {
        if file == Path::new("-") {
            let mut text = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut text)?;
            Ok(text)
        } else {
            std::fs::read_to_string(file).with_context(|| format!("reading {}", file.display()))
        }
    };
    let (tool, kernel) = match command {
        ChainCommand::Schema(_) => unreachable!("dispatch starts the schema"),
        ChainCommand::Print(c) => {
            (Tool { verb: "print", project: Some(c.project), part: Some(c.part), ..Tool::default() }, c.kernel)
        }
        ChainCommand::Check(c) => c.tool("check"),
        ChainCommand::Lint(c) => c.tool("lint"),
        ChainCommand::Test(c) => c.tool("test"),
        ChainCommand::Fmt(c) => (Tool { verb: "fmt", file: Some(c.file), check: c.check, ..Tool::default() }, c.kernel),
        ChainCommand::Apply(c) => {
            let tool = Tool {
                verb: "apply",
                file: Some(c.file),
                project: Some(c.project),
                part: Some(c.part),
                force: c.force,
                dry_run: c.dry_run,
                ..Tool::default()
            };
            (tool, c.kernel)
        }
    };
    let Tool { verb, file, project, part, check, force, dry_run } = tool;
    let text = file.as_deref().map(read).transpose()?.unwrap_or_default();
    let request = serde_json::json!({
        "verb": verb,
        "text": text,
        "file": file.as_deref().map_or_else(String::new, |file| file.display().to_string()),
        "part": part,
        "json": kernel.json,
        "check": check,
        "force": force,
        "dry_run": dry_run,
    });
    let run = args::Run {
        project,
        clean: kernel.clean,
        no_plugins: kernel.no_plugins,
        config: kernel.config,
        ..args::Run::default()
    };
    Ok(Start::Kernel(Box::new(run), Purpose::ChainTool(request.to_string())))
}

fn run() -> Result<i32> {
    let (args, purpose) = match dispatch(Cli::parse())? {
        Start::Done(code) => return Ok(code),
        Start::Kernel(args, purpose) => (*args, purpose),
    };
    let schema_only = purpose == Purpose::ChainSchema;
    let tool = match &purpose {
        Purpose::ChainTool(request) => Some(request.clone()),
        _ => None,
    };
    if let Some(file) = &args.startuptime {
        startuptime::start(file);
    }
    // paw-gui starts the kernel with `--listen`: a kernel that would not
    // listen must stop at once rather than leave it waiting for the socket.
    if args.no_listen && args.listen.is_some() {
        bail!("--no-listen and --listen contradict each other (the window always talks to the kernel through a socket)");
    }
    let script = args.script_path();
    let script_args = args.script_args();
    // The schema needs no terminal, socket or sound: it starts as a script does.
    let scripted = script.is_some() || schema_only || tool.is_some();
    let terminal = !scripted && !args.headless;
    if join_running(&args, scripted)? {
        return Ok(0);
    }
    // After the join: a terminal that joins a running paw must not rotate
    // the log that paw writes.
    let log_note = start_log(!scripted);
    // A terminal older than the display it names cannot open a plugin's
    // window. Put that right while this is still the only thread.
    // SAFETY: Called from `main` before any thread starts: only the arguments were parsed and, at
    // most, a running paw asked over its socket, so nothing else reads or writes the environment.
    let display_note = unsafe { plugins::repair_display_env() };

    // A script only makes sound if it asks for a device.
    let backend = match args.audio.as_deref() {
        Some(word) => BackendChoice::from(word),
        None if scripted && purpose != Purpose::Doctor => BackendChoice::Null,
        None => BackendChoice::Auto,
    };
    let (registry, plugin_notes, scanned) = plugins::registry(&args, display_note);
    startuptime::event(if args.no_plugins { "devices" } else { "devices, the plugin scan" });
    let mut kernel = Kernel::new(KernelOpts {
        registry,
        backend: BackendOptions {
            backend,
            sample_rate: args.rate,
            buffer_size: args.buffer,
            input: !args.no_input,
            output_device: args.output.clone(),
            input_device: args.input.clone(),
            test_input: None,
        },
        config_dir: args.config.clone().unwrap_or_else(config_dir),
        runtime_dir: args.runtime.clone().or_else(|| std::env::var_os("PAW_RUNTIME").map(PathBuf::from)),
        home: home_dir(),
        dirs: dirs().clone(),
        clean: args.clean,
        scripted,
        terminal,
        argv: script_args.clone(),
        clock: match args.clock {
            ClockChoice::Wall => Clock::wall(),
            ClockChoice::Manual => Clock::manual(),
        },
        free_pages,
        threads: paw_core::Threads::of_the_machine(),
    })?;

    startuptime::event("kernel, engine, audio device");
    install_safety_copy_hook();
    let attached = if terminal {
        Some(attach_terminal(&mut kernel)?)
    } else {
        None
    };
    install_log_hook();
    if attached.is_some() {
        startuptime::event("terminal");
    }
    kernel.boot()?;
    if schema_only {
        println!("{}", kernel.chain_schema());
        return Ok(0);
    }
    if let Some(attached) = &attached {
        kernel.eval("paw.api.log(...)", &[&attached.described])?;
        if let Some(message) = &attached.no_log {
            kernel.eval("paw.notify(..., 'warn')", &[message])?;
        }
    }
    if let Some(note) = &log_note {
        kernel.eval("paw.notify(..., 'warn')", &[note])?;
    }
    if !scripted {
        // Opening a project or adding a plugin does not wait for plugins
        // to be made: they come in as they are ready.
        kernel.eval("paw.api.load_apart(true)", &[])?;
    }
    report_plugin_notes(&mut kernel, &plugin_notes, scanned)?;
    if !scripted {
        // The rest of the start header: what only the runtime knows.
        kernel.eval("require('paw.logfile').header()", &[])?;
    }
    if let Some(request) = &tool {
        return run_tool(&args, &mut kernel, request);
    }
    let _server = serve_listeners(&args, scripted, &mut kernel)?;
    startuptime::event("plugin notes, control socket");
    open_and_feed(&args, &mut kernel)?;
    if let Some(script) = &script {
        kernel.startup_done("the script starts");
        kernel.run_file(script, script_args)?;
        return Ok(kernel.exit_code().unwrap_or(0));
    }
    kernel.run()
}

/// Run a verb of `paw chain` in the kernel, with the project of `args`
/// open, and print what it gives.
fn run_tool(args: &args::Run, kernel: &mut Kernel, request: &str) -> Result<i32> {
    if args.project.is_some() {
        open_and_feed(args, kernel)?;
    }
    let (out, code) = kernel.chain_tool(request)?;
    print!("{out}");
    Ok(code)
}

fn main() -> ExitCode {
    let result = run();
    stdio::release();
    match result {
        Ok(code) => ExitCode::from(code.clamp(0, 255) as u8),
        Err(err) => {
            logging::fatal(&format!("{err:#}"));
            say(&format!("{err:#}"));
            ExitCode::FAILURE
        }
    }
}
