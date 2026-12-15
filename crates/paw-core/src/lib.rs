//! The kernel of paw: the project model, the engine it drives, and the Lua
//! state that everything user-facing is written in.

// The interface of the crate: what the binary (paw-tui), the fuzz targets
// and the benchmarks use. In these modules, an item is `pub` only when one
// of them uses it, or when it is part of an item that they use (the type
// of a `pub` field, for example). Each other module is private to the crate.
pub mod api;
pub mod clipfile;
pub mod clock;
pub mod grid;
pub mod lang_tool;
pub mod logging;
pub mod media;
pub mod model;
pub mod remote;
pub mod rpc;
pub mod session;
pub mod startuptime;
pub mod stretch;
pub mod sync;
#[cfg(feature = "native")]
pub mod tls;

pub use kernel::{Frontend, InputEvent, Kernel, KernelMsg, KernelOpts, KernelSender};
pub use session::Threads;

mod admission;
mod api_schema;
mod attr_map;
mod bake;
mod bars;
mod chain_schema;
mod chain_text;
mod codec;
mod colour_depth;
mod compose;
mod dir_listing;
mod doorbell;
mod cmdline;
mod edits;
mod ex;
mod events;
mod ext_api;
mod frontend_state;
mod audio;
mod freeze;
mod lane_lookup;
mod words;
#[cfg(test)]
mod golden;
mod fs_api;
mod history;
mod tmpname;
mod undofile;
#[cfg(not(feature = "native"))]
mod host;
mod io;
mod jobs;
#[cfg(feature = "native")]
mod io_runtime;
#[cfg(target_os = "linux")]
mod jit_profile;
mod kernel;
mod keymap;
mod textbuf;
mod lua_heap;
mod luadev_api;
mod measure;
mod messages;
mod monitor;
mod names;
mod mixer;
mod painter;
mod peaks;
mod path_complete;
mod pick;
#[cfg(test)]
mod props;
mod resample;
mod rows;
mod safe;
mod scene;
mod stretched;
mod tempo_api;
mod ticker;
mod toml_api;
mod upload;
mod view_state;
mod views;
mod surfaces;
mod warp;
mod watchdog;
mod xml;

