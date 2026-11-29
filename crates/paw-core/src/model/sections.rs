//! The sections of a project: files that paw keeps byte for byte and does
//! not read itself. `ext/<name>/` holds the files of the extension `name`,
//! and `templates/<kind>/` the project layer of the template store
//! (`paw/store.tl`). A project folder keeps each section at its path, and a
//! project in one JSON file keeps them under `sections`, each in base64.
//! The bytes stay when the extension that wrote them is absent.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The folders at the top of a project that hold sections.
pub const SECTION_ROOTS: [&str; 2] = ["ext", "templates"];

/// The path of a section in the project folder: `ext/<name>/...` or
/// `templates/<kind>/...`, with `/` between its parts. Each part is a
/// name: not empty, not `.` or `..`, with no `\`, and not a temporary file
/// of a save (`.paw-tmp` at its end).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RelPath(String);

/// Why a text is not the path of a section.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum SectionError {
    #[error("`{0}`: a section is under ext/<name>/ or templates/<kind>/")]
    Root(String),
    #[error("`{0}`: a section names a file in the folder of an extension or a kind")]
    TooShort(String),
    #[error("`{0}`: each part of the path is the name of a file or a folder")]
    Part(String),
    #[error("`{path}`: the section `{other}` is a file and a folder of it at once, so the project cannot keep both")]
    Conflict { path: String, other: String },
}

impl RelPath {
    /// The path `text` as a section path.
    ///
    /// # Errors
    ///
    /// [`SectionError`] when `text` is not under a root of
    /// [`SECTION_ROOTS`], names no file inside the folder of an extension
    /// or a kind, or has a part that is not a plain name.
    pub fn parse(text: &str) -> Result<Self, SectionError> {
        let parts: Vec<&str> = text.split('/').collect();
        if !SECTION_ROOTS.contains(&parts[0]) {
            return Err(SectionError::Root(text.into()));
        }
        if parts.len() < 3 {
            return Err(SectionError::TooShort(text.into()));
        }
        if !parts.iter().all(|part| is_plain_name(part)) {
            return Err(SectionError::Part(text.into()));
        }
        Ok(Self(text.into()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A name that a file in a section can have: a save never takes it for
/// its own temporary file, and no part leaves the folder.
fn is_plain_name(part: &str) -> bool {
    !matches!(part, "" | "." | "..") && !part.contains('\\') && !part.ends_with(".paw-tmp")
}

impl fmt::Display for RelPath {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// The sections of a project, by path.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Sections(BTreeMap<RelPath, Arc<[u8]>>);

impl Sections {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The bytes of the section at `path`, if there is one.
    pub fn get(&self, path: &RelPath) -> Option<&Arc<[u8]>> {
        self.0.get(path)
    }

    /// Put `bytes` at `path`, or take the section away with `None`.
    ///
    /// # Errors
    ///
    /// [`SectionError::Conflict`] when `bytes` is some and `path` is the
    /// folder of another section or has a section as its folder: a file
    /// and a folder cannot have one path on the disk.
    pub fn set(&mut self, path: RelPath, bytes: Option<Arc<[u8]>>) -> Result<(), SectionError> {
        let Some(bytes) = bytes else {
            self.0.remove(&path);
            return Ok(());
        };
        if let Some(other) = self.folder_conflict(&path) {
            return Err(SectionError::Conflict { path: path.0, other });
        }
        self.0.insert(path, bytes);
        Ok(())
    }

    /// A section that is a folder of `path`, or that has `path` as its folder.
    fn folder_conflict(&self, path: &RelPath) -> Option<String> {
        let folders = path.0.match_indices('/').map(|(at, _)| &path.0[..at]);
        let above = folders.filter_map(|folder| self.0.keys().find(|key| key.0 == folder));
        above.chain(self.under(&path.0)).next().map(|key| key.0.clone())
    }

    /// Whether the section at `path` holds `bytes` (`None`: there is none).
    pub fn holds(&self, path: &RelPath, bytes: Option<&[u8]>) -> bool {
        self.0.get(path).map(|b| &**b) == bytes
    }

    /// Each section, in the order of its path.
    pub fn iter(&self) -> impl Iterator<Item = (&RelPath, &Arc<[u8]>)> {
        self.0.iter()
    }

    /// The paths of the sections under the folder `prefix` (`ext/notation`,
    /// `templates/export`), in order.
    pub fn under<'a>(&'a self, prefix: &'a str) -> impl Iterator<Item = &'a RelPath> {
        let folder = prefix.trim_end_matches('/');
        self.0.keys().filter(move |path| {
            path.0.strip_prefix(folder).is_some_and(|rest| rest.starts_with('/'))
        })
    }
}

impl FromIterator<(RelPath, Arc<[u8]>)> for Sections {
    fn from_iter<I: IntoIterator<Item = (RelPath, Arc<[u8]>)>>(iter: I) -> Self {
        Self(iter.into_iter().collect())
    }
}

impl Serialize for Sections {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(path, bytes)| (path.as_str(), BASE64.encode(bytes))))
    }
}

impl<'de> Deserialize<'de> for Sections {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = BTreeMap::<String, String>::deserialize(deserializer)?;
        raw.into_iter()
            .map(|(path, text)| {
                let path = RelPath::parse(&path).map_err(D::Error::custom)?;
                let bytes = BASE64.decode(text).map_err(|e| D::Error::custom(format!("{path}: {e}")))?;
                Ok((path, Arc::from(bytes)))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_section_path_is_a_file_under_a_named_folder_of_a_root() {
        for good in ["ext/notation/score.json", "templates/export/mine.json", "ext/a/b/c.bin", "ext/a/.hidden"] {
            assert_eq!(RelPath::parse(good).map(|p| p.to_string()), Ok(good.to_string()), "{good}");
        }
        let cases = [
            ("parts/Bass/part.json", SectionError::Root("parts/Bass/part.json".into())),
            ("ext/notation", SectionError::TooShort("ext/notation".into())),
            ("ext/../project.toml", SectionError::Part("ext/../project.toml".into())),
            ("ext/a//b", SectionError::Part("ext/a//b".into())),
            ("ext/a/./b", SectionError::Part("ext/a/./b".into())),
            ("ext/a/b\\c", SectionError::Part("ext/a/b\\c".into())),
            ("ext/a/b.paw-tmp", SectionError::Part("ext/a/b.paw-tmp".into())),
        ];
        for (bad, want) in cases {
            assert_eq!(RelPath::parse(bad), Err(want), "{bad}");
        }
    }

    #[test]
    fn under_a_folder_gives_its_sections_and_not_those_of_a_longer_name() {
        let path = |p: &str| RelPath::parse(p).unwrap();
        let sections: Sections = ["ext/a/x", "ext/ab/y", "templates/export/m.json"]
            .into_iter()
            .map(|p| (path(p), Arc::from(&b"1"[..])))
            .collect();
        let under: Vec<&str> = sections.under("ext/a").map(RelPath::as_str).collect();
        assert_eq!(under, ["ext/a/x"]);
    }

    #[test]
    fn a_path_is_never_a_file_and_a_folder_of_two_sections() {
        let path = |p: &str| RelPath::parse(p).unwrap();
        let bytes = || Some(Arc::<[u8]>::from(&b"1"[..]));
        let mut sections = Sections::default();
        sections.set(path("ext/a/x"), bytes()).unwrap();
        sections.set(path("ext/a/y/z"), bytes()).unwrap();
        let cases = [
            ("ext/a/x/deeper", "ext/a/x"),
            ("ext/a/y", "ext/a/y/z"),
        ];
        for (new, other) in cases {
            let error = sections.set(path(new), bytes()).unwrap_err();
            assert_eq!(error, SectionError::Conflict { path: new.into(), other: other.into() }, "{new}");
        }
        assert!(sections.get(&path("ext/a/y")).is_none() && sections.get(&path("ext/a/x/deeper")).is_none());
        for fine in ["ext/a/xy", "ext/a/x", "ext/b/y", "ext/a/y/w"] {
            sections.set(path(fine), bytes()).unwrap();
        }
        sections.set(path("ext/a/y/z"), None).unwrap();
        sections.set(path("ext/a/y/w"), None).unwrap();
        sections.set(path("ext/a/y"), bytes()).unwrap();
    }

    #[test]
    fn sections_that_are_not_text_come_back_from_json_byte_for_byte() {
        let bytes: Arc<[u8]> = Arc::from(&[0u8, 255, 10, 13, 0x80][..]);
        let sections: Sections = [(RelPath::parse("ext/gone/data.bin").unwrap(), bytes)].into_iter().collect();
        let json = serde_json::to_string(&sections).unwrap();
        assert_eq!(serde_json::from_str::<Sections>(&json).unwrap(), sections);
        let Err(error) = serde_json::from_str::<Sections>(r#"{"parts/x/y": ""}"#) else { panic!("a part file read as a section") };
        assert!(error.to_string().contains("a section is under ext/<name>/"), "{error}");
    }
}
