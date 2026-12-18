//! `paw.api`: sound files, programs, the file system, the environment and kept state.
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::path::Path;
use std::rc::Rc;

use mlua::{Lua, Table, Value as LuaValue};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use crate::dir_listing::{Detail, list_dir};

use super::{Shared, from_lua, to_lua};

mod sound;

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

/// The space of a disk, in bytes (`fs_space`). `free` is what a program
/// that is not root can use.
#[derive(Serialize, JsonSchema)]
struct DiskSpace {
    free: f64,
    total: f64,
}

/// What a build of paw has (`build`): its Lua and the features that the
/// `needs` of a manifest names.
#[derive(Serialize, JsonSchema)]
struct Build {
    vm: &'static str,
    features: Vec<&'static str>,
}

/// `paw.api.env()`: where paw keeps its files, and how it runs.
#[derive(Serialize, JsonSchema)]
struct Env<'a> {
    config_dir: String,
    runtime_dir: Option<String>,
    /// The folder with the extensions, the examples and the manual that
    /// come with paw: `$PAW_HOME`, the `share/paw` folder of the package,
    /// or the source tree that the program was built in. Nil when paw
    /// found none.
    bundle_dir: Option<String>,
    clean: bool,
    scripted: bool,
    /// paw draws in the terminal that started it, for a person who works
    /// there: false for a script (`-l`) and for `--headless` (the window,
    /// `--keys`).
    terminal: bool,
    /// paw's folder in the data directory (`$XDG_DATA_HOME/paw`).
    data_dir: String,
    /// paw's folder in the state directory (`$XDG_STATE_HOME/paw`).
    state_dir: String,
    /// paw's folder in the cache directory (`$XDG_CACHE_HOME/paw`): files
    /// that paw can make again.
    cache_dir: String,
    pid: u32,
    /// What tells the safety copies of this session from those of every
    /// other session: the process id and 64 random bits.
    session: &'static str,
    /// When this process started, in clock ticks after the boot.
    started: Option<u64>,
    argv: &'a [String],
    /// A hash of the Teal declarations and modules of the runtime: it
    /// changes when the types that an extension in Teal sees change.
    teal_types: &'static str,
}

/// The records that the doc lines of this area name (`types.Env`).
pub(super) fn named_types(generator: &mut schemars::SchemaGenerator) {
    generator.subschema_for::<DiskSpace>();
    generator.subschema_for::<Build>();
    generator.subschema_for::<Env<'static>>();
    generator.subschema_for::<crate::dir_listing::ListedEntry>();
}

/// A folder as the Lua side sees it.
fn lua_path(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

pub(super) fn install(lua: &Lua, api: &Table, shared: &Rc<Shared>) -> mlua::Result<()> {
    define! { lua, api, shared;
        // --- sound files, programs ---

        /// The levels of a sound file, any format the engine plays: `{ rate,
        /// channels, frames, seconds, peaks, peak, onset, blocks }`, levels
        /// as linear gain. `peaks` holds the loudest sample of each channel,
        /// `peak` the loudest of all. `onset(level, from)` gives the time in
        /// seconds of the first frame, at `from` seconds or later, where a
        /// channel is louder than `level` (nil when none is). `blocks(from,
        /// to, ms)` gives the loudest sample of each block of `ms`
        /// milliseconds (default 1) between two times in seconds.
        /// @return types.SoundEnvelope
        fn sound_envelope(lua, _sh, path => String) { sound::sound_envelope(lua, &path) }
        /// Write a WAV file: `opts` is `{ rate, channels (2), bits (16, 24,
        /// or 32 for float) }`. `samples` is the interleaved samples as bytes
        /// of 32-bit floats in the order of the machine (`ffi.string` of a
        /// `float[?]`), or a function `(frame, count)` that gives them one
        /// piece at a time and nil at the end. Returns the number of frames.
        /// @param opts types.SoundWriteOptions
        /// @param samples string | function(frame: integer, count: integer): string
        /// @return integer
        fn sound_write(_, sh, (path, opts, samples) => (String, Table, LuaValue)) {
            let own = sh.session.borrow().own_writes();
            let claim = own.begin(path.into());
            sound::sound_write(&claim, &opts, samples)
        }
        /// Where a program is on `PATH`, as `command -v` says; nil when it
        /// is not there. A name with a `/` is checked as it is.
        /// @return string
        fn which(_, _sh, program => String) { Ok(program_path(&program)) }
        /// The space of the disk that holds a path: `{ free, total }` in
        /// bytes (free: what a program that is not root can use).
        /// @return types.DiskSpace
        fn fs_space(lua, _sh, path => String) {
            let st = rustix::fs::statvfs(path.as_str())
                .map_err(|e| mlua::Error::runtime(format!("{path}: {}", std::io::Error::from(e))))?;
            let free = st.f_bavail as f64 * st.f_frsize as f64;
            let total = st.f_blocks as f64 * st.f_frsize as f64;
            to_lua(lua, &DiskSpace { free, total })
        }
        /// The path of a new empty file in the temporary folder: `$TMPDIR`, or
        /// `/tmp` when it is not set. It is made with an exclusive create, so
        /// two callers never get the same name. An error comes back when the
        /// folder cannot be written, and it names the folder and the reason.
        /// The caller removes the file.
        /// @return string
        fn fs_tmpname(_, _sh, () => ()) {
            let folder = std::env::temp_dir();
            crate::tmpname::make(&folder)
                .map(|path| lua_path(&path))
                .map_err(|e| mlua::Error::runtime(format!("{}: {e}", lua_path(&folder))))
        }
        /// True when a file or directory is there (a link that leads nowhere is not).
        /// @return boolean
        fn fs_exists(_, _sh, path => String) { Ok(Path::new(&path).exists()) }
        /// @return {string}
        fn warnings(_, sh, () => ()) { Ok(std::mem::take(&mut sh.session.borrow_mut().doc.warnings)) }
        /// Open an item of the start that `paw --startuptime` times: a module,
        /// an extension, the configuration. `startup_leave` closes it with its
        /// line. Nothing happens when the start is not timed.
        /// @return nil
        fn startup_enter(_, _sh, () => ()) {
            crate::startuptime::enter();
            Ok(())
        }
        /// Close the item `startup_enter` opened last: its line in the file of
        /// `--startuptime` gives its time with and without the items opened in it.
        /// @return nil
        fn startup_leave(_, _sh, label => String) {
            crate::startuptime::leave(&label);
            Ok(())
        }
        /// True while `paw --startuptime` times the start.
        /// @return boolean
        fn startup_timed(_, _sh, () => ()) { Ok(crate::startuptime::is_on()) }
        /// What this build of paw has: `{ vm, features }`. `vm` is the Lua
        /// that runs the code, `"luajit"` or `"lua52"`. `features` lists
        /// what an extension can name in the `needs` of its manifest:
        /// `"ffi"` (LuaJIT's `ffi`), `"processes"` (helper programs,
        /// `io.popen`), `"network"` (sockets and requests over the network)
        /// and `"native"` (parts that Nix builds, such as plugins).
        /// @return types.Build
        fn build(lua, _sh, () => ()) {
            to_lua(lua, &Build { vm: BUILD_VM, features: build_features() })
        }
        /// @return types.Env
        fn env(lua, sh, () => ()) {
            let dirs = sh.session.borrow().places.dirs.clone();
            let env = Env {
                config_dir: lua_path(&sh.env.config_dir),
                runtime_dir: sh.env.runtime_dir.as_deref().map(lua_path),
                bundle_dir: sh.env.bundle_dir.as_deref().map(lua_path),
                clean: sh.env.clean,
                scripted: sh.env.scripted,
                terminal: sh.env.terminal,
                data_dir: lua_path(&dirs.paw_data()),
                state_dir: lua_path(&dirs.paw_state()),
                cache_dir: lua_path(&dirs.paw_cache()),
                pid: std::process::id(),
                session: crate::session::session_token(),
                started: crate::session::process_started(std::process::id()),
                argv: &sh.env.argv,
                teal_types: crate::kernel::teal_types(),
            };
            to_lua(lua, &env)
        }
        /// The text of a file of the runtime that is built into the program,
        /// by its path under `runtime`: a module (`lua/paw/util.tl`) or a
        /// declaration of Teal (`types/paw.d.tl`). Nil when the program has
        /// no such file. The loader checks the types of a file in Teal with
        /// these.
        /// @return string
        fn runtime_file(_, _sh, path => String) { Ok(crate::kernel::runtime_file(&path)) }
        /// @return any
        fn state_get(lua, sh, key => String) {
            match sh.state.borrow().get(&key) {
                Some(value) => to_lua(lua, value),
                None => Ok(LuaValue::Nil),
            }
        }
        /// @return nil
        fn state_set(lua, sh, (key, value) => (String, LuaValue)) {
            if value.is_nil() {
                sh.state.borrow_mut().remove(&key);
            } else {
                let value: Value = from_lua(lua, value)?;
                sh.state.borrow_mut().insert(key, value);
            }
            Ok(())
        }
        /// The entries of the folder `path`, sorted by name. With `prefix`,
        /// only the entries whose name starts with it, ASCII case ignored.
        /// paw reads the metadata of those entries only, so a completion
        /// in a folder of many files stays fast. With `metadata` false, paw
        /// skips the metadata: the entries then have no `mtime`, and
        /// `is_dir` comes from the entry type (a link to a folder is a
        /// folder).
        /// @return {types.DirEntry}
        fn read_dir(lua, _sh, (path, prefix, metadata) => (String, Option<String>, Option<bool>)) {
            let detail = Detail::from_metadata_flag(metadata);
            to_lua(lua, &list_dir(&path, &prefix.unwrap_or_default(), detail))
        }
    }
    Ok(())
}

/// `paw.api.which`: where a program is on `PATH`, like `command -v`.
fn program_path(program: &str) -> Option<String> {
    use std::os::unix::fs::PermissionsExt;
    let runnable = |p: &Path| {
        p.metadata()
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false)
    };
    if program.contains('/') {
        return runnable(Path::new(program)).then(|| program.to_string());
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(program))
        .find(|p| runnable(p))
        .map(|p| p.to_string_lossy().into_owned())
}
