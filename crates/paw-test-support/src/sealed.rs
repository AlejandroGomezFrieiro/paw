//! The environment of each paw that a test starts: nothing of the machine.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Give `command` the environment of tests/tools/env.sh, with each folder
/// under `dir`: a scratch home, XDG folders, a runtime folder for its
/// sockets, a scratch `WINEPREFIX`, empty plugin folders, a user name that
/// is not the owner's, no desktop bus, and the same terminal, language,
/// time zone and display on each machine. The owner's ~/.clap and ~/.vst3
/// are never searched: a bundle there can be a yabridge bridge, which starts
/// wine in the owner's prefix.
///
/// A variable that the caller set on `command` before this call stays as
/// the caller set it. A test that loads a plugin can also set its own
/// folder after this call.
pub fn seal<'a>(command: &'a mut Command, dir: &Path) -> &'a mut Command {
    let empty = dir.join("no-plugins");
    let xdg = dir.join("xdg");
    // The runtime folder is `dir` itself: a socket path must fit in 108
    // bytes, and the callers give a short `dir` for their sockets.
    let folders: [(&str, PathBuf); 13] = [
        ("HOME", dir.join("home")),
        ("XDG_CONFIG_HOME", xdg.join("config")),
        ("XDG_DATA_HOME", xdg.join("data")),
        ("XDG_STATE_HOME", xdg.join("state")),
        ("XDG_CACHE_HOME", xdg.join("cache")),
        ("XDG_RUNTIME_DIR", dir.to_path_buf()),
        ("WINEPREFIX", dir.join("wine")),
        ("CLAP_PATH", empty.clone()),
        ("LV2_PATH", empty.clone()),
        ("VST3_PATH", empty.clone()),
        ("LADSPA_PATH", empty.clone()),
        ("DSSI_PATH", empty.clone()),
        ("VST3_PRESET_PATH", empty),
    ];
    let values: [(&str, &OsStr); 5] = [
        ("USER", OsStr::new("paw-test")),
        ("LOGNAME", OsStr::new("paw-test")),
        ("DBUS_SESSION_BUS_ADDRESS", OsStr::new("unix:path=/nonexistent/bus")),
        ("GIT_CONFIG_NOSYSTEM", OsStr::new("1")),
        ("PAW_TEST_ENV", OsStr::new("1")),
    ];
    let unset = unset_on(command);
    for (name, folder) in folders {
        if unset(name) {
            std::fs::create_dir_all(&folder).expect("a scratch folder of the test");
            command.env(name, folder);
        }
    }
    for (name, value) in values {
        if unset(name) {
            command.env(name, value);
        }
    }
    seal_terminal(command)
}

/// Give `command` the terminal, the language, the time zone and the display
/// of every machine: `TERM`, `COLORTERM`, `LANG`, `LC_ALL` and `TZ` of
/// tests/tools/env.sh, and no `NO_COLOR`, display or `PAW_SOCKET` of a
/// paw that runs around the test. The values of the
/// shell that started the test do not reach the command. A variable that
/// the caller set on `command` before this call stays as the caller set it.
pub fn seal_terminal(command: &mut Command) -> &mut Command {
    let values = [
        ("TERM", "xterm-256color"),
        ("COLORTERM", "truecolor"),
        ("LANG", "C.UTF-8"),
        ("LC_ALL", "C.UTF-8"),
        ("TZ", "UTC"),
    ];
    let removed = ["NO_COLOR", "DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "PAW_SOCKET"];
    let unset = unset_on(command);
    for (name, value) in values {
        if unset(name) {
            command.env(name, value);
        }
    }
    for name in removed {
        if unset(name) {
            command.env_remove(name);
        }
    }
    command
}

/// Whether the caller left a variable unset on `command`.
fn unset_on(command: &Command) -> impl Fn(&str) -> bool + use<> {
    let given: Vec<_> = command
        .get_envs()
        .map(|(name, _)| name.to_os_string())
        .collect();
    move |name: &str| !given.iter().any(|set| set == name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn value<'a>(command: &'a Command, name: &str) -> Option<Option<&'a OsStr>> {
        command
            .get_envs()
            .find(|(key, _)| *key == name)
            .map(|(_, value)| value)
    }

    #[test]
    fn a_sealed_command_has_the_terminal_and_language_of_each_machine_and_no_display_or_socket() {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let mut command = Command::new("true");
        command.env("TZ", "Europe/Madrid");
        seal(&mut command, dir.path());
        for (name, want) in [
            ("TERM", "xterm-256color"),
            ("COLORTERM", "truecolor"),
            ("LANG", "C.UTF-8"),
            ("LC_ALL", "C.UTF-8"),
            ("TZ", "Europe/Madrid"),
        ] {
            assert_eq!(value(&command, name), Some(Some(OsStr::new(want))), "{name}");
        }
        for name in ["NO_COLOR", "DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY", "PAW_SOCKET"] {
            assert_eq!(value(&command, name), Some(None), "{name} is removed");
        }
    }
}
