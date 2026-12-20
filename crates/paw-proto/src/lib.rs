//! The client's side of the kernel's control protocol: one JSON object per
//! line over a Unix socket, or over TCP inside TLS. docs/reference/protocol.md
//! describes it; the server's side is `paw_core::rpc`. Kept apart from the
//! kernel so that a program that only talks to one (the window, a remote
//! terminal) need not be built with it.
//!
//! The I/O runs on one tokio runtime for the process (`runtime`), and
//! [`Connection`] is a blocking facade over it: a call waits for its
//! answer, and what the kernel pushes waits in a channel until it is taken.

pub mod dirs;
pub mod monitor;
#[cfg(feature = "net")]
pub mod runtime;
#[cfg(feature = "net")]
pub mod tls;
#[cfg(feature = "net")]
mod client;

#[cfg(feature = "net")]
pub use client::{Connection, call, client_socket, instances_text, proof, sha256};
#[cfg(feature = "net")]
pub use tls::Wire;

/// The protocol's version, told in `hello`: 2 added pushed events,
/// subscriptions, the screen for remote terminals, and TCP; 3 put TCP inside
/// TLS and gave every attached terminal and window a seat of its own.
pub const VERSION: u32 = 3;

/// The error of a call whose kernel stopped before it answered.
pub const KERNEL_GONE: &str = "the kernel went away";

/// A connection, as the kernel names it. 0 is no connection at all: the
/// program's own terminal, or a call made from inside.
pub type ClientId = u64;
