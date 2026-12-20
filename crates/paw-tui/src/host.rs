//! What the process reads of the machine, and where it writes what it
//! says: the home and XDG folders, the folders of paw in them, the log, and
//! the script of `paw doctor`.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::OnceLock;

use anyhow::{Context, Result};
use paw_core::logging;
use paw_proto::dirs::Dirs;

use crate::stdio;

/// The user's home folder (`HOME`). The program reads it here only, and
/// gives it to the parts that name files from it (`~/`).
pub(crate) fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// The user's base directories (`XDG_*`, else folders in `HOME`). The
/// program reads them here only, once, and gives them to the kernel and the
/// parts that keep files in them.
pub(crate) fn dirs() -> &'static Dirs {
    static DIRS: OnceLock<Dirs> = OnceLock::new();
    DIRS.get_or_init(|| Dirs::from_vars(|name| std::env::var_os(name)))
}

/// Tell the user of the command line `text` on the standard error, as
/// `paw: text`. It is for what the user reads before the terminal shows
/// paw or after it gives the terminal back. The log has its own lines.
pub(crate) fn say(text: &str) {
    // A standard error that cannot be written cannot say so.
    let _ = writeln!(std::io::stderr().lock(), "paw: {text}");
}

/// Start the log (paw-core's logging.rs): `paw.log` in the state folder for
/// a session, else warnings to the standard error. Returns a note for the
/// user when a part of it did not start.
pub(crate) fn start_log(session: bool) -> Option<String> {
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

pub(crate) fn config_dir() -> PathBuf {
    let base = dirs().config.clone().unwrap_or_else(|| PathBuf::from("."));
    base.join("paw")
}

/// How [`output_log`] opens the log.
pub(crate) enum LogStart {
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
pub(crate) fn capture_output(start: LogStart) -> Option<String> {
    let captured = output_log(start).and_then(|log| Ok(stdio::capture(&log)?));
    captured.err().map(|err| {
        format!("no log for the output of plugins, so it can come on the screen ({err:#}); <C-l> draws the screen again")
    })
}

pub(crate) fn cache_dir() -> PathBuf {
    dirs().paw_cache()
}

/// The folder with the extensions, the examples and the manual that come
/// with paw: `$PAW_HOME`, else the first folder with an `extensions`
/// folder of the candidates of [`bundle_candidates`] for the program.
pub(crate) fn bundle_dir() -> Option<PathBuf> {
    if let Some(home) = std::env::var_os("PAW_HOME") {
        return Some(PathBuf::from(home));
    }
    let exe = std::env::current_exe().ok()?;
    bundle_candidates(&exe).into_iter().find(|dir| dir.join("extensions").is_dir())
}

/// The folders where the files that come with the program `exe` can be:
/// `share/paw` beside its `bin` folder (the layout of the package and of
/// an install), then the folders above it (a source tree, where the
/// program is in `target/<profile>`).
fn bundle_candidates(exe: &std::path::Path) -> Vec<PathBuf> {
    let exe = exe.canonicalize().unwrap_or_else(|_| exe.to_path_buf());
    let mut out: Vec<PathBuf> = exe.ancestors().skip(2).take(1).map(|prefix| prefix.join("share/paw")).collect();
    out.extend(exe.ancestors().skip(1).take(4).map(PathBuf::from));
    out
}

/// What a start that failed says on the standard error: the first line of
/// `text`, as a message of paw says an error (`paw.messages.failure`). The
/// place in the code goes to the end of an internal error, and the place of
/// an error that the code raised on purpose goes. A first line that ends
/// with `:` keeps the indented lines under it: they are its list, such as
/// the instances that `paw ctl` can talk to. The log keeps the whole text.
pub(crate) fn start_failure(text: &str) -> String {
    let short = text.split("stack traceback:").next().unwrap_or_default();
    let mut lines = short.lines().skip_while(|line| line.trim().is_empty());
    let first = lines.next().unwrap_or_default().trim();
    let first = first.trim_start_matches("runtime error: ");
    let Some((place, rest)) = code_place(first) else {
        if !first.ends_with(':') {
            return first.to_owned();
        }
        let list = lines.take_while(|line| line.starts_with("  "));
        return std::iter::once(first).chain(list).collect::<Vec<_>>().join("\n");
    };
    let internal = ["attempt to ", "bad argument", "stack overflow", "table index is "].iter().any(|start| rest.starts_with(start));
    if internal { format!("{rest} ({place})") } else { rest.to_owned() }
}

/// The last place in the code in `line`, as `file.lua:12` or `file.tl:12`,
/// and the text after its `: `.
fn code_place(line: &str) -> Option<(&str, &str)> {
    line.rmatch_indices(": ").find_map(|(at, _)| {
        let head = &line[..at];
        let (file, number) = head.rsplit_once(':')?;
        let digits = !number.is_empty() && number.bytes().all(|b| b.is_ascii_digit());
        let name = file.rsplit(['/', ' ', '"', '[', ']', ':']).next()?;
        let source = name.ends_with(".lua") || name.ends_with(".tl");
        (digits && source).then(|| (&line[at - number.len() - 1 - name.len()..at], &line[at + 2..]))
    })
}

#[cfg(test)]
mod tests {
    use super::start_failure;

    #[test]
    fn a_start_error_is_its_first_line_and_the_list_under_it_with_the_place_of_an_internal_error_at_the_end() {
        let rows = [
            ("runtime error: [string \"paw\"]:1: paw/loading.lua:88: the folder song has no project\nstack traceback:\n\t[C]: in ?", "the folder song has no project"),
            ("runtime error: paw/textbuf.lua:735: attempt to index field 'kind' (a nil value)\nstack traceback:\n\tx", "attempt to index field 'kind' (a nil value) (textbuf.lua:735)"),
            ("opening the project: the file is cut short", "opening the project: the file is cut short"),
            ("\nlocal song: cannot read\nmore", "local song: cannot read"),
            ("2 instances run, give one with --socket:\n  7  song  /run/7.sock\n  9  ?  /run/9.sock\nmore", "2 instances run, give one with --socket:\n  7  song  /run/7.sock\n  9  ?  /run/9.sock"),
            ("a list:\nnot indented", "a list:"),
        ];
        for (text, want) in rows {
            assert_eq!(start_failure(text), want, "{text:?}");
        }
    }
}
