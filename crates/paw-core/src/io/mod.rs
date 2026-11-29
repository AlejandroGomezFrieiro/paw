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

use std::sync::Arc;

/// Called from the task reading a piped process's output when a piped process has written something.
pub(crate) type Wake = Arc<dyn Fn() + Send + Sync>;

#[cfg(feature = "native")]
mod unix;
#[cfg(feature = "native")]
pub(crate) use unix::Io;

#[cfg(not(feature = "native"))]
mod none;
#[cfg(not(feature = "native"))]
pub(crate) use none::Io;
