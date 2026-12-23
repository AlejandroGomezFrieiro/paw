//! Opening a plugin's shared library where the system's libraries are not
//! where the loader looks.
//!
//! A plugin built elsewhere names the libraries it needs (`libfreetype.so.6`,
//! `libcurl.so.4`) and expects the loader to find them. On NixOS nothing is
//! on the loader's default path, and this program's own search path only
//! covers what it was built against. So when a library is missing, it is
//! looked for in the places a system keeps libraries for programs that were
//! not built for it, loaded from there, and the plugin tried again.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, Once};

use anyhow::{Context, Result, anyhow};
use libloading::os::unix::{Library, RTLD_LAZY, RTLD_LOCAL};

/// What the loader says when a needed library is not found.
const MISSING: &str = ": cannot open shared object file";

/// Libraries that plugins open by name while they run, rather than name as
/// needed: a window toolkit looks for the display's libraries this way.
/// Loading them ahead means those lookups succeed.
const OPENED_LATER: &[&str] = &[
    "libX11.so.6",
    "libXext.so.6",
    "libXrender.so.1",
    "libXrandr.so.2",
    "libXinerama.so.1",
    "libXcursor.so.1",
    "libXcomposite.so.1",
    "libxcb.so.1",
    "libGL.so.1",
    "libasound.so.2",
    "libfontconfig.so.1",
    "libfreetype.so.6",
];

/// The library a loader error says is missing, if that is what it says.
fn missing(message: &str) -> Option<&str> {
    let end = message.find(MISSING)?;
    let name = message[..end].rsplit(": ").next()?.trim();
    (!name.is_empty() && !name.contains('/')).then_some(name)
}

/// The folders of `dirs` that exist now, in order: a folder can come after
/// the program starts (a package is installed).
fn existing(dirs: &[PathBuf]) -> impl Iterator<Item = &PathBuf> {
    dirs.iter().filter(|dir| dir.is_dir())
}

/// Load a library found in one of the folders of `dirs`, and whatever it
/// needs in turn. It stays loaded: the plugins that need it are never
/// unloaded either.
fn preload(name: &str, dirs: &[PathBuf], depth: usize) -> bool {
    for dir in existing(dirs) {
        let candidate = dir.join(name);
        if candidate.exists() && open_at(&candidate, dirs, depth + 1).is_ok() {
            return true;
        }
    }
    false
}

fn open_at(path: &Path, dirs: &[PathBuf], depth: usize) -> Result<()> {
    let library = open_with(path, dirs, depth)?;
    std::mem::forget(library);
    Ok(())
}

fn open_with(path: &Path, dirs: &[PathBuf], depth: usize) -> Result<Library> {
    let mut given_up: Vec<String> = Vec::new();
    loop {
        // SAFETY: Loading a library runs its initializers; paw loads only plugin libraries it was asked
        // to open, and the path is a valid file path. The same trust as any plugin load.
        let err = match unsafe { Library::open(Some(path), RTLD_LAZY | RTLD_LOCAL) } {
            Ok(library) => return Ok(library),
            Err(err) => err.to_string(),
        };
        // Bounded: a library is looked for once, and chains are short.
        match missing(&err) {
            Some(name)
                if depth < 8 && !given_up.iter().any(|n| n == name) && given_up.len() < 64 =>
            {
                if !preload(name, dirs, depth) {
                    return Err(anyhow!(
                        "{err} (looked for {name} in {} too; set PAW_PLUGIN_LIBS to where it is)",
                        existing(dirs)
                            .map(|d| d.display().to_string())
                            .collect::<Vec<_>>()
                            .join(", ")
                    ));
                }
                given_up.push(name.to_string());
            }
            _ => return Err(anyhow!("{err}")),
        }
    }
}

/// What tells one version of a file on disk from the next. A new file in
/// its place has another inode. A write into the file changes its size or
/// its times, and a write always sets the time of the change (`ctime`),
/// which no program can set back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LibraryStamp {
    device: u64,
    inode: u64,
    size: u64,
    modified: (i64, i64),
    changed: (i64, i64),
}

impl LibraryStamp {
    fn of(path: &Path) -> Result<Self> {
        let meta = std::fs::metadata(path).with_context(|| format!("cannot read {}", path.display()))?;
        Ok(Self {
            device: meta.dev(),
            inode: meta.ino(),
            size: meta.size(),
            modified: (meta.mtime(), meta.mtime_nsec()),
            changed: (meta.ctime(), meta.ctime_nsec()),
        })
    }

    /// Whether both are of one file on disk, under any path.
    fn same_file(&self, other: &Self) -> bool {
        (self.device, self.inode) == (other.device, other.inode)
    }
}

/// Why no new plugin comes from a library that this process opened before
/// its file changed. It is true of this process only: another process
/// loads the new file, so the cache of plugin files does not keep it.
#[derive(Debug, thiserror::Error)]
#[error(
    "{} changed on disk after paw loaded it: restart paw to load the new file. \
     A plugin that runs in paw's own process loads its file only once",
    path.display()
)]
pub(crate) struct ChangedOnDisk {
    path: PathBuf,
}

/// The plugin libraries that this process opened, each with its stamp at
/// the open. A library is never closed, and the loader gives the open
/// library again for its path and for its inode under another path (a
/// link), whatever the file holds now. A file that is written over in
/// place is worse: the kernel drops the pages that the loader relocated,
/// so the next call into the library jumps to an offset of the file. So a
/// library whose file changed is not used again.
static OPENED: Mutex<Vec<(PathBuf, LibraryStamp)>> = Mutex::new(Vec::new());

/// The stamp of `path` now, or why no new plugin can come from it: this
/// process opened it, or the same file under another path, and the file
/// changed on disk since then ([`ChangedOnDisk`]).
fn stamp_if_unchanged(path: &Path) -> Result<LibraryStamp> {
    let now = LibraryStamp::of(path)?;
    let opened = OPENED.lock().expect("a thread panicked while it held the lock");
    let changed = opened.iter().any(|(known, then)| (known == path || then.same_file(&now)) && *then != now);
    if changed {
        return Err(ChangedOnDisk { path: path.to_path_buf() }.into());
    }
    Ok(now)
}

/// Fail when this process opened the library `path` and its file changed
/// on disk since then. Call it before each use of a library that a format
/// keeps open.
pub(crate) fn check_unchanged(path: &Path) -> Result<()> {
    stamp_if_unchanged(path).map(drop)
}

/// Open a plugin's shared library, finding the libraries it needs where the
/// loader alone would not: in `dirs` ([`crate::PluginDirs`] gives them).
/// It fails when this process opened the file before, under any path, and
/// the file changed on disk since then.
pub fn open_library(path: &Path, dirs: &[PathBuf]) -> Result<Library> {
    open_stamped(path, || open_plugin_library(path, dirs))
}

/// Open the library of an attachment, which names all that it needs. It
/// fails for a changed file as [`open_library`] does.
pub(crate) fn open_attachment(path: &Path) -> Result<Library> {
    open_stamped(path, || {
        // SAFETY: Loading a library runs its initializers; an extension of the user asked for this one,
        // with the same trust as a plugin.
        Ok(unsafe { Library::open(Some(path), RTLD_LAZY | RTLD_LOCAL) }?)
    })
}

/// Open the library `path` with `open` and keep its stamp, or fail when
/// its file changed since this process opened it.
fn open_stamped(path: &Path, open: impl FnOnce() -> Result<Library>) -> Result<Library> {
    let stamp = stamp_if_unchanged(path)?;
    let library = open()?;
    let mut opened = OPENED.lock().expect("a thread panicked while it held the lock");
    if !opened.iter().any(|(opened, _)| opened == path) {
        opened.push((path.to_path_buf(), stamp));
    }
    Ok(library)
}

fn open_plugin_library(path: &Path, dirs: &[PathBuf]) -> Result<Library> {
    // Have ready what a plugin will look for by name once it runs. Every
    // plugin, not only one whose own needs were missing: a plugin that names
    // nothing as needed still opens the display's libraries for its editor,
    // and without them the editor's window stays empty.
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for name in OPENED_LATER {
            // SAFETY: Loading a library the plugin would look for by name runs its initializers, the same
            // trust as loading the plugin; the handle is forgotten so the library stays loaded.
            let found = unsafe {
                Library::open(Some(name), RTLD_LAZY | RTLD_LOCAL)
                    .map(std::mem::forget)
                    .is_ok()
            };
            if !found {
                preload(name, dirs, 0);
            }
        }
    });
    // SAFETY: Loading a library runs its initializers; this is the plugin load the user asked for.
    let library = match unsafe { Library::open(Some(path), RTLD_LAZY | RTLD_LOCAL) } {
        Ok(library) => library,
        Err(err) if missing(&err.to_string()).is_some() => open_with(path, dirs, 0)?,
        Err(err) => return Err(anyhow!("{err}")),
    };
    crate::window::tolerate_x_errors();
    Ok(library)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loader_error_names_the_library_that_is_missing() {
        assert_eq!(
            missing("libfreetype.so.6: cannot open shared object file: No such file or directory"),
            Some("libfreetype.so.6")
        );
        assert_eq!(
            missing("/x/a.so: libcurl.so.4: cannot open shared object file: No such file"),
            Some("libcurl.so.4")
        );
        // The plugin's own file being absent is not a missing dependency.
        assert_eq!(
            missing("/x/a.so: cannot open shared object file: No such file or directory"),
            None
        );
        assert_eq!(missing("undefined symbol: foo"), None);
    }
}
