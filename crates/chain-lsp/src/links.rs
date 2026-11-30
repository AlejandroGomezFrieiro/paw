//! The definitions of linked splits: a `link "Name"` names the file
//! `<folder>/<Name>.chain` of the first folder of the host that has it.
//! The folders are the layers of the host, the nearest first.

use std::path::{Component, Path, PathBuf};

use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};

/// The folders where the definitions of linked splits are, the nearest
/// first. A relative folder is looked for in the folder of the text and in
/// each folder above it, so `templates/rack` finds the project that holds
/// the text.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LinkFolders(pub Vec<PathBuf>);

impl LinkFolders {
    /// The file of the definition `name` for the text at `uri`, or none
    /// when no folder has it. A name that is not one plain file name finds
    /// nothing.
    pub fn find(&self, uri: &str, name: &str) -> Option<PathBuf> {
        if name.is_empty() {
            return None;
        }
        let file = format!("{name}.chain");
        let mut parts = Path::new(&file).components();
        if !matches!((parts.next(), parts.next()), (Some(Component::Normal(_)), None)) {
            return None;
        }
        let text = path_of(uri);
        let above = text.as_deref().and_then(Path::parent);
        self.0.iter().find_map(|folder| {
            if folder.is_absolute() {
                Some(folder.join(&file)).filter(|path| path.is_file())
            } else {
                above?.ancestors().map(|dir| dir.join(folder).join(&file)).find(|path| path.is_file())
            }
        })
    }
}

/// The bytes of a path that a `file:` URI keeps as they are: the others
/// are escaped.
const ESCAPED: &AsciiSet = &NON_ALPHANUMERIC.remove(b'/').remove(b'-').remove(b'.').remove(b'_').remove(b'~');

/// The path of a `file:` URI, with its escapes read. None for another
/// scheme.
pub(crate) fn path_of(uri: &str) -> Option<PathBuf> {
    let escaped = uri.strip_prefix("file://")?;
    percent_decode_str(escaped).decode_utf8().ok().map(|path| PathBuf::from(path.as_ref()))
}

/// The `file:` URI of an absolute path, with each byte that a path of a URI
/// cannot hold escaped.
pub(crate) fn uri_of(path: &Path) -> String {
    format!("file://{}", utf8_percent_encode(&path.to_string_lossy(), ESCAPED))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_path_with_a_space_goes_to_a_uri_and_back() {
        let path = Path::new("/songs/My song/templates/rack/Bus glue.chain");
        let uri = uri_of(path);
        assert_eq!(uri, "file:///songs/My%20song/templates/rack/Bus%20glue.chain");
        assert_eq!(path_of(&uri).as_deref(), Some(path));
        assert_eq!(path_of("untitled:Untitled-1"), None, "a URI of another scheme");
    }

    #[test]
    fn a_name_that_leaves_its_folder_finds_nothing() {
        let dir = tempfile::tempdir().expect("a folder");
        std::fs::write(dir.path().join("x.chain"), "chain 1\n").expect("a file");
        let folders = LinkFolders(vec![dir.path().join("rack")]);
        let uri = uri_of(&dir.path().join("a.chain"));
        assert_eq!(folders.find(&uri, "../x"), None);
        assert_eq!(folders.find(&uri, ""), None);
    }
}
