//! Writing files so that no crash, power cut or full disk loses what was
//! there before.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};

/// `path` with `suffix` added to its name.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// The temporary file that a new version of `path` is written to before it
/// takes the name: `song.json.tmp`.
pub(crate) fn temp_path(path: &Path) -> PathBuf {
    with_suffix(path, ".tmp")
}

/// The file the previous version of `path` is kept in: `song.json.bak`.
pub(crate) fn backup_path(path: &Path) -> PathBuf {
    with_suffix(path, ".bak")
}

/// The files that [`write_file`] writes beside `path`: its temporary file,
/// the backup and the backup's temporary file.
pub(crate) fn side_files(path: &Path) -> [PathBuf; 3] {
    [temp_path(path), backup_path(path), temp_path(&backup_path(path))]
}

/// Write `bytes` to `path` so that at every moment `path` holds either all of
/// the old contents or all of the new: write a temporary file beside it,
/// flush it to the disk, rename it over `path` and flush the directory.
/// With `keep_backup`, the old contents are kept as `<path>.bak` first.
pub(crate) fn write_file(path: &Path, bytes: &[u8], keep_backup: bool) -> Result<()> {
    let tmp = stage(path, bytes)?;
    if keep_backup && path.is_file() {
        keep_previous(path).with_context(|| format!("keeping the previous {}", path.display()))?;
    }
    if let Err(err) = std::fs::rename(&tmp, path) {
        let _ = std::fs::remove_file(&tmp);
        return Err(err).with_context(|| format!("writing {}", path.display()));
    }
    sync_dir(&folder_of(path));
    Ok(())
}

/// Write `bytes` to the temporary file of `path` and flush it to the disk,
/// so that one rename makes it `path`. Gives the temporary file. A write
/// that fails leaves no temporary file.
pub(crate) fn stage(path: &Path, bytes: &[u8]) -> Result<PathBuf> {
    // An empty path would write `.tmp` into the current folder.
    if path.file_name().is_none() {
        bail!("a file needs a name, not the path \"{}\"", path.display());
    }
    let tmp = temp_path(path);
    let written = (|| -> std::io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .open(&tmp)?;
        file.write_all(bytes)?;
        file.sync_all()
    })();
    if let Err(err) = written {
        let _ = std::fs::remove_file(&tmp);
        return Err(err).with_context(|| format!("writing {}", tmp.display()));
    }
    Ok(tmp)
}

/// The folder that holds `path`: `.` for a bare name.
pub(crate) fn folder_of(path: &Path) -> PathBuf {
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

/// Make `<path>.bak` a copy of `path` as it is now. A hard link is instant
/// and costs no space; where links are not possible the file is copied.
/// Either way the `.bak` is replaced in one step, so it is never half there.
fn keep_previous(path: &Path) -> std::io::Result<()> {
    let bak = backup_path(path);
    let staged = temp_path(&bak);
    let _ = std::fs::remove_file(&staged);
    if std::fs::hard_link(path, &staged).is_err() {
        std::fs::copy(path, &staged)?;
        File::open(&staged)?.sync_all()?;
    }
    std::fs::rename(&staged, &bak)
}

/// Flush a directory's entries (a rename in it) to the disk. Best effort:
/// some file systems refuse to open a directory for this.
pub(crate) fn sync_dir(dir: &Path) {
    if let Ok(dir) = File::open(dir) {
        let _ = dir.sync_all();
    }
}

/// Bytes free for this user on the file system that holds `dir`.
pub(crate) fn free_space(dir: &Path) -> Option<u64> {
    let stat = rustix::fs::statvfs(dir).ok()?;
    Some(stat.f_bavail * stat.f_frsize)
}

#[cfg(test)]
mod tests {
    use super::*;
    use paw_test_support::scratch;

    #[test]
    fn a_path_without_a_file_name_is_refused_and_writes_nothing() {
        let dir = scratch("empty");
        assert!(write_file(&dir.join(".."), b"x", false).is_err());
        assert!(write_file(Path::new(""), b"x", false).is_err());
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0);
        assert!(!Path::new(".tmp").exists(), "nothing in the current folder");
    }

    #[test]
    fn the_previous_file_is_kept_as_bak() {
        let dir = scratch("bak");
        let path = dir.join("song.json");
        write_file(&path, b"one", true).unwrap();
        assert!(
            !backup_path(&path).exists(),
            "a first save has nothing to keep"
        );
        write_file(&path, b"two", true).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"two");
        assert_eq!(std::fs::read(backup_path(&path)).unwrap(), b"one");
        write_file(&path, b"three", true).unwrap();
        assert_eq!(std::fs::read(backup_path(&path)).unwrap(), b"two");
        let left: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(left.len(), 2, "no temporary files are left: {left:?}");
    }

    #[test]
    fn a_failed_write_leaves_the_old_file() {
        let dir = scratch("fail");
        let path = dir.join("song.json");
        write_file(&path, b"good", true).unwrap();
        // A directory where the temporary file would go makes the write fail.
        std::fs::create_dir_all(dir.join("song.json.tmp")).unwrap();
        assert!(write_file(&path, b"bad", true).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"good");
    }
}
