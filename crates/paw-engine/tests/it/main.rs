//! The integration tests of the engine, in one binary: each file in
//! `tests/` links the crate again, so the areas are modules of this
//! binary. `tests/no_alloc.rs` stays a binary of its own, because it sets
//! a global allocator for its process.

#![expect(clippy::unwrap_used, reason = "test code: a failed unwrap is a failed test")]

mod common;

mod bend;
mod bus_clips;
mod clips;
mod decode;
mod graph;
mod launch;
mod meters;
mod midi_out;
mod midi_ports;
mod nest_transport;
mod null;
mod outs;
mod punch;
mod sleep;
mod states;
mod takes;
mod tempo;
mod threads;
