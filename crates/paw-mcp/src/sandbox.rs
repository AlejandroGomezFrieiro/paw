//! Where the tools read and write files: relative paths start at the root,
//! and a write outside the root is refused unless the server was started
//! with `--allow-any-path`. The rules change for reasons of safety, so they
//! are apart from the table of tools.

use std::path::{Component, Path, PathBuf};

use crate::tools::ToolError;

/// The root of the paths of the tools, and whether a write may leave it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sandbox {
    /// Where relative paths start, and the only place files are written to
    /// unless `anywhere`.
    pub root: PathBuf,
    /// Let file-writing tools write anywhere, not only under `root`.
    pub anywhere: bool,
}

impl Sandbox {
    /// A path to read from: relative ones start at the root.
    pub(crate) fn read(&self, raw: &str) -> PathBuf {
        normalize(&self.root.join(raw))
    }

    /// A path to write to, refused outside the root unless allowed.
    pub(crate) fn write(&self, raw: &str) -> Result<PathBuf, ToolError> {
        if raw.trim().is_empty() {
            return Err(ToolError("the path is empty".into()));
        }
        let path = self.read(raw);
        if self.anywhere {
            return Ok(path);
        }
        let root = self.root.canonicalize().unwrap_or_else(|_| self.root.clone());
        if !resolve_links(&path).starts_with(&root) {
            return Err(ToolError(format!(
                "refusing to write {}: it is outside the working directory {} (the server was not started with --allow-any-path). Use a relative path such as \"song\".",
                path.display(),
                root.display()
            )));
        }
        Ok(path)
    }

    /// [`write`](Self::write), with its folder made if needed.
    pub(crate) fn output(&self, raw: &str) -> Result<PathBuf, ToolError> {
        let path = self.write(raw)?;
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| ToolError(format!("creating {}: {e}", dir.display())))?;
        }
        Ok(path)
    }
}

/// Remove `.` and `..` without touching the file system.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out
}

/// The path with every symbolic link in the part that exists resolved.
fn resolve_links(path: &Path) -> PathBuf {
    let mut rest = Vec::new();
    let mut base = path.to_path_buf();
    loop {
        if let Ok(real) = base.canonicalize() {
            let mut out = real;
            for part in rest.iter().rev() {
                out.push(part);
            }
            return out;
        }
        match (base.file_name(), base.parent()) {
            (Some(name), Some(parent)) => {
                rest.push(name.to_os_string());
                base = parent.to_path_buf();
            }
            _ => return path.to_path_buf(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_stay_inside_the_root() {
        let dir = paw_test_support::scratch("sandbox");
        let root = dir.path().canonicalize().unwrap().join("root");
        std::fs::create_dir_all(root.join("inside")).unwrap();
        std::os::unix::fs::symlink(dir.path(), root.join("out")).unwrap();
        let sandbox = Sandbox { root: root.clone(), anywhere: false };
        assert_eq!(sandbox.write("a/b.wav").unwrap(), root.join("a/b.wav"));
        assert_eq!(sandbox.write("inside/../c.wav").unwrap(), root.join("c.wav"));
        for outside in ["../x.wav", "/etc/x.json", "a/../../x.wav", "out/x.wav", " "] {
            assert!(sandbox.write(outside).is_err(), "{outside} is refused");
        }
        let anywhere = Sandbox { root, anywhere: true };
        assert_eq!(anywhere.write("/etc/x.json").unwrap(), PathBuf::from("/etc/x.json"));
    }
}
