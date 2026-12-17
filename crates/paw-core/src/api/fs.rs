//! `paw.api.fs_*`: what the file manager (`paw/files.lua`) does to files.
//! A file of the user leaves its place by being moved, to another place or
//! to the trash, and what would overwrite is refused (`paw.api.fs_remove`
//! is for what paw made itself). Each change goes through [`Files`], which
//! claims the paths it changes.
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mlua::{Lua, Table};
use schemars::JsonSchema;
use serde::Serialize;
use paw_proto::dirs::Dirs;
use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};

use paw_types::names::{self, Scheme};
use crate::session::{OwnFile, OwnWrites};

use super::to_lua;

fn fail(what: String) -> mlua::Error {
    mlua::Error::runtime(what)
}

/// Make an empty file at `path` with an exclusive create: the call fails
/// with `AlreadyExists` when anything is at `path`, and never opens or
/// changes it. The mode is the default of a new file, the mode of the
/// process without its umask bits. Each place in paw-core that makes a file
/// this way calls this function.
pub(crate) fn create_exclusive(path: &Path) -> io::Result<()> {
    fs::OpenOptions::new().write(true).create_new(true).open(path).map(|_| ())
}

fn seconds(t: io::Result<std::time::SystemTime>) -> Option<f64> {
    t.ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64())
}

/// What the file manager changes on the disk. Each change gets a claim
/// from [`OwnWrites`] for every path that it makes, moves or removes, so
/// that a change in the project's folder made here is not asked about as
/// one from outside paw. The functions of `paw.api` that change files go
/// through it.
pub(crate) struct Files {
    own: OwnWrites,
    trash: Option<PathBuf>,
}

impl Files {
    pub(crate) fn new(own: OwnWrites, dirs: &Dirs) -> Self {
        Self { own, trash: trash_dir(dirs) }
    }

    /// Claims for each path in `places` and for each path under it that
    /// `walk` has: what a change of the tree at `walk` changes there.
    fn claims(&self, walk: &Path, places: &[&Path]) -> Vec<OwnFile> {
        let mut rels = Vec::new();
        tree_paths(walk, PathBuf::new(), &mut rels);
        let mut claims = Vec::new();
        for place in places {
            let place = std::path::absolute(place).unwrap_or_else(|_| place.to_path_buf());
            for rel in &rels {
                let path = if rel.as_os_str().is_empty() { place.clone() } else { place.join(rel) };
                claims.push(self.own.begin(path));
            }
        }
        claims
    }

    /// Make an empty file where there is none.
    pub(crate) fn create(&self, path: &Path) -> io::Result<()> {
        let _claims = self.claims(path, &[path]);
        create_exclusive(path)
    }

    /// Write `bytes` to the file `path`, in place of what is there, at
    /// once: through a temporary file beside it and a rename, both claimed.
    pub(crate) fn write(&self, path: &Path, bytes: &[u8]) -> anyhow::Result<()> {
        self.own.write_file(path, bytes, false)
    }

    /// Move `from` to `to`; see [`relocate`]. The paths are claimed only
    /// for a move that can be made.
    pub(crate) fn relocate(&self, from: &Path, to: &Path) -> Result<(), String> {
        from.symlink_metadata().map_err(|e| format!("{}: {e}", from.display()))?;
        if to.symlink_metadata().is_ok() {
            return Err(format!("{} is there already", to.display()));
        }
        let _claims = self.claims(from, &[from, to]);
        relocate(from, to)
    }

    /// Copy a file, or a directory with all it holds, to where there is
    /// nothing.
    pub(crate) fn copy(&self, from: &Path, to: &Path) -> Result<(), String> {
        if to.symlink_metadata().is_ok() {
            return Err(format!("{} is there already", to.display()));
        }
        let _claims = self.claims(from, &[to]);
        copy_tree(from, to).map_err(|e| format!("{}: {e}", from.display()))
    }

    /// Put a file or directory in the trash; returns where it is now. The
    /// paths are claimed only when there is a file and a trash.
    pub(crate) fn trash(&self, path: &Path) -> Result<PathBuf, String> {
        path.symlink_metadata().map_err(|e| format!("{}: {e}", path.display()))?;
        let Some(root) = self.trash.as_deref() else {
            return Err("there is no trash: no home directory".into());
        };
        let _claims = self.claims(path, &[path]);
        trash(path, Some(root))
    }

    /// Remove a file, or a directory with all it holds; nothing there is
    /// no error.
    pub(crate) fn remove(&self, path: &Path) -> io::Result<()> {
        let Ok(meta) = path.symlink_metadata() else { return Ok(()) };
        let _claims = self.claims(path, &[path]);
        if meta.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) }
    }
}

/// `rel` and the path under it, from `root`, of each entry that `root/rel`
/// holds. A link is not followed.
fn tree_paths(root: &Path, rel: PathBuf, out: &mut Vec<PathBuf>) {
    let here = root.join(&rel);
    let is_dir = here.symlink_metadata().is_ok_and(|m| m.is_dir());
    out.push(rel.clone());
    if !is_dir {
        return;
    }
    let Ok(entries) = fs::read_dir(&here) else {
        return;
    };
    for entry in entries.flatten() {
        tree_paths(root, rel.join(entry.file_name()), out);
    }
}

/// Move `from` to `to`, across file systems too (a file is copied and then
/// the original goes; a directory across file systems is refused).
fn relocate(from: &Path, to: &Path) -> Result<(), String> {
    if to.symlink_metadata().is_ok() {
        return Err(format!("{} is there already", to.display()));
    }
    match fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {
            if from.is_dir() {
                return Err(format!(
                    "{} cannot be moved to another disk as a folder: copy it with another program",
                    from.display()
                ));
            }
            fs::copy(from, to).map_err(|e| format!("copying {}: {e}", from.display()))?;
            fs::remove_file(from)
                .map_err(|e| format!("{} was copied but not removed: {e}", from.display()))
        }
        Err(e) => Err(format!("{}: {e}", from.display())),
    }
}

/// Copy a file, or a directory and all it holds; links are copied as links.
fn copy_tree(from: &Path, to: &Path) -> io::Result<()> {
    let meta = from.symlink_metadata()?;
    if meta.file_type().is_symlink() {
        std::os::unix::fs::symlink(fs::read_link(from)?, to)
    } else if meta.is_dir() {
        fs::create_dir(to)?;
        for entry in fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
        Ok(())
    } else {
        fs::copy(from, to).map(|_| ())
    }
}

/// The user's trash directory (freedesktop.org Trash specification).
fn trash_dir(dirs: &Dirs) -> Option<PathBuf> {
    Some(dirs.data.as_ref()?.join("Trash"))
}

/// A name in `dir` that is free, from `name`: `a.wav`, `a.2.wav`, `a.3.wav`.
/// A broken link takes its name too.
fn free_name(dir: &Path, name: &str) -> String {
    let (stem, ext) = names::split_ext(name);
    names::free(|n| dir.join(n).symlink_metadata().is_ok(), stem, ext, Scheme::Dot)
}

/// Everything but ASCII letters, digits and `/-_.~` is escaped.
const ESCAPED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'/')
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'~');

fn percent_encode(path: &str) -> String {
    utf8_percent_encode(path, ESCAPED).to_string()
}

/// Now, local time, as the trash records it: `2026-11-17T09:30:00`.
// libc, not jiff or chrono: the spec wants local time with no zone, and `localtime_r` gives it with no new dependency.
fn deletion_date() -> String {
    // SAFETY: `time` accepts a null pointer; `tm` is plain integers (and a pointer that
    // `localtime_r` sets), valid as all zeros; `localtime_r` writes only into `tm` and is
    // thread-safe.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        libc::localtime_r(&raw const now, &raw mut tm);
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            tm.tm_year + 1900,
            tm.tm_mon + 1,
            tm.tm_mday,
            tm.tm_hour,
            tm.tm_min,
            tm.tm_sec
        )
    }
}

/// Put a file in the trash, with the record of where it came from that
/// lets a file manager put it back, in the trash directory `root`. Returns
/// where it is now.
fn trash(path: &Path, root: Option<&Path>) -> Result<PathBuf, String> {
    path.symlink_metadata()
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let name = path.file_name().ok_or("there is no name to trash")?;
    let abs = fs::canonicalize(path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")))
        .map_err(|e| format!("{}: {e}", path.display()))?
        .join(name);
    let Some(root) = root else {
        return Err("there is no trash: no home directory".into());
    };
    let (files, info) = (root.join("files"), root.join("info"));
    for dir in [&files, &info] {
        fs::create_dir_all(dir).map_err(|e| format!("making the trash {}: {e}", dir.display()))?;
    }
    let kept = free_name(&files, &name.to_string_lossy());
    let record = format!(
        "[Trash Info]\nPath={}\nDeletionDate={}\n",
        percent_encode(&abs.to_string_lossy()),
        deletion_date()
    );
    let note = info.join(format!("{kept}.trashinfo"));
    fs::write(&note, record).map_err(|e| format!("writing {}: {e}", note.display()))?;
    let at = files.join(&kept);
    match fs::rename(&abs, &at) {
        Ok(()) => Ok(at),
        Err(e) => {
            let _ = fs::remove_file(&note);
            if e.raw_os_error() == Some(libc::EXDEV) {
                Err(format!(
                    "{} is on another disk than the trash, so it is left where it is",
                    abs.display()
                ))
            } else {
                Err(format!("{}: {e}", abs.display()))
            }
        }
    }
}

/// What is at a path, as `fs_stat` says: a link is looked at, not followed.
#[derive(Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum FileKind {
    File,
    Dir,
    Link,
}

/// `paw.api.fs_stat(path)`.
#[derive(Serialize, JsonSchema)]
struct FileStat {
    kind: FileKind,
    /// Whether a link leads to a directory.
    dir: bool,
    size: f64,
    /// Seconds since 1970.
    mtime: Option<f64>,
}

/// The format that the header of a sound file gives (`fs_sound`).
#[derive(Serialize, JsonSchema)]
struct SoundFormat {
    rate: u32,
    channels: u32,
    /// None when the header does not give it.
    seconds: Option<f64>,
}

/// The records that the doc lines of this area name (`types.FileStat`).
pub(crate) fn named_types(generator: &mut schemars::SchemaGenerator) {
    generator.subschema_for::<FileStat>();
    generator.subschema_for::<SoundFormat>();
}

pub(crate) fn install(lua: &Lua, api: &Table, files: &Rc<Files>) -> mlua::Result<()> {
    // `{ kind = "file" | "dir" | "link", dir, size, mtime }`, or nil when
    // nothing is there. A link is looked at, not followed, for its kind,
    // and `dir` is true if it leads to a directory.
    // @return types.FileStat
    api.set(
        "fs_stat",
        lua.create_function(guarded!("fs_stat", |lua, path: String| {
            let Ok(meta) = fs::symlink_metadata(&path) else {
                return Ok(mlua::Value::Nil);
            };
            let link = meta.file_type().is_symlink();
            let target = if link { fs::metadata(&path).ok() } else { None };
            let dir = target.as_ref().map_or(meta.is_dir(), |m| m.is_dir());
            let kind = if link {
                FileKind::Link
            } else if dir {
                FileKind::Dir
            } else {
                FileKind::File
            };
            let size = target.as_ref().map_or(meta.len(), |m| m.len()) as f64;
            to_lua(lua, &FileStat { kind, dir, size, mtime: seconds(meta.modified()) })
        }))?,
    )?;
    // The format a sound file's header says: `{ rate, channels, seconds }`
    // (`seconds` nil when the header does not say); an error for a file
    // that is not one.
    // @return types.SoundFormat
    api.set(
        "fs_sound",
        lua.create_function(guarded!("fs_sound", |lua, path: String| {
            let probe =
                paw_engine::probe::probe(Path::new(&path)).map_err(|e| fail(e.to_string()))?;
            to_lua(lua, &SoundFormat { rate: probe.sample_rate, channels: probe.channels, seconds: probe.seconds })
        }))?,
    )?;
    // Make a directory and the ones above it that are missing.
    // @return nil
    api.set(
        "fs_mkdir",
        lua.create_function(guarded!("fs_mkdir", |_, path: String| {
            fs::create_dir_all(&path).map_err(|e| fail(format!("{path}: {e}")))
        }))?,
    )?;
    let f = Rc::clone(files);
    // Make an empty file where there is none.
    // @return nil
    api.set(
        "fs_create",
        lua.create_function(guarded!("fs_create", move |_, path: String| {
            f.create(Path::new(&path)).map_err(|e| fail(format!("{path}: {e}")))
        }))?,
    )?;
    let f = Rc::clone(files);
    // Write `data` to the file `path`, in place of what is there. The file
    // holds the old bytes or all of the new ones at each moment: they go to
    // a temporary file beside it, which then takes its name.
    // @param path string
    // @param data string
    // @return nil
    api.set(
        "fs_write",
        lua.create_function(guarded!("fs_write", move |_, (path, data): (String, mlua::LuaString)| {
            f.write(Path::new(&path), &data.as_bytes()).map_err(|e| fail(format!("{path}: {}", e.root_cause())))
        }))?,
    )?;
    let f = Rc::clone(files);
    // Move a file or directory; it is refused where `to` is there already.
    // @return nil
    api.set(
        "fs_move",
        lua.create_function(guarded!("fs_move", move |_, (from, to): (String, String)| {
            f.relocate(Path::new(&from), Path::new(&to)).map_err(fail)
        }))?,
    )?;
    let f = Rc::clone(files);
    // Copy a file, or a directory with all it holds, to where there is nothing.
    // @return nil
    api.set(
        "fs_copy",
        lua.create_function(guarded!("fs_copy", move |_, (from, to): (String, String)| {
            f.copy(Path::new(&from), Path::new(&to)).map_err(fail)
        }))?,
    )?;
    let f = Rc::clone(files);
    // Put a file or directory in the freedesktop trash; returns where it is.
    // @return string
    api.set(
        "fs_trash",
        lua.create_function(guarded!("fs_trash", move |_, path: String| {
            f.trash(Path::new(&path))
                .map(|p| p.to_string_lossy().into_owned())
                .map_err(fail)
        }))?,
    )?;
    let f = Rc::clone(files);
    // Remove a file, or a directory with all it holds: only for what paw
    // or an extension made for itself, a cache or a temporary folder.
    // The files of the user go to the trash (`fs_trash`) instead.
    // Nothing there is no error.
    // @return nil
    api.set(
        "fs_remove",
        lua.create_function(guarded!("fs_remove", move |_, path: String| {
            f.remove(Path::new(&path)).map_err(|e| fail(format!("{path}: {e}")))
        }))?,
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(home: &Path) -> (Files, OwnWrites) {
        let own = OwnWrites::default();
        let dirs = Dirs { data: Some(home.join("data")), ..Dirs::default() };
        (Files::new(own.clone(), &dirs), own)
    }

    #[test]
    fn an_exclusive_create_makes_an_empty_file_and_refuses_a_name_that_is_taken() {
        use std::os::unix::fs::PermissionsExt;
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new");
        create_exclusive(&path).expect("a name that is free");
        let meta = fs::metadata(&path).unwrap();
        assert!(meta.is_file() && meta.len() == 0, "an empty regular file");
        assert_eq!(meta.permissions().mode() & 0o7111, 0, "a new file has no execute bit and no special bit");

        fs::write(&path, "kept").unwrap();
        let error = create_exclusive(&path).expect_err("a name that is taken");
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists, "{error}");
        assert_eq!(fs::read_to_string(&path).unwrap(), "kept", "the file that was there is not changed");

        let missing = folder.path().join("gone").join("new");
        let error = create_exclusive(&missing).expect_err("a folder that is not there");
        assert_eq!(error.kind(), io::ErrorKind::NotFound, "{error}");
    }

    #[test]
    fn a_move_and_a_copy_are_paws_at_both_ends() {
        let home = tempfile::tempdir().unwrap();
        let (files, own) = files(home.path());
        let media = home.path().join("media");
        fs::create_dir_all(media.join("takes")).unwrap();
        fs::write(media.join("takes/Mic-take1.wav"), b"RIFF").unwrap();
        files.relocate(&media.join("takes"), &media.join("kept")).unwrap();
        assert!(own.is_own(&media.join("takes/Mic-take1.wav")), "the file that left");
        assert!(own.is_own(&media.join("kept/Mic-take1.wav")), "the file where it went");
        files.copy(&media.join("kept/Mic-take1.wav"), &media.join("copy.wav")).unwrap();
        assert!(own.is_own(&media.join("copy.wav")), "the copy");
    }

    #[test]
    fn a_file_put_in_the_trash_is_paws_where_it_was() {
        let home = tempfile::tempdir().unwrap();
        let (files, own) = files(home.path());
        let take = home.path().join("media/Mic-take1.wav");
        fs::create_dir_all(take.parent().unwrap()).unwrap();
        fs::write(&take, b"RIFF").unwrap();
        files.trash(&take).unwrap();
        assert!(!take.exists());
        assert!(own.is_own(&take));
    }

    #[test]
    fn percent_encode_escapes_all_but_the_safe_bytes() {
        assert_eq!(percent_encode("/a b/100%/ü#?.wav~-_"), "/a%20b/100%25/%C3%BC%23%3F.wav~-_");
    }
}
