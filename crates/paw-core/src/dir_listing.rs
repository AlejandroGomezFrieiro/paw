//! Reading a folder: the names that start with a prefix, the folder
//! flag of each entry and, when asked, its time of the last write.
//! `paw.api.read_dir` and the completion of paths share it.

/// True when `name` starts with `prefix`, ASCII case ignored. An empty
/// prefix matches each name.
pub(crate) fn name_starts_with(name: &std::ffi::OsStr, prefix: &str) -> bool {
    name.as_encoded_bytes()
        .get(..prefix.len())
        .is_some_and(|head| head.eq_ignore_ascii_case(prefix.as_bytes()))
}

/// One entry of a folder as `read_dir` gives it. `mtime` is the time of
/// the last write in seconds since 1970, and is `None` when the caller
/// asked for no metadata.
#[derive(Debug, PartialEq, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "DirEntry")]
pub(crate) struct ListedEntry {
    pub(crate) name: String,
    pub(crate) is_dir: bool,
    pub(crate) mtime: Option<f64>,
}

/// Whether the folder flag of an entry comes from its type only, or the
/// entry also gets its time of the last write.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Detail {
    Type,
    Metadata,
}

impl Detail {
    pub(crate) fn from_metadata_flag(metadata: Option<bool>) -> Self {
        if metadata.unwrap_or(true) { Self::Metadata } else { Self::Type }
    }
}

/// The folder flag and the time of the last write of `entry`, from one
/// read of its metadata. A link is a folder when its target is a folder.
fn entry_with_metadata(entry: &std::fs::DirEntry) -> (bool, Option<f64>) {
    let metadata = entry.metadata().ok();
    let is_dir = match &metadata {
        Some(m) if m.file_type().is_symlink() => entry.path().is_dir(),
        Some(m) => m.is_dir(),
        None => false,
    };
    let mtime = metadata
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs_f64());
    (is_dir, mtime)
}

/// The folder flag of `entry` from the type that the folder read gave.
/// Only a link costs one more call, to follow it.
fn entry_type_only(entry: &std::fs::DirEntry) -> bool {
    match entry.file_type() {
        Ok(kind) if kind.is_symlink() => entry.path().is_dir(),
        Ok(kind) => kind.is_dir(),
        Err(_) => false,
    }
}

/// The entries of the folder `path` whose names start with `prefix`,
/// sorted by name. Empty when the folder cannot be read.
pub(crate) fn list_dir(path: &str, prefix: &str, detail: Detail) -> Vec<ListedEntry> {
    let Ok(entries) = std::fs::read_dir(path) else { return Vec::new() };
    let mut listed: Vec<ListedEntry> = entries
        .flatten()
        .filter(|e| name_starts_with(&e.file_name(), prefix))
        .map(|e| {
            let (is_dir, mtime) = match detail {
                Detail::Metadata => entry_with_metadata(&e),
                Detail::Type => (entry_type_only(&e), None),
            };
            ListedEntry { name: e.file_name().to_string_lossy().into_owned(), is_dir, mtime }
        })
        .collect();
    listed.sort_by(|a, b| a.name.cmp(&b.name));
    listed
}

#[cfg(test)]
mod tests {
    use super::{Detail, ListedEntry, list_dir, name_starts_with};

    #[test]
    fn a_name_matches_a_prefix_with_ascii_case_ignored() {
        let rows = [
            ("Song.wav", "", true),
            ("Song.wav", "so", true),
            ("Song.wav", "SONG.WAV", true),
            ("Song.wav", "sp", false),
            ("Song", "Song.wav", false),
            (".hidden", ".h", true),
            (".hidden", "h", false),
            ("Ñu.wav", "ñ", false),
            ("Ñu.wav", "Ñ", true),
        ];
        for (name, prefix, want) in rows {
            assert_eq!(name_starts_with(name.as_ref(), prefix), want, "{name:?} starts with {prefix:?}");
        }
    }

    #[test]
    fn a_folder_read_without_metadata_has_the_same_names_and_folder_flags() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        std::fs::create_dir(root.join("Songs")).unwrap();
        std::fs::write(root.join("take.wav"), "").unwrap();
        std::fs::write(root.join(".hidden"), "").unwrap();
        std::os::unix::fs::symlink(root.join("Songs"), root.join("link-to-folder")).unwrap();
        std::os::unix::fs::symlink(root.join("take.wav"), root.join("link-to-file")).unwrap();
        std::os::unix::fs::symlink(root.join("gone"), root.join("link-to-nothing")).unwrap();
        let path = root.to_str().unwrap();

        let flags = |detail| {
            list_dir(path, "", detail).into_iter().map(|e| (e.name, e.is_dir)).collect::<Vec<_>>()
        };
        let want = [
            (".hidden", false),
            ("Songs", true),
            ("link-to-file", false),
            ("link-to-folder", true),
            ("link-to-nothing", false),
            ("take.wav", false),
        ]
        .map(|(name, is_dir)| (name.to_owned(), is_dir));
        assert_eq!(flags(Detail::Type), want, "the entry type gives the flags");
        assert_eq!(flags(Detail::Metadata), want, "and the metadata gives the same");
        assert!(list_dir(path, "", Detail::Type).iter().all(|e| e.mtime.is_none()), "no time without metadata");
        let with_time = list_dir(path, "so", Detail::Metadata);
        assert!(matches!(with_time.as_slice(), [ListedEntry { name, mtime: Some(_), .. }] if name == "Songs"));
    }

    #[test]
    fn a_folder_that_cannot_be_read_has_no_entries() {
        assert!(list_dir("/nonexistent-folder-for-paw-test", "", Detail::Type).is_empty());
    }
}
