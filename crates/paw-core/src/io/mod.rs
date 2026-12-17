//! Helper processes and Unix sockets, for extensions that drive a program of
//! their own (a renderer, a language server) from Lua.
//!
//! Everything is addressed by number and moves as plain bytes, so `paw.api`
//! stays plain data. Reads never block. A process started with pipes is read
//! by a task on the kernel's I/O runtime (`crate::io_runtime`), which wakes
//! the kernel when bytes arrive, so that a script hears of them as an event
//! instead of polling; sockets are polled from a timer. Writes wait in
//! `poll(2)` for room, with a time limit. Handles live in the kernel, not in the Lua state, so they
//! survive `:reload`.
//!
//! A build without the feature `native` has no helper process and no
//! socket: there each call that would make one fails (`none`).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

/// Called from the task reading a piped process's output when a piped process has written something.
pub(crate) type Wake = Arc<dyn Fn() + Send + Sync>;

/// What `paw.api.proc_spawn` takes. A build without the feature `native`
/// reads it and starts no process.
#[derive(Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[cfg_attr(not(feature = "native"), expect(dead_code, reason = "no process starts in this build"))]
#[schemars(rename = "SpawnOptions")]
pub(crate) struct SpawnOpts {
    pub env: BTreeMap<String, String>,
    pub cwd: Option<PathBuf>,
    /// File that receives the program's output and errors, appended to.
    /// Without it they are discarded. With `pipe` it receives the errors alone.
    pub log: Option<PathBuf>,
    /// Talk to the program over its standard input and output, as a
    /// language server is talked to.
    pub pipe: bool,
    /// The program runs until something stops it (a tracker, a server): its
    /// running is not work that paw waits for. Paw waits for it until it
    /// writes to its `log` for the first time, and after it was asked to
    /// stop, until it ends. Ignored with `pipe`.
    pub until_stopped: bool,
}

/// `paw.api.proc_status(id)`: `code` is nil while the process runs or when
/// a signal ended it.
#[derive(Serialize, JsonSchema)]
pub(crate) struct ProcStatus {
    pub running: bool,
    pub code: Option<i32>,
    pub pid: u32,
}

#[cfg(feature = "native")]
mod unix;
#[cfg(feature = "native")]
pub(crate) use unix::Io;

#[cfg(not(feature = "native"))]
mod none;
#[cfg(not(feature = "native"))]
pub(crate) use none::Io;
