//! The names of the files and folders that paw makes in a project folder,
//! and how a project names a file outside it.

use std::collections::BTreeSet;
use std::path::{Component, Path, PathBuf};

/// A name made of letters, digits, `-`, `_` and `.`, for a file or a
/// folder, that does not start with a dot. Each name that paw makes from
/// a name of the user comes from here, so that the files of one project
/// folder obey one rule.
pub(crate) fn file_name(name: &str) -> String {
    let safe: String = name
        .trim()
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '-'
            }
        })
        .collect();
    let safe = safe.trim_start_matches('.').to_string();
    if safe.is_empty() {
        "unnamed".into()
    } else {
        safe
    }
}

/// A name from `stem` not in `taken` (`riff`, `riff-2`, ...), now taken.
/// `taken` holds lowercase names: two names that differ only in case are
/// one file on some disks.
pub(super) fn unique(taken: &mut BTreeSet<String>, stem: &str, ext: &str) -> String {
    let name = paw_types::names::free(|n| taken.contains(&n.to_lowercase()), stem, ext, paw_types::names::Scheme::Dash);
    taken.insert(name.to_lowercase());
    name
}

/// The home folder that `~/` names in a project's files. The program finds
/// it once at its start and gives it to the session (`KernelOpts::home`),
/// so that the library code does not read `HOME`. With no home folder, a
/// path outside the project stays absolute and a `~/` path stays as it is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Home(Option<PathBuf>);

impl Home {
    /// The home folder at `path`, or no home folder.
    pub(crate) fn new(path: Option<PathBuf>) -> Self {
        Self(path)
    }

    /// How a project in the folder `dir` names a file: from `dir` when it
    /// is in it, from the home folder as `~/...` when it is there, else by
    /// the absolute path.
    pub(super) fn outside_name(&self, file: &Path, dir: &Path) -> PathBuf {
        if let Ok(rel) = file.strip_prefix(dir) {
            return rel.to_path_buf();
        }
        if let Some(home) = &self.0
            && let Ok(rel) = file.strip_prefix(home)
        {
            return Path::new("~").join(rel);
        }
        file.to_path_buf()
    }

    /// A path as a project file in the folder `dir` gives it, made
    /// absolute: `~/` from the home folder, a relative one from `dir`.
    pub(crate) fn resolve(&self, file: &Path, dir: &Path) -> PathBuf {
        if let Ok(rel) = file.strip_prefix("~")
            && let Some(home) = &self.0
        {
            return home.join(rel);
        }
        if file.is_absolute() {
            file.to_path_buf()
        } else {
            tidy(&dir.join(file))
        }
    }
}

/// The folder that holds `file`, or the empty path for a file with no
/// folder.
pub(crate) fn dir_of(file: &Path) -> PathBuf {
    file.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// `path` without its `.` parts, and with each `..` part that follows a
/// name taken away with that name.
pub(crate) fn tidy(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other),
        }
    }
    out
}
