//! The model side of paw: the project and the edits of it.
//!
//! The kernel (paw-core) keeps a [`document::Document`] in its session
//! and re-exports these modules at its own root, so that its code names
//! them as `crate::model` and `crate::document`. An item is `pub` only
//! when paw-core or another crate uses it. Each module here names only
//! the other modules here, paw-types and chain-syntax: no Lua, no engine,
//! no thread and no call to the operating system, so the crate builds for
//! `wasm32-unknown-unknown`.

pub mod attr_map;
pub mod clipfile;
pub mod document;
pub mod edits;
pub mod events;
pub mod history;
pub mod model;
