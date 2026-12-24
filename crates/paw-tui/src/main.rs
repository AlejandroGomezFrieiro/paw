//! The `paw` command: start the kernel with a terminal UI, without one, to run
//! a script, or to talk to an instance that is already running.

mod args;
mod doctor;
mod graphics;
mod host;
mod lang;
mod panics;
mod plugins;
mod remote;
mod stdio;
mod terminal;
mod tools;
#[cfg(all(target_os = "linux", target_env = "gnu", not(target_vendor = "browserpod")))]
mod zeroed_heap;

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::{Result, bail};
use args::{Cli, ClipCommand, Command, DoctorDevices};
use clap::Parser;
use paw_core::{Kernel, KernelOpts, logging, rpc, startuptime};
use paw_engine::backend::{BackendChoice, BackendOptions};
// The terminal's keys; terminal.rs reads them as `crate::keys`.
use paw_tui::keys;

use host::{LogStart, bundle_dir, capture_output, config_dir, dirs, home_dir, say, start_log};
use panics::{give_back_on_panic, install_log_hook, install_safety_copy_hook};
use remote::{attach, ctl, join_running};
use tools::{ChainRequest, chain_tool, clip_cat};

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
    /// `paw doctor`: its script, with the sound devices that its options
    /// ask for.
    Doctor(DoctorRun),
    /// A verb of `paw chain`: it runs as a script does, with no terminal,
    /// socket or sound, and the program ends after it.
    Chain(ChainJob),
}

/// What `paw doctor` runs, and the sound devices that it opens.
#[derive(Clone, PartialEq, Eq)]
struct DoctorRun {
    script: doctor::Script,
    devices: DoctorDevices,
}

/// What a verb of `paw chain` does after the start.
#[derive(Clone, PartialEq, Eq)]
enum ChainJob {
    /// `paw chain schema`: print the kinds of device.
    Schema,
    /// The other verbs: `paw.chain_cli` runs the request, with the project
    /// open.
    Tool(ChainRequest),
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
        Some(Command::Chain { command }) => chain_tool(command)?,
        Some(Command::Lang { command }) => Start::Done(lang::run(command, &config_dir())?),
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
        Some(Command::PluginScan(raw)) => Start::Done(plugins::scan(&raw.args)),
        Some(Command::Doctor(doctor)) => {
            let own = doctor.script_args();
            let devices = doctor.devices();
            let script = doctor::Script::find();
            let mut run = doctor.run;
            run.script = std::iter::once(script.name()).chain(own).collect();
            Start::Kernel(Box::new(run), Purpose::Doctor(DoctorRun { script, devices }))
        }
    })
}

/// What the terminal said about itself, for the log, and the message to
/// show when the output of the process has no log.
struct Attached {
    described: String,
    no_log: Option<String>,
}


/// Start the terminal and attach it to the kernel. The output of the
/// process is captured already: `no_log` says why it is not.
fn attach_terminal(kernel: &mut Kernel, no_log: Option<String>) -> Result<Attached> {
    // Descriptor 2 is stderr.log now, or the screen: the log goes only to
    // its file.
    logging::set_echo(logging::Echo::Off);
    let sender = kernel.sender();
    let keys = sender.keys();
    let (terminal, width, height) = terminal::Terminal::start(
        move |event| sender.send(paw_core::KernelMsg::Input(event)).is_ok(),
        Some(keys),
    )?;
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


/// Tell the programs that paw starts where its socket is (`$PAW_SOCKET`).
/// With no socket, they get none, also not the socket of a paw that runs
/// around this one.
///
/// # Safety
///
/// It writes the environment: call it before any thread starts.
unsafe fn give_socket_to_programs(socket: Option<&std::path::Path>) {
    match socket {
        // SAFETY: The caller calls it before any thread starts.
        Some(socket) => unsafe { std::env::set_var("PAW_SOCKET", socket) },
        // SAFETY: As above.
        None => unsafe { std::env::remove_var("PAW_SOCKET") },
    }
}

fn run() -> Result<i32> {
    let (args, purpose) = match dispatch(Cli::parse())? {
        Start::Done(code) => return Ok(code),
        Start::Kernel(args, purpose) => (*args, purpose),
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
    let scripted = is_scripted(&args, &purpose);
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
    let socket = (!scripted && !args.no_listen).then(|| args.listen.clone().unwrap_or_else(|| rpc::default_path(dirs())));
    // SAFETY: Still before any thread starts, as above.
    unsafe { give_socket_to_programs(socket.as_deref()) };

    // What plugins print while the scan loads them goes to the log, as it
    // does once the terminal shows paw.
    let no_log = if terminal { capture_output(LogStart::Empty) } else { None };
    let (registry, plugin_notes, scanned) = plugins::registry(&args, display_note, terminal);
    startuptime::event(if args.no_plugins { "devices" } else { "devices, the plugin scan" });
    let mut kernel = Kernel::new(KernelOpts {
        registry,
        backend: backend_options(&args, &purpose, scripted),
        config_dir: args.config.clone().unwrap_or_else(config_dir),
        runtime_dir: args.runtime.clone().or_else(|| std::env::var_os("PAW_RUNTIME").map(PathBuf::from)),
        home: home_dir(),
        dirs: dirs().clone(),
        clean: args.clean,
        scripted,
        terminal,
        argv: script_args.clone(),
        clock: args.clock.clock(),
        free_pages,
        threads: paw_core::Threads::of_the_machine(),
        program: std::env::current_exe().ok(),
        bundle_dir: bundle_dir(),
    })?;

    startuptime::event("kernel, engine, audio device");
    install_safety_copy_hook();
    let attached = if terminal {
        Some(attach_terminal(&mut kernel, no_log)?)
    } else {
        None
    };
    install_log_hook();
    if attached.is_some() {
        startuptime::event("terminal");
    }
    kernel.boot()?;
    if purpose == Purpose::Chain(ChainJob::Schema) {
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
    if let Purpose::Chain(ChainJob::Tool(request)) = &purpose {
        return run_tool(&args, &mut kernel, request);
    }
    let _server = serve_listeners(&args, scripted, &mut kernel)?;
    startuptime::event("plugin notes, control socket");
    open_and_feed(&args, &mut kernel)?;
    if let Purpose::Doctor(doctor) = &purpose {
        kernel.startup_done("the doctor starts");
        doctor.script.run(&mut kernel, script_args)?;
        return Ok(kernel.exit_code().unwrap_or(0));
    }
    if let Some(script) = &script {
        kernel.startup_done("the script starts");
        kernel.run_file(script, script_args)?;
        return Ok(kernel.exit_code().unwrap_or(0));
    }
    kernel.run()
}

/// Whether the kernel runs a script with no terminal and no socket: `-l`,
/// `paw doctor`, or a verb of `paw chain`.
fn is_scripted(args: &args::Run, purpose: &Purpose) -> bool {
    args.script_path().is_some() || matches!(purpose, Purpose::Chain(_))
}

/// The sound system and the devices to open. A session opens the
/// devices of the machine. A script and a verb of `paw chain` open none
/// unless `--audio` names a sound system. `paw doctor` opens only the
/// devices that its options ask for ([`DoctorDevices`]).
fn backend_options(args: &args::Run, purpose: &Purpose, scripted: bool) -> BackendOptions {
    let asked = args.audio.as_deref().map(BackendChoice::from);
    let (backend, input) = match purpose {
        Purpose::Doctor(DoctorRun { devices: DoctorDevices::None, .. }) => (BackendChoice::Null, false),
        Purpose::Doctor(DoctorRun { devices: DoctorDevices::Output, .. }) => (asked.unwrap_or_default(), false),
        Purpose::Session | Purpose::Chain(_) if scripted => (asked.unwrap_or(BackendChoice::Null), true),
        Purpose::Doctor(DoctorRun { devices: DoctorDevices::OutputAndInput, .. }) | Purpose::Session | Purpose::Chain(_) => {
            (asked.unwrap_or_default(), true)
        }
    };
    BackendOptions {
        backend,
        sample_rate: args.rate,
        buffer_size: args.buffer,
        input: input && !args.no_input,
        output_device: args.output.clone(),
        input_device: args.input.clone(),
        test_input: None,
    }
}

/// Run a verb of `paw chain` in the kernel, with the project of `args`
/// open, and print what it gives.
fn run_tool(args: &args::Run, kernel: &mut Kernel, request: &ChainRequest) -> Result<i32> {
    if args.project.is_some() {
        open_and_feed(args, kernel)?;
    }
    let (out, code) = kernel.chain_tool(&serde_json::to_string(request)?)?;
    print!("{out}");
    Ok(code)
}

fn main() -> ExitCode {
    let result = run();
    stdio::release();
    match result {
        Ok(code) => ExitCode::from(u8::try_from(code.clamp(0, 255)).unwrap_or(u8::MAX)),
        Err(err) => {
            let whole = format!("{err:#}");
            logging::fatal(&whole);
            say(&host::start_failure(&whole));
            if let Some(log) = logging::files().current {
                say(&format!("the log has the whole error: {}", log.display()));
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The sound system and whether the input opens, for a command line.
    fn sound(line: &[&str]) -> (BackendChoice, bool) {
        let cli = Cli::try_parse_from(line).expect("a command line of paw");
        let Ok(Start::Kernel(args, purpose)) = dispatch(cli) else { panic!("{line:?} starts no kernel") };
        let options = backend_options(&args, &purpose, is_scripted(&args, &purpose));
        (options.backend, options.input)
    }

    #[test]
    fn a_command_line_opens_only_the_sound_devices_that_it_asks_for() {
        let host = |name: &str| BackendChoice::Host(name.to_owned());
        let rows: [(&[&str], (BackendChoice, bool)); 9] = [
            (&["paw"], (BackendChoice::Auto, true)),
            (&["paw", "--no-input"], (BackendChoice::Auto, false)),
            (&["paw", "-l", "script.lua"], (BackendChoice::Null, true)),
            (&["paw", "doctor"], (BackendChoice::Null, false)),
            (&["paw", "doctor", "--only", "system,midi"], (BackendChoice::Null, false)),
            (&["paw", "doctor", "--audio", "pipewire"], (host("pipewire"), false)),
            (&["paw", "doctor", "--output", "USB"], (BackendChoice::Auto, false)),
            (&["paw", "doctor", "--input", "USB"], (BackendChoice::Auto, true)),
            (&["paw", "doctor", "--record"], (BackendChoice::Auto, true)),
        ];
        for (line, want) in rows {
            assert_eq!(sound(line), want, "{line:?}");
        }
    }
}
