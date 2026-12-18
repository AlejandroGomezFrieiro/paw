//! Checkpoints: named states of the undo tree written beside the project.
//!
//! A checkpoint is a named state written to `<project>.checkpoints/` beside
//! the project file (`song/project.toml` → `song/project.checkpoints/`), one file per
//! checkpoint: `<milliseconds since 1970>-<name, percent-encoded>.json`, so
//! listing them reads only the directory. The folder is made by the first
//! checkpoint written. A project with no file has no folder, and writing a
//! checkpoint for it fails.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

use super::Session;
use super::project::{Checked, FILE_VERSION};
use super::undo::share_with;
use crate::history::StateId;
use crate::model::Project;

/// A checkpoint on disk.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct Checkpoint {
    pub file: PathBuf,
    pub name: String,
    pub time: f64,
    /// The state that it names: only from `checkpoint_write`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<StateId>,
}

#[derive(Serialize, Deserialize)]
struct CheckpointFile {
    version: u32,
    name: String,
    time: f64,
    project: Project,
}

impl Session {
    /// Where this project's checkpoints go, or None for a project with no file.
    pub(crate) fn checkpoint_dir(&self) -> Option<PathBuf> {
        self.opened.path.as_ref().map(|p| p.with_extension("checkpoints"))
    }

    /// Write a state beside the project under `name`, and name it so in the
    /// tree: the current one (with the open step closed) unless `id` says
    /// which.
    pub(crate) fn checkpoint_write(&mut self, name: &str, id: Option<StateId>) -> Result<Checkpoint> {
        let name = name.trim();
        if name.is_empty() {
            bail!("a checkpoint needs a name");
        }
        let dir = self.checkpoint_dir().context(
            "the project has no file yet, so there is nowhere to keep checkpoints: save it first",
        )?;
        let id = self.undo_name(id, Some(name.to_string()))?;
        let project = if id == self.doc.undo.history.current() {
            // As saving does: what the plugins hold now goes with it.
            self.capture_states();
            self.doc.project.clone()
        } else {
            self.undo_file_state(id)?;
            self.doc.undo.history.get(id).with_context(|| format!("no state {id}"))?.snapshot.clone()
        };
        let time = crate::clock::unix_seconds();
        let file = CheckpointFile {
            version: FILE_VERSION,
            name: name.to_string(),
            time,
            project,
        };
        std::fs::create_dir_all(&dir).with_context(|| format!("creating {}", dir.display()))?;
        // The files are listed in the order of the number they start with,
        // so one made in the same millisecond as the last gets the next number.
        let newest = std::fs::read_dir(&dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.split_once('-')?.0.parse::<u64>().ok()
            })
            .max();
        let now = std::time::Duration::try_from_secs_f64(time).map_or(0, |since| u64::try_from(since.as_millis()).unwrap_or(u64::MAX));
        let ms = now.max(newest.map_or(0, |ms| ms + 1));
        let path = dir.join(format!("{ms}-{}.json", encode(name)));
        self.files_watch.own().write_file(&path, serde_json::to_string(&file)?.as_bytes(), false)?;
        Ok(Checkpoint { file: path, name: name.to_string(), time, state: Some(id) })
    }

    /// The checkpoints kept beside the project, oldest first.
    pub(crate) fn checkpoint_list(&self) -> Vec<Checkpoint> {
        let mut out: Vec<(f64, String, PathBuf)> = Vec::new();
        if let Some(dir) = self.checkpoint_dir()
            && let Ok(entries) = std::fs::read_dir(&dir)
        {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().is_none_or(|e| e != "json") {
                    continue;
                }
                let stem = path.file_stem().unwrap_or_default().to_string_lossy();
                let Some((ms, name)) = stem.split_once('-') else {
                    continue;
                };
                let Ok(ms) = ms.parse::<u64>() else { continue };
                out.push((ms as f64 / 1000.0, decode(name), path));
            }
        }
        out.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.into_iter()
            .map(|(time, name, file)| Checkpoint { file, name, time, state: None })
            .collect()
    }

    fn checkpoint_path(&self, file: &str) -> Result<PathBuf> {
        let path = Path::new(file);
        if path.is_absolute() || path.exists() {
            return Ok(path.to_path_buf());
        }
        let dir = self
            .checkpoint_dir()
            .context("the project has no file, so it has no checkpoints")?;
        Ok(dir.join(path))
    }

    /// Make a checkpoint written earlier the current state, as a new step
    /// below the current one (so undo comes back), named as the checkpoint.
    /// `file` is a path from [`checkpoint_list`](Self::checkpoint_list), or a
    /// file name in the checkpoint folder.
    pub(crate) fn checkpoint_restore(&mut self, file: &str) -> Result<StateId> {
        let path = self.checkpoint_path(file)?;
        let text = std::fs::read_to_string(&path)
            .with_context(|| format!("reading {}", path.display()))?;
        let file: CheckpointFile =
            serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        let Checked { mut project, problems } = Checked::of(file.project, file.version, &path.display().to_string())?;
        share_with(&mut project, &self.doc.project);
        self.flush();
        self.checkpoint();
        self.doc.undo.history.clear_labels();
        self.doc.undo.history
            .label(Some(format!("checkpoint.restore {}", file.name)));
        self.doc.next_id = self.doc.next_id.max(project.max_id() + 1);
        self.doc.edit(|p| {
            *p = project;
            Ok(())
        })?;
        self.doc.undo.restoring = true;
        self.checkpoint();
        let id = self.doc.undo.history.current();
        self.doc.undo.history.set_name(id, Some(file.name));
        self.doc.warnings.extend(problems);
        Ok(id)
    }

    /// Delete a checkpoint file.
    pub(crate) fn checkpoint_delete(&mut self, file: &str) -> Result<()> {
        let path = self.checkpoint_path(file)?;
        self.files_watch.own().remove(&path).with_context(|| format!("deleting {}", path.display()))
    }
}

/// A name as part of a file name: letters, digits, `_` and `.` stay, a space
/// becomes `+`, and every other byte `%XX`.
fn encode(name: &str) -> String {
    let mut out = String::new();
    for byte in name.bytes().take(120) {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_' | b'.' => out.push(byte as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

fn decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            b => out.push(b),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_survive_a_file_name() {
        for name in [
            "before the bridge",
            "v2/final?",
            "ünïcode — ok",
            "a+b%c",
            "x_y.z",
        ] {
            assert_eq!(decode(&encode(name)), name);
        }
        assert_eq!(encode("before the bridge"), "before+the+bridge");
    }
}
