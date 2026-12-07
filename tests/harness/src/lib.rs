//! The Lua suite as tests of cargo-nextest.
//!
//! `tests/suite.lua` is the runner. It runs the test files of one part in
//! one paw. A part is a file of `tests/`, or all the test files of one
//! extension. This crate gives each part to nextest as one test, so that
//! nextest gives the parallelism, the limits of `.config/nextest.toml`,
//! the timeouts and the reports. Each part runs in a paw of its own,
//! through `tests/tools/run.sh`, which gives the sealed environment of
//! `tests/tools/env.sh`.

// The harness is test code: it tells the person at the terminal what it
// waits for, as a test does.
#![expect(clippy::print_stderr, reason = "test code: the harness of the suite prints to the terminal of the run")]

use std::collections::HashSet;
use std::env;
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::os::fd::{AsFd as _, AsRawFd as _, OwnedFd};
use std::os::unix::process::{CommandExt as _, ExitStatusExt as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};
use std::sync::Arc;
use std::time::Duration;

mod limit;
mod slot;
use limit::{Budget, Clock as _, SystemClock, Timing};
use slot::Slots;

/// Set in the environment of each paw of a run. A command that runs the
/// suite refuses to start when it is set: a test that starts the suite
/// again would start processes without end.
pub const IN_SUITE: &str = "PAW_TEST_IN_SUITE";

/// The path of this binary, in the environment of each paw of a run.
const HARNESS: &str = "PAW_TEST_HARNESS";

/// The words of `tests/tools/suite.sh only`, one on each line. A test runs
/// when its name holds one of them.
const WORDS: &str = "PAW_TEST_WORDS";

/// Set to 1 by the person who runs the suite, or by the nightly `grouped`
/// job of `.github/workflows/extended-tests.yml`: the parts that are not in
/// `ALONE` run in groups that share one paw. Not set: each part runs in a
/// paw of its own.
const GROUPS: &str = "PAW_TEST_GROUPS";

/// The file in the folder of a group that names its parts, one on each
/// line. `tests/tools/suite.sh` finds the groups by it.
const GROUP_MARKER: &str = "group-parts";

/// The parts that run in a paw of their own when the parts run in groups,
/// one on each line (`#` starts a line of text).
const ALONE: &str = include_str!("../alone.txt");

/// The most parts of one group. A paw takes about 1.6 s to start, and the
/// tests of a small part take less than 1 s.
const GROUP_SIZE: usize = 8;

/// The plugin folders of `tests/tools/suite.sh plugins`. When it is set,
/// each paw scans the plugins that tests/tools/env.sh gives it.
const WITH_PLUGINS: &str = "PAW_TEST_WITH_PLUGINS";

/// The line of the pass on the manual clock that gives the number of live
/// tests of the part that it selected (tests/suite.lua).
const LIVE_LINE: &str = "live tests: ";

/// The limit of the data memory of each paw of a run, in kB (the value of
/// `ulimit -d`, which is `RLIMIT_DATA`). The address space is not limited:
/// Wasm devices reserve much of it.
const MEMORY: &str = "PAW_TEST_MEMORY";

/// The limit when `PAW_TEST_MEMORY` is not set: 4 GB. The largest part
/// that works well uses about 2.1 GB.
const DEFAULT_MEMORY_KB: u64 = 4_000_000;

/// The file in the folder of a part that holds its peak memory in kB.
pub const PEAK_FILE: &str = "peak-kb";

/// The file in the folder of a part with three numbers in ms: the wait for
/// its slot, the time that its paws ran, and the CPU time of its paws.
pub const TIMES_FILE: &str = "times-ms";

/// The lines that the message of a failed part keeps after each line that
/// starts with `FAIL`: the reason of the failure.
const FAIL_CONTEXT: usize = 8;

/// The two passes of a part (tests/suite.lua). The tests run on the manual
/// clock and the stepped audio backend. The live tests, which need real
/// time, run after them in a second paw on the wall clock.
#[derive(Clone, Copy)]
enum Pass {
    Manual,
    Live,
}

impl Pass {
    fn name(self) -> &'static str {
        match self {
            Self::Manual => "the pass on the manual clock",
            Self::Live => "the live pass",
        }
    }
}

/// How the paw of one pass ended.
struct End {
    pass: Pass,
    pid: u32,
    status: ExitStatus,
}

impl End {
    fn passed(&self) -> bool {
        self.status.success()
    }

    /// The line of a failed part that tells how its paw ended: the exit
    /// status, or the signal that stopped it and the place of a core dump.
    /// A paw can print that all its tests passed and still end badly.
    fn describe(&self) -> String {
        let how = match (self.status.code(), self.status.signal()) {
            (Some(code), _) => format!("ended with the exit status {code}"),
            (None, Some(signal)) => {
                let name = signal_name(signal).map_or_else(String::new, |name| format!(" ({name})"));
                let core = if self.status.core_dumped() {
                    format!(
                        ", and the kernel kept a core dump: `coredumpctl info {}` shows it, \
                         or /proc/sys/kernel/core_pattern names its place",
                        self.pid
                    )
                } else {
                    String::new()
                };
                format!("was stopped by the signal {signal}{name}{core}")
            }
            (None, None) => format!("ended with the wait status {}", self.status.into_raw()),
        };
        format!("paw (pid {}) of {} {how}", self.pid, self.pass.name())
    }
}

/// The name of a signal that can end a paw.
fn signal_name(signal: i32) -> Option<&'static str> {
    Some(match signal {
        libc::SIGHUP => "SIGHUP",
        libc::SIGINT => "SIGINT",
        libc::SIGQUIT => "SIGQUIT",
        libc::SIGILL => "SIGILL",
        libc::SIGTRAP => "SIGTRAP",
        libc::SIGABRT => "SIGABRT",
        libc::SIGBUS => "SIGBUS",
        libc::SIGFPE => "SIGFPE",
        libc::SIGKILL => "SIGKILL",
        libc::SIGUSR1 => "SIGUSR1",
        libc::SIGSEGV => "SIGSEGV",
        libc::SIGUSR2 => "SIGUSR2",
        libc::SIGPIPE => "SIGPIPE",
        libc::SIGALRM => "SIGALRM",
        libc::SIGTERM => "SIGTERM",
        libc::SIGXCPU => "SIGXCPU",
        libc::SIGXFSZ => "SIGXFSZ",
        libc::SIGSYS => "SIGSYS",
        _ => return None,
    })
}

/// One run of the suite: the checkout, the folder of its files, the slots
/// of the machine, the words that select the tests, and whether paw scans
/// the test plugins.
#[derive(Clone)]
pub struct Suite {
    root: PathBuf,
    scratch: PathBuf,
    words: Option<String>,
    groups: bool,
    with_plugins: bool,
    memory_kb: Result<u64, String>,
    slots: Slots,
    limit: Result<Duration, String>,
    clock: Arc<SystemClock>,
}

impl Suite {
    /// The suite of this checkout. `PAW_ROOT` gives the checkout, as
    /// tests/tools/env.sh sets it, `PAW_TEST_SCRATCH` the folder of the
    /// run, `PAW_TEST_WORDS` the words, and `PAW_TEST_WITH_PLUGINS` the
    /// folders of the test plugins.
    #[must_use]
    pub fn from_env() -> Self {
        // Canonical, so that the scratch path has no `..`: paw gives the
        // canonical path of a folder, and a test compares against it.
        let root = env::var_os("PAW_ROOT").map_or_else(
            || Path::new(env!("CARGO_MANIFEST_DIR")).join("../.."),
            PathBuf::from,
        );
        let root = root.canonicalize().unwrap_or(root);
        let scratch = env::var_os("PAW_TEST_SCRATCH")
            .map_or_else(|| root.join("target/test-scratch"), PathBuf::from);
        let words = env::var(WORDS)
            .ok()
            .filter(|words| !words.trim().is_empty());
        Self {
            root,
            scratch,
            words,
            groups: env::var_os(GROUPS).is_some_and(|value| value == "1"),
            with_plugins: env::var_os(WITH_PLUGINS).is_some_and(|folders| !folders.is_empty()),
            memory_kb: memory_from(env::var(MEMORY).ok().as_deref()),
            slots: Slots::from_env(),
            limit: limit::limit_env(),
            clock: Arc::new(SystemClock::new()),
        }
    }

    /// The tests of the run: the parts of the suite, in the order of
    /// tests/suite.lua. With words, a paw loads the test files and gives
    /// only the parts that hold a test whose name holds a word. With
    /// `PAW_TEST_GROUPS=1` and no words, a test is a part of `ALONE`, or a
    /// group of other parts that share a paw (`grouped`).
    ///
    /// # Errors
    ///
    /// The message of a paw that did not list the parts, for example a
    /// binary that is older than the runtime.
    pub fn tests(&self) -> Result<Vec<String>, String> {
        match &self.words {
            None if self.groups => Ok(grouped(parts_in(&self.root), ALONE)),
            None => Ok(parts_in(&self.root)),
            Some(words) => self.parts_with(words),
        }
    }

    /// The parts that hold a test of the words: a paw prints one line
    /// `part<tab><part>` for each of them.
    fn parts_with(&self, words: &str) -> Result<Vec<String>, String> {
        let _slot = self.slots.take()?;
        let scratch = self.fresh_folder("list")?;
        let out = scratch.join("list.out");
        let status = self
            .paw(&scratch, &out, Pass::Manual, None)?
            .env("PAW_TEST_LIST", "1")
            .status();
        let printed = fs::read_to_string(&out).unwrap_or_default();
        match status {
            Ok(status) if status.success() => {
                show_errors(&out, 0);
                Ok(printed
                    .lines()
                    .filter_map(|line| line.strip_prefix("part\t"))
                    .map(str::to_owned)
                    .collect())
            }
            Ok(_) => {
                let errors = fs::read_to_string(error_path(&out)).unwrap_or_default();
                let limit = match (&self.memory_kb, pass_ran_out_of_memory(&out)) {
                    (Ok(kb), true) => format!("{}\n", memory_message(*kb)),
                    _ => String::new(),
                };
                Err(format!(
                    "{limit}paw did not list the parts of the words {words:?}:\n{printed}{errors}"
                ))
            }
            Err(error) => Err(format!("cannot start tests/tools/run.sh: {error}")),
        }
    }

    /// Run the tests of `part`, a part or a group of parts with a space
    /// between them: the pass on the manual clock, then the live pass when
    /// the part has live tests. The output of both is in
    /// `<scratch>/parts/<part>/suite.out`.
    ///
    /// # Errors
    ///
    /// The tests that failed, with their reasons, and the path of the
    /// whole output.
    pub fn run(&self, part: &str) -> Result<(), String> {
        let limit = self.limit.clone()?;
        // The slot holds for both passes: a part runs one paw at a time.
        // The limit counts from the moment it is taken.
        limit::with_slot(&self.slots, self.clock.as_ref(), limit, |budget, timing| {
            self.run_with_slot(part, budget, timing)
        })?
    }

    fn run_with_slot(&self, part: &str, budget: &Budget, timing: &Timing) -> Result<(), String> {
        let scratch = self.fresh_folder(&format!("parts/{}", group_folder_name(part)))?;
        if part.contains(char::is_whitespace) {
            let marker = scratch.join(GROUP_MARKER);
            fs::write(&marker, part.split_whitespace().collect::<Vec<_>>().join("\n") + "\n")
                .map_err(|error| format!("cannot write {}: {error}", marker.display()))?;
        }
        let out = scratch.join("suite.out");
        let started = self.clock.now();
        let manual = self.pass(part, &scratch, &out, Pass::Manual, budget);
        let printed = fs::read_to_string(&out).unwrap_or_default();
        let live = match &manual {
            Ok(_) if live_tests(&printed) > 0 => self.pass(part, &scratch, &out, Pass::Live, budget).map(Some),
            _ => Ok(None),
        };
        let _ = fs::write(scratch.join(PEAK_FILE), peak_memory_kb().to_string());
        let _ = fs::write(
            scratch.join(TIMES_FILE),
            format!(
                "{} {} {}\n",
                timing.waited.as_millis(),
                self.clock.now().saturating_sub(started).as_millis(),
                children_cpu_ms()
            ),
        );
        let ends = match (manual, live) {
            (Ok(manual), Ok(live)) => [Some(manual), live],
            (Err(message), _) | (_, Err(message)) => {
                return Err(format!("{message}\nthe whole output: {}", out.display()));
            }
        };
        let bad: Vec<String> = ends.iter().flatten().filter(|end| !end.passed()).map(End::describe).collect();
        if bad.is_empty() {
            return Ok(());
        }
        let printed = fs::read_to_string(&out).unwrap_or_default();
        let limit = match (&self.memory_kb, pass_ran_out_of_memory(&out)) {
            (Ok(kb), true) => format!("{}\n", memory_message(*kb)),
            _ => String::new(),
        };
        Err(format!(
            "{limit}{}\n{}\nthe whole output: {}",
            failures(&printed),
            bad.join("\n"),
            out.display()
        ))
    }

    /// Run one pass of `part`. Gives how its paw ended. When it ended
    /// badly, the end is also the last line of the errors of the part, so
    /// that the folder of the part keeps it.
    fn pass(
        &self,
        part: &str,
        scratch: &Path,
        out: &Path,
        pass: Pass,
        budget: &Budget,
    ) -> Result<End, String> {
        let shown = fs::metadata(error_path(out)).map_or(0, |meta| meta.len());
        let result = match self.paw(scratch, out, pass, Some(part))?.process_group(0).spawn() {
            Ok(mut child) => {
                let pid = child.id();
                budget.wait(&mut child).map(|status| End { pass, pid, status })
            }
            Err(error) => Err(format!("cannot start paw for {part}: {error}")),
        };
        if let Ok(end) = &result
            && !end.passed()
            && let Ok(mut errors) = OpenOptions::new().append(true).open(error_path(out))
        {
            let _ = writeln!(errors, "suite: {}", end.describe());
        }
        show_errors(out, shown);
        result
    }

    /// A paw of the suite in the sealed environment, with the folders of
    /// `scratch`. Its output goes to `out`, and its errors to the file next
    /// to it (`error_path`), which the harness reads for the memory abort and
    /// then shows on its own error output. The paw also holds a copy of the
    /// error output of this test, so that a process that paw leaves behind
    /// holds it open and nextest reports the leak.
    fn paw(
        &self,
        scratch: &Path,
        out: &Path,
        pass: Pass,
        part: Option<&str>,
    ) -> Result<Command, String> {
        let memory_kb = self.memory_kb.clone()?;
        let mut command = limited_command(memory_kb);
        command.arg(self.root.join("tests/tools/run.sh")).arg("--clean");
        if !self.with_plugins {
            command.arg("--no-plugins");
        }
        match pass {
            Pass::Manual => {
                command
                    .args(["--clock", "manual", "--audio", "step"])
                    .env_remove("PAW_TEST_LIVE");
            }
            Pass::Live => {
                command.env("PAW_TEST_LIVE", "1");
            }
        }
        command.arg("-l").arg("tests/suite.lua");
        if let Some(words) = &self.words {
            command.arg(words);
        }
        match part {
            Some(part) => command.env("PAW_TEST_PART", part),
            None => command.env_remove("PAW_TEST_PART"),
        };
        let file = output_file(out, pass)
            .map_err(|error| format!("cannot write {}: {error}", out.display()))?;
        // tests/runner.lua runs this binary to check its guard and its list
        // of the parts.
        if let Ok(harness) = env::current_exe() {
            command.env(HARNESS, harness);
        }
        let errors = error_file(out, pass)
            .map_err(|error| format!("cannot write {}: {error}", error_path(out).display()))?;
        let leak_guard = std::io::stderr()
            .as_fd()
            .try_clone_to_owned()
            .map_err(|error| format!("cannot copy the error output: {error}"))?;
        paw_test_support::sealed::seal_terminal(&mut command);
        limit::die_with_parent(&mut command);
        command
            .env_remove("PAW_TEST_LIST")
            .env("PAW_TEST_SCRATCH", scratch)
            .env(IN_SUITE, "1")
            .stdout(file)
            .stderr(errors);
        hold_open(&mut command, leak_guard);
        Ok(command)
    }

    /// An empty folder of the run (the files of an earlier run go).
    fn fresh_folder(&self, name: &str) -> Result<PathBuf, String> {
        let folder = self.scratch.join(name);
        match fs::remove_dir_all(&folder) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                return Err(format!("cannot empty {}: {error}", folder.display()));
            }
            _ => {}
        }
        fs::create_dir_all(&folder)
            .map_err(|error| format!("cannot make {}: {error}", folder.display()))?;
        Ok(folder)
    }
}

/// The limit in kB that the value of `PAW_TEST_MEMORY` gives.
fn memory_from(value: Option<&str>) -> Result<u64, String> {
    let Some(value) = value.filter(|value| !value.trim().is_empty()) else {
        return Ok(DEFAULT_MEMORY_KB);
    };
    value
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|kb| *kb > 0)
        .ok_or_else(|| format!("{MEMORY} is {value:?}: give a number of kB, for example 4000000"))
}

/// A `sh` that sets the data limit of `ulimit -d` and then runs the rest of
/// the arguments (`sh <script>`). The limit is for the paw and its children
/// only: this process and `tests/tools/run.sh` used by hand have none.
fn limited_command(memory_kb: u64) -> Command {
    let mut command = Command::new("sh");
    command
        .args(["-c", r#"ulimit -d "$0" && exec "$@""#])
        .arg(memory_kb.to_string())
        .arg("sh");
    command
}

/// The most memory in kB that one process of the paws that this process
/// waited for used (`ru_maxrss`). A part runs in a process of its own
/// (nextest), so this is the peak of its paw.
fn peak_memory_kb() -> u64 {
    u64::try_from(children_usage().ru_maxrss).unwrap_or(0)
}

/// The CPU time in ms (user and system) of the paws that this process
/// waited for.
fn children_cpu_ms() -> u64 {
    let usage = children_usage();
    let ms = |time: libc::timeval| {
        u64::try_from(time.tv_sec).unwrap_or(0) * 1000 + u64::try_from(time.tv_usec).unwrap_or(0) / 1000
    };
    ms(usage.ru_utime) + ms(usage.ru_stime)
}

/// What the children that this process waited for used (zeros when the
/// call fails).
fn children_usage() -> libc::rusage {
    // SAFETY: `getrusage` writes one `rusage` through the pointer, which is a
    // zeroed value of the right type that lives for the whole call.
    unsafe {
        let mut usage: libc::rusage = std::mem::zeroed();
        if libc::getrusage(libc::RUSAGE_CHILDREN, &raw mut usage) != 0 {
            return std::mem::zeroed();
        }
        usage
    }
}

/// Whether the output tells that paw could not get memory: the allocator
/// of Rust names the size that it could not get, and LuaJIT says "not
/// enough memory".
fn ran_out_of_memory(printed: &str) -> bool {
    printed.contains("memory allocation of") || printed.contains("not enough memory")
}

fn memory_message(memory_kb: u64) -> String {
    format!(
        "paw ran out of memory: the limit of a paw of the suite is {memory_kb} kB ({MEMORY}). \
         A test that needs more, or code that allocates without end, stops here."
    )
}

/// The file of the output of a pass: the live pass adds to the output of
/// the pass before it.
fn output_file(out: &Path, pass: Pass) -> std::io::Result<File> {
    match pass {
        Pass::Manual => File::create(out),
        Pass::Live => OpenOptions::new().append(true).open(out),
    }
}

/// Make `command` and each process that it leaves behind hold `held` open.
/// The close-on-exec flag of `held` goes in the child, so the descriptor
/// stays open in the paw and in its children.
fn hold_open(command: &mut Command, held: OwnedFd) {
    let raw = held.as_raw_fd();
    // SAFETY: the closure runs in the child before `exec` and calls only
    // `fcntl`, which is async-signal-safe, on a descriptor that the closure
    // owns.
    unsafe {
        command.pre_exec(move || {
            let _keep = &held;
            if libc::fcntl(raw, libc::F_SETFD, 0) == -1 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
}

/// The file of the errors of a pass: next to the output, with the
/// extension `err`. Rust prints the failure of an allocation, and the
/// shell of `tests/tools/run.sh` prints its `Aborted` line, to this file.
fn error_path(out: &Path) -> PathBuf {
    out.with_extension("err")
}

fn error_file(out: &Path, pass: Pass) -> std::io::Result<File> {
    match pass {
        Pass::Manual => File::create(error_path(out)),
        Pass::Live => OpenOptions::new().append(true).open(error_path(out)),
    }
}

/// Show the errors of a pass on the error output of this test, where
/// nextest shows them. `skip` is the number of bytes that an earlier pass
/// wrote.
fn show_errors(out: &Path, skip: u64) {
    if let Ok(errors) = fs::read(error_path(out)) {
        let from = usize::try_from(skip).unwrap_or(usize::MAX).min(errors.len());
        let _ = std::io::stderr().write_all(&errors[from..]);
    }
}

/// Whether the output or the errors of a pass tell that paw ran out of
/// memory. Rust prints the failure of an allocation to the errors.
fn pass_ran_out_of_memory(out: &Path) -> bool {
    [out.to_path_buf(), error_path(out)]
        .iter()
        .any(|file| fs::read_to_string(file).is_ok_and(|text| ran_out_of_memory(&text)))
}

/// The parts of the checkout at `root`, as tests/suite.lua makes them:
/// each `tests/*.lua` but `suite.lua`, then `extensions/<name>/` for each
/// extension that has a file `tests*.lua`. A folder that is not there
/// gives no part (a build sandbox has no test files).
fn parts_in(root: &Path) -> Vec<String> {
    let mut parts: Vec<String> = file_names(&root.join("tests"))
        .into_iter()
        .filter(|name| name.ends_with(".lua") && name != "suite.lua")
        .map(|name| format!("tests/{name}"))
        .collect();
    let mut extensions = folder_names(&root.join("extensions"));
    extensions.sort();
    for extension in extensions {
        let has_tests = file_names(&root.join("extensions").join(&extension))
            .iter()
            .any(|name| name.starts_with("tests") && name.ends_with(".lua"));
        if has_tests {
            parts.push(format!("extensions/{extension}/"));
        }
    }
    parts
}

/// The names of the files in `dir`, sorted.
fn file_names(dir: &Path) -> Vec<String> {
    names(dir, false)
}

/// The names of the folders in `dir`, not sorted.
fn folder_names(dir: &Path) -> Vec<String> {
    names(dir, true)
}

fn names(dir: &Path, folders: bool) -> Vec<String> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<String> = entries
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir() == folders))
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    out.sort();
    out
}

/// The tests of a run in groups: each part of the list `alone` (one part on
/// each line), then the other parts in their order, in groups of up to
/// `GROUP_SIZE` parts with a space between them. A part of the list that
/// the checkout does not have makes no test.
fn grouped(parts: Vec<String>, alone: &str) -> Vec<String> {
    let alone: HashSet<&str> = alone
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .collect();
    let (mut tests, shared): (Vec<String>, Vec<String>) =
        parts.into_iter().partition(|part| alone.contains(part.as_str()));
    tests.extend(shared.chunks(GROUP_SIZE).map(|group| group.join(" ")));
    tests
}

/// The name of the scratch folder of a part, or of a group: the folder of
/// its first part, and the number of the other parts. A socket path under
/// it must fit in 108 bytes.
fn group_folder_name(test: &str) -> String {
    let mut parts = test.split_whitespace();
    let first = folder_name(parts.next().unwrap_or_default());
    match parts.count() {
        0 => first,
        more => format!("{first}-and-{more}-more"),
    }
}

/// The name of the scratch folder of a part: its path with each character
/// that is not a letter or a digit as `-`.
fn folder_name(part: &str) -> String {
    part.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// The number of live tests that the pass on the manual clock selected.
fn live_tests(printed: &str) -> usize {
    printed
        .lines()
        .find_map(|line| line.strip_prefix(LIVE_LINE)?.trim().parse().ok())
        .unwrap_or(0)
}

/// What a person reads first of the output of a part that failed: each
/// line that starts with `FAIL` and the lines of its reason. With no such
/// line (paw stopped), the end of the output.
fn failures(printed: &str) -> String {
    let lines: Vec<&str> = printed.lines().collect();
    let mut keep = vec![false; lines.len()];
    for (index, line) in lines.iter().enumerate() {
        if line.starts_with("FAIL") {
            let end = (index + FAIL_CONTEXT + 1).min(lines.len());
            keep[index..end].fill(true);
        }
    }
    if !keep.contains(&true) {
        let start = lines.len().saturating_sub(20);
        return lines[start..].join("\n");
    }
    lines
        .iter()
        .zip(keep)
        .filter(|(_, kept)| *kept)
        .map(|(line, _)| *line)
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::FromRawFd as _;

    #[test]
    fn the_parts_are_the_test_files_and_the_extensions_with_tests() {
        let root = tempfile::tempdir().expect("a scratch folder");
        for file in [
            "tests/modal.lua",
            "tests/core.lua",
            "tests/suite.lua",
            "tests/notes.txt",
            "tests/tools/env.sh",
            "extensions/utau/tests.lua",
            "extensions/utau/tests_engine.lua",
            "extensions/euclid/init.lua",
            "extensions/doctor/tests.lua",
        ] {
            let path = root.path().join(file);
            fs::create_dir_all(path.parent().expect("a folder")).expect("make the folder");
            fs::write(&path, "").expect("write the file");
        }
        let parts = parts_in(root.path());
        assert_eq!(
            parts,
            [
                "tests/core.lua",
                "tests/modal.lua",
                "extensions/doctor/",
                "extensions/utau/"
            ]
        );
    }

    #[test]
    fn the_parts_that_are_not_alone_share_a_paw_in_groups_of_eight_in_their_order() {
        let parts: Vec<String> = (1..=11).map(|n| format!("tests/p{n:02}.lua")).collect();
        let alone = "# a line of text\ntests/p03.lua\n\n extensions/gone/ \ntests/p10.lua\n";
        assert_eq!(
            grouped(parts, alone),
            [
                "tests/p03.lua",
                "tests/p10.lua",
                "tests/p01.lua tests/p02.lua tests/p04.lua tests/p05.lua tests/p06.lua tests/p07.lua tests/p08.lua tests/p09.lua",
                "tests/p11.lua",
            ]
        );
    }

    #[test]
    fn a_group_keeps_its_files_in_the_folder_of_its_first_part() {
        assert_eq!(group_folder_name("tests/zip.lua"), "tests-zip-lua");
        assert_eq!(
            group_folder_name("tests/zip.lua extensions/drums/ tests/cues.lua"),
            "tests-zip-lua-and-2-more"
        );
    }

    /// A suite of the checkout `root`, with its scratch and one slot in it.
    fn suite_at(root: &Path) -> Suite {
        Suite {
            root: root.to_path_buf(),
            scratch: root.to_path_buf(),
            words: None,
            groups: false,
            with_plugins: false,
            memory_kb: Ok(4_000_000),
            slots: Slots::new(&root.join("locks"), 1),
            limit: Ok(Duration::from_secs(300)),
            clock: Arc::new(SystemClock::new()),
        }
    }

    #[test]
    fn a_paw_that_ends_badly_after_all_its_tests_passed_fails_the_part_with_its_signal() {
        let root = tempfile::tempdir().expect("a scratch folder");
        let run = root.path().join("tests/tools/run.sh");
        fs::create_dir_all(run.parent().expect("a folder")).expect("make the folder");
        fs::write(&run, "echo 'ok    a test'\necho\necho 'all passed'\nkill -KILL $$\n").expect("write the stand-in for paw");
        let message = suite_at(root.path()).run("tests/a.lua").expect_err("the paw was killed");
        assert!(message.contains("all passed"), "{message}");
        assert!(message.contains("of the pass on the manual clock was stopped by the signal 9 (SIGKILL)"), "{message}");
        let errors = fs::read_to_string(root.path().join("parts/tests-a-lua/suite.err")).expect("the errors of the part");
        assert!(errors.contains("was stopped by the signal 9 (SIGKILL)"), "{errors}");
    }

    #[test]
    fn the_end_of_a_paw_names_its_exit_status_or_its_signal_and_core_dump() {
        let rows = [
            (3 << 8, "paw (pid 42) of the live pass ended with the exit status 3"),
            (
                libc::SIGSEGV | 0x80,
                "paw (pid 42) of the live pass was stopped by the signal 11 (SIGSEGV), and the kernel kept a core dump: \
                 `coredumpctl info 42` shows it, or /proc/sys/kernel/core_pattern names its place",
            ),
            (40, "paw (pid 42) of the live pass was stopped by the signal 40"),
        ];
        for (raw, want) in rows {
            let end = End { pass: Pass::Live, pid: 42, status: ExitStatus::from_raw(raw) };
            assert_eq!(end.describe(), want, "the wait status {raw}");
        }
    }

    #[test]
    fn each_paw_has_the_terminal_language_and_time_zone_of_every_machine_whatever_the_caller_has() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let suite = suite_at(dir.path());
        let out = dir.path().join("suite.out");
        let command = suite
            .paw(dir.path(), &out, Pass::Manual, Some("tests/a.lua"))
            .expect("a paw command");
        let mut envs: Vec<(String, Option<String>)> = command
            .get_envs()
            .filter(|(name, _)| {
                ["TERM", "COLORTERM", "LANG", "LC_ALL", "TZ", "NO_COLOR", "DISPLAY"]
                    .iter()
                    .any(|wanted| name == wanted)
            })
            .map(|(name, value)| {
                (
                    name.to_string_lossy().into_owned(),
                    value.map(|value| value.to_string_lossy().into_owned()),
                )
            })
            .collect();
        envs.sort();
        let given = |value: &str| Some(value.to_owned());
        assert_eq!(
            envs,
            [
                ("COLORTERM".to_owned(), given("truecolor")),
                ("DISPLAY".to_owned(), None),
                ("LANG".to_owned(), given("C.UTF-8")),
                ("LC_ALL".to_owned(), given("C.UTF-8")),
                ("NO_COLOR".to_owned(), None),
                ("TERM".to_owned(), given("xterm-256color")),
                ("TZ".to_owned(), given("UTC")),
            ],
            "the variables that the paw gets, set or removed, not those of the caller"
        );
    }

    #[test]
    fn a_checkout_without_tests_has_no_parts() {
        assert!(parts_in(Path::new("/nonexistent/checkout")).is_empty());
    }

    #[test]
    fn the_live_pass_runs_only_for_live_tests() {
        assert_eq!(live_tests("ok    a test\nlive tests: 3\n\nall passed\n"), 3);
        assert_eq!(live_tests("ok    a test\nlive tests: 0\n"), 0);
        assert_eq!(
            live_tests("FAIL  the binary has the kernel API of the runtime\n"),
            0
        );
    }

    #[test]
    fn a_failure_keeps_each_failed_test_and_its_reason() {
        let printed = "ok    one\nFAIL  two\n      the reason\nok    three\nok    four\nok    five\nok    six\n\
                       ok    seven\nok    eight\nok    nine\nok    ten\n\n1 failed";
        assert_eq!(
            failures(printed),
            "FAIL  two\n      the reason\nok    three\nok    four\nok    five\nok    six\nok    seven\nok    eight\nok    nine"
        );
    }

    #[test]
    fn a_paw_that_stopped_shows_the_end_of_its_output() {
        assert_eq!(
            failures("ok    one\npanicked at the kernel"),
            "ok    one\npanicked at the kernel"
        );
    }

    #[test]
    fn the_memory_limit_is_4_gb_unless_the_variable_gives_another() {
        assert_eq!(memory_from(None), Ok(4_000_000));
        assert_eq!(memory_from(Some("  ")), Ok(4_000_000));
        assert_eq!(memory_from(Some("200000")), Ok(200_000));
        for bad in ["0", "4GB", "-1"] {
            let error = memory_from(Some(bad)).expect_err("a bad limit");
            assert!(error.contains("PAW_TEST_MEMORY"), "{error}");
        }
    }

    #[test]
    fn a_process_that_allocates_without_end_stops_at_the_limit_and_leaves_nothing() {
        let mut child = limited_command(200_000)
            .args(["awk", "BEGIN { s = \"x\"; while (1) s = s s }"])
            .stderr(std::process::Stdio::null())
            .spawn()
            .expect("start the process");
        let status = child.wait().expect("wait for the process");
        assert!(!status.success(), "the runaway process ended well");
        assert!(child.try_wait().expect("ask again").is_some(), "the process is gone");
        assert!(peak_memory_kb() < 2_000_000, "the peak was {} kB", peak_memory_kb());
    }

    #[test]
    fn the_abort_of_a_paw_is_found_in_its_errors() {
        let scratch = tempfile::tempdir().expect("a scratch folder");
        let out = scratch.path().join("suite.out");
        let status = Command::new("sh")
            .args(["-c", "echo 'ok    a test'; echo 'memory allocation of 9 bytes failed' >&2; exit 134"])
            .stdout(output_file(&out, Pass::Manual).expect("the output file"))
            .stderr(error_file(&out, Pass::Manual).expect("the error file"))
            .status()
            .expect("run the process");
        assert!(!status.success());
        assert!(pass_ran_out_of_memory(&out));
        fs::write(&out, "ok    a test\n").expect("write the output");
        fs::write(error_path(&out), "a warning\n").expect("write the errors");
        assert!(!pass_ran_out_of_memory(&out));
    }

    fn pipe() -> (OwnedFd, OwnedFd) {
        let mut ends = [0; 2];
        // SAFETY: `pipe2` writes two descriptors, close-on-exec like a copy of stderr made by std, into the array of two.
        assert_eq!(unsafe { libc::pipe2(ends.as_mut_ptr(), libc::O_CLOEXEC) }, 0, "make a pipe");
        // SAFETY: `pipe` made both descriptors, and nothing else owns them.
        unsafe { (OwnedFd::from_raw_fd(ends[0]), OwnedFd::from_raw_fd(ends[1])) }
    }

    /// Whether no process holds the write end of the pipe any more: the
    /// reader would see the end of the file.
    fn pipe_is_closed(reader: &OwnedFd) -> bool {
        let mut poll = libc::pollfd { fd: reader.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: `poll` points at one valid `pollfd`, and the time is zero.
        assert!(unsafe { libc::poll(&raw mut poll, 1, 0) } >= 0, "poll the pipe");
        poll.revents & libc::POLLHUP != 0
    }

    /// Runs a shell that leaves a `sleep` behind and exits. Gives the pipe
    /// of the reader and the process id of the sleep.
    fn leave_a_process_behind() -> (OwnedFd, String) {
        let (reader, writer) = pipe();
        let mut shell = Command::new("sh");
        shell
            .args(["-c", "sleep 600 >/dev/null 2>&1 & echo $!"])
            .stderr(std::process::Stdio::null());
        hold_open(&mut shell, writer);
        let output = shell.output().expect("run the shell");
        assert!(output.status.success());
        drop(shell);
        (reader, String::from_utf8(output.stdout).expect("a number").trim().to_owned())
    }

    #[test]
    fn a_process_that_paw_leaves_behind_holds_the_error_output_open() {
        let (reader, pid) = leave_a_process_behind();
        assert!(!pipe_is_closed(&reader), "the output closed with a process left behind");
        let killed = Command::new("kill").arg(&pid).status().expect("run kill");
        assert!(killed.success());
        let mut byte = [0_u8; 1];
        // SAFETY: `read` writes at most one byte into the array, and blocks
        // until the last writer is gone.
        assert_eq!(unsafe { libc::read(reader.as_raw_fd(), byte.as_mut_ptr().cast(), 1) }, 0);
    }

    #[test]
    fn a_failure_for_memory_names_the_limit() {
        assert!(ran_out_of_memory("memory allocation of 8589934592 bytes failed"));
        assert!(ran_out_of_memory("PANIC: not enough memory"));
        assert!(!ran_out_of_memory("FAIL  a test\n"));
        assert!(memory_message(4_000_000).contains("PAW_TEST_MEMORY"));
    }
}
