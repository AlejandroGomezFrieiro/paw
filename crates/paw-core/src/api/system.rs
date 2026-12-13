//! `paw.api`: sound files, programs, the file system, the environment and kept state.
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::path::Path;
use std::rc::Rc;

use mlua::{Lua, Table, Value as LuaValue};
use serde_json::Value;

use super::{Shared, from_lua, to_lua};

// What `paw.api.build()` gives, so that the loader of extensions refuses one
// whose `needs` this build does not have (runtime/lua/paw/ext.lua). The Lua
// follows the mlua feature of Cargo.toml.
#[cfg(not(target_vendor = "browserpod"))]
const BUILD_VM: &str = "luajit";
// A BrowserPod pod: PUC Lua 5.2 without `ffi`, and no plugins.
#[cfg(target_vendor = "browserpod")]
const BUILD_VM: &str = "lua52";

/// The names of `paw.api.build().features`: LuaJIT's `ffi` and the parts
/// that Nix builds outside a pod, and helper processes and sockets with
/// the cargo feature `native`.
fn build_features() -> Vec<&'static str> {
    let outside_a_pod = cfg!(not(target_vendor = "browserpod"));
    let mut features = Vec::new();
    if outside_a_pod {
        features.push("ffi");
    }
    if cfg!(feature = "native") {
        features.extend(["processes", "network"]);
    }
    if outside_a_pod {
        features.push("native");
    }
    features
}

/// A folder as the Lua side sees it.
fn lua_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

/// True when `name` starts with `prefix`, ASCII case ignored. An empty
/// prefix matches each name.
fn name_starts_with(name: &std::ffi::OsStr, prefix: &str) -> bool {
    name.as_encoded_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

/// The name, the folder flag and the time of the last write (in seconds
/// since 1970) of `entry`, from one read of its metadata. A link is a
/// folder when its target is a folder.
fn dir_entry(entry: &std::fs::DirEntry) -> (String, bool, Option<f64>) {
    let metadata = entry.metadata().ok();
    let is_dir = match &metadata {
        Some(m) if m.file_type().is_symlink() => entry.path().is_dir(),
        Some(m) => m.is_dir(),
        None => false,
    };
    let mtime = metadata
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64());
    (entry.file_name().to_string_lossy().into_owned(), is_dir, mtime)
}

pub(super) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        // --- sound files, programs ---

        // The levels of a sound file, any format the engine plays: `{ rate,
        // channels, frames, seconds, peaks, peak, onset, blocks }`, levels
        // as linear gain. `peaks` holds the loudest sample of each channel,
        // `peak` the loudest of all. `onset(level, from)` gives the time in
        // seconds of the first frame, at `from` seconds or later, where a
        // channel is louder than `level` (nil when none is). `blocks(from,
        // to, ms)` gives the loudest sample of each block of `ms`
        // milliseconds (default 1) between two times in seconds.
        // @return types.SoundEnvelope
        fn sound_envelope(lua, _sh, path => String) { crate::ext_api::sound_envelope(lua, &path) }
        // Write a WAV file: `opts` is `{ rate, channels (2), bits (16, 24,
        // or 32 for float) }`. `samples` is the interleaved samples as bytes
        // of 32-bit floats in the order of the machine (`ffi.string` of a
        // `float[?]`), or a function `(frame, count)` that gives them one
        // piece at a time and nil at the end. Returns the number of frames.
        // @param opts types.SoundWriteOptions
        // @param samples string | function(frame: integer, count: integer): string
        // @return integer
        fn sound_write(_, sh, (path, opts, samples) => (String, Table, LuaValue)) {
            let own = sh.session.borrow().own_writes();
            let claim = own.begin(path.into());
            crate::ext_api::sound_write(&claim, &opts, samples)
        }
        // Where a program is on `PATH`, as `command -v` says; nil when it
        // is not there. A name with a `/` is checked as it is.
        // @return string
        fn which(_, _sh, program => String) { Ok(crate::ext_api::which(&program)) }
        // The space of the disk that holds a path: `{ free, total }` in
        // bytes (free: what a program that is not root can use).
        // @return types.DiskSpace
        fn fs_space(lua, _sh, path => String) {
            let st = rustix::fs::statvfs(path.as_str())
                .map_err(|e| mlua::Error::runtime(format!("{path}: {}", std::io::Error::from(e))))?;
            let t = lua.create_table()?;
            t.set("free", st.f_bavail as f64 * st.f_frsize as f64)?;
            t.set("total", st.f_blocks as f64 * st.f_frsize as f64)?;
            Ok(t)
        }
        // The path of a new empty file in the temporary folder: `$TMPDIR`, or
        // `/tmp` when it is not set. It is made with an exclusive create, so
        // two callers never get the same name. An error comes back when the
        // folder cannot be written, and it names the folder and the reason.
        // The caller removes the file.
        // @return string
        fn fs_tmpname(_, _sh, () => ()) {
            let folder = std::env::temp_dir();
            crate::tmpname::make(&folder)
                .map(|path| lua_path(&path))
                .map_err(|e| mlua::Error::runtime(format!("{}: {e}", lua_path(&folder))))
        }
        // True when a file or directory is there (a link that leads nowhere is not).
        // @return boolean
        fn fs_exists(_, _sh, path => String) { Ok(Path::new(&path).exists()) }
        // @return {string}
        fn warnings(_, sh, () => ()) { Ok(std::mem::take(&mut sh.session.borrow_mut().doc.warnings)) }
        // Open an item of the start that `paw --startuptime` times: a module,
        // an extension, the configuration. `startup_leave` closes it with its
        // line. Nothing happens when the start is not timed.
        // @return nil
        fn startup_enter(_, _sh, () => ()) {
            crate::startuptime::enter();
            Ok(())
        }
        // Close the item `startup_enter` opened last: its line in the file of
        // `--startuptime` gives its time with and without the items opened in it.
        // @return nil
        fn startup_leave(_, _sh, label => String) {
            crate::startuptime::leave(&label);
            Ok(())
        }
        // True while `paw --startuptime` times the start.
        // @return boolean
        fn startup_timed(_, _sh, () => ()) { Ok(crate::startuptime::is_on()) }
        // What this build of paw has: `{ vm, features }`. `vm` is the Lua
        // that runs the code, `"luajit"` or `"lua52"`. `features` lists
        // what an extension can name in the `needs` of its manifest:
        // `"ffi"` (LuaJIT's `ffi`), `"processes"` (helper programs,
        // `io.popen`), `"network"` (sockets and requests over the network)
        // and `"native"` (parts that Nix builds, such as plugins).
        // @return types.Build
        fn build(lua, _sh, () => ()) {
            let t = lua.create_table()?;
            t.set("vm", BUILD_VM)?;
            t.set("features", build_features())?;
            Ok(t)
        }
        // @return types.Env
        fn env(lua, sh, () => ()) {
            let env = lua.create_table()?;
            env.set("config_dir", sh.env.config_dir.to_string_lossy().into_owned())?;
            env.set("runtime_dir", sh.env.runtime_dir.as_ref().map(|p| p.to_string_lossy().into_owned()))?;
            env.set("clean", sh.env.clean)?;
            env.set("scripted", sh.env.scripted)?;
            env.set("terminal", sh.env.terminal)?;
            // Where the program keeps what is the user's but not configuration:
            // recordings and the like, and what it needs between runs.
            let dirs = sh.session.borrow().places.dirs.clone();
            env.set("data_dir", lua_path(&dirs.paw_data()))?;
            env.set("state_dir", lua_path(&dirs.paw_state()))?;
            env.set("pid", std::process::id())?;
            env.set("session", crate::session::session_token())?;
            env.set("started", crate::session::process_started(std::process::id()))?;
            env.set("argv", sh.env.argv.clone())?;
            // A hash of the Teal declarations and modules of the runtime: it
            // changes when the types that an extension in Teal sees change.
            env.set("teal_types", crate::kernel::teal_types())?;
            Ok(env)
        }
        // The text of a file of the runtime that is built into the program,
        // by its path under `runtime`: a module (`lua/paw/util.tl`) or a
        // declaration of Teal (`types/paw.d.tl`). Nil when the program has
        // no such file. The loader checks the types of a file in Teal with
        // these.
        // @return string
        fn runtime_file(_, _sh, path => String) { Ok(crate::kernel::runtime_file(&path)) }
        // @return any
        fn state_get(lua, sh, key => String) {
            match sh.state.borrow().get(&key) {
                Some(value) => to_lua(lua, value),
                None => Ok(LuaValue::Nil),
            }
        }
        // @return nil
        fn state_set(lua, sh, (key, value) => (String, LuaValue)) {
            if value.is_nil() {
                sh.state.borrow_mut().remove(&key);
            } else {
                let value: Value = from_lua(lua, value)?;
                sh.state.borrow_mut().insert(key, value);
            }
            Ok(())
        }
        // The entries of the folder `path`, sorted by name. With `prefix`,
        // only the entries whose name starts with it, ASCII case ignored.
        // paw reads the metadata of those entries only, so a completion
        // in a folder of many files stays fast.
        // @return {types.DirEntry}
        fn read_dir(lua, _sh, (path, prefix) => (String, Option<String>)) {
            let list = lua.create_table()?;
            let Ok(entries) = std::fs::read_dir(&path) else { return Ok(list) };
            let prefix = prefix.unwrap_or_default();
            let mut names: Vec<(String, bool, Option<f64>)> = entries
                .flatten()
                .filter(|e| name_starts_with(&e.file_name(), &prefix))
                .map(|e| dir_entry(&e))
                .collect();
            names.sort_by(|a, b| a.0.cmp(&b.0));
            for (name, is_dir, mtime) in names {
                let entry = lua.create_table()?;
                entry.set("name", name)?;
                entry.set("is_dir", is_dir)?;
                entry.set("mtime", mtime)?;
                list.push(entry)?;
            }
            Ok(list)
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::name_starts_with;

    #[test]
    fn a_name_matches_a_prefix_with_ascii_case_ignored() {
        let rows = [
            ("Song.wav", "", true),
            ("Song.wav", "so", true),
            ("Song.wav", "SONG.WAV", true),
            ("Song.wav", "sp", false),
            ("Song", "Song.wav", false),
            (".hidden", ".h", true),
            (".hidden", "h", false),
            ("Ñu.wav", "ñ", false),
            ("Ñu.wav", "Ñ", true),
        ];
        for (name, prefix, want) in rows {
            assert_eq!(name_starts_with(name.as_ref(), prefix), want, "{name:?} starts with {prefix:?}");
        }
    }
}
