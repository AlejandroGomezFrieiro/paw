//! CLAP hosting. The file's entry, its plugin factory, the plugin instance,
//! the host's callbacks, processing (events, buffers, transport, tail) and the
//! plugin's extensions go through Clack (`clack-host` and `clack-extensions`).
//! paw's own types are the extensions Clack has none for: the preset-load
//! extension's compatible id and paw's `dev.paw.call/1`.
//!
//! Threading follows the CLAP rules: a plugin is created, activated,
//! deactivated and destroyed on the main thread, and `start_processing` and
//! `process` run on the audio thread. [`device::ClapDevice`] is the
//! audio-thread half and [`controller::ClapController`] the main-thread half;
//! both hold the same [`shared::Shared`], which destroys the plugin when the
//! last of them is dropped.
//!
//! The files, by role:
//!
//! - `library.rs`: the load of a `.clap` file and the list of its plugins.
//! - `host.rs`: what the host offers the plugin (its callbacks), and the
//!   flags in which they note what the plugin asked for.
//! - `shared.rs`: the plugin instance that both halves hold.
//! - `factory.rs`: the creation of an instance, and what the plugin tells of
//!   itself (parameters, ports, note dialects, key names).
//! - `device.rs`: the audio thread only: `process` and its buffers.
//! - `events.rs`: paw's events to CLAP's events, and the plugin's output
//!   events back.
//! - `controller.rs`: the main-thread half: parameters, changes, calls and
//!   attachments.
//! - `editor.rs`: the plugin's editor window.
//! - `state.rs`: the plugin's state and its presets.

mod controller;
mod device;
mod editor;
mod events;
mod factory;
mod host;
mod library;
mod shared;
mod state;

use std::ffi::CString;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use anyhow::Result;
use paw_engine::{DeviceFactory, DeviceFormat, DeviceInfo, Registry};

use crate::{Folder, Found, PluginDirs, PluginFormat, PluginSource};

/// The text in a fixed-size buffer that a plugin filled, as Clack gives it:
/// up to its first NUL, or the whole buffer when the plugin wrote none.
fn buffer_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Load a file and list the plugins in it.
/// What is in a plugin file, for the helper that looks into them.
pub(crate) fn list_file(path: &Path, libraries: &[PathBuf]) -> Result<Vec<Found>> {
    library::list(path, libraries)
}

/// CLAP, for [`scan_in`](crate::scan_in): a `.clap` is a single shared
/// library on Linux, and its plugins are `clap:<id>`. CLAP asks a host to
/// search folders to the end, so a folder named `.clap` is searched too.
pub(crate) struct Clap;

impl PluginFormat for Clap {
    const NAME: &'static str = "clap";
    const FORMAT: DeviceFormat = DeviceFormat::Clap;
    const ONE_PER_ID: bool = false;
    const FOLDER: Folder = Folder::Searched;

    fn library(bundle: &Path) -> Result<PathBuf, String> {
        if bundle.is_dir() {
            return Err("it is a folder with no CLAP library in it".into());
        }
        Ok(bundle.to_path_buf())
    }

    fn usual(dirs: &PluginDirs) -> &[PathBuf] {
        &dirs.clap
    }

    fn list(bundle: &Path, libraries: &[PathBuf]) -> Result<Vec<Found>> {
        library::list(bundle, libraries)
    }

    fn kind(found: &Found, _registry: &Registry) -> String {
        format!("clap:{}", found.id)
    }

    fn source(info: &DeviceInfo, bundle: &Path) -> Option<PluginSource> {
        Some(PluginSource::Clap { library: bundle.to_path_buf(), id: info.id.clone() })
    }
}

/// The factory of the plugin `info.id` of the CLAP `library`, or `None`
/// when the id is not one that CLAP can use.
pub(crate) fn factory(info: DeviceInfo, library: &Path, dirs: &PluginDirs) -> Option<Rc<dyn DeviceFactory>> {
    let id = CString::new(info.id.as_str()).ok()?;
    Some(Rc::new(factory::ClapFactory {
        info,
        id,
        path: library.to_path_buf(),
        libraries: dirs.libraries.clone(),
    }))
}
