//! The empty files with new names in the temporary folder that
//! `paw.api.fs_tmpname` gives. They are made outside a project folder, so
//! they are not claimed (tools/ast-grep/writes/allowed.txt).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The names a temporary file tries before it gives up: another process took
/// each of them.
const TMPNAME_TRIES: u32 = 64;

static TMPNAME_COUNT: AtomicU64 = AtomicU64::new(0);

/// Make a new empty file in `folder` and give its path. The create is
/// exclusive, so two callers never get the same file. The name holds the
/// process id, `count` and the number of the try, so a name that another
/// process took gets the next one.
fn make_in(folder: &Path, count: u64) -> std::io::Result<PathBuf> {
    let pid = std::process::id();
    let mut taken = std::io::Error::other("every name is taken");
    for attempt in 0..TMPNAME_TRIES {
        let path = folder.join(format!("paw-{pid}-{count}-{attempt}"));
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(_file) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => taken = e,
            Err(e) => return Err(e),
        }
    }
    Err(taken)
}

/// [`make_in`] with the next count of this process, so that a caller
/// never takes the names of another caller.
pub(crate) fn make(folder: &Path) -> std::io::Result<PathBuf> {
    make_in(folder, TMPNAME_COUNT.fetch_add(1, Ordering::Relaxed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_call_gives_its_own_empty_file() {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let first = make(folder.path()).expect("a first name");
        let second = make(folder.path()).expect("a second name");
        assert_ne!(first, second, "a name is never given two times");
        for path in [first, second] {
            assert!(path.is_file(), "{} is a file", path.display());
            assert_eq!(std::fs::metadata(&path).expect("the size of the file").len(), 0, "{} is empty", path.display());
        }
    }

    #[test]
    fn a_folder_that_is_not_there_gives_the_reason() {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let reason = make(&folder.path().join("gone")).expect_err("a folder that is not there");
        assert_eq!(reason.kind(), std::io::ErrorKind::NotFound, "{reason}");
    }

    #[test]
    fn a_count_whose_names_are_all_taken_gives_an_error_and_keeps_each_file() {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let count = TMPNAME_COUNT.fetch_add(1, Ordering::Relaxed);
        let pid = std::process::id();
        let written: Vec<PathBuf> =
            (0..TMPNAME_TRIES).map(|attempt| folder.path().join(format!("paw-{pid}-{count}-{attempt}"))).collect();
        for path in &written {
            std::fs::write(path, "kept").expect("a file with the name that another caller took");
        }
        let error = make_in(folder.path(), count).expect_err("every name of the count is taken");
        assert_eq!(error.kind(), std::io::ErrorKind::AlreadyExists, "{error}");
        for path in &written {
            assert_eq!(std::fs::read_to_string(path).expect("a file that the name holds"), "kept", "{} is not overwritten", path.display());
        }
    }
}
