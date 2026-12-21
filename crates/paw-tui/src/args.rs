//! The command line of `paw`, in clap's derive form.

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand, ValueEnum};

const EXAMPLES: &str = "\
ctl and attach reach the instance on this machine's socket, or on another one with
--socket, or on the network with --connect and a token.

ctl examples:
  paw ctl eval 'return paw.transport.position'
  paw ctl cmd transport.toggle
  paw ctl --json eval 'return paw.project.tempo'
  paw ctl part_add '{\"name\": \"Bass\"}'
  paw ctl --connect studio:7700 --token-file studio.token cmd transport.toggle

In an attached terminal, `:detach` leaves and the instance runs on, and
`:upload <file>` brings a sound file from this machine into the project.";

/// paw: a personal audio workstation
#[derive(Parser, Debug)]
#[command(name = "paw", version, args_conflicts_with_subcommands = true, after_help = EXAMPLES)]
pub(crate) struct Cli {
    #[command(flatten)]
    pub run: Run,
    #[command(subcommand)]
    pub command: Option<Command>,
}

#[derive(Subcommand, Debug)]
pub(crate) enum Command {
    /// Call a running instance over its socket
    Ctl(Ctl),
    /// Show a running instance's terminal UI here
    Attach(Attach),
    /// Check the audio, MIDI, plugins and environment, and print a report
    Doctor(Box<Doctor>),
    /// Work with MIDI 2.0 clip files (git's textconv for project folders)
    Clip {
        #[command(subcommand)]
        command: ClipCommand,
    },
    /// Work with the chain language, the text form of a chain of devices
    Chain {
        #[command(subcommand)]
        command: ChainCommand,
    },
    /// Compile and check files in Teal with the Teal compiler, in a
    /// process of its own
    Lang {
        #[command(subcommand)]
        command: LangCommand,
    },
    /// Hold one plugin in a process of its own (internal)
    #[command(hide = true, disable_help_flag = true)]
    PluginHost(Raw),
    /// Look into one plugin file (internal)
    #[command(hide = true, disable_help_flag = true)]
    PluginScan(Raw),
}

#[derive(Subcommand, Debug)]
pub(crate) enum ClipCommand {
    /// Print a MIDI 2.0 clip file as text, one note to a line
    Cat { file: PathBuf },
}

#[derive(Subcommand, Debug)]
pub(crate) enum LangCommand {
    /// Print the type errors and warnings of Teal files, one to a line, as
    /// `file:line:col: kind: message`
    Check(LangCheck),
    /// Print the Lua of a Teal file, as paw compiles it when it loads it
    Compile {
        /// The Teal file
        file: PathBuf,
    },
    /// Answer one request of a running paw: JSON in, JSON out (internal)
    #[command(hide = true)]
    Request,
}

/// The options of `paw lang check`.
#[derive(Args, Debug)]
pub(crate) struct LangCheck {
    /// The Teal files
    #[arg(required = true)]
    pub files: Vec<PathBuf>,
    /// Another folder in which a check finds modules (it may repeat)
    #[arg(long, value_name = "DIR")]
    pub include: Vec<PathBuf>,
    /// Check with the tlconfig.lua of the current folder, as `tl check`
    /// does, not as paw finds modules when it loads a file
    #[arg(long)]
    pub tlconfig: bool,
    /// Also report each file whose Lua at load differs from its Lua with
    /// the types
    #[arg(long)]
    pub compare: bool,
}

#[derive(Subcommand, Debug)]
pub(crate) enum ChainCommand {
    /// Print paw's schema of the chain language as JSON: each kind of
    /// device (built-in, plugins and Lua devices), split and modulator
    Schema(Box<ChainSchema>),
    /// Print the part graph of a part of a project as a text of version 2:
    /// its head with the inserts, its sends and its wires
    Print(Box<ChainPrint>),
    /// Find the errors of a chain file: the parse and the check against
    /// paw's schema
    Check(Box<ChainFile>),
    /// Find the errors, warnings and hints of a chain file, the lints of
    /// your extensions too
    Lint(Box<ChainFile>),
    /// Print a chain file in its one layout
    Fmt(Box<ChainFmt>),
    /// Run the checks of the `checks` block of a chain file on a render of
    /// a test signal through it, offline: for a part graph, through the
    /// inserts of its head
    Test(Box<ChainFile>),
    /// Apply a chain file to a part of a project as one undo step, and
    /// save the project: a part graph (`chain 2`) to the part graph of
    /// the part, the inserts of a strip (`chain 1`) to its chain
    Apply(Box<ChainApply>),
}

/// The options of `paw chain` that start the kernel: they decide the
/// kinds of device and the lints of your extensions.
#[derive(Args, Debug)]
pub(crate) struct ChainKernel {
    /// Skip your configuration and extensions
    #[arg(long)]
    pub clean: bool,
    /// Skip the scan of the plugins of the machine
    #[arg(long)]
    pub no_plugins: bool,
    /// Configuration directory (default: ~/.config/paw)
    #[arg(long, value_name = "DIR")]
    pub config: Option<PathBuf>,
    /// Give the diagnostics and results as JSON
    #[arg(long)]
    pub json: bool,
}

/// `paw chain check|lint|test FILE [--project DIR --part PART]`: a file of
/// the chain language, `-` for the standard input.
#[derive(Args, Debug)]
pub(crate) struct ChainFile {
    pub file: PathBuf,
    /// The project of `--part`
    #[arg(long, value_name = "DIR", requires = "part")]
    pub project: Option<PathBuf>,
    /// Read a part graph (`chain 2`) as the part graph of this part of
    /// `--project`, its name or its number from 1: check its lanes, its
    /// wires to other parts and its routes
    #[arg(long, value_name = "PART", requires = "project")]
    pub part: Option<String>,
    #[command(flatten)]
    pub kernel: ChainKernel,
}

/// `paw chain fmt FILE [--check]`.
#[derive(Args, Debug)]
pub(crate) struct ChainFmt {
    pub file: PathBuf,
    /// Print nothing, and fail when the file is not in its layout
    #[arg(long)]
    pub check: bool,
    #[command(flatten)]
    pub kernel: ChainKernel,
}

/// `paw chain print PROJECT PART`.
#[derive(Args, Debug)]
pub(crate) struct ChainPrint {
    pub project: PathBuf,
    /// The name of the part, or its number from 1
    pub part: String,
    #[command(flatten)]
    pub kernel: ChainKernel,
}

/// `paw chain apply PROJECT PART FILE [--dry-run] [--force]`.
#[derive(Args, Debug)]
pub(crate) struct ChainApply {
    pub project: PathBuf,
    /// The name of the part, or its number from 1
    pub part: String,
    pub file: PathBuf,
    /// Say what would change, and change nothing
    #[arg(long)]
    pub dry_run: bool,
    /// Apply a file of version 1 even when its `rev` is not the chain of
    /// the part now
    #[arg(long)]
    pub force: bool,
    #[command(flatten)]
    pub kernel: ChainKernel,
}

/// `paw chain schema [options]`: the options of `paw` that decide the
/// kinds of device (`--clean`, `--no-plugins`, `--config`).
#[derive(Args, Debug)]
pub(crate) struct ChainSchema {
    #[command(flatten)]
    pub run: Run,
}

/// Arguments handed on untouched.
#[derive(Args, Debug)]
pub(crate) struct Raw {
    #[arg(num_args = 0.., allow_hyphen_values = true, trailing_var_arg = true)]
    pub args: Vec<String>,
}

/// The options that start a kernel, with or without a terminal.
#[derive(Args, Debug, Default)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each field is a switch of the command line"
)]
pub(crate) struct Run {
    /// A project (a folder or file), or a sound file to start a project with
    pub project: Option<PathBuf>,
    /// Run a Lua script without a UI, then exit; the rest of the line is its arguments (-l SCRIPT [ARGS]...)
    #[arg(short = 'l', value_name = "SCRIPT", num_args = 1.., allow_hyphen_values = true)]
    pub script: Vec<String>,
    /// Run Lua code after startup (repeatable)
    #[arg(short = 'e', value_name = "LUA", allow_hyphen_values = true)]
    pub exprs: Vec<String>,
    /// Type keys after startup, such as 'jj<Space>'
    #[arg(long, value_name = "KEYS", allow_hyphen_values = true)]
    pub keys: Vec<String>,
    /// Run without a UI until told to quit
    #[arg(long)]
    pub headless: bool,
    /// Skip your configuration and extensions
    #[arg(long)]
    pub clean: bool,
    /// Configuration directory (default: ~/.config/paw)
    #[arg(long, value_name = "DIR")]
    pub config: Option<PathBuf>,
    /// Load the Lua runtime from disk instead of the built-in copy
    #[arg(long, value_name = "DIR")]
    pub runtime: Option<PathBuf>,
    /// Audio backend: auto, null, step (the null backend run by the tests, block by block), pipewire, alsa, jack
    #[arg(long, value_name = "NAME")]
    pub audio: Option<String>,
    /// Sample rate
    #[arg(long, value_name = "HZ")]
    pub rate: Option<u32>,
    /// Frames per audio callback
    #[arg(long, value_name = "N")]
    pub buffer: Option<u32>,
    /// Output device by name or part of it (see :audio)
    #[arg(long, value_name = "NAME")]
    pub output: Option<String>,
    /// Input device by name or part of it
    #[arg(long, value_name = "NAME")]
    pub input: Option<String>,
    /// Do not open the audio device's input
    #[arg(long)]
    pub no_input: bool,
    /// Schedule time for timers and delays: wall, or manual for tests
    /// (it moves only when a script waits)
    #[arg(long, value_enum, value_name = "CLOCK", default_value_t)]
    pub clock: ClockChoice,
    /// Control socket path (default: $XDG_RUNTIME_DIR/paw/<pid>.sock)
    #[arg(long, value_name = "PATH")]
    pub listen: Option<PathBuf>,
    /// Do not open a control socket
    #[arg(long)]
    pub no_listen: bool,
    /// Also take connections from the network, on host:port (127.0.0.1:7700;
    /// 0.0.0.0:7700 for any machine that knows the token), in TLS with a
    /// certificate made the first time
    #[arg(long, value_name = "ADDRESS")]
    pub listen_tcp: Option<String>,
    /// Take them in the clear instead: for a network you trust
    #[arg(long)]
    pub no_tls: bool,
    /// Where the token for network connections is kept (default:
    /// ~/.local/state/paw/token, made if missing)
    #[arg(long, value_name = "PATH")]
    pub token_file: Option<PathBuf>,
    /// Do not look for CLAP, LV2 and VST3 plugins
    #[arg(long)]
    pub no_plugins: bool,
    /// Load plugins into this process, not each into its own
    #[arg(long)]
    pub plugins_in_process: bool,
    /// Open the project with every plugin offline (:plugins.online)
    #[arg(long)]
    pub plugins_offline: bool,
    /// Write the time of each step of the start to FILE, as Neovim's --startuptime
    #[arg(long, value_name = "FILE")]
    pub startuptime: Option<PathBuf>,
}

impl Run {
    pub(crate) fn script_path(&self) -> Option<PathBuf> {
        self.script.first().map(PathBuf::from)
    }

    pub(crate) fn script_args(&self) -> Vec<String> {
        self.script.iter().skip(1).cloned().collect()
    }
}

/// Where `ctl` and `attach` find the instance.
#[derive(Args, Debug, Default)]
#[command(next_help_heading = "Connection")]
pub(crate) struct Connect {
    /// The socket of the instance (default: $PAW_SOCKET, else the only
    /// instance that runs)
    #[arg(long, value_name = "PATH")]
    pub socket: Option<PathBuf>,
    /// An instance listening on the network
    #[arg(long, value_name = "HOST:PORT")]
    pub connect: Option<String>,
    /// The token for --connect (or $PAW_TOKEN)
    #[arg(long, value_name = "TOKEN")]
    pub token: Option<String>,
    /// A file that holds the token
    #[arg(long, value_name = "PATH")]
    pub token_file: Option<PathBuf>,
    /// Take the certificate it shows though another was remembered for it
    #[arg(long)]
    pub accept_certificate: bool,
    /// Connect in the clear, to one started with --no-tls
    #[arg(long)]
    pub no_tls: bool,
}

/// `paw ctl [--json] <method> [params...]`
#[derive(Args, Debug)]
pub(crate) struct Ctl {
    #[command(flatten)]
    pub connect: Connect,
    /// Print one line of JSON, {"ok": ..., "result": ...}, whatever happens
    #[arg(long)]
    pub json: bool,
    /// The method to call
    pub method: String,
    /// Each parameter is JSON, or a plain string when it is not
    #[arg(num_args = 0.., allow_hyphen_values = true, trailing_var_arg = true)]
    pub params: Vec<String>,
}

#[derive(Args, Debug, Default)]
pub(crate) struct Attach {
    #[command(flatten)]
    pub connect: Connect,
    /// Play the instance's sound on this machine (about 1 Mbit/s)
    #[arg(long)]
    pub listen_audio: bool,
    /// Write the instance's sound to a file
    #[arg(long, value_name = "FILE.WAV")]
    pub listen_audio_to: Option<PathBuf>,
}

/// `paw doctor [options]`: the options of `paw` too. It opens a sound
/// device only when an option asks for one ([`Doctor::devices`]).
#[derive(Args, Debug)]
pub(crate) struct Doctor {
    #[command(flatten)]
    pub run: Run,
    /// Length of the dropout runs
    #[arg(long, value_name = "N")]
    pub seconds: Option<String>,
    /// A plugin to test (repeatable)
    #[arg(long, value_name = "NAME")]
    pub plugin: Vec<String>,
    /// Only these checks (comma separated)
    #[arg(long, value_name = "IDS")]
    pub only: Option<String>,
    /// Open the sound devices, the input too, and let the recording check
    /// record from the input with nobody there (without it, and without
    /// --audio, --output or --input, the doctor opens no sound device)
    #[arg(long)]
    pub record: bool,
}

/// The sound devices that `paw doctor` opens: only what its options ask
/// for, so that a report never opens a device, and a microphone least of
/// all, that the user did not name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DoctorDevices {
    /// No option asks for a device: the null backend.
    None,
    /// `--audio` or `--output`: the output device, not the input.
    Output,
    /// `--record` or `--input`: the output and the input devices.
    OutputAndInput,
}

impl DoctorDevices {
    /// The word for the script of the doctor (`--devices=`).
    fn word(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Output => "output",
            Self::OutputAndInput => "all",
        }
    }
}

impl Doctor {
    /// The options the report script takes, as `--seconds=20`.
    pub(crate) fn script_args(&self) -> Vec<String> {
        let mut own = Vec::new();
        if let Some(seconds) = &self.seconds {
            own.push(format!("--seconds={seconds}"));
        }
        own.extend(self.plugin.iter().map(|p| format!("--plugin={p}")));
        if let Some(only) = &self.only {
            own.push(format!("--only={only}"));
        }
        if self.record {
            own.push("--record=yes".to_owned());
        }
        own.push(format!("--devices={}", self.devices().word()));
        own
    }

    /// The sound devices that the options ask for.
    pub(crate) fn devices(&self) -> DoctorDevices {
        if self.record || self.run.input.is_some() {
            DoctorDevices::OutputAndInput
        } else if self.run.audio.is_some() || self.run.output.is_some() {
            DoctorDevices::Output
        } else {
            DoctorDevices::None
        }
    }
}

/// The schedule clock of the process (`--clock`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
pub(crate) enum ClockChoice {
    /// Schedule time is the time on the wall.
    #[default]
    Wall,
    /// Schedule time moves only when a script waits (`paw.wait`): for tests.
    Manual,
}

impl ClockChoice {
    /// The clock of the kernel.
    pub(crate) fn clock(self) -> paw_core::clock::Clock {
        match self {
            Self::Wall => paw_core::clock::Clock::wall(),
            Self::Manual => paw_core::clock::Clock::manual(),
        }
    }
}
