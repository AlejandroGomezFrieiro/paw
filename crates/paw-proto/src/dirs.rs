//! The user's base directories and the default control socket.
//!
//! A program resolves the base directories once at its start
//! ([`Dirs::from_vars`]) and gives them to the parts that name files in them.
//! Library code does not read `HOME` or `XDG_*` itself, so that a test gives
//! its own folders as a value.
//!
//! Each directory follows the XDG base directory rule: the variable, when it
//! is set and not empty (an empty value counts as unset), else a folder in
//! `$HOME`. It is `None` when neither exists; the caller chooses the last
//! fallback. This is kept by hand and not taken from the `dirs` crate: that
//! crate reads the environment itself, has no rule for `XDG_RUNTIME_DIR` in
//! the temporary directory, and each caller here wants its own last fallback.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The user's base directories, as the program found them at its start.
/// `Dirs::default()` has none: each caller then uses its last fallback, the
/// temporary directory for most.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Dirs {
    /// `$XDG_CONFIG_HOME`, else `~/.config`.
    pub config: Option<PathBuf>,
    /// `$XDG_DATA_HOME`, else `~/.local/share`.
    pub data: Option<PathBuf>,
    /// `$XDG_STATE_HOME`, else `~/.local/state`.
    pub state: Option<PathBuf>,
    /// `$XDG_CACHE_HOME`, else `~/.cache`.
    pub cache: Option<PathBuf>,
    /// `$XDG_RUNTIME_DIR`. There is no fallback in `$HOME`.
    pub runtime: Option<PathBuf>,
}

impl Dirs {
    /// The directories from the variables that `var` gives: the program
    /// gives `std::env::var_os`, a test gives its own.
    pub fn from_vars(var: impl Fn(&str) -> Option<OsString>) -> Self {
        // An empty value counts as unset.
        let var = |name: &str| {
            var(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let home = var("HOME");
        let base = |name: &str, fallback: &str| {
            var(name).or_else(|| home.as_ref().map(|home| home.join(fallback)))
        };
        Self {
            config: base("XDG_CONFIG_HOME", ".config"),
            data: base("XDG_DATA_HOME", ".local/share"),
            state: base("XDG_STATE_HOME", ".local/state"),
            cache: base("XDG_CACHE_HOME", ".cache"),
            runtime: var("XDG_RUNTIME_DIR"),
        }
    }

    /// paw's folder in the data directory, in the temporary directory
    /// without one.
    pub fn paw_data(&self) -> PathBuf {
        paw_folder(self.data.as_deref())
    }

    /// paw's folder in the state directory: what this program learns on this
    /// machine. In the temporary directory without one.
    pub fn paw_state(&self) -> PathBuf {
        paw_folder(self.state.as_deref())
    }

    /// paw's folder in the cache directory, in the temporary directory
    /// without one.
    pub fn paw_cache(&self) -> PathBuf {
        paw_folder(self.cache.as_deref())
    }

    /// The folder of the control sockets: `$XDG_RUNTIME_DIR/paw`. Without
    /// the variable, a folder of this user in the temporary directory,
    /// `paw-<uid>`, so that the users of one machine do not share one.
    pub fn socket_folder(&self) -> PathBuf {
        match &self.runtime {
            Some(runtime) => runtime.join("paw"),
            None => std::env::temp_dir().join(format!("paw-{}", rustix::process::getuid().as_raw())),
        }
    }

    /// The control socket of the kernel of process `pid` when it was not
    /// told where to listen: `<pid>.sock` in [`Dirs::socket_folder`]. Each
    /// instance has its own socket.
    pub fn listen_socket(&self, pid: u32) -> PathBuf {
        self.socket_folder().join(format!("{pid}.sock"))
    }
}

impl Dirs {
    /// The sockets of [`Dirs::socket_folder`] that a kernel listens on, by
    /// process id. A socket file whose process stopped is left over, and
    /// goes. The socket of a process that runs and does not listen yet
    /// stays.
    pub fn live_sockets(&self) -> Vec<LiveSocket> {
        self.live_sockets_by(process_runs)
    }

    /// [`Dirs::live_sockets`], with `runs` to tell whether a process runs.
    pub fn live_sockets_by(&self, runs: impl Fn(u32) -> bool) -> Vec<LiveSocket> {
        let Ok(entries) = std::fs::read_dir(self.socket_folder()) else { return Vec::new() };
        let mut live: Vec<LiveSocket> = entries
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let pid = path.file_name()?.to_str()?.strip_suffix(".sock")?.parse().ok()?;
                if std::os::unix::net::UnixStream::connect(&path).is_ok() {
                    return Some(LiveSocket { pid, path });
                }
                if !runs(pid) {
                    let _ = std::fs::remove_file(&path);
                }
                None
            })
            .collect();
        live.sort_by_key(|socket| socket.pid);
        live
    }
}

/// A control socket that a kernel listens on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveSocket {
    /// The process of the kernel, from the name of the socket.
    pub pid: u32,
    pub path: PathBuf,
}

/// Why a client found no socket to talk to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NoSocket {
    /// No kernel listens in the folder of the sockets.
    NoneRuns,
    /// More than one kernel listens: the client must name one.
    Many(Vec<LiveSocket>),
}

/// The socket that a client talks to: `given` (`--socket`), else `from_env`
/// (`$PAW_SOCKET`, which paw sets for the programs that it starts), else
/// the one socket of `live`.
pub fn choose_socket(given: Option<PathBuf>, from_env: Option<PathBuf>, live: Vec<LiveSocket>) -> Result<PathBuf, NoSocket> {
    if let Some(path) = given.or(from_env) {
        return Ok(path);
    }
    let mut live = live;
    match live.len() {
        0 => Err(NoSocket::NoneRuns),
        1 => Ok(live.remove(0).path),
        _ => Err(NoSocket::Many(live)),
    }
}

/// Whether process `pid` runs: a signal 0 finds it, also a process of
/// another user.
fn process_runs(pid: u32) -> bool {
    let Some(pid) = i32::try_from(pid).ok().and_then(rustix::process::Pid::from_raw) else { return false };
    rustix::process::test_kill_process(pid) != Err(rustix::io::Errno::SRCH)
}

/// `base/paw`, with the temporary directory for a missing `base`.
fn paw_folder(base: Option<&Path>) -> PathBuf {
    base.map_or_else(std::env::temp_dir, Path::to_path_buf)
        .join("paw")
}

/// `$XDG_RUNTIME_DIR`, read from the environment now. Only the window
/// (`paw-gui`, paused) calls it; a new caller takes [`Dirs::runtime`] from
/// its program's start.
pub fn runtime() -> Option<PathBuf> {
    Dirs::from_vars(|name| std::env::var_os(name)).runtime
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_takes_the_socket_it_is_given_else_the_only_one_that_runs() {
        let socket = |pid: u32| LiveSocket { pid, path: PathBuf::from(format!("/r/paw/{pid}.sock")) };
        let path = |text: &str| Some(PathBuf::from(text));
        let rows = [
            ("--socket wins", path("/given"), path("/env"), vec![socket(1), socket(2)], Ok(PathBuf::from("/given"))),
            ("PAW_SOCKET next", None, path("/env"), vec![socket(1), socket(2)], Ok(PathBuf::from("/env"))),
            ("the only one", None, None, vec![socket(7)], Ok(PathBuf::from("/r/paw/7.sock"))),
            ("none runs", None, None, Vec::new(), Err(NoSocket::NoneRuns)),
            ("two run", None, None, vec![socket(1), socket(2)], Err(NoSocket::Many(vec![socket(1), socket(2)]))),
        ];
        for (what, given, from_env, live, want) in rows {
            assert_eq!(choose_socket(given, from_env, live), want, "{what}");
        }
    }

    fn check(vars: &[(&str, &str)], expected: Dirs) {
        let found = Dirs::from_vars(|name| {
            vars.iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        });
        assert_eq!(found, expected, "the variables {vars:?}");
    }

    #[test]
    fn a_variable_wins_over_home_and_an_empty_one_counts_as_unset() {
        check(
            &[
                ("HOME", "/h"),
                ("XDG_CONFIG_HOME", "/c"),
                ("XDG_DATA_HOME", ""),
                ("XDG_RUNTIME_DIR", "/r"),
            ],
            Dirs {
                config: Some("/c".into()),
                data: Some("/h/.local/share".into()),
                state: Some("/h/.local/state".into()),
                cache: Some("/h/.cache".into()),
                runtime: Some("/r".into()),
            },
        );
    }

    #[test]
    fn the_sockets_of_a_user_without_a_runtime_folder_are_in_a_folder_of_its_own() {
        let folder = Dirs::default().socket_folder();
        let name = folder.file_name().and_then(|name| name.to_str()).expect("a name");
        assert_eq!(name, format!("paw-{}", rustix::process::getuid().as_raw()));
        assert_eq!(Dirs { runtime: Some("/r".into()), ..Dirs::default() }.socket_folder(), Path::new("/r/paw"));
    }

    #[test]
    fn without_home_or_variables_there_are_no_directories() {
        check(&[("HOME", "")], Dirs::default());
    }
}
