//! The terminal shows paw's frame and nothing else: what plugins, libraries
//! and child processes print goes to a log, `<C-l>` draws the whole screen
//! again over text that came another way, and a panic gives the terminal
//! back before its message. paw.log keeps the lines of paw, of Lua and of
//! plugins, at the levels that `PAW_LOG` and `paw.opt.loglevel` give, and
//! `:log` shows it.

#![expect(clippy::unwrap_used, reason = "test code: a failed unwrap is a failed test")]

use std::io::Write;
use std::os::fd::AsRawFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc::Receiver;

use paw_core::rpc::Connection;
use paw_test_support::pty;
use paw_test_support::terminal::{read_in_background, visible, wait_for};
use paw_test_support::{Scratch, scratch, sealed, sealed_command};
use serde_json::json;

/// The end of a frame: paw ends each one with the end of a synchronized
/// update.
const FRAME_END: &str = "\x1b[?2026l";

/// paw in a pseudo-terminal, with what it wrote there so far. It ends
/// with the test.
struct Screen {
    child: Child,
    dir: Scratch,
    keys: std::fs::File,
    written: Receiver<Vec<u8>>,
    /// The bytes that came on the terminal, as text.
    text: String,
    socket: PathBuf,
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Screen {
    /// Start paw with no project and wait for its first frame.
    fn start(name: &str) -> Self {
        Self::start_with(name, |_, _| {})
    }

    /// The same, with what `change` does to the command first, in the
    /// test's folder.
    fn start_with(name: &str, change: impl FnOnce(&Path, &mut Command)) -> Self {
        let dir = scratch(&format!("sc-{name}"));
        let socket = dir.join("paw.sock");
        let mut command = Command::new(env!("CARGO_BIN_EXE_paw"));
        change(&dir, &mut command);
        command.args(["--clean", "--no-plugins", "--audio", "null", "--listen"]).arg(&socket);
        Self::run(command, dir, socket)
    }

    /// `paw attach` to the paw of `instance`, in a terminal and a folder of
    /// its own, after its first frame.
    fn attach(name: &str, instance: &Screen) -> Self {
        let dir = scratch(&format!("sc-{name}"));
        let mut command = Command::new(env!("CARGO_BIN_EXE_paw"));
        command.arg("attach").arg("--socket").arg(&instance.socket);
        Self::run(command, dir, instance.socket.clone())
    }

    /// Run `command` sealed in `dir`, in a pseudo-terminal, with no core
    /// dump, and wait for its first frame.
    fn run(mut command: Command, dir: Scratch, socket: PathBuf) -> Self {
        let (master, slave) = pty::pty();
        sealed::seal(&mut command, &dir);
        command.env("TERM", "xterm-256color").env("COLORTERM", "truecolor");
        pty::run_in(&mut command, &slave);
        // SAFETY: setrlimit is async-signal-safe.
        unsafe {
            command.pre_exec(|| {
                let none = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
                libc::setrlimit(libc::RLIMIT_CORE, &raw const none);
                Ok(())
            });
        }
        let child = command.spawn().expect("starting paw");
        // What paw writes is read at once, so that it never waits on a
        // full terminal.
        let written = read_in_background(master.try_clone().unwrap());
        let mut screen = Self { child, dir, keys: master, written, text: String::new(), socket };
        screen.wait_for("the first frame", |text| text.contains(FRAME_END));
        screen
    }

    /// The settings of the terminal that paw runs in.
    fn termios(&self) -> libc::termios {
        // SAFETY: a zeroed termios is valid, and tcgetattr fills it from the open master side.
        unsafe {
            let mut termios: libc::termios = std::mem::zeroed();
            assert_eq!(libc::tcgetattr(self.keys.as_raw_fd(), &raw mut termios), 0);
            termios
        }
    }

    /// Whether the terminal is in raw mode: no line editing and no echo.
    fn is_raw(&self) -> bool {
        self.termios().c_lflag & (libc::ICANON | libc::ECHO) == 0
    }

    /// The process id of paw.
    fn pid(&self) -> libc::pid_t {
        libc::pid_t::try_from(self.child.id()).expect("a process id fits a pid_t")
    }

    /// Send `signal` to paw.
    fn signal(&self, signal: libc::c_int) {
        // SAFETY: kill of the child that this test started.
        assert_eq!(unsafe { libc::kill(self.pid(), signal) }, 0);
    }

    /// Wait until paw stops, as a shell waits for a job.
    fn wait_for_stop(&self) {
        let mut status = 0;
        // SAFETY: waitpid of the child that this test started.
        let pid = unsafe { libc::waitpid(self.pid(), &raw mut status, libc::WUNTRACED) };
        assert!(pid > 0 && libc::WIFSTOPPED(status), "paw stops: status {status:#x}");
    }

    /// The control socket. paw listens on it before it draws the first
    /// frame.
    fn connect(&self) -> Connection {
        Connection::unix(&self.socket).expect("paw listens before its first frame")
    }

    /// Read what paw writes on the terminal until `done` holds of all of
    /// it. The stall guard of the test runner ends a wait that never ends.
    fn wait_for(&mut self, what: &str, done: impl Fn(&str) -> bool) {
        wait_for(&self.written, &mut self.text, what, done);
    }

    /// The log that takes what the process and its children print.
    fn log(&self) -> String {
        std::fs::read_to_string(self.dir.join("xdg/cache/paw/stderr.log")).unwrap_or_default()
    }

    /// paw.log of this run, in the state folder.
    fn paw_log(&self) -> String {
        std::fs::read_to_string(self.dir.join("xdg/state/paw/paw.log")).unwrap_or_default()
    }

    /// Type `keys` on the terminal and wait until a frame after them shows
    /// `shown`.
    fn type_until(&mut self, keys: &str, shown: &str) {
        let before = self.text.len();
        self.keys.write_all(keys.as_bytes()).unwrap();
        self.wait_for(shown, |text| visible(&text[before..]).contains(shown));
    }
}

/// Wait until the frame drawn after `mark` shows on the message line: the
/// terminal then has everything that paw wrote before it.
fn sync(screen: &mut Screen, c: &mut Connection, mark: &str) {
    c.call("eval", json!(["paw.notify(...)", mark])).unwrap();
    screen.wait_for("the mark", |text| visible(text).contains(mark));
}

#[test]
fn what_plugins_libraries_and_child_processes_print_goes_to_the_log_and_not_on_the_screen() {
    let mut screen = Screen::start("print");
    let mut c = screen.connect();
    // As a library in the process writes, and as a plugin host or a helper
    // that inherits the descriptors does.
    let print = "io.stdout:write('stray-out\\n') io.stdout:flush() io.stderr:write('stray-err\\n') \
                 os.execute('echo stray-child; echo stray-child-err >&2')";
    c.call("eval", json!([print])).unwrap();
    sync(&mut screen, &mut c, "after-the-print");
    assert!(!screen.text.contains("stray"), "nothing printed reaches the terminal:\n{:?}", screen.text);
    let log = screen.log();
    for line in ["stray-out", "stray-err", "stray-child", "stray-child-err"] {
        assert!(log.contains(line), "{line} is in the log:\n{log}");
    }
}

/// A device written in Lua runs in a plugin host, as a plugin does.
const PRINTER: &str = r#"
io.stdout:write("host-out\n")
io.stdout:flush()
io.stderr:write("host-err\n")
local dsp = require("paw.dsp")
local dev = dsp.device { name = "Printer" }
function dev.process(b) end
return dev
"#;

#[test]
fn what_a_plugin_host_prints_goes_to_paw_log_with_the_name_of_the_plugin() {
    let mut screen = Screen::start("host");
    let mut c = screen.connect();
    let devices = screen.dir.join("devices");
    std::fs::create_dir_all(&devices).unwrap();
    std::fs::write(devices.join("printer.lua"), PRINTER).unwrap();
    let add = "paw.luadev.add_dir(...) paw.add_part({ name = 'P' }):add_device('lua:printer')";
    c.call("eval", json!([add, devices.to_string_lossy()])).unwrap();
    // The reader of the host's pipe writes to the log on a thread of its
    // own: each round trip lets it go on.
    while !(screen.paw_log().contains("INFO  plugin: Printer: host-out")
        && screen.paw_log().contains("INFO  plugin: Printer: host-err"))
    {
        c.call("eval", json!(["return true"])).unwrap();
    }
    sync(&mut screen, &mut c, "after-the-host");
    assert!(!screen.text.contains("host-out") && !screen.text.contains("host-err"), "not on the screen:\n{:?}", screen.text);
}

#[test]
fn with_no_log_paw_starts_and_says_that_plugin_output_can_come_on_the_screen() {
    // A cache folder that cannot be made: its path is a file.
    let mut screen = Screen::start_with("nolog", |dir, command| {
        std::fs::write(dir.join("cache"), "").unwrap();
        command.env("XDG_CACHE_HOME", dir.join("cache"));
    });
    screen.wait_for("the message", |text| visible(text).contains("no log for the output of plugins"));
}

#[test]
fn ctrl_l_clears_the_terminal_and_draws_each_cell_again() {
    let mut screen = Screen::start("redraw");
    let mut c = screen.connect();
    // Text that comes on the terminal another way: a program that writes
    // to the terminal itself.
    c.call("eval", json!(["os.execute('printf stray-tty > /dev/tty')"])).unwrap();
    screen.wait_for("the stray text", |text| text.contains("stray-tty"));
    let before = screen.text.len();
    screen.keys.write_all(b"\x0c").unwrap();
    screen.wait_for("a frame after the key", |text| text[before..].contains(FRAME_END));
    let after = &screen.text[before..];
    let cleared = after.find("\x1b[2J").expect("the terminal is cleared");
    let shown = visible(&after[cleared..]);
    assert!(shown.contains("NOR"), "the whole screen is written again, the status line too:\n{shown}");
}

#[test]
fn a_terminal_that_takes_a_new_size_gets_a_whole_frame_of_that_size() {
    let mut screen = Screen::start("resize");
    let before = screen.text.len();
    let size = libc::winsize { ws_row: 20, ws_col: 60, ws_xpixel: 0, ws_ypixel: 0 };
    // SAFETY: TIOCSWINSZ on the open master side, with a winsize that lives through the call.
    assert_eq!(unsafe { libc::ioctl(screen.keys.as_raw_fd(), libc::TIOCSWINSZ, &raw const size) }, 0);

    screen.wait_for("a frame of the new size", |text| {
        text[before..].find("\x1b[2J").is_some_and(|cleared| text[before + cleared..].contains(FRAME_END))
    });
    let after = &screen.text[before..];
    let frame = &after[after.find("\x1b[2J").expect("the terminal is cleared")..];

    assert!(frame.contains("\x1b[20;"), "the last row is row 20:\n{frame:?}");
    assert!(!frame.contains("\x1b[30;"), "no row of the old size:\n{frame:?}");
}

/// Whether an SGR sequence in `text` sets the parameter `param`, as one
/// of its parameters.
fn sets(text: &str, param: &str) -> bool {
    text.split("\x1b[").filter_map(|sgr| sgr.split_once('m')).any(|(params, _)| {
        params.chars().all(|c| c.is_ascii_digit() || c == ';') && params.split(';').any(|p| p == param)
    })
}

/// paw's own background, `#101216`, as SGR.
const OWN_BACKGROUND: &str = "48;2;16;18;22";

#[test]
fn a_terminal_that_does_not_say_its_colours_shows_its_own_background_and_termpalette_flips_to_paws() {
    let mut screen = Screen::start("palette");
    assert!(!screen.text.contains(OWN_BACKGROUND), "the screen is in the terminal's background:\n{:?}", screen.text);
    assert!(screen.text.contains("48;2;22;25;31"), "the chrome in paw's tint, as the terminal said no colours:\n{:?}", screen.text);

    let before = screen.text.len();
    screen.type_until(":set termpalette!\r", "termpalette = false");
    assert!(screen.text[before..].contains(OWN_BACKGROUND), "paw's own background:\n{:?}", &screen.text[before..]);

    let before = screen.text.len();
    screen.type_until(":set termpalette!\r", "termpalette = true");
    let after: String = screen.text[before..]
        .split_inclusive(FRAME_END)
        .skip_while(|frame| !visible(frame).contains("termpalette = true"))
        .collect();
    assert!(sets(&after, "49") && !after.contains(OWN_BACKGROUND), "the terminal's background again (SGR 49):\n{after:?}");
}

#[test]
fn a_panic_gives_the_terminal_back_and_prints_its_message_there() {
    let mut screen = Screen::start("panic");
    let mut c = screen.connect();
    // The program ends in the call, so it has no answer.
    let _ = c.call("eval", json!(["paw.api.test_panic('a bug for the screen test')"]));
    screen.wait_for("the message of the panic", |text| text.contains("a bug for the screen test"));
    let message = screen.text.find("a bug for the screen test").unwrap();
    assert!(screen.text[..message].contains("\x1b[?1049l"), "the normal screen comes back before the message");
}

#[test]
fn a_panic_leaves_its_message_its_backtrace_and_the_detail_before_it_in_paw_log() {
    let mut screen = Screen::start("panic-log");
    let mut c = screen.connect();
    c.call("eval", json!(["paw.api.log('the detail before', 'debug')"])).unwrap();
    let _ = c.call("eval", json!(["paw.api.test_panic('a bug for the log')"]));
    screen.wait_for("where the log is", |text| text.contains("the log of this run is"));
    let log = screen.paw_log();
    let detail = log.find("DEBUG lua: the detail before").expect("the flight recorder is in the log");
    let panic = log.find("ERROR panic: ").expect("the panic is in the log");
    assert!(detail < panic, "the detail comes before the panic:\n{log}");
    assert!(log[panic..].contains("a bug for the log") && log[panic..].contains("end_program"), "with its backtrace:\n{log}");
}

#[test]
fn paw_log_has_the_start_and_the_lines_of_lua_at_the_levels_of_loglevel() {
    let mut screen = Screen::start("levels");
    let mut c = screen.connect();
    let say = "paw.api.log('info-before') paw.opt.loglevel = 'warn,undo=info' \
               paw.api.log('info-after') paw.api.log('warn-after', 'warn') \
               paw.api.log('kept-detail', 'debug') paw.notify('a failure', 'error')";
    c.call("eval", json!([say])).unwrap();
    let log = screen.paw_log();
    assert!(log.contains("INFO  start: paw ") && log.contains("INFO  lua: sound: "), "the start header:\n{log}");
    // An error writes the detail that the file left out before it.
    let recorder = log.find("---- flight recorder").expect("the flight recorder is in the log");
    let (before, dump) = log.split_at(recorder);
    assert!(before.contains("info-before") && !before.contains("info-after") && before.contains("WARN  lua: warn-after"), "{log}");
    let detail = dump.find("DEBUG lua: kept-detail").expect("the detail is in the flight recorder");
    assert!(dump.contains("info-after") && detail < dump.find("ERROR lua: a failure").unwrap(), "{log}");
    sync(&mut screen, &mut c, "after-the-levels");
}

#[test]
fn paw_log_wins_over_loglevel() {
    let screen = Screen::start_with("paw-log", |_, command| {
        command.env("PAW_LOG", "error");
    });
    let mut c = screen.connect();
    c.call("eval", json!(["paw.opt.loglevel = 'debug' paw.api.log('not-written', 'warn')"])).unwrap();
    let log = screen.paw_log();
    assert!(!log.contains("not-written") && !log.contains("INFO  start"), "{log}");
}

#[test]
fn two_sessions_at_once_each_keep_their_own_log() {
    let first = Screen::start("log-a");
    let xdg = first.dir.join("xdg");
    let second = Screen::start_with("log-b", |_, command| {
        command.env("XDG_STATE_HOME", xdg.join("state")).env("XDG_CACHE_HOME", xdg.join("cache"));
    });
    first.connect().call("eval", json!(["paw.api.log('from-first')"])).unwrap();
    let mut c = second.connect();
    c.call("eval", json!(["paw.api.log('from-second')"])).unwrap();
    let files = c.call("eval", json!(["local f = paw.api.log_files() return f.current .. ' ' .. f.stderr"])).unwrap();
    let state = xdg.join("state/paw");
    let read = |name: &str| std::fs::read_to_string(state.join(name)).unwrap_or_default();
    // The second session did not rotate the log that the first writes.
    assert!(!state.join("paw.log.1").exists(), "paw.log of the first session was renamed");
    assert!(read("paw.log").contains("from-first") && !read("paw.log").contains("from-second"), "{}", read("paw.log"));
    assert!(read("paw.2.log").contains("from-second") && !read("paw.2.log").contains("from-first"), "{}", read("paw.2.log"));
    let files = files.to_string();
    assert!(files.contains("paw/paw.2.log ") && files.contains("stderr.2.log"), ":log of the second session: {files}");
}

#[test]
fn log_dump_writes_the_detail_that_the_file_left_out() {
    let mut screen = Screen::start("log-dump");
    screen.connect().call("eval", json!(["paw.api.log('kept-detail', 'debug')"])).unwrap();
    assert!(!screen.paw_log().contains("kept-detail"));
    screen.type_until(":log dump\r", "flight recorder");
    let log = screen.paw_log();
    let dump = log.find("---- flight recorder").expect("a dump in the log");
    assert!(log[dump..].contains("DEBUG lua: kept-detail"), "{log}");
}

#[test]
fn an_error_that_ends_paw_is_said_once() {
    let dir = scratch("sc-once");
    let mut paw = sealed_command(env!("CARGO_BIN_EXE_paw"), &dir);
    paw.args(["--clean", "--no-plugins", "--audio", "null", "-l", "no-such-script.lua"]);
    let out = paw.output().unwrap();
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success());
    assert_eq!(said.matches("no-such-script.lua").count(), 1, "{said}");
}

#[test]
fn a_project_that_does_not_open_at_the_start_shows_why_and_recover_in_place_of_the_welcome() {
    let mut screen = Screen::start_with("broken-song", |dir, command| {
        let song = dir.join("song");
        std::fs::create_dir_all(&song).unwrap();
        std::fs::write(song.join("project.toml"), "{ broken").unwrap();
        std::fs::write(song.join("project.toml.bak"), "").unwrap();
        command.arg(&song);
    });
    screen.wait_for("the page in place of the parts", |text| {
        let shown = visible(text);
        shown.contains("did not open") || shown.contains("A new project")
    });
    let shown = visible(&screen.text);
    assert!(shown.contains("song did not open"), "the name of the project and that it did not open: {shown}");
    assert!(shown.contains(":recover") && shown.contains("its place, such as its backup"), "{shown}");
    assert!(!shown.contains("A new project"), "{shown}");
}

#[test]
fn log_shows_this_run_and_log_bang_the_run_before() {
    let mut screen = Screen::start_with("log-cmd", |dir, _| {
        let state = dir.join("xdg/state/paw");
        std::fs::create_dir_all(&state).unwrap();
        std::fs::write(state.join("paw.log"), "a line of the run before\n").unwrap();
    });
    screen.type_until(":log\r", "Log of this run");
    assert!(visible(&screen.text).contains("start:"), "the header of this run shows");
    screen.type_until(":log!\r", "a line of the run before");
}

/// The end of what paw writes when it gives the terminal back: the normal
/// screen, then the cursor shown.
const GIVEN_BACK: &str = "\x1b[?1049l\x1b[?25h";

#[test]
fn a_crash_signal_gives_the_terminal_back_and_still_ends_paw_with_that_signal() {
    for (name, signal) in [("abrt", libc::SIGABRT), ("segv", libc::SIGSEGV)] {
        let mut screen = Screen::start(name);
        assert!(screen.is_raw(), "{name}: raw mode while paw runs");
        let before = screen.text.len();
        screen.signal(signal);
        screen.wait_for("the terminal given back", |text| text[before..].contains(GIVEN_BACK));
        let status = screen.child.wait().unwrap();
        assert_eq!(status.signal(), Some(signal), "{name}: paw ends with the signal");
        let after = &screen.text[before..];
        assert!(after.contains("\x1b[?1000l") && after.contains("\x1b[?1003l"), "{name}: the pointer is not reported:\n{after:?}");
        assert!(after.contains("\x1b[?2004l"), "{name}: pasting is not reported:\n{after:?}");
        assert!(!screen.is_raw(), "{name}: the terminal is out of raw mode");
    }
}

/// Continue paw after a stop, with the terminal in the settings that a
/// shell gives it, and check that paw draws the whole frame again in raw
/// mode.
fn continue_draws_the_whole_frame(screen: &mut Screen) {
    let mut cooked = screen.termios();
    cooked.c_lflag |= libc::ICANON | libc::ECHO;
    // SAFETY: the termios that tcgetattr gave, on the open master side.
    assert_eq!(unsafe { libc::tcsetattr(screen.keys.as_raw_fd(), libc::TCSANOW, &raw const cooked) }, 0);
    let before = screen.text.len();
    screen.signal(libc::SIGCONT);
    screen.wait_for("a frame after the continue", |text| text[before..].contains(FRAME_END));
    let after = &screen.text[before..];
    let entered = after.find("\x1b[?1049h").expect("the alternate screen again");
    let cleared = after[entered..].find("\x1b[2J").expect("the terminal is cleared");
    let shown = visible(&after[entered + cleared..]);
    assert!(shown.contains("NOR"), "the whole frame is written again, the status line too:\n{shown}");
    assert!(after[entered..].contains("\x1b[?1000h"), "the pointer is reported again:\n{after:?}");
    assert!(screen.is_raw(), "raw mode again");
}

#[test]
fn a_stop_and_a_continue_draw_the_whole_frame_again_in_raw_mode() {
    let mut screen = Screen::start("stop");
    screen.signal(libc::SIGSTOP);
    screen.wait_for_stop();
    continue_draws_the_whole_frame(&mut screen);
}

#[test]
fn a_terminal_stop_gives_the_terminal_back_and_the_continue_takes_it_again() {
    let mut screen = Screen::start("tstp");
    let before = screen.text.len();
    screen.signal(libc::SIGTSTP);
    screen.wait_for_stop();
    screen.wait_for("the terminal given back", |text| text[before..].contains(GIVEN_BACK));
    assert!(!screen.is_raw(), "out of raw mode while stopped");
    continue_draws_the_whole_frame(&mut screen);
}

#[test]
fn a_panic_in_paw_attach_gives_the_terminal_back_and_prints_its_message_there() {
    let instance = Screen::start("attach-panic");
    let mut attached = Screen::attach("attached-panic", &instance);
    let push = "for _, id in ipairs(paw.api.rpc_clients()) do paw.api.rpc_push(id, 'test.panic', { why = 'a bug in paw attach' }) end";
    instance.connect().call("eval", json!([push])).unwrap();
    attached.wait_for("the message of the panic", |text| text.contains("a bug in paw attach"));
    let message = attached.text.find("a bug in paw attach").unwrap();
    assert!(attached.text[..message].contains(GIVEN_BACK), "the normal screen comes back before the message");
    assert!(!attached.is_raw(), "the terminal is out of raw mode");
}
