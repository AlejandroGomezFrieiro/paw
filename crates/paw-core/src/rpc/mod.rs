//! The control socket: other processes, on this machine or another, call
//! into a running kernel and hear from it, one JSON object per line.
//!
//! Request: `{"id": 1, "method": "eval", "params": ["return paw.transport.position"]}`
//! Reply: `{"id": 1, "result": 3.5}` or `{"id": 1, "error": "..."}`
//! Pushed: `{"event": "transport.play", "payload": {"position": 0}}`
//!
//! A connection only hears what it asked for (`subscribe`, `frontend.watch`,
//! `ui.attach`: see docs/reference/protocol.md). Replies and events go out through one
//! queue per connection, in the order they were made.
//!
//! Two ways in: a Unix socket, which whoever may open the file may use, and
//! TCP, inside TLS (see `crate::tls`), where a connection first has to show
//! that it knows the token without sending it (`hello`). TCP in the clear
//! is only there when asked for, for a network you trust.
//!
//! Every connection is two tasks on the kernel's I/O runtime (see
//! `crate::io_runtime`): one reads requests and hands them to the kernel's
//! channel, the other writes what the kernel queued. The kernel's Lua loop
//! never waits on them.
//!
//! The server is in `server`, with the feature `native`. A build without
//! it has no control socket, and so no connection: `none`.

use serde_json::Value;
use tokio::sync::oneshot;

pub(crate) use paw_proto::{ClientId, VERSION};

#[cfg(feature = "native")]
mod server;
#[cfg(feature = "native")]
pub use server::*;

#[cfg(not(feature = "native"))]
mod none;
#[cfg(not(feature = "native"))]
pub use none::Clients;

/// Where the kernel puts its answer to one call.
pub(crate) type Reply = oneshot::Sender<Result<Value, String>>;
