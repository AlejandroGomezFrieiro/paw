//! A rescan of the plugin files in two steps, so that the slow step can
//! run on a thread: [`Rescan::look`] asks a helper process what is in
//! each CLAP and VST3 file that the cache does not know, and
//! [`Rescan::register`](paw_engine::PluginRescan::register) registers the
//! plugins again on the main thread with the answers.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use paw_engine::Registry;

use crate::{Cache, Found, PluginDirs, PluginFormat, clap::Clap, find_bundles, list_apart, sandbox, vst3::Vst3};

/// A file that the look reads: its format, the bundle, and the real path
/// of the library that the cache keys it by.
struct Unknown {
    format: &'static str,
    bundle: PathBuf,
    real: PathBuf,
}

/// A rescan of plugin files, as if they had changed: every one, or (with
/// a name) those whose file name or plugin names contain it. All plugins
/// are then registered again, in helper processes where those are used,
/// with the kinds that a new start gives them: a plugin that is not found
/// again has no kind any more. The register starts from no plugin kind, as
/// a helper process does: a kind of the last scan that stayed would take
/// the name of a VST3 plugin, and the plugin would come back as
/// `vst3:<name> (2)`, a kind that no helper knows.
///
/// The look reads files only when a helper process can read them. Without
/// one, a file is loaded into this process, which only the main thread
/// may do: then the register step reads it.
pub struct Rescan {
    cache_file: Option<PathBuf>,
    dirs: PluginDirs,
    unknown: Vec<Unknown>,
    answers: Vec<(PathBuf, Result<Vec<Found>, String>)>,
}

impl Rescan {
    /// Forget what the cache knows of the files to read again, and find
    /// the files that the look reads.
    pub fn start(cache_file: Option<&Path>, name: Option<&str>, dirs: &PluginDirs) -> Self {
        let mut cache = Cache::load(cache_file);
        forget(&mut cache, name);
        cache.write();
        let unknown = if sandbox::host_command().is_some() {
            let mut unknown = unknown_files::<Clap>(&cache, dirs);
            unknown.extend(unknown_files::<Vst3>(&cache, dirs));
            unknown
        } else {
            Vec::new()
        };
        Self { cache_file: cache_file.map(Path::to_path_buf), dirs: dirs.clone(), unknown, answers: Vec::new() }
    }
}

impl paw_engine::PluginRescan for Rescan {
    fn files(&self) -> usize {
        self.unknown.len()
    }

    fn look(&mut self, done: &AtomicUsize) {
        for file in std::mem::take(&mut self.unknown) {
            let answer = list_apart(file.format, &file.bundle, || anyhow::bail!("no helper process can read it"))
                .map_err(|err| format!("{err:#}"));
            self.answers.push((file.real, answer));
            done.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn register(self: Box<Self>, registry: &mut Registry) -> Vec<String> {
        let mut cache = Cache::load(self.cache_file.as_deref());
        cache.answers.extend(self.answers);
        registry.unregister_where(|info| info.format.is_plugin());
        let notes = crate::register_with(registry, cache, &self.dirs, |_| {});
        sandbox::wrap(registry, &self.dirs);
        notes
    }
}

/// Forget the files that `name` matches, or every file and the LV2
/// plugins with no name.
fn forget(cache: &mut Cache, name: Option<&str>) {
    match name {
        None => {
            cache.files.clear();
            cache.lv2 = None;
        }
        Some(name) => {
            let name = name.to_lowercase();
            cache.files.retain(|path, file| {
                let named = path.to_string_lossy().to_lowercase().contains(&name)
                    || file.plugins.as_ref().is_ok_and(|found| found.iter().any(|p| p.name.to_lowercase().contains(&name)));
                !named
            });
        }
    }
}

/// The files of format `F` that `cache` does not know as they are now.
fn unknown_files<F: PluginFormat>(cache: &Cache, dirs: &PluginDirs) -> Vec<Unknown> {
    find_bundles(&dirs.search(F::usual(dirs)), F::NAME)
        .into_iter()
        .filter_map(|bundle| {
            let library = F::library(&bundle).ok()?;
            let real = std::fs::canonicalize(&library).unwrap_or(library);
            (!cache.knows(&real)).then_some(Unknown { format: F::NAME, bundle, real })
        })
        .collect()
}
