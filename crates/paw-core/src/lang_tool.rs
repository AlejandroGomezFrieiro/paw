//! The tool process of the Teal compiler: `paw lang` (ADR 0125).
//!
//! The Lua state of the kernel never loads the compiler (`runtime/lua/tl.lua`):
//! its type environment keeps about 250 MB live, and one check runs billions
//! of instructions. A compile of a user `.tl` file, a build of the shipped
//! ones and each check go to a process of their own. That process runs a
//! bare LuaJIT state with the compiler and the modules built into the
//! program, under `RLIMIT_DATA` and `RLIMIT_CPU`, and answers one
//! `LangRequest` with one [`LangAnswer`] as JSON. The Teal side of the work
//! is `runtime/lua/paw/lang/tool.tl`.

use std::io::{Read as _, Write as _};
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use mlua::{Function, Lua, LuaSerdeExt as _, Table, Value as LuaValue};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// The most data memory of the tool process, in bytes (`RLIMIT_DATA`).
pub const DATA_LIMIT: u64 = 1 << 30;

/// The most processor time of the tool process, in seconds (`RLIMIT_CPU`).
/// The system stops the process with `SIGXCPU` after it.
pub const CPU_SECONDS: u64 = 60;

/// The work that a `LangRequest` asks of the tool process.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LangVerb {
    /// The Lua of one file, as a load needs it: `file` and `source`.
    Compile,
    /// The Lua of each of `files`, each compiled alone, for the build.
    Build,
    /// The type errors and warnings of `files`.
    Check,
}

/// What the kernel asks of the tool process (`paw.api.lang_tool`).
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct LangRequest {
    pub verb: LangVerb,
    /// The search path of modules (`package.path` of the kernel): a check
    /// finds the modules and the declarations of a file along it.
    #[serde(default)]
    pub path: String,
    /// The file to compile: its name in errors.
    #[serde(default)]
    pub file: Option<String>,
    /// The text of the file to compile.
    #[serde(default)]
    pub source: Option<String>,
    /// The files to build or to check.
    #[serde(default)]
    pub files: Vec<String>,
    /// The folder of `tlconfig.lua` for a check, else the current folder.
    #[serde(default)]
    pub root: Option<String>,
    /// More folders where a check finds modules.
    #[serde(default)]
    pub include: Vec<String>,
    /// Check as a load finds modules: along `path` and in the runtime built
    /// into the program, not by `tlconfig.lua`.
    #[serde(default)]
    pub loader: bool,
    /// Also report each file outside the runtime whose Lua at load differs
    /// from its Lua with the types.
    #[serde(default)]
    pub compare: bool,
}

/// The kind of a `LangProblem`.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LangProblemKind {
    Error,
    Warning,
}

/// A problem that a check or a build found: a place in a file and its
/// message.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct LangProblem {
    pub file: String,
    pub line: u32,
    pub col: u32,
    pub msg: String,
    pub kind: LangProblemKind,
}

/// The Lua of one file that a build made.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct LangBuilt {
    pub file: String,
    pub code: String,
}

/// What the tool process answers to a `LangRequest`.
#[derive(Clone, Debug, Default, Deserialize, Serialize, JsonSchema, PartialEq, Eq)]
pub struct LangAnswer {
    /// The Lua of the compiled file. Nil when `error` is set.
    #[serde(default)]
    pub code: Option<String>,
    /// Why the file does not compile, as `line:col: message`.
    #[serde(default)]
    pub error: Option<String>,
    /// The compile read the types of other modules: an `is` of the file
    /// names a type of another module.
    #[serde(default)]
    pub typed: bool,
    /// The Lua of each built file.
    #[serde(default)]
    pub built: Vec<LangBuilt>,
    /// The problems of a check or a build, sorted by file and line.
    #[serde(default)]
    pub problems: Vec<LangProblem>,
}

/// The bounds of the tool process: `RLIMIT_DATA` of [`DATA_LIMIT`] and
/// `RLIMIT_CPU` of [`CPU_SECONDS`].
#[cfg(unix)]
const BOUNDS: [(rustix::process::Resource, u64); 2] =
    [(rustix::process::Resource::Data, DATA_LIMIT), (rustix::process::Resource::Cpu, CPU_SECONDS)];

/// Whether this process has the bounds of the tool process, or lower ones.
#[must_use]
pub fn bounded() -> bool {
    #[cfg(unix)]
    {
        BOUNDS.iter().all(|&(resource, bound)| rustix::process::getrlimit(resource).current.is_some_and(|now| now <= bound))
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Put the bounds of the tool process on the calling process. A lower bound
/// stays. It allocates nothing, so a child calls it between `fork` and
/// `exec`.
#[cfg(unix)]
fn limit_this_process() -> std::io::Result<()> {
    use rustix::process::{Rlimit, getrlimit, setrlimit};
    for (resource, bound) in BOUNDS {
        let now = getrlimit(resource);
        let current = now.current.map_or(bound, |current| current.min(bound));
        setrlimit(resource, Rlimit { current: Some(current), maximum: now.maximum })?;
    }
    Ok(())
}

/// A command of `program` that starts with the bounds of the tool process.
/// The bounds hold from the start of the program: a bound that a program
/// sets on itself comes after its allocator reserved its first arena,
/// which `RLIMIT_DATA` counts.
pub fn bounded_command(program: &Path) -> Command {
    let mut command = Command::new(program);
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt as _;
        // SAFETY: the hook runs in the child between `fork` and `exec`. It calls only
        // `getrlimit` and `setrlimit`, which are async-signal-safe, and it allocates nothing.
        unsafe {
            command.pre_exec(limit_this_process);
        }
    }
    command
}

/// Do the work of `request` in a new bare Lua state of this process.
///
/// # Errors
///
/// The message of a failure of the Teal side of the tool: a bug, or the
/// Lua heap is full.
pub fn serve(request: &LangRequest) -> Result<LangAnswer, String> {
    answer(request).map_err(|err| crate::kernel::told(&err))
}

fn answer(request: &LangRequest) -> mlua::Result<LangAnswer> {
    let lua = tool_state(&request.path)?;
    let runtime_file = lua.create_function(|_, path: String| Ok(crate::kernel::runtime_file(&path)))?;
    ask(&lua, request, runtime_file)
}

/// A bare Lua state that finds modules along `path`, then in the runtime
/// built into the program.
fn tool_state(path: &str) -> mlua::Result<Lua> {
    let lua = Lua::new();
    let package: Table = lua.globals().get("package")?;
    package.set("path", path)?;
    package.get::<Table>("loaders")?.push(crate::kernel::embedded_searcher(&lua)?)?;
    Ok(lua)
}

/// Do the work of `request` with `paw.lang.tool`, which reads the files of
/// the runtime through `runtime_file`.
fn ask(lua: &Lua, request: &LangRequest, runtime_file: Function) -> mlua::Result<LangAnswer> {
    let tool: Table = lua.load("return require('paw.lang.tool')").set_name("=paw lang").eval()?;
    let serve: Function = tool.get("serve")?;
    let answer: LuaValue = serve.call((crate::api::to_lua(lua, request)?, runtime_file))?;
    lua.from_value(answer)
}

/// Answer the request on the standard input with JSON on the standard
/// output: the work of `paw lang request`.
///
/// # Errors
///
/// The request is not a `LangRequest`, or [`serve`] fails.
pub fn serve_stdio() -> anyhow::Result<()> {
    let mut text = Vec::new();
    std::io::stdin().lock().read_to_end(&mut text)?;
    let request: LangRequest = serde_json::from_slice(&text)?;
    let answer = serve(&request).map_err(anyhow::Error::msg)?;
    let mut out = std::io::stdout().lock();
    serde_json::to_writer(&mut out, &answer)?;
    out.flush()?;
    Ok(())
}

/// Ask the tool process of `program` (the `paw` program) for `request`, and
/// wait for its answer. The caller waits outside the time limit of Lua.
///
/// # Errors
///
/// A message for the user: the process does not start, stops (at its
/// bounds), or gives no answer.
pub(crate) fn call(program: &Path, request: &LangRequest) -> Result<LangAnswer, String> {
    let mut child = bounded_command(program)
        .args(["lang", "request"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| format!("cannot start the Teal compiler ({}): {err}", program.display()))?;
    let body = serde_json::to_vec(request).map_err(|err| err.to_string())?;
    let written = child.stdin.take().map_or(Ok(()), |mut stdin| stdin.write_all(&body));
    let output = child.wait_with_output().map_err(|err| format!("the Teal compiler: {err}"))?;
    if !output.status.success() {
        return Err(failure(output.status, &output.stderr));
    }
    written.map_err(|err| format!("the Teal compiler did not read its request: {err}"))?;
    serde_json::from_slice(&output.stdout).map_err(|err| format!("the Teal compiler gave no answer: {err}"))
}

/// Why the tool process failed, for the user: its status and what it
/// wrote to its standard error.
#[must_use]
pub fn failure(status: ExitStatus, stderr: &[u8]) -> String {
    let said = String::from_utf8_lossy(stderr);
    let said = said.trim();
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt as _;
        if status.signal() == Some(libc::SIGXCPU) {
            return format!("the Teal compiler stopped: it used its {CPU_SECONDS} s of processor time");
        }
        if let Some(signal) = status.signal() {
            return format!("the Teal compiler stopped on signal {signal} {said}").trim_end().to_string();
        }
    }
    if said.is_empty() {
        return format!("the Teal compiler failed ({status})");
    }
    format!("the Teal compiler failed: {said}")
}

#[cfg(test)]
mod tests {
    use std::os::unix::process::ExitStatusExt as _;

    use super::*;

    fn request(verb: LangVerb) -> LangRequest {
        LangRequest {
            verb,
            path: String::new(),
            file: None,
            source: None,
            files: Vec::new(),
            root: None,
            include: Vec::new(),
            loader: false,
            compare: false,
        }
    }

    /// The end of a tool process tells the user why it failed: its bound
    /// of processor time, a signal, or what it wrote.
    #[test]
    fn a_failed_tool_process_says_why() {
        let rows = [
            (ExitStatus::from_raw(libc::SIGXCPU), "", "it used its 60 s of processor time"),
            (ExitStatus::from_raw(libc::SIGKILL), "", "stopped on signal 9"),
            (ExitStatus::from_raw(1 << 8), "paw: not enough memory\n", "failed: paw: not enough memory"),
        ];
        for (status, stderr, said) in rows {
            let message = failure(status, stderr.as_bytes());
            assert!(message.contains(said), "{message}");
        }
    }

    /// A tool process starts with its bounds of data memory and processor
    /// time, before its allocator reserves memory.
    #[test]
    fn a_bounded_command_starts_with_the_bounds_of_the_tool_process() {
        let output = bounded_command(Path::new("sh")).args(["-c", "ulimit -d; ulimit -t"]).output().unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "1048576\n60\n");
    }

    /// A check reads the declarations of the runtime (`.d.tl`), not the
    /// sources of its modules (ADR 0125, point 3).
    #[test]
    fn a_check_reads_the_declarations_of_the_runtime_not_its_sources() {
        let home = tempfile::tempdir().unwrap();
        let file = home.path().join("small.tl");
        std::fs::write(&file, "local n: integer = 1\nreturn n\n").unwrap();
        let mut check = request(LangVerb::Check);
        check.files = vec![file.display().to_string()];
        check.loader = true;
        let lua = tool_state("").unwrap();
        let read = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = std::rc::Rc::clone(&read);
        let runtime_file = lua
            .create_function(move |_, path: String| {
                let found = crate::kernel::runtime_file(&path);
                if found.is_some() {
                    seen.borrow_mut().push(path);
                }
                Ok(found)
            })
            .unwrap();
        let answer = ask(&lua, &check, runtime_file).unwrap();
        assert_eq!(answer.problems, Vec::new());
        let read = read.borrow();
        assert!(read.iter().any(|path| path == "types/paw.d.tl"), "the check read the declarations: {read:?}");
        let sources: Vec<&String> = read.iter().filter(|path| path.starts_with("lua/")).collect();
        assert_eq!(sources, Vec::<&String>::new(), "a module of the runtime read from its source");
    }
}
