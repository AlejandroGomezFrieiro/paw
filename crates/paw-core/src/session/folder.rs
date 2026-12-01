//! A project as a folder of files.
//!
//! ```text
//! song/
//! ├── project.toml            the tempo, the meter, the marks, the order of the parts
//! ├── meta.json               the project's `meta`, when it has some
//! ├── racks.json              the definitions of the linked racks, when it has some
//! ├── screen.json             the tabs and windows it opens with
//! ├── .gitattributes          `*.midi2 diff=paw-midi2`
//! ├── master/                 the master part, as a part folder
//! ├── parts/<name>/
//! │   ├── part.json          the part, its cues, the folders of its lanes and,
//! │   │                      when they do not give it, the order of its clips
//! │   ├── devices.chain       the part graph: the fader, the devices, the sends
//! │   │                      and the wires that end in the part
//! │   ├── <n>-<kind>.state    a plugin's state, as the plugin gives it
//! │   ├── lanes/<lane>/lane.json   a curve or state lane: its kind, name and
//! │   │                       points; `devices.chain` holds its wire
//! │   ├── lanes/<lane>/lane.json   a clip lane and the folders of its takes
//! │   ├── lanes/<lane>/takes/<take>/take.json
//! │   │                       the take and its clips, without their notes
//! │   ├── lanes/<lane>/takes/<take>/<name>.midi2
//! │   │                       a MIDI 2.0 clip file (crate::clipfile)
//! │   ├── lanes/<lane>/takes/<take>/<name>.<kind>.json, .signals.json, .sound.midi2
//! │   │                       the parts of a custom clip (`Writer::custom_clip`)
//! │   └── clips/<name>.midi2  the file of a cue
//! ├── media.json              what each file the clips use is: hash, size, header
//! ├── media/                  sound files, and `derived/` for those a kind makes
//! ├── nests/<name>/           a nest (subproject): see `folder/nests.rs`
//! ├── linked/notes/<link>.midi2  the notes of each definition of linked clips
//! │                          (`model/links.rs`)
//! ├── ext/<name>/             the files of an extension, kept as bytes
//! ├── templates/<kind>/       the project layer of the template store
//! └── unused/                 files the project does not use any more, and
//!                             `unused/nests/`, the nests no clip places
//! ```
//!
//! [`layout`] turns a project into the bytes of each file, [`commit`]
//! writes the files that changed and moves those the project no longer
//! uses to `unused/` at the same path, and [`read`] puts the project
//! together again. The JSON files are written with their keys in order, so
//! the same project gives the same bytes.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]

use crate::events::{KernelEvent as E, Saved};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use serde_json::{Map, Value, json};

use super::BASE64;
use super::media::MEDIA_FILE;
use super::project_files::{DiskFiles, MemoryFiles, ProjectFiles};
use super::files_watch::OwnWrites;
use crate::clipfile;
use crate::model::sections::{RelPath, SECTION_ROOTS, Sections};
use crate::model::linked::Defs;
use crate::model::{Chain, Clip, ClipContent, ClipLane, Control, KindData, Notes, NotesDef, PartLane, Project, Part};

pub(crate) mod chain_file;
#[cfg(test)]
mod markings;
mod nests;
pub(crate) mod old_meta;
pub(super) use nests::read_nested;

/// The file that makes a folder a project.
pub(crate) const PROJECT_FILE: &str = "project.toml";
/// The version of the folder's format.
const VERSION: u32 = 2;
/// The folders and the files at the top of a project that paw writes, and
/// so may move to `unused/` when the project does not need them.
const MANAGED_DIRS: [&str; 6] = ["parts", "master", "nests", LINKED_DIR, SECTION_ROOTS[0], SECTION_ROOTS[1]];
/// The folder of the linked definitions, a folder for each kind.
const LINKED_DIR: &str = "linked";
/// The folder in [`LINKED_DIR`] of the definitions of linked clips: one
/// file of notes for each definition, named after it.
const LINKED_NOTES: &str = "notes";
const MANAGED_FILES: [&str; 4] = ["meta.json", "racks.json", "screen.json", MEDIA_FILE];
const GITATTRIBUTES: &str = "*.midi2 diff=paw-midi2\n";
/// The key of `part.json` that gives the order of the part's clips, by
/// id, when the order of its lanes and takes does not give it.
const CLIP_ORDER: &str = "clip_order";

/// Whether a path names a project kept as a folder: a folder, its
/// `project.toml`, or a name with no extension that is not a file yet.
/// Anything else is a project in one JSON file.
pub(crate) fn is_folder_path(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == PROJECT_FILE)
        || path.is_dir()
        || (!path.exists() && path.extension().is_none())
}

/// Whether `rel`, a path in a project folder, is one of the files that paw
/// writes there: the project file, the files at the top that it manages,
/// and everything under the folders that it manages (`parts/`, `master/`,
/// the sections).
pub(crate) fn is_managed(rel: &Path) -> bool {
    rel.as_os_str() == PROJECT_FILE
        || MANAGED_FILES.iter().any(|f| rel.as_os_str() == *f)
        || rel
            .components()
            .next()
            .is_some_and(|c| MANAGED_DIRS.iter().any(|d| c.as_os_str() == *d))
}

/// The project file as it was before the last save that changed it.
pub(crate) fn backup_of(dir: &Path) -> PathBuf {
    dir.join(format!("{PROJECT_FILE}.bak"))
}

/// The `project.toml` of a project folder named by itself or by that file.
pub(crate) fn project_file(path: &Path) -> PathBuf {
    if path.file_name().is_some_and(|n| n == PROJECT_FILE) {
        path.to_path_buf()
    } else {
        path.join(PROJECT_FILE)
    }
}

/// A name made of letters, digits, `-`, `_` and `.`, for a file or a
/// folder, that does not start with a dot.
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
fn unique(taken: &mut BTreeSet<String>, stem: &str, ext: &str) -> String {
    let name = crate::names::free(|n| taken.contains(&n.to_lowercase()), stem, ext, crate::names::Scheme::Dash);
    taken.insert(name.to_lowercase());
    name
}

/// The files of a project, by their path in its folder.
#[derive(Default)]
pub(crate) struct Layout {
    pub files: BTreeMap<PathBuf, Vec<u8>>,
    /// The sections of the project, by path, as they are in the model:
    /// [`layout_cached`] leaves them out of `files`, so that no byte is
    /// copied when a section did not change.
    pub sections: BTreeMap<PathBuf, Arc<[u8]>>,
    /// The file each clip's notes are in, by clip id: a path in the folder,
    /// or a file outside it the clip refers to.
    pub clip_files: HashMap<u64, PathBuf>,
    /// The folder of each part, by part id.
    pub part_folders: HashMap<u64, PathBuf>,
}

fn pretty(value: &Value) -> Vec<u8> {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text.into_bytes()
}

/// `value` as TOML, without the nulls TOML has no word for.
fn to_toml(value: &Value) -> Option<toml::Value> {
    Some(match value {
        Value::Null => return None,
        Value::Bool(b) => toml::Value::Boolean(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => toml::Value::Integer(i),
            None => toml::Value::Float(n.as_f64()?),
        },
        Value::String(s) => toml::Value::String(s.clone()),
        Value::Array(list) => toml::Value::Array(list.iter().filter_map(to_toml).collect()),
        Value::Object(map) => toml::Value::Table(
            map.iter()
                .filter_map(|(k, v)| Some((k.clone(), to_toml(v)?)))
                .collect(),
        ),
    })
}

fn from_toml(value: toml::Value) -> Value {
    match value {
        toml::Value::String(s) => Value::String(s),
        toml::Value::Integer(i) => json!(i),
        toml::Value::Float(f) => json!(f),
        toml::Value::Boolean(b) => Value::Bool(b),
        toml::Value::Datetime(d) => Value::String(d.to_string()),
        toml::Value::Array(list) => Value::Array(list.into_iter().map(from_toml).collect()),
        toml::Value::Table(map) => {
            Value::Object(map.into_iter().map(|(k, v)| (k, from_toml(v))).collect())
        }
    }
}

/// A clip as `part.json` holds it: everything but its notes, which are in
/// the file it names.
fn clip_entry(clip: &Clip, file: Option<&Path>) -> Result<Value> {
    let mut bare = clip.clone();
    if let ClipContent::Midi { notes, controls } = &mut bare.content {
        *notes = Notes::new();
        controls.clear();
    }
    // Where the notes are is the entry's `file`.
    bare.source = None;
    let mut value = serde_json::to_value(&bare)?;
    if let (Some(file), Some(content)) = (file, value.get_mut("content")) {
        *content = json!({ "kind": "midi", "file": file });
    }
    Ok(value)
}

/// The keys of a part record that `devices.chain` holds, which
/// `part.json` leaves out.
const MIX_KEYS: [&str; 16] = [
    "volume", "pan", "mute", "solo", "output", "sends", "devices", "graph", "midi_output", "automation", "channels", "attr_map", "unresolved",
    "producers",
    chain_file::LANE_WIRES,
    chain_file::LANE_STRIPS,
];

/// The keys of the meta of a part record that `devices.chain` holds.
const MIX_META: [&str; 3] = ["vca", "group_head", "vcas"];

struct Writer<'a> {
    layout: Layout,
    /// The file that holds each set of clip bytes already written: repeats
    /// of a part share one.
    written: HashMap<Vec<u8>, PathBuf>,
    dir: &'a Path,
    home: &'a Home,
    /// How the `devices.chain` of a part names the other parts.
    paths: &'a chain_file::Paths,
    /// The definitions that linked clips name.
    links: &'a Defs<NotesDef>,
}

impl Writer<'_> {
    fn part(&mut self, part: &Part, folder: &Path) -> Result<()> {
        self.layout
            .part_folders
            .insert(part.id(), folder.to_path_buf());
        let mut taken = BTreeSet::new();
        let mut entry = part.clone();
        entry.retain_devices(|_| false);
        entry.clips = Default::default();
        entry.lanes = Vec::new();
        entry.cues = Default::default();
        let mut value = serde_json::to_value(&entry)?;
        let (lanes, written) = self.lanes(part, folder)?;
        let order: Vec<crate::model::Id> = part.clips.iter().map(|c| c.id).collect();
        let mut cues = Vec::new();
        let cue_files = folder.join("clips");
        for clip in &part.cues {
            cues.push(self.clip(clip, &cue_files, &mut taken)?);
        }
        // A chain kept in a file outside the folder: named, not written.
        let outside_chain = part.chain_source.as_ref().map(|f| self.home.outside_name(f, self.dir));
        let mut device_files = Vec::new();
        if outside_chain.is_none() {
            let (names, states) = chain_files(part)?;
            device_files = names;
            for (name, bytes) in states {
                self.layout.files.insert(folder.join(name), bytes);
            }
        }
        let map = value.as_object_mut().context("a part")?;
        for key in MIX_KEYS.iter().chain(&["clips", "lanes", "cues"]) {
            map.remove(*key);
        }
        if let Some(Value::Object(meta)) = map.get_mut("meta") {
            for key in MIX_META {
                meta.remove(key);
            }
        }
        if !lanes.is_empty() {
            map.insert("lanes".into(), json!(lanes));
        }
        if written != order {
            map.insert(CLIP_ORDER.into(), json!(order));
        }
        if !cues.is_empty() {
            map.insert("cues".into(), Value::Array(cues));
        }
        // The folder a part is in says which nest it belongs to.
        for key in ["source", "chain_source", "nest"] {
            map.remove(key);
        }
        if let Some(chain) = &outside_chain {
            map.insert("devices_file".into(), json!(chain));
        }
        self.layout
            .files
            .insert(folder.join("part.json"), pretty(&value));
        let text = chain_file::write(part, self.paths, &device_files, outside_chain.is_none());
        self.layout.files.insert(folder.join(chain_file::FILE), text.into_bytes());
        Ok(())
    }

    /// Write parts in order, each in `<root>/parts/<name>`, and give the
    /// list of their folders' names as `project.toml` and `nest.toml` keep
    /// it: a part folder outside the project is named by its path and the
    /// id of its part.
    fn parts<'t>(
        &mut self,
        parts: impl Iterator<Item = &'t Arc<Part>>,
        root: &Path,
        mut cache: Option<&mut PartCache>,
    ) -> Result<Vec<PartListEntry>> {
        let mut folders = BTreeSet::new();
        let mut order = Vec::new();
        for part in parts {
            if let Some(source) = &part.source {
                // A part folder outside the project: the project names it and
                // writes nothing of it.
                for clip in part.clips.iter().chain(&part.cues) {
                    if let Some(file) = &clip.source {
                        self.layout.clip_files.insert(clip.id, file.clone());
                    }
                }
                let folder = self.home.outside_name(source, self.dir).to_string_lossy().into_owned();
                order.push(PartListEntry::Outside { folder, id: part.id() });
                continue;
            }
            let name = unique(&mut folders, &file_name(&part.name), "");
            let folder = root.join("parts").join(&name);
            match cache.as_deref_mut() {
                Some(cache) => cache.part(self, part, &folder)?,
                None => self.part(part, &folder)?,
            }
            order.push(PartListEntry::Name(name));
        }
        Ok(order)
    }

    /// A clip as its list in a file holds it, its own files written in
    /// `files`, with the notes of each of its other MIDI takes in a clip
    /// file of its own there (`<clip> take <n>.midi2`), which the entry of
    /// the take names as its `content.file`.
    fn clip(&mut self, clip: &Clip, files: &Path, taken: &mut BTreeSet<String>) -> Result<Value> {
        let mut entry = self.clip_content(clip, files, taken)?;
        let Some(takes) = clip.takes.as_deref() else { return Ok(entry) };
        let stem = file_name(if clip.name.is_empty() { "clip" } else { &clip.name });
        for (i, take) in takes.list.iter().enumerate() {
            let Some(ClipContent::Midi { notes, controls }) = &take.content else { continue };
            let bytes = clipfile::encode(notes.iter(), controls, clip.length)
                .with_context(|| format!("writing take {} of clip {}", i + 1, clip.id))?;
            let path = self.clip_file(files, taken, &stem, &format!(" take {}", i + 1), "midi2", bytes);
            entry["takes"]["list"][i]["content"] = json!({ "kind": "midi", "file": path });
        }
        Ok(entry)
    }

    /// A clip as its list in a file holds it, but for its takes.
    fn clip_content(&mut self, clip: &Clip, files: &Path, taken: &mut BTreeSet<String>) -> Result<Value> {
        let ClipContent::Midi { notes, controls } = &clip.content else {
            if let ClipContent::Custom(_) = &clip.content {
                return self.custom_clip(clip, files, taken);
            }
            return self.audio_clip(clip, files, taken);
        };
        // A clip that refers to a file outside goes on referring to it.
        if let Some(source) = &clip.source {
            let file = self.home.outside_name(source, self.dir);
            self.layout.clip_files.insert(clip.id, source.clone());
            return clip_entry(clip, Some(&file));
        }
        if let Some(link) = &clip.link {
            let def = self.links.get(link.of).with_context(|| format!("clip {} is linked to {}, which the project does not have", clip.id, link.of))?;
            return self.linked_clip(clip, def);
        }
        let bytes = clipfile::encode(notes.iter(), controls, clip.length)
            .with_context(|| format!("writing clip {}", clip.id))?;
        let path = match self.written.get(&bytes) {
            Some(path) => path.clone(),
            None => {
                let stem = file_name(if clip.name.is_empty() {
                    "clip"
                } else {
                    &clip.name
                });
                let name = unique(taken, &stem, ".midi2");
                let path = files.join(name);
                self.written.insert(bytes.clone(), path.clone());
                self.layout.files.insert(path.clone(), bytes);
                path
            }
        };
        self.layout.clip_files.insert(clip.id, path.clone());
        clip_entry(clip, Some(&path))
    }
}

impl Writer<'_> {
    /// Write each lane of `part` in `<folder>/lanes/<lane>/`: its
    /// `lane.json`, and for a clip lane a folder `takes/<take>/` for each
    /// take, with its `take.json` (the take and its clips) and its clips'
    /// files. Gives the names of the lanes' folders, in order, and the ids
    /// of the clips in the order written. Refuses a clip that is on no take
    /// of a lane of the part: no clip is left out of the folder.
    fn lanes(&mut self, part: &Part, folder: &Path) -> Result<(Vec<String>, Vec<crate::model::Id>)> {
        let mut written = Vec::new();
        let mut lane_names = BTreeSet::new();
        let mut order = Vec::new();
        for lane in &part.lanes {
            let lane_name = unique(&mut lane_names, &file_name(lane.name()), "");
            let lane_dir = folder.join("lanes").join(&lane_name);
            let value = match lane {
                PartLane::Clips(lane) => self.clip_lane(part, lane, &lane_dir, &mut written)?,
                PartLane::Curve(lane) => serde_json::to_value(&**lane)?,
            };
            self.layout.files.insert(lane_dir.join("lane.json"), pretty(&value));
            order.push(lane_name);
        }
        if written.len() != part.clips.len() {
            let lost = part.clips.iter().find(|c| !written.contains(&c.id)).context("a clip written twice")?;
            match lost.take {
                Some(take) => bail!("cannot save clip {} of {}: no lane of the part has its take {take}", lost.name, part.name),
                None => bail!("cannot save clip {} of {}: it is on no lane", lost.name, part.name),
            }
        }
        Ok((order, written))
    }

    /// Write the folder `takes/<take>/` of each take of clip lane `lane`
    /// in `lane_dir`, and add the ids of its clips to `written`. Gives the
    /// `lane.json` of the lane.
    fn clip_lane(&mut self, part: &Part, lane: &ClipLane, lane_dir: &Path, written: &mut Vec<crate::model::Id>) -> Result<Value> {
        let mut take_names = BTreeSet::new();
        let mut takes = Vec::new();
        for take in &lane.takes {
            let take_name = unique(&mut take_names, &file_name(&take.name), "");
            let take_dir = lane_dir.join("takes").join(&take_name);
            let mut taken = BTreeSet::new();
            let mut clips = Vec::new();
            for clip in part.clips.iter().filter(|c| c.take == Some(take.id)) {
                written.push(clip.id);
                let mut entry = self.clip(clip, &take_dir, &mut taken)?;
                entry.as_object_mut().map(|e| e.remove("take"));
                clips.push(entry);
            }
            let value = json!({ "id": take.id, "name": take.name, "clips": clips });
            self.layout.files.insert(take_dir.join("take.json"), pretty(&value));
            takes.push(take_name);
        }
        let mut value = serde_json::to_value(lane)?;
        value["takes"] = json!(takes);
        Ok(value)
    }

    /// An instance of a definition of linked notes: its entry names the
    /// definition by its name, and its file `linked/notes/<name>.midi2`,
    /// which every instance names. The file has no length of its own: the
    /// instances may each be of another length, and each part writes the
    /// file alone in the undo file (`PartCache`), so the bytes come from
    /// the notes and the controller moves only.
    fn linked_clip(&mut self, clip: &Clip, def: &NotesDef) -> Result<Value> {
        let path = Path::new(LINKED_DIR).join(LINKED_NOTES).join(format!("{}.midi2", def.name));
        if !self.layout.files.contains_key(&path) {
            let bytes = clipfile::encode(def.notes.iter(), &def.controls, 0.0)
                .with_context(|| format!("writing the linked clip {}", def.name))?;
            self.layout.files.insert(path.clone(), bytes);
        }
        self.layout.clip_files.insert(clip.id, path.clone());
        let mut entry = clip_entry(clip, Some(&path))?;
        entry["link"] = json!(def.name);
        Ok(entry)
    }
}

/// The `.state` files of a chain's plugins: each file's name and bytes.
type StateFiles = Vec<(String, Vec<u8>)>;

/// A device as a chain file outside the project (a `devices.json`) holds
/// it: its state and its files by the names of their files.
fn device_json(device: &crate::model::DeviceInst, names: chain_file::DeviceFiles) -> Result<Value> {
    let mut d = serde_json::to_value(device)?;
    let map = d.as_object_mut().context("a device")?;
    map.remove("state");
    map.remove("files");
    if let Some(state) = names.state {
        map.insert("state_file".into(), json!(state));
    }
    if !names.files.is_empty() {
        map.insert("file_names".into(), json!(names.files));
    }
    Ok(d)
}

/// The names of the files beside `devices.chain` that each device of a
/// part keeps, in the order of the devices, and the bytes of each file.
fn chain_files(part: &Part) -> Result<(Vec<chain_file::DeviceFiles>, StateFiles)> {
    let mut devices = Vec::new();
    let mut files = Vec::new();
    let mut states = BTreeSet::new();
    for (i, device) in part.devices().iter().enumerate() {
        let mut names = chain_file::DeviceFiles::default();
        if let Some(state) = device.state.as_deref() {
            let bytes = BASE64
                .decode(state)
                .with_context(|| format!("the state of device {}", device.id))?;
            let name = unique(&mut states, &file_name(&format!("{}-{}", i + 1, device.kind)), ".state");
            names.state = Some(name.clone());
            files.push((name, bytes));
        }
        for (key, text) in &device.files {
            let bytes = BASE64
                .decode(text)
                .with_context(|| format!("the {key} file of device {}", device.id))?;
            let stem = file_name(&format!("{}-{}", i + 1, device.kind));
            let name = unique(&mut states, &stem, &format!(".{}", file_name(key)));
            names.files.insert(key.clone(), name.clone());
            files.push((name, bytes));
        }
        devices.push(names);
    }
    Ok((devices, files))
}

impl Writer<'_> {
    /// An audio clip as its list holds it. Its edit list, when it has
    /// one, is a file of its own in `files` (`<name>.edits.json`), which
    /// the entry names as `edits_file`: pencil fixes hold many samples.
    fn audio_clip(&mut self, clip: &Clip, files: &Path, taken: &mut BTreeSet<String>) -> Result<Value> {
        let mut value = clip_entry(clip, None)?;
        let Some(edits) = value.get_mut("content").and_then(|c| c.as_object_mut()).and_then(|c| c.remove("edits")) else {
            return Ok(value);
        };
        let stem = file_name(if clip.name.is_empty() { "clip" } else { &clip.name });
        let path = files.join(unique(taken, &stem, ".edits.json"));
        self.layout.files.insert(path.clone(), pretty(&edits));
        value["content"]["edits_file"] = json!(path);
        Ok(value)
    }
}

impl Writer<'_> {
    /// The file for `bytes` in `files`: named `<stem><middle>.<ext>`, and
    /// shared by every clip with the same bytes (a split clip keeps its
    /// data, so both halves name one file).
    fn clip_file(
        &mut self,
        files: &Path,
        taken: &mut BTreeSet<String>,
        stem: &str,
        middle: &str,
        ext: &str,
        bytes: Vec<u8>,
    ) -> PathBuf {
        let ext = format!(".{ext}");
        // The same bytes under another name or kind are another file.
        let mut key = format!("{middle}{ext}\0").into_bytes();
        key.extend_from_slice(&bytes);
        if let Some(path) = self.written.get(&key) {
            return path.clone();
        }
        let name = unique(taken, &format!("{stem}{middle}"), &ext);
        let path = files.join(name);
        self.written.insert(key, path.clone());
        self.layout.files.insert(path.clone(), bytes);
        path
    }

    /// A custom clip as its list holds it. Its data, its signals and its
    /// sound when that is MIDI are files of their own in `files`, named by
    /// the entry (`data.json_file`, `data.text_file`, `signals_file`,
    /// `sound.file`): JSON data is pretty with sorted keys and text data is
    /// as the kind wrote it, so a change reads in `git diff`, and the entry
    /// keeps the rest.
    fn custom_clip(&mut self, clip: &Clip, files: &Path, taken: &mut BTreeSet<String>) -> Result<Value> {
        let ClipContent::Custom(custom) = &clip.content else {
            bail!("clip {} is not a custom clip", clip.id);
        };
        let mut value = clip_entry(clip, None)?;
        let stem = file_name(if clip.name.is_empty() { "clip" } else { &clip.name });
        let kind = format!(".{}", custom.kind);
        let (data, path) = match &custom.data {
            KindData::Json(json) => {
                let bytes = pretty(json.get());
                let path = self.clip_file(files, taken, &stem, &kind, "json", bytes);
                (json!({ "json_file": path }), path)
            }
            KindData::Text { ext, text } => {
                let bytes = text.as_bytes().to_vec();
                let path = self.clip_file(files, taken, &stem, &kind, ext.as_str(), bytes);
                (json!({ "text_file": path, "ext": ext }), path)
            }
        };
        self.layout.clip_files.insert(clip.id, path);
        let content = value
            .get_mut("content")
            .and_then(Value::as_object_mut)
            .context("a custom clip")?;
        content.insert("data".into(), data);
        if !custom.signals.is_empty() {
            let bytes = pretty(&serde_json::to_value(&*custom.signals)?);
            let path = self.clip_file(files, taken, &stem, ".signals", "json", bytes);
            content.remove("signals");
            content.insert("signals_file".into(), json!(path));
        }
        if let Some(ClipContent::Midi { notes, controls }) = custom.sound.as_ref().map(|s| s.content()) {
            let bytes = clipfile::encode(notes.iter(), controls, clip.length)
            .with_context(|| format!("writing clip {}", clip.id))?;
            let path = self.clip_file(files, taken, &stem, ".sound", "midi2", bytes);
            content.insert("sound".into(), json!({ "kind": "midi", "file": path }));
        }
        Ok(value)
    }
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
    fn outside_name(&self, file: &Path, dir: &Path) -> PathBuf {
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

/// The files of a project in the folder `dir`. Its media paths are already
/// as the folder names them (see `media::for_file`).
pub(crate) fn layout(
    project: &Project,
    transport: &Value,
    screen: Option<&Value>,
    dir: &Path,
    home: &Home,
) -> Result<Layout> {
    lay_out(project, transport, screen, dir, home, None)
}

/// The files of each part laid out alone, kept from one [`layout_cached`]
/// to the next: states of the undo tree share most of their parts.
#[derive(Default)]
pub(crate) struct PartCache {
    now: HashMap<(usize, PathBuf), CachedPart>,
    before: HashMap<(usize, PathBuf), CachedPart>,
}

struct CachedPart {
    /// Keeps the part, so that no other part gets its address.
    _part: Arc<Part>,
    /// The stamp of the paths that its `devices.chain` names other parts by.
    paths: u64,
    files: Vec<(PathBuf, Vec<u8>)>,
}

impl PartCache {
    /// Put the files of `part` in `folder` into `w`'s layout: from the
    /// cache when the last layout had the very same part there.
    fn part(&mut self, w: &mut Writer<'_>, part: &Arc<Part>, folder: &Path) -> Result<()> {
        let key = (Arc::as_ptr(part) as usize, folder.to_path_buf());
        let paths = w.paths.stamp(part);
        let kept = self.now.remove(&key).or_else(|| self.before.remove(&key)).filter(|entry| entry.paths == paths);
        let entry = match kept {
            Some(entry) => entry,
            None => {
                // Alone: no file is shared with another part, so the files
                // stay right whatever the other parts become.
                let mut alone = Writer {
                    layout: Layout::default(),
                    written: HashMap::new(),
                    dir: w.dir,
                    home: w.home,
                    paths: w.paths,
                    links: w.links,
                };
                alone.part(part, folder)?;
                CachedPart { _part: Arc::clone(part), paths, files: alone.layout.files.into_iter().collect() }
            }
        };
        for (path, bytes) in &entry.files {
            w.layout.files.insert(path.clone(), bytes.clone());
        }
        w.layout.part_folders.insert(part.id(), folder.to_path_buf());
        self.now.insert(key, entry);
        Ok(())
    }
}

/// The files of a project as [`layout`] gives them, except that no two
/// parts share a file, `clip_files` is empty and the sections are in
/// `sections`, not in `files`: for the states of the undo file, which read
/// back as the same project. The parts that the last call
/// laid out come from `cache`.
pub(crate) fn layout_cached(
    project: &Project,
    transport: &Value,
    screen: Option<&Value>,
    dir: &Path,
    home: &Home,
    cache: &mut PartCache,
) -> Result<Layout> {
    cache.before = std::mem::take(&mut cache.now);
    lay_out(project, transport, screen, dir, home, Some(cache))
}

fn lay_out(
    project: &Project,
    transport: &Value,
    screen: Option<&Value>,
    dir: &Path,
    home: &Home,
    mut cache: Option<&mut PartCache>,
) -> Result<Layout> {
    let cached = cache.is_some();
    let project = &*project.with_lanes_fitted();
    let paths = chain_file::Paths::of(project);
    let mut w = Writer {
        layout: Layout::default(),
        written: HashMap::new(),
        dir,
        home,
        paths: &paths,
        links: &project.linked_notes,
    };
    let order = w.parts(project.song_parts(), Path::new(""), cache.as_deref_mut())?;
    match cache {
        Some(cache) => cache.part(&mut w, &project.master, Path::new("master"))?,
        None => w.part(&project.master, Path::new("master"))?,
    }
    let nests = w.nests(project)?;
    let mut bare = project.clone();
    bare.master = Arc::new(Part::new(0));
    bare.parts = Vec::new();
    bare.nests = BTreeMap::new();
    bare.meta = Map::new();
    bare.racks = Default::default();
    bare.linked_notes = Default::default();
    bare.sections = Sections::default();
    let mut head = serde_json::to_value(&bare)?;
    let map = head.as_object_mut().context("a project")?;
    map.remove("master");
    map.remove("parts");
    map.remove("meta");
    map.insert("version".into(), json!(VERSION));
    map.insert("parts".into(), json!(order));
    if !nests.is_empty() {
        map.insert("nests".into(), json!(nests));
    }
    map.insert("transport".into(), transport.clone());
    let head = to_toml(&head).context("a project")?;
    let mut text = toml::to_string_pretty(&head).context("writing project.toml")?;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    w.layout
        .files
        .insert(PROJECT_FILE.into(), text.into_bytes());
    if !project.meta.is_empty() {
        w.layout.files.insert(
            "meta.json".into(),
            pretty(&Value::Object(project.meta.clone())),
        );
    }
    let racks = project.racks_of_the_song();
    if !racks.is_empty() {
        w.layout.files.insert("racks.json".into(), pretty(&serde_json::to_value(&racks)?));
    }
    if let Some(screen) = screen {
        w.layout.files.insert("screen.json".into(), pretty(screen));
    }
    for (path, bytes) in project.sections.iter() {
        if cached {
            w.layout.sections.insert(path.as_str().into(), Arc::clone(bytes));
        } else {
            w.layout.files.insert(path.as_str().into(), bytes.to_vec());
        }
    }
    Ok(w.layout)
}

/// What a save did to the files.
#[derive(Debug, Default)]
pub(crate) struct Committed {
    /// Paths in the folder that were written, `project.toml` last.
    pub written: Vec<PathBuf>,
    /// Those that were the same already.
    pub unchanged: usize,
    /// Files moved in the folder, as a renamed part's are: (from, to).
    pub moved: Vec<(PathBuf, PathBuf)>,
    /// Files the project does not use any more, now in `unused/`.
    pub unused: Vec<PathBuf>,
}

/// Every file under the folders paw writes, by its path in the folder.
fn managed_files(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack: Vec<PathBuf> = MANAGED_DIRS.iter().map(PathBuf::from).collect();
    while let Some(rel) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(dir.join(&rel)) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = rel.join(entry.file_name());
            match entry.file_type() {
                Ok(t) if t.is_dir() => stack.push(path),
                Ok(t) if t.is_symlink() && in_section_root(section_path(&path)) => {}
                Ok(_) => {
                    if is_paws(&path) {
                        out.push(path);
                    }
                }
                Err(_) => {}
            }
        }
    }
    for name in MANAGED_FILES {
        if dir.join(name).is_file() {
            out.push(name.into());
        }
    }
    out.sort();
    out
}

/// Whether paw wrote the file at `rel` in a managed folder: not a
/// temporary file of a save cut short, and not a file in a section folder
/// of the song or of a nest whose name paw cannot keep, which
/// `read_sections` leaves where it is. `managed_files` also leaves out a
/// symbolic link in a section folder: the user made it, so a save never
/// moves it.
fn is_paws(rel: &Path) -> bool {
    if rel.to_string_lossy().ends_with(".paw-tmp") {
        return false;
    }
    let section = section_path(rel);
    !in_section_root(section) || section.to_str().is_some_and(|text| RelPath::parse(text).is_ok())
}

/// The path of `rel` below its place: below `nests/<name>/` for a file of a
/// nest, and `rel` itself for a file of the song.
fn section_path(rel: &Path) -> &Path {
    match rel.strip_prefix("nests") {
        Ok(in_nests) => {
            let mut below_the_nest = in_nests.components();
            below_the_nest.next();
            below_the_nest.as_path()
        }
        Err(_) => rel,
    }
}

fn in_section_root(rel: &Path) -> bool {
    rel.components().next().is_some_and(|c| SECTION_ROOTS.iter().any(|r| c.as_os_str() == *r))
}

fn tmp_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".paw-tmp");
    PathBuf::from(name)
}

/// Run `f` on each item, on up to eight threads: flushes to the disk that
/// wait on each other less when they are asked for together.
fn in_parallel<T: Sync>(
    items: &[T],
    f: impl Fn(&T) -> std::io::Result<()> + Sync,
) -> std::io::Result<()> {
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8);
    if items.len() < 8 || threads < 2 {
        return items.iter().try_for_each(&f);
    }
    let chunk = items.len().div_ceil(threads);
    std::thread::scope(|s| {
        let f = &f;
        let handles: Vec<_> = items
            .chunks(chunk)
            .map(|chunk| s.spawn(move || chunk.iter().try_for_each(f)))
            .collect();
        handles.into_iter().try_for_each(|h| {
            h.join()
                .unwrap_or_else(|_| Err(std::io::Error::other("a writer stopped")))
        })
    })
}

/// Flush directories' entries (the renames in them) to the disk.
fn sync_dirs(dirs: &BTreeSet<PathBuf>) {
    let list: Vec<&PathBuf> = dirs.iter().collect();
    let _ = in_parallel(&list, |d| {
        crate::safe::sync_dir(d);
        Ok(())
    });
}

/// A place in `unused/` for `rel` that nothing has yet.
pub(super) fn unused_place(dir: &Path, rel: &Path) -> PathBuf {
    let base = Path::new("unused").join(rel);
    let mut place = base.clone();
    let mut n = 2;
    while dir.join(&place).exists() {
        let stem = base
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let ext = base
            .extension()
            .map(|e| format!(".{}", e.to_string_lossy()))
            .unwrap_or_default();
        place = base.with_file_name(format!("{stem}-{n}{ext}"));
        n += 1;
    }
    place
}

/// Write the files of `layout` into `dir` that are not there already as
/// they are, the project file last, each written in full beside its place
/// and then renamed over it, so a crash leaves each file old or new. Files
/// paw wrote that the project does not use any more go to `unused/`, or are
/// moved to where a file of the same bytes is wanted (a renamed part).
pub(crate) fn commit(dir: &Path, layout: &Layout, only: Option<&BTreeSet<PathBuf>>, own: &OwnWrites) -> Result<Committed> {
    std::fs::create_dir_all(dir).with_context(|| format!("creating {}", dir.display()))?;
    let mut done = Committed::default();
    let before = managed_files(dir);
    let leaving: Vec<PathBuf> = if only.is_some() {
        Vec::new()
    } else {
        before
            .iter()
            .filter(|p| !layout.files.contains_key(*p))
            .cloned()
            .collect()
    };
    // Files that leave, by their bytes: one wanted elsewhere moves there.
    let mut by_bytes: HashMap<Vec<u8>, Vec<PathBuf>> = HashMap::new();
    for rel in &leaving {
        if let Ok(bytes) = std::fs::read(dir.join(rel)) {
            by_bytes.entry(bytes).or_default().push(rel.clone());
        }
    }
    let mut staged = Vec::new();
    let mut gone = BTreeSet::new();
    let wanted = |rel: &PathBuf| only.is_none_or(|o| o.contains(rel));
    for (rel, bytes) in layout.files.iter().filter(|(rel, _)| wanted(rel)) {
        let path = dir.join(rel);
        if std::fs::read(&path).is_ok_and(|old| &old == bytes) {
            done.unchanged += 1;
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .with_context(|| format!("creating {}", parent.display()))?;
        }
        if !path.exists()
            && let Some(from) = by_bytes.get_mut(bytes).and_then(|list| list.pop())
        {
            own.rename(&dir.join(&from), &path)
                .with_context(|| format!("moving {} to {}", from.display(), rel.display()))?;
            gone.insert(from.clone());
            done.moved.push((from, rel.clone()));
            continue;
        }
        staged.push((rel.clone(), bytes));
    }
    // Each file in full on the disk beside its place before any is renamed.
    in_parallel(&staged, |(rel, bytes)| {
        use std::io::Write;
        let tmp = own.begin(tmp_of(&dir.join(rel)));
        let mut file = tmp.create()?;
        file.write_all(bytes)?;
        file.sync_all()
    })
    .context("writing the project's files")?;
    // The project file last, so that a project file is never newer than
    // what it names.
    let mut staged: Vec<PathBuf> = staged.into_iter().map(|(rel, _)| rel).collect();
    staged.sort_by_key(|rel| rel.as_os_str() == PROJECT_FILE);
    let mut touched_dirs = BTreeSet::new();
    for rel in &staged {
        let path = dir.join(rel);
        if rel.as_os_str() == PROJECT_FILE && path.is_file() {
            // The project file before is kept as `project.toml.bak`: a
            // damaged one is then put right from it (`:recover`).
            let bak = backup_of(dir);
            let _ = own.remove(&bak);
            if own.hard_link(&path, &bak).is_err() {
                let _ = own.copy(&path, &bak);
            }
        }
        own.rename(&tmp_of(&path), &path)
            .with_context(|| format!("writing {}", path.display()))?;
        done.written.push(rel.clone());
        touched_dirs.extend(path.parent().map(Path::to_path_buf));
    }
    for (_, to) in &done.moved {
        touched_dirs.extend(dir.join(to).parent().map(Path::to_path_buf));
    }
    for rel in leaving.iter().filter(|r| !gone.contains(*r)) {
        let place = unused_place(dir, rel);
        if let Some(parent) = dir.join(&place).parent() {
            std::fs::create_dir_all(parent)?;
        }
        own.rename(&dir.join(rel), &dir.join(&place))
            .with_context(|| format!("moving {} to {}", rel.display(), place.display()))?;
        done.unused.push(rel.clone());
        touched_dirs.extend(dir.join(&place).parent().map(Path::to_path_buf));
    }
    // Folders left empty by moves go; `rmdir` takes nothing that has a file.
    for rel in leaving.iter() {
        let mut parent = rel.parent();
        while let Some(p) = parent.filter(|p| !p.as_os_str().is_empty()) {
            if own.remove_dir(&dir.join(p)).is_err() {
                break;
            }
            parent = p.parent();
        }
    }
    if dir.join(".gitattributes").metadata().is_err() {
        own.write(&dir.join(".gitattributes"), GITATTRIBUTES.as_bytes())?;
        done.written.push(".gitattributes".into());
    }
    touched_dirs.insert(dir.to_path_buf());
    sync_dirs(&touched_dirs);
    Ok(done)
}

/// A project folder read back.
pub struct Read {
    pub project: Project,
    pub transport: Value,
    pub screen: Option<Value>,
    /// The file each MIDI clip's notes were read from, by clip id.
    pub clip_files: HashMap<u64, PathBuf>,
    /// What could not be read, said once each.
    pub problems: Vec<String>,
}

fn read_json(fs: &dyn ProjectFiles, path: &Path) -> Result<Value> {
    let text = fs.read(path).with_context(|| format!("reading {}", path.display()))?;
    serde_json::from_slice(&text).with_context(|| format!("parsing {}", path.display()))
}

/// The JSON of a part from its folder, its clips' files still to read:
/// (part, the files its MIDI clips name by the clips' place).
fn read_part(
    fs: &dyn ProjectFiles,
    home: &Home,
    dir: &Path,
    folder: &Path,
    problems: &mut Vec<String>,
) -> Result<(Value, Option<chain_file::Links>)> {
    let base = dir.join(folder);
    let mut part = read_json(fs, &base.join("part.json"))?;
    let graph = read_graph(fs, &base.join(chain_file::FILE))?;
    // A chain kept in a file outside the folder: the part refers to it.
    let chain_file = part
        .as_object_mut()
        .and_then(|t| t.remove("devices_file"))
        .and_then(|v| v.as_str().map(|s| home.resolve(Path::new(s), &base)));
    let (chain, chain_source) = match (chain_file, &graph) {
        (Some(file), _) => match read_chain(fs, home, &file, problems) {
            Ok(chain) => (chain, Some(file)),
            Err(e) => {
                problems.push(format!("{e:#}: the part has no devices until it is there"));
                (Vec::new(), Some(file))
            }
        },
        (None, Some(graph)) => {
            let mut devices = graph.fields.get("devices").and_then(Value::as_array).cloned().unwrap_or_default();
            for device in &mut devices {
                load_device_files(fs, home, &base, device, problems);
            }
            (devices, None)
        }
        (None, None) => (read_chain(fs, home, &base.join("devices.json"), problems)?, None),
    };
    let links = graph.map(|graph| {
        let chain_file::Read { mut fields, role, links, problems: lines } = graph;
        problems.extend(lines);
        fields.remove("devices");
        if let Some(map) = part.as_object_mut() {
            map.extend(fields);
            if let Some(role) = role {
                let meta = map.entry("meta").or_insert_with(|| json!({}));
                meta[role] = json!(true);
            }
        }
        links
    });
    if part.get(OLD_CLIP_LANES).is_some() {
        bail!(
            "{}: `{OLD_CLIP_LANES}` is the list of lanes of an older paw, which this paw does not read: it reads one list, `lanes`",
            base.join("part.json").display()
        );
    }
    let (lanes, mut clips) = read_lanes(fs, &base, &part)?;
    name_lane_wires(&mut part, &lanes, &base, problems);
    let map = part.as_object_mut().context("a part")?;
    if let Some(Value::Array(own)) = map.remove("clips") {
        clips.splice(0..0, own);
    }
    if let Some(Value::Array(order)) = map.remove(CLIP_ORDER) {
        let places: HashMap<u64, usize> = order.iter().enumerate().filter_map(|(i, id)| Some((id.as_u64()?, i))).collect();
        clips.sort_by_cached_key(|clip| clip.get("id").and_then(Value::as_u64).and_then(|id| places.get(&id).copied()).unwrap_or(order.len()));
    }
    map.insert("clips".into(), Value::Array(clips));
    map.insert("devices".into(), Value::Array(chain));
    map.insert("lanes".into(), Value::Array(lanes));
    if let Some(file) = chain_source {
        map.insert("chain_source".into(), json!(file));
    }
    Ok((part, links))
}

/// Give the wire of each lane of a part record, which `devices.chain` names
/// by the name of the lane, the id of its lane. A wire from a lane that
/// the part does not have is left out, with a problem. A wire of a
/// `part.json` of before names its lane by its id already.
fn name_lane_wires(part: &mut Value, lanes: &[Value], base: &Path, problems: &mut Vec<String>) {
    let Some(Value::Array(wires)) = part.get_mut(chain_file::LANE_WIRES) else { return };
    wires.retain_mut(|wire| {
        if wire.get("lane").is_some_and(Value::is_u64) {
            return true;
        }
        let name = wire.get("lane").and_then(Value::as_str).unwrap_or_default().to_owned();
        let id = lanes.iter().find(|lane| lane.get("name").and_then(Value::as_str) == Some(&name)).and_then(|lane| lane.get("id").cloned());
        match id {
            Some(id) => {
                wire["lane"] = id;
                true
            }
            None => {
                problems.push(format!("{}: a wire from the lane \"{name}\", which the part does not have: it is left out", base.join(chain_file::FILE).display()));
                false
            }
        }
    });
}

/// The files that a save of a folder of before writes in each part folder,
/// whatever it is asked to write: a wire into a part is in the
/// `devices.chain` of that part, so one part alone in the new form loses the
/// outputs and sends that the other parts give it. Empty when each part
/// folder on the disk has its `devices.chain`.
fn converted_files(dir: &Path, layout: &Layout) -> Vec<PathBuf> {
    let new_form = |rel: &PathBuf| {
        !rel.ends_with(chain_file::FILE) || dir.join(rel).exists() || !dir.join(rel.with_file_name("part.json")).exists()
    };
    if layout.files.keys().all(new_form) {
        return Vec::new();
    }
    layout.files.keys().filter(|rel| rel.ends_with(chain_file::FILE) || rel.ends_with("part.json")).cloned().collect()
}

/// The records of the parts of a folder, the record of its master, and the
/// links of each record read from a `devices.chain`, by its place (the
/// master is after the parts).
type ReadParts = (Vec<Value>, Value, Vec<(usize, chain_file::Links)>);

/// The part graph of a part folder from its `devices.chain`, or `None` for
/// a folder that has no such file: a folder of before, whose `part.json`
/// and `devices.json` hold the mix.
fn read_graph(fs: &dyn ProjectFiles, file: &Path) -> Result<Option<chain_file::Read>> {
    if !fs.exists(file) {
        return Ok(None);
    }
    let bytes = fs.read(file).with_context(|| format!("reading {}", file.display()))?;
    let text = std::str::from_utf8(&bytes).with_context(|| format!("reading {}", file.display()))?;
    chain_file::read(text, file).map(Some)
}

/// Whether `rel` is a file of a clip's own in a part folder: in its
/// `clips/` (the cues), or in the folder of a take, but not the take's
/// `take.json`.
fn is_clip_data(rel: &Path) -> bool {
    let parent = rel.parent();
    parent.and_then(Path::file_name).is_some_and(|n| n == "clips")
        || (parent.and_then(Path::parent).and_then(Path::file_name).is_some_and(|n| n == "takes")
            && rel.file_name().is_some_and(|n| n != "take.json"))
}

/// The key of `part.json` that held the names of the clip lanes before
/// the lanes of every kind were one list, `lanes`.
const OLD_CLIP_LANES: &str = "clip_lanes";

/// The lanes that `part.json` names, read from `<base>/lanes/<lane>/`,
/// each clip lane with its takes in place of their folders' names, and the
/// clips of every take, each with its take.
fn read_lanes(fs: &dyn ProjectFiles, base: &Path, part: &Value) -> Result<(Vec<Value>, Vec<Value>)> {
    let names = |value: &Value, key: &str| -> Vec<String> {
        value.get(key).and_then(Value::as_array).into_iter().flatten().filter_map(|n| n.as_str().map(str::to_string)).collect()
    };
    let mut lanes = Vec::new();
    let mut clips = Vec::new();
    for lane_name in names(part, "lanes") {
        let lane_dir = base.join("lanes").join(&lane_name);
        let mut lane = read_json(fs, &lane_dir.join("lane.json"))?;
        if is_curve_lane(&lane) {
            lanes.push(lane);
            continue;
        }
        let mut takes = Vec::new();
        for take_name in names(&lane, "takes") {
            let mut take = read_json(fs, &lane_dir.join("takes").join(&take_name).join("take.json"))?;
            let id = take.get("id").cloned().unwrap_or(Value::Null);
            if let Some(Value::Array(list)) = take.as_object_mut().and_then(|t| t.remove("clips")) {
                for mut clip in list {
                    clip["take"] = id.clone();
                    clips.push(clip);
                }
            }
            takes.push(take);
        }
        lane["takes"] = Value::Array(takes);
        lanes.push(lane);
    }
    Ok((lanes, clips))
}

/// The devices of a chain file (a `devices.json`), each with its state
/// read from the file beside it that it names. A file that is not there is
/// an empty chain.
pub(crate) fn read_chain(
    fs: &dyn ProjectFiles,
    home: &Home,
    file: &Path,
    problems: &mut Vec<String>,
) -> Result<Vec<Value>> {
    let base = file.parent().map(Path::to_path_buf).unwrap_or_default();
    let devices = match read_json(fs, file) {
        Ok(Value::Array(list)) => list,
        Ok(_) => bail!("{} is not a list of devices", file.display()),
        Err(e) if !fs.exists(file) => {
            let _ = e;
            Vec::new()
        }
        Err(e) => return Err(e),
    };
    let mut chain = Vec::new();
    for mut d in devices {
        load_device_files(fs, home, &base, &mut d, problems);
        chain.push(d);
    }
    Ok(chain)
}

/// Give the device `d` the state and the files beside it that it names
/// (`state_file`, `file_names`), read from `base`.
fn load_device_files(fs: &dyn ProjectFiles, home: &Home, base: &Path, d: &mut Value, problems: &mut Vec<String>) {
    if let Some(name) = d.get("state_file").and_then(Value::as_str).map(str::to_string) {
        let path = home.resolve(Path::new(&name), base);
        match fs.read(&path) {
            Ok(bytes) => d["state"] = json!(BASE64.encode(bytes)),
            Err(e) => problems.push(format!("{}: {e}", path.display())),
        }
        d.as_object_mut().map(|o| o.remove("state_file"));
    }
    if let Some(names) = d.get("file_names").and_then(Value::as_object).cloned() {
        let mut files = serde_json::Map::new();
        for (key, name) in names {
            let Some(name) = name.as_str() else { continue };
            let path = home.resolve(Path::new(name), base);
            match fs.read(&path) {
                Ok(bytes) => {
                    files.insert(key, json!(BASE64.encode(bytes)));
                }
                Err(e) => problems.push(format!("{}: {e}", path.display())),
            }
        }
        d["files"] = Value::Object(files);
        d.as_object_mut().map(|o| o.remove("file_names"));
    }
}

/// The folder that the clip files of a part folder outside the project are
/// named from: the project that the part folder is in (`<project>/parts/
/// <name>`), or the part folder itself.
fn part_root(folder: &Path) -> PathBuf {
    match folder.parent() {
        Some(parts) if parts.file_name().is_some_and(|n| n == "parts") => {
            parts.parent().map(Path::to_path_buf).unwrap_or_default()
        }
        _ => folder.to_path_buf(),
    }
}

/// The ids that a part's JSON gives to the part, its clips, devices and
/// lanes.
fn ids_in(part: &Value, used: &mut BTreeSet<u64>) {
    let id = |v: &Value| v.get("id").and_then(Value::as_u64);
    used.extend(id(part));
    // A chain from a file outside is numbered after the rest.
    let chain = if part.get("chain_source").is_some() { "" } else { "devices" };
    for key in ["clips", "cues", chain, "lanes"] {
        if let Some(Value::Array(list)) = part.get(key) {
            used.extend(list.iter().filter_map(id));
        }
    }
    if let Some(chain) = part
        .get("graph")
        .and_then(|g| serde_json::from_value::<Chain>(g.clone()).ok())
    {
        used.extend(chain.root.ids().into_iter().map(|id| id.get()));
    }
    for lane in part.get("lanes").and_then(Value::as_array).into_iter().flatten() {
        used.extend(lane.get("takes").and_then(Value::as_array).into_iter().flatten().filter_map(id));
    }
}

/// Whether `lane`, a lane of a part record, is a curve or state lane.
fn is_curve_lane(lane: &Value) -> bool {
    !PartLane::is_clip_record(lane)
}

/// Give a new id to each thing of a part from outside (its devices alone
/// with `devices_only`) whose id a part of the project has, and take the
/// ids. The wire of a lane follows its lane, and its node to its new id.
fn renumber(part: &mut Value, used: &mut BTreeSet<u64>, devices_only: bool) {
    let fresh = |v: &mut Value, used: &mut BTreeSet<u64>| -> Option<(u64, u64)> {
        let old = v.get("id").and_then(Value::as_u64)?;
        if used.insert(old) {
            return None;
        }
        let new = used.iter().next_back().map_or(1, |m| m + 1);
        used.insert(new);
        v["id"] = json!(new);
        Some((old, new))
    };
    let mut devices = HashMap::new();
    let mut device_ids = BTreeSet::new();
    if let Some(Value::Array(list)) = part.get_mut("devices") {
        for d in list {
            device_ids.extend(d.get("id").and_then(Value::as_u64));
            devices.extend(fresh(d, used));
        }
    }
    // The chain follows its devices, and its own ids that the project has
    // get new ones. A lane follows its device or its macro.
    let mut nodes = HashMap::new();
    if let Some(value) = part.get_mut("graph")
        && let Ok(mut chain) = serde_json::from_value::<Chain>(value.clone())
    {
        let own: BTreeSet<u64> = chain
            .root
            .ids()
            .into_iter()
            .map(|id| id.get())
            .filter(|id| !device_ids.contains(id))
            .collect();
        let mut mapped: HashMap<u64, u64> = HashMap::new();
        for id in own {
            let new = if used.insert(id) {
                id
            } else {
                used.iter().next_back().map_or(1, |m| m + 1)
            };
            used.insert(new);
            mapped.insert(id, new);
        }
        chain.map_ids(&mut |id| {
            let id = id.get();
            devices
                .get(&id)
                .or_else(|| mapped.get(&id))
                .copied()
                .unwrap_or(id)
                .into()
        });
        *value = serde_json::to_value(&chain).unwrap_or(Value::Null);
        nodes = mapped;
    }
    let mut lanes = HashMap::new();
    if let Some(Value::Array(list)) = part.get_mut("lanes")
        && !devices_only
    {
        for lane in list.iter_mut().filter(|lane| is_curve_lane(lane)) {
            lanes.extend(fresh(lane, used));
        }
    }
    let moved_part = if devices_only { None } else { fresh(part, used) };
    let node = |id: u64| devices.get(&id).or_else(|| nodes.get(&id)).copied().or_else(|| moved_part.filter(|(old, _)| *old == id).map(|(_, new)| new));
    for wire in part.get_mut(chain_file::LANE_WIRES).and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(new) = wire.get("lane").and_then(Value::as_u64).and_then(|l| lanes.get(&l)) {
            wire["lane"] = json!(new);
        }
        let moved = wire.get("to").and_then(Value::as_str).and_then(|to| {
            let (word, key) = to.split_once('.')?;
            Some(format!("{}.{key}", node(word.parse().ok()?)?))
        });
        if let Some(to) = moved {
            wire["to"] = json!(to);
        }
    }
    if devices_only {
        return;
    }
    let mut takes = HashMap::new();
    for lane in part.get_mut("lanes").and_then(Value::as_array_mut).into_iter().flatten().filter(|lane| !is_curve_lane(lane)) {
        fresh(lane, used);
        for take in lane.get_mut("takes").and_then(Value::as_array_mut).into_iter().flatten() {
            takes.extend(fresh(take, used));
        }
        if let Some(new) = lane.get("active").and_then(Value::as_u64).and_then(|t| takes.get(&t)) {
            lane["active"] = json!(new);
        }
    }
    for key in ["clips", "cues"] {
        if let Some(Value::Array(clips)) = part.get_mut(key) {
            for clip in clips {
                fresh(clip, used);
                if let Some(new) = clip.get("take").and_then(Value::as_u64).and_then(|t| takes.get(&t)) {
                    clip["take"] = json!(new);
                }
            }
        }
    }
}

/// A part folder outside a project, read as a part that refers to it:
/// with the id `id` that the project gave it (when `None`, its id in the
/// folder, or a new one when the project has that), the other ids the
/// project does not have (`used`), and played into the master with no
/// sends, no group and no VCAs, because the parts of its folder's song
/// that they name are not here.
pub(crate) fn read_outside_part(
    fs: &dyn ProjectFiles,
    home: &Home,
    folder: &Path,
    id: Option<u64>,
    used: &mut BTreeSet<u64>,
    problems: &mut Vec<String>,
) -> Result<Value> {
    let (mut part, _) = read_part(fs, home, Path::new(""), folder, problems)
        .with_context(|| format!("reading the part {}", folder.display()))?;
    let map = part.as_object_mut().with_context(|| format!("{}: a part is a table", folder.display()))?;
    if id.is_some() {
        map.remove("id");
    }
    renumber(&mut part, used, false);
    if let Some(map) = part.as_object_mut() {
        if let Some(id) = id {
            map.insert("id".into(), json!(id));
        }
        map.insert("source".into(), json!(folder));
        map.insert("output".into(), Value::Null);
        map.insert("sends".into(), json!([]));
        for key in ["origin", "chain_origin", "parent"] {
            map.remove(key);
        }
        if let Some(Value::Object(meta)) = map.get_mut("meta") {
            meta.remove("vcas");
        }
    }
    if let Some(Value::Array(devices)) = part.get_mut("devices") {
        for d in devices {
            if let Some(o) = d.as_object_mut() {
                o.remove("sidechain");
                o.remove("outputs");
            }
        }
    }
    Ok(part)
}

/// Whether a name in `project.toml`'s list of parts is a part folder
/// outside the project (a path), not a folder in its `parts`.
fn is_outside_entry(name: &str) -> bool {
    name.contains('/') || name.starts_with('~')
}

/// An entry of a list of parts in `project.toml` or a `nest.toml`: the
/// name of a folder in `parts/`, or a part folder outside the project with
/// the id that the project gives its part. The id stays the same at each
/// open, so that the sends, outputs, groups and VCAs of other parts that
/// name the part stay true. A path with no id (written by hand) takes the
/// part's id in its folder, or a new one when the project has that id.
#[derive(Debug, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(untagged)]
enum PartListEntry {
    Name(String),
    Outside { folder: String, id: u64 },
}

/// Take the file a clip's entry names out of it, leaving an empty note
/// list to fill.
fn take_clip_file(
    fs: &dyn ProjectFiles,
    home: &Home,
    clip: &mut Value,
    files: &mut Vec<(u64, PathBuf)>,
    dir: &Path,
    problems: &mut Vec<String>,
) -> Result<()> {
    drop_old_recipes(clip, problems);
    let id = clip.get("id").and_then(Value::as_u64).unwrap_or(0);
    let Some(content) = clip.get_mut("content") else {
        return Ok(());
    };
    if content.get("kind").and_then(Value::as_str) == Some("custom") {
        return take_custom_files(fs, home, content, dir);
    }
    if content.get("kind").and_then(Value::as_str) == Some("audio") {
        // An audio clip's edit list, from its file.
        if let Some(file) = content.as_object_mut().and_then(|c| c.remove("edits_file")) {
            let path = home.resolve(Path::new(file.as_str().unwrap_or_default()), dir);
            content["edits"] = read_json(fs, &path).unwrap_or_else(|_| json!([]));
        }
        return Ok(());
    }
    if content.get("kind").and_then(Value::as_str) != Some("midi") {
        return Ok(());
    }
    if let Some(file) = content.get("file").and_then(Value::as_str) {
        files.push((id, home.resolve(Path::new(file), dir)));
    }
    *content = json!({ "kind": "midi", "notes": [] });
    read_take_files(fs, home, clip, dir, problems);
    Ok(())
}

/// Take the recipe and the seed that an older paw kept on a take of a
/// clip's entry out of it, with a line in `problems`: a recipe has no hash
/// of its source, so the take is a source take now.
fn drop_old_recipes(clip: &mut Value, problems: &mut Vec<String>) {
    let name = clip.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
    let Some(list) = clip.pointer_mut("/takes/list").and_then(Value::as_array_mut) else { return };
    for (i, take) in list.iter_mut().enumerate() {
        let Some(take) = take.as_object_mut() else { continue };
        take.remove("seed");
        if take.remove("recipe").is_some() {
            let label = take.get("name").and_then(Value::as_str).map_or_else(|| (i + 1).to_string(), str::to_owned);
            problems.push(crate::model::takes::old_recipe(&name, &label));
        }
    }
}

/// Put the notes of each MIDI take of a clip's entry back into it, from the
/// clip file that the take names as its `content.file`. A take whose file
/// is missing or cannot be read is left out, and `problems` says so; with
/// one take left, the clip keeps no takes.
fn read_take_files(fs: &dyn ProjectFiles, home: &Home, clip: &mut Value, dir: &Path, problems: &mut Vec<String>) {
    let name = clip.get("name").and_then(Value::as_str).unwrap_or_default().to_owned();
    let Some(takes) = clip.get_mut("takes") else { return };
    let active = takes.get("active").and_then(Value::as_u64).and_then(|a| usize::try_from(a).ok()).unwrap_or(0);
    let Some(list) = takes.get_mut("list").and_then(Value::as_array_mut) else { return };
    let mut kept = Vec::with_capacity(list.len());
    let mut new_active = active;
    for (i, mut take) in std::mem::take(list).into_iter().enumerate() {
        if let Some(path) = take.pointer("/content/file").and_then(Value::as_str).map(|f| home.resolve(Path::new(f), dir)) {
            let read = fs
                .read(&path)
                .with_context(|| format!("reading {}", path.display()))
                .and_then(|bytes| clipfile::decode(&bytes));
            match read {
                Ok(read) => {
                    if !read.skipped.is_empty() {
                        problems.push(format!("{}: left out {}", path.display(), read.skipped.join(", ")));
                    }
                    let content = ClipContent::Midi { notes: Notes::from(read.notes), controls: read.controls };
                    take["content"] = serde_json::to_value(content).unwrap_or_default();
                }
                Err(e) => {
                    problems.push(format!("clip {name}: take {} is left out: {e:#}", i + 1));
                    if i < active {
                        new_active -= 1;
                    }
                    continue;
                }
            }
        }
        kept.push(take);
    }
    if kept.len() < 2 {
        clip.as_object_mut().map(|c| c.remove("takes"));
        return;
    }
    *list = kept;
    takes["active"] = json!(new_active);
}

/// The text of a file that a custom clip's entry names.
fn read_text(fs: &dyn ProjectFiles, home: &Home, file: &str, dir: &Path) -> Result<String> {
    let path = home.resolve(Path::new(file), dir);
    let bytes = fs.read(&path).with_context(|| format!("reading {}", path.display()))?;
    String::from_utf8(bytes.into_owned()).with_context(|| format!("reading {}", path.display()))
}

/// Put the files that a custom clip's entry names back into it: its data,
/// its signals and its sound when that is MIDI. An error names the file and,
/// for JSON, the line and column.
fn take_custom_files(fs: &dyn ProjectFiles, home: &Home, content: &mut Value, dir: &Path) -> Result<()> {
    let Some(map) = content.as_object_mut() else {
        return Ok(());
    };
    let data = map.get("data").and_then(Value::as_object);
    if let Some(file) = data.and_then(|d| d.get("json_file")).and_then(Value::as_str) {
        let value = read_json(fs, &home.resolve(Path::new(file), dir))?;
        map.insert("data".into(), json!({ "json": value }));
    } else if let Some(file) = data.and_then(|d| d.get("text_file")).and_then(Value::as_str) {
        let ext = data.and_then(|d| d.get("ext")).cloned().unwrap_or(Value::Null);
        let text = read_text(fs, home, file, dir)?;
        map.insert("data".into(), json!({ "text": { "ext": ext, "text": text } }));
    }
    if let Some(file) = map.remove("signals_file") {
        let path = home.resolve(Path::new(file.as_str().unwrap_or_default()), dir);
        map.insert("signals".into(), read_json(fs, &path)?);
    }
    let sound = map.get("sound").and_then(|s| s.get("file")).and_then(Value::as_str);
    if let Some(file) = sound {
        let path = home.resolve(Path::new(file), dir);
        let bytes = fs.read(&path).with_context(|| format!("reading {}", path.display()))?;
        let read = clipfile::decode(&bytes).with_context(|| format!("reading {}", path.display()))?;
        let midi = ClipContent::Midi { notes: Notes::from(read.notes), controls: read.controls };
        map.insert("sound".into(), serde_json::to_value(&midi)?);
    }
    Ok(())
}

/// Read a project folder (`dir/project.toml`) from the disk.
pub(crate) fn read(home: &Home, dir: &Path) -> Result<Read> {
    read_from(&DiskFiles, home, dir)
}

/// Read the project folder `dir` from `fs`: the disk, or its files in
/// memory.
pub fn read_from(fs: &dyn ProjectFiles, home: &Home, dir: &Path) -> Result<Read> {
    read_with(fs, home, dir, &dir.join(PROJECT_FILE))
}

/// Read a project folder with `head_path` in place of its `project.toml`
/// (its `.bak`, for one that is damaged).
pub(crate) fn read_with(fs: &dyn ProjectFiles, home: &Home, dir: &Path, head_path: &Path) -> Result<Read> {
    read_at(fs, home, dir, head_path, 0)
}

/// [`read_with`] for a project folder that `depth` songs refer to as a
/// subproject (`nests::adopt_references`).
fn read_at(fs: &dyn ProjectFiles, home: &Home, dir: &Path, head_path: &Path, depth: usize) -> Result<Read> {
    let (mut head, order, nest_names, transport) = read_head(fs, head_path)?;
    let mut problems = Vec::new();
    let mut files = Vec::new();
    let mut entries: Vec<PartEntry> = order.iter().map(|name| PartEntry::of(name, Path::new(""), None)).collect();
    let mut references = Vec::new();
    let mut nests = nests::read_heads(fs, dir, &nest_names, &mut entries, &mut references, &mut problems)?;
    let (mut parts, mut master, links) = read_all_parts(fs, home, dir, &entries, &mut files, &mut problems)?;
    let mut records: Vec<&mut Value> = parts.iter_mut().chain(std::iter::once(&mut master)).collect();
    chain_file::settle(&mut records, links, &mut problems);
    problems.extend(parts.iter().filter_map(crate::model::lost_at_load));
    nests::tag_parts(&mut nests.heads, &entries, &mut parts)?;
    let map = head
        .as_object_mut()
        .expect("read_head checked that the head is a table");
    map.insert("parts".into(), Value::Array(parts));
    if !nests.heads.is_empty() {
        map.insert("nests".into(), Value::Array(std::mem::take(&mut nests.heads)));
    }
    map.insert("master".into(), master);
    let meta = match read_json(fs, &dir.join("meta.json")) {
        Ok(v) => v,
        Err(_) if !fs.exists(&dir.join("meta.json")) => json!({}),
        Err(e) => return Err(e),
    };
    map.insert("meta".into(), meta);
    if fs.exists(&dir.join("racks.json")) {
        map.insert("racks".into(), read_json(fs, &dir.join("racks.json"))?);
    }
    let screen = read_json(fs, &dir.join("screen.json")).ok();
    let links = take_link_names(&mut head);
    let mut project: Project =
        serde_json::from_value(head).with_context(|| format!("reading {}", dir.display()))?;
    project.sections = read_sections(fs, dir, &mut problems)?;
    nests.give_sections(&mut project);
    let clip_files = fill_clips(fs, &mut project, &files, &mut problems, dir);
    problems.extend(project.link_by_names(&links));
    for part in project.all_parts() {
        part.check_lanes().with_context(|| format!("reading {}", dir.display()))?;
    }
    problems.extend(old_meta::convert(&mut project));
    problems.extend(project.take_route_problems());
    bring_outside_racks(fs, &mut project, &mut problems);
    nests::adopt_references(fs, home, dir, &mut project, references, &mut problems, depth)?;
    problems.extend(project.take_double_letters());
    Ok(Read {
        project,
        transport,
        screen,
        clip_files,
        problems,
    })
}

/// Take the name of its link out of each linked clip of the parts of
/// `head`: (clip id, link name), in the order of the parts and their
/// clips. The project links them by name when the clips have their notes
/// ([`Project::link_by_names`]).
fn take_link_names(head: &mut Value) -> Vec<(u64, String)> {
    let mut names = Vec::new();
    if let Some(Value::Array(parts)) = head.get_mut("parts") {
        for part in parts {
            take_links_of_part(part, &mut names);
        }
    }
    if let Some(master) = head.get_mut("master") {
        take_links_of_part(master, &mut names);
    }
    names
}

fn take_links_of_part(part: &mut Value, names: &mut Vec<(u64, String)>) {
    for key in ["clips", "cues"] {
        let Some(Value::Array(clips)) = part.get_mut(key) else { continue };
        for clip in clips {
            let Some(map) = clip.as_object_mut() else { continue };
            let Some(id) = map.get("id").and_then(Value::as_u64) else { continue };
            if let Some(Value::String(name)) = map.get("link") {
                names.push((id, name.clone()));
                map.remove("link");
            }
        }
    }
}

/// The sections of the project folder `dir`: each file under `ext/` and
/// `templates/`, as bytes. A file whose path is not a section path is left
/// where it is and said in `problems`.
fn read_sections(fs: &dyn ProjectFiles, dir: &Path, problems: &mut Vec<String>) -> Result<Sections> {
    let mut sections = Vec::new();
    for root in SECTION_ROOTS {
        for file in fs.files_under(&dir.join(root)) {
            let rel = file.strip_prefix(dir).unwrap_or(&file);
            let Some(path) = rel.to_str().and_then(|text| RelPath::parse(text).ok()) else {
                problems.push(format!("{}: not a name that paw keeps; it stays as it is", rel.display()));
                continue;
            };
            let bytes = fs.read(&file).with_context(|| format!("reading {}", file.display()))?;
            sections.push((path, Arc::from(bytes.into_owned())));
        }
    }
    Ok(sections.into_iter().collect())
}

/// The head of a project folder (`project.toml`): the head as JSON
/// without the lists of parts and nests and the transport, which come
/// back apart.
fn read_head(fs: &dyn ProjectFiles, head_path: &Path) -> Result<(Value, Vec<PartListEntry>, Vec<String>, Value)> {
    let bytes = fs.read(head_path).with_context(|| format!("reading {}", head_path.display()))?;
    let text = std::str::from_utf8(&bytes).with_context(|| format!("reading {}", head_path.display()))?;
    let head: toml::Value =
        toml::from_str(text).with_context(|| format!("parsing {}", head_path.display()))?;
    let mut head = from_toml(head);
    let map = head
        .as_object_mut()
        .context("project.toml is not a table")?;
    let version = map
        .remove("version")
        .and_then(|v| v.as_u64())
        .unwrap_or(VERSION as u64);
    if version > VERSION as u64 {
        bail!("{} was saved by a newer version", head_path.display());
    }
    let order: Vec<PartListEntry> = match map.remove("parts") {
        Some(v) => {
            serde_json::from_value(v).context("project.toml: parts is a list of folder names and of { folder, id } entries")?
        }
        None => Vec::new(),
    };
    let nests: Vec<String> = match map.remove("nests") {
        Some(v) => {
            serde_json::from_value(v).context("project.toml: nests is a list of folder names")?
        }
        None => Vec::new(),
    };
    let transport = map.remove("transport").unwrap_or(Value::Null);
    Ok((head, order, nests, transport))
}

/// The linked rack definitions of the song that has the folder `root`:
/// its `racks.json`, or none when it has no such file.
fn read_song_racks(fs: &dyn ProjectFiles, root: &Path) -> Result<crate::model::linked::Defs<crate::model::RackDef>> {
    let file = root.join("racks.json");
    if !fs.exists(&file) {
        return Ok(Default::default());
    }
    serde_json::from_value(read_json(fs, &file)?).with_context(|| format!("reading {}", file.display()))
}

/// Give each part that refers to a part folder outside the project the
/// rack definitions that its chain links, from the racks.json of the song
/// that the folder is in. The project does not save them: the folder has
/// them. A part whose definition is not there plays as a copy, and a
/// problem says so.
fn bring_outside_racks(fs: &dyn ProjectFiles, project: &mut Project, problems: &mut Vec<String>) {
    let outside: Vec<(u64, PathBuf)> = project
        .all_parts()
        .filter(|t| !t.linked_racks().is_empty())
        .filter_map(|t| Some((t.id(), t.source.clone()?)))
        .collect();
    for (id, folder) in outside {
        let brought = read_song_racks(fs, &part_root(&folder)).and_then(|racks| project.bring_racks(id, &racks));
        if let Err(e) = brought {
            problems.push(format!("{e:#}; it plays as a copy until then"));
            project.unlink_racks_of(id);
        }
    }
}

/// A part to read: from its folder in the project, or from a part folder
/// outside it, for the song or a nest.
struct PartEntry {
    /// The folder in the project (`parts/Bass`, `nests/Bridge/master`), or
    /// the path of one outside it as the list names it.
    folder: PathBuf,
    outside: bool,
    nest: Option<u64>,
    /// The nest's master part (`nests/<name>/master`).
    master: bool,
    /// The id that the project gives the part of a folder outside it.
    id: Option<u64>,
}

impl PartEntry {
    /// An entry of a list of parts (`project.toml`'s, a `nest.toml`'s)
    /// whose folders are in `<root>/parts`.
    fn of(entry: &PartListEntry, root: &Path, nest: Option<u64>) -> Self {
        let outside = |folder: &str, id| Self { folder: PathBuf::from(folder), outside: true, nest, master: false, id };
        match entry {
            PartListEntry::Outside { folder, id } => outside(folder, Some(*id)),
            PartListEntry::Name(name) if is_outside_entry(name) => outside(name, None),
            PartListEntry::Name(name) => {
                Self { folder: root.join("parts").join(name), outside: false, nest, master: false, id: None }
            }
        }
    }
}

/// Read every part and the master, outside parts included. The clips'
/// files that the parts name are collected in `files`.
///
/// The ids that the project gave its parts from outside are reserved
/// before a part with a chain file or a part from outside takes new ids,
/// so that nothing else takes them. An id that a part of the project has
/// (a file changed by hand) is not given, and `problems` says so.
fn read_all_parts(
    fs: &dyn ProjectFiles,
    home: &Home,
    dir: &Path,
    entries: &[PartEntry],
    files: &mut Vec<(u64, PathBuf)>,
    problems: &mut Vec<String>,
) -> Result<ReadParts> {
    let mut parts = Vec::new();
    let mut links = Vec::new();
    let fix = |mut part: Value, files: &mut Vec<(u64, PathBuf)>, root: &Path, problems: &mut Vec<String>| -> Result<Value> {
        for key in ["clips", "cues"] {
            if let Some(Value::Array(clips)) = part.get_mut(key) {
                for clip in clips {
                    take_clip_file(fs, home, clip, files, root, problems)?;
                }
            }
        }
        Ok(part)
    };
    // The project's own parts first: their ids are the project's. What
    // comes from outside (a part folder, a chain file) keeps its ids where
    // no part of the project has them, and gets new ones where one has.
    let mut read_parts: Vec<Option<Value>> = Vec::new();
    let mut used = BTreeSet::new();
    for entry in entries {
        if entry.outside {
            read_parts.push(None);
            continue;
        }
        let (part, own) = read_part(fs, home, dir, &entry.folder, problems)
            .with_context(|| format!("reading the part {}", entry.folder.display()))?;
        ids_in(&part, &mut used);
        links.extend(own.map(|own| (read_parts.len(), own)));
        read_parts.push(Some(part));
    }
    let mut master = if fs.exists(&dir.join("master/part.json")) {
        let (master, own) = read_part(fs, home, dir, Path::new("master"), problems)?;
        links.extend(own.map(|own| (entries.len(), own)));
        master
    } else {
        serde_json::to_value(&*Project::default().master)?
    };
    ids_in(&master, &mut used);
    let mut given = Vec::with_capacity(entries.len());
    for entry in entries {
        let id = entry.id.filter(|id| used.insert(*id));
        if let (Some(asked), None) = (entry.id, id) {
            problems.push(format!(
                "the part from {} takes a new id: the project gives its id {asked} to another part",
                entry.folder.display()
            ));
        }
        given.push(id);
    }
    for part in read_parts.iter_mut().flatten().chain(std::iter::once(&mut master)) {
        if part.get("chain_source").is_some() {
            renumber(part, &mut used, true);
        }
    }
    for ((entry, part), id) in entries.iter().zip(read_parts).zip(given) {
        if let Some(part) = part {
            parts.push(fix(part, files, dir, problems)?);
            continue;
        }
        // A part folder outside the project: read from where it is.
        let folder = home.resolve(&entry.folder, dir);
        let part = read_outside_part(fs, home, &folder, id, &mut used, problems)?;
        parts.push(fix(part, files, &part_root(&folder), problems)?);
    }
    let master = fix(master, files, dir, problems)?;
    Ok((parts, master, links))
}

/// Give the clips of the project their notes from the clips' files, each
/// file read once however many clips share it. Returns each clip's file.
fn fill_clips(
    fs: &dyn ProjectFiles,
    project: &mut Project,
    files: &[(u64, PathBuf)],
    problems: &mut Vec<String>,
    dir: &Path,
) -> HashMap<u64, PathBuf> {
    // The clips' files, each once however many clips share it, on as many
    // threads as there are cores.
    let unique: Vec<PathBuf> = files
        .iter()
        .map(|(_, p)| p.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let decoded = read_clips(fs, &unique);
    left_out(&unique, &decoded, problems);
    // The notes of each file made once: the clips that name one file (the
    // clips of a link, a split clip's halves) share them, as copies do.
    type FileNotes<'r> = (Notes, &'r [Control]);
    type Decoded<'r> = Result<FileNotes<'r>, &'r anyhow::Error>;
    let decoded: Vec<Decoded<'_>> = decoded
        .iter()
        .map(|read| read.as_ref().map(|clip| (Notes::from(clip.notes.clone()), clip.controls.as_slice())))
        .collect();
    let mut by_path: HashMap<&Path, &Decoded<'_>> = HashMap::new();
    for (path, clip) in unique.iter().zip(&decoded) {
        by_path.insert(path, clip);
    }
    let mut clip_files = HashMap::new();
    let mut contents: HashMap<u64, (Option<&FileNotes<'_>>, PathBuf)> = HashMap::new();
    for (id, path) in files {
        clip_files.insert(*id, path.clone());
        let read = match by_path.get(path.as_path()) {
            Some(Ok(clip)) => Some(clip),
            Some(Err(e)) => {
                problems.push(format!("{e:#}: the clip stays empty until it is there"));
                None
            }
            None => None,
        };
        contents.insert(*id, (read, path.clone()));
    }
    let tidy_dir = tidy(dir);
    let fill = |clip: &mut Arc<Clip>| {
        let Some((read, path)) = contents.get(&clip.id) else {
            return;
        };
        let clip = Arc::make_mut(clip);
        if let Some((read_notes, read_controls)) = read
            && let ClipContent::Midi { notes, controls } = &mut clip.content
        {
            *notes = read_notes.clone();
            *controls = read_controls.to_vec();
        }
        // A file outside the folder, or one that is missing, stays where
        // the project said it is.
        if !path.starts_with(&tidy_dir) || read.is_none() {
            clip.source = Some(path.clone());
        }
    };
    for part in project
        .parts
        .iter_mut()
        .chain(std::iter::once(&mut project.master))
    {
        let needs = part
            .clips
            .iter()
            .chain(&part.cues)
            .any(|c| contents.contains_key(&c.id));
        if !needs {
            continue;
        }
        let part = Arc::make_mut(part);
        for clip in &mut part.clips {
            fill(clip);
        }
        for clip in &mut part.cues {
            fill(clip);
        }
    }
    clip_files
}

/// Say what each clip file read had that its clip has no place for, such
/// as a lyric with no note: an open tells it, as an import does.
fn left_out(paths: &[PathBuf], read: &[Result<clipfile::Clip>], problems: &mut Vec<String>) {
    for (path, clip) in paths.iter().zip(read) {
        if let Ok(clip) = clip
            && !clip.skipped.is_empty()
        {
            problems.push(format!("{}: left out {}", path.display(), clip.skipped.join(", ")));
        }
    }
}

/// Read and decode clip files, in parallel.
fn read_clips(fs: &dyn ProjectFiles, paths: &[PathBuf]) -> Vec<Result<clipfile::Clip>> {
    let one = |path: &PathBuf| -> Result<clipfile::Clip> {
        let bytes = fs.read(path).with_context(|| format!("reading {}", path.display()))?;
        clipfile::decode(&bytes)
    };
    let threads = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(8);
    if paths.len() < 64 || threads < 2 {
        return paths.iter().map(one).collect();
    }
    let chunk = paths.len().div_ceil(threads);
    std::thread::scope(|s| {
        let handles: Vec<_> = paths
            .chunks(chunk)
            .map(|chunk| s.spawn(move || chunk.iter().map(one).collect::<Vec<_>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    })
}

impl super::Session {
    /// The project's folder and its files as a save would write them now,
    /// or `None` for a project that is not kept in a folder.
    fn folder_layout(&mut self) -> Result<Option<(PathBuf, Layout)>> {
        let Some(file) = self.path.clone() else {
            return Ok(None);
        };
        if file.file_name().is_none_or(|n| n != PROJECT_FILE) {
            return Ok(None);
        }
        let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
        self.capture_states();
        let project = self.file_project(&file);
        let transport = serde_json::to_value(&self.transport)?;
        let mut layout = layout(&project, &transport, self.screen.as_ref(), &dir, &self.home)?;
        self.add_media_file(&mut layout, &dir);
        Ok(Some((dir, layout)))
    }

    /// Put `media.json` into the files of the folder `dir`, when the project
    /// uses any file.
    fn add_media_file(&mut self, layout: &mut Layout, dir: &Path) {
        let media = self.media_for_folder(dir);
        if !media.is_empty() {
            layout.files.insert(MEDIA_FILE.into(), media.to_json());
        }
    }

    /// The files of a project kept in a folder, each with what it holds and
    /// whether it differs from the file on the disk: `{ path, modified,
    /// what, part, clip }`. Empty for a project in one file or none.
    pub(crate) fn project_files(&mut self) -> Result<Value> {
        let Some((dir, layout)) = self.folder_layout()? else {
            return Ok(json!([]));
        };
        let mut owner: HashMap<&Path, (u64, Option<u64>)> = HashMap::new();
        for (part, folder) in &layout.part_folders {
            owner.insert(folder.as_path(), (*part, None));
        }
        let clip_of: HashMap<&Path, u64> = layout
            .clip_files
            .iter()
            .map(|(id, p)| (p.as_path(), *id))
            .collect();
        let mut out = Vec::new();
        for (rel, bytes) in &layout.files {
            let modified = std::fs::read(dir.join(rel)).map_or(true, |old| &old != bytes);
            let part = rel.ancestors().find_map(|a| owner.get(a).map(|o| o.0));
            let what = match rel.extension().and_then(|e| e.to_str()) {
                Some("midi2") => "clip",
                Some("state") => "state",
                _ if rel.file_name().is_some_and(|n| n == nests::NEST_FILE) => "nest",
                Some("toml") => "project",
                _ if rel.to_string_lossy().ends_with(".edits.json") => "edits",
                _ if rel.to_string_lossy().ends_with(".signals.json") => "signals",
                _ if is_clip_data(rel) => "data",
                _ if ["parts", "master", "nests", "unused"].iter().any(|d| rel.starts_with(d))
                    && rel.file_name().is_some_and(|n| n != "meta.json") =>
                {
                    match rel.file_name().and_then(|n| n.to_str()) {
                        Some("part.json") => "part",
                        Some("devices.json" | chain_file::FILE) => "devices",
                        Some("lane.json") => "lane",
                        Some("take.json") => "take",
                        _ => "automation",
                    }
                }
                _ => match rel.file_name().and_then(|n| n.to_str()) {
                    Some("screen.json") => "screen",
                    Some(MEDIA_FILE) => "media",
                    _ => "meta",
                },
            };
            out.push(json!({
                "path": rel,
                "modified": modified,
                "what": what,
                "part": part,
                "clip": clip_of.get(rel.as_path()),
            }));
        }
        Ok(Value::Array(out))
    }

    /// Save some of the files of a project kept in a folder, by their path
    /// in it. The project counts as saved when no file differs any more.
    /// Returns the paths written.
    pub(crate) fn project_save_files(&mut self, paths: &[PathBuf]) -> Result<Vec<PathBuf>> {
        let Some(file) = self
            .path
            .clone()
            .filter(|f| f.file_name().is_some_and(|n| n == PROJECT_FILE))
        else {
            bail!("the project is not kept in a folder: `:w` saves all of it");
        };
        let mut only: BTreeSet<PathBuf> = paths.iter().cloned().collect();
        // A file written names others: those not on the disk yet go too,
        // so that everything the written files name is there.
        if let Some((dir, layout)) = self.folder_layout()? {
            loop {
                let more: Vec<PathBuf> = layout
                    .files
                    .keys()
                    .filter(|rel| !only.contains(*rel) && !dir.join(rel).exists())
                    .filter(|rel| {
                        only.iter().any(|o| {
                            o.as_os_str() == PROJECT_FILE
                                || (o.file_name().is_some_and(|n| n == "part.json")
                                    && o.parent().is_some_and(|f| rel.starts_with(f)))
                        })
                    })
                    .cloned()
                    .collect();
                if more.is_empty() {
                    break;
                }
                only.extend(more);
            }
            only.extend(converted_files(&dir, &layout));
        }
        let (_, done) = self.project_save_folder(&file, Some(&only))?;
        if let Some((dir, layout)) = self.folder_layout()?
            && layout
                .files
                .iter()
                .all(|(rel, bytes)| std::fs::read(dir.join(rel)).is_ok_and(|old| &old == bytes))
        {
            self.doc.undo.history.mark_saved(false);
        }
        Ok(done.written)
    }

    /// Open the project kept in a folder: `song`, or `song/project.toml`.
    pub(super) fn project_load_folder(&mut self, path: &Path) -> Result<()> {
        let file = std::path::absolute(project_file(path))?;
        let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let read = read(&self.home, &dir)?;
        let mut project = read.project;
        project
            .validate()
            .with_context(|| format!("{} cannot be loaded", dir.display()))?;
        let transport: super::Transport = if read.transport.is_null() {
            super::Transport::default()
        } else {
            serde_json::from_value(read.transport).context("project.toml: transport")?
        };
        let moved = self.find_media(&mut project, &file);
        self.replace_project(project, transport, Some(file));
        self.screen = read.screen;
        for problem in read.problems {
            self.doc.warnings.push(problem);
        }
        self.doc.undo.touched |= moved;
        Ok(())
    }

    /// Read the project kept in a folder (`song`, or `song/project.toml`)
    /// without opening it, to compare it with the project that is open.
    /// `files` gives the folder's own files by their path in it, for a
    /// version that is not on the disk (a revision of git). Without
    /// `files`, the reader takes them from the disk. The other files (the
    /// media, and the part folders outside the project) always come from
    /// the disk.
    pub(crate) fn project_read(
        &self,
        path: &Path,
        files: Option<BTreeMap<PathBuf, Arc<[u8]>>>,
    ) -> Result<Project> {
        let file = std::path::absolute(project_file(path))?;
        let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let read = match files {
            Some(files) => read_from(&MemoryFiles::new(&dir, files), &self.home, &dir)?,
            None => read(&self.home, &dir)?,
        };
        Ok(read.project)
    }

    /// Every id the project gives out now, and the next one it will, so that
    /// parts from outside get ids of their own.
    fn used_ids(&self) -> BTreeSet<u64> {
        let mut used: BTreeSet<u64> = self.doc.project.own_ids().into_iter().collect();
        used.insert(self.doc.next_id);
        used
    }

    /// Add the part of a part folder outside the project (one with a
    /// `part.json`), at `index` (from 1; the end when `None`). The project
    /// refers to the folder and keeps no copy, until the part's first edit.
    /// Returns the part's id.
    pub(crate) fn part_import_folder(&mut self, folder: &Path, index: Option<usize>) -> Result<u64> {
        let folder = tidy(&std::path::absolute(folder)?);
        if !folder.join("part.json").is_file() {
            bail!("{} is not a part folder: it has no part.json", folder.display());
        }
        let mut used = self.used_ids();
        let mut problems = Vec::new();
        let mut value = read_outside_part(&DiskFiles, &self.home, &folder, None, &mut used, &mut problems)?;
        let mut links = Vec::new();
        take_links_of_part(&mut value, &mut links);
        let root = part_root(&folder);
        let mut files = Vec::new();
        for key in ["clips", "cues"] {
            if let Some(Value::Array(clips)) = value.get_mut(key) {
                for clip in clips {
                    take_clip_file(&DiskFiles, &self.home, clip, &mut files, &root, &mut problems)?;
                }
            }
        }
        let part: Part = serde_json::from_value(value).with_context(|| format!("reading {}", folder.display()))?;
        let mut part = Arc::new(part);
        problems.extend(old_meta::convert_one(&mut part));
        let mut part = Arc::unwrap_or_clone(part);
        let unique: Vec<PathBuf> = files.iter().map(|(_, p)| p.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        let read = read_clips(&DiskFiles, &unique);
        left_out(&unique, &read, &mut problems);
        let decoded: HashMap<PathBuf, Result<clipfile::Clip>> = unique.iter().cloned().zip(read).collect();
        let by_id: HashMap<u64, PathBuf> = files.into_iter().collect();
        let mut empty = HashSet::new();
        for clip in part.clips.iter_mut().chain(part.cues.iter_mut()) {
            let Some(path) = by_id.get(&clip.id) else {
                continue;
            };
            let clip = Arc::make_mut(clip);
            match decoded.get(path) {
                Some(Ok(read)) => {
                    if let ClipContent::Midi { notes, controls } = &mut clip.content {
                        *notes = Notes::from(read.notes.clone());
                        *controls = read.controls.clone();
                    }
                }
                Some(Err(e)) => {
                    problems.push(format!("{e:#}: the clip stays empty until it is there"));
                    empty.insert(clip.id);
                }
                None => {}
            }
            clip.source = Some(path.clone());
        }
        links.retain(|(clip, name)| {
            let found = !empty.contains(clip);
            if !found {
                problems.push(format!("the notes of the link {name} are not there: clip {clip} leaves the link"));
            }
            found
        });
        let racks = if part.linked_racks().is_empty() {
            Default::default()
        } else {
            read_song_racks(&DiskFiles, &part_root(&folder))?
        };
        let mut candidate = self.doc.project.clone();
        let at = index.map_or(usize::MAX, |i| i.saturating_sub(1)).min(candidate.parts.len());
        let id = part.id();
        candidate.parts.insert(at, Arc::new(part));
        problems.extend(candidate.link_imported(&links));
        problems.extend(candidate.settle_routes());
        candidate.bring_racks(id, &racks)?;
        self.doc.edit(|p| {
            *p = candidate;
            Ok(())
        })?;
        self.doc.next_id = self.doc.next_id.max(used.last().map_or(0, |last| last + 1)).max(self.doc.project.max_id() + 1);
        self.doc.warnings.extend(problems);
        self.watch_project_files();
        Ok(id)
    }

    /// Give a part the chain of devices in a chain file (a `devices.json`
    /// and the `.state` files beside it). With `refer`, the part refers to
    /// the file and keeps no copy until the chain's first edit; without, the
    /// devices are the part's own at once. Returns how many devices.
    pub(crate) fn part_chain_file(&mut self, part: u64, file: &Path, refer: bool) -> Result<usize> {
        let file = tidy(&std::path::absolute(file)?);
        if !file.is_file() {
            bail!("{}: no such chain file", file.display());
        }
        let mut problems = Vec::new();
        let chain = read_chain(&DiskFiles, &self.home, &file, &mut problems)?;
        let mut used = self.used_ids();
        let mut value = json!({ "devices": chain });
        renumber(&mut value, &mut used, true);
        let devices: Vec<Arc<crate::model::DeviceInst>> =
            serde_json::from_value(value["devices"].take()).with_context(|| format!("reading {}", file.display()))?;
        let count = devices.len();
        self.doc.edit(|p| {
            let t = p.part_mut(part).with_context(|| format!("no part {part}"))?;
            let before: BTreeSet<u64> = t.devices().iter().map(|d| d.id).collect();
            *t.devices_mut()? = devices;
            // Lanes of the devices that went go with them.
            let ids: BTreeSet<u64> = t.devices().iter().map(|d| d.id).collect();
            for gone in before.difference(&ids) {
                t.drop_lanes_of(*gone);
            }
            t.chain_source = refer.then(|| file.clone());
            t.chain_origin = None;
            Ok(())
        })?;
        self.doc.next_id = self.doc.next_id.max(self.doc.project.max_id() + 1);
        self.doc.warnings.extend(problems);
        self.watch_project_files();
        Ok(count)
    }

    /// Write a part's chain of devices as a chain file: `file` (a
    /// `devices.json`) and a `.state` file beside it for each plugin's state.
    /// Returns the files written.
    pub(crate) fn chain_write(&mut self, part: u64, file: &Path) -> Result<Vec<PathBuf>> {
        self.capture_states();
        let mut t = self.doc.project.part(part).with_context(|| format!("no part {part}"))?.clone();
        self.keep_param_ids(&mut t);
        let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
        let (names, states) = chain_files(&t)?;
        let devices = t.devices().iter().zip(names).map(|(d, names)| device_json(d, names)).collect::<Result<Vec<_>>>()?;
        let mut written = Vec::new();
        for (name, bytes) in states {
            let path = dir.join(name);
            self.files_watch.own.write_file(&path, &bytes, false)?;
            written.push(path);
        }
        self.files_watch.own.write_file(file, &pretty(&Value::Array(devices)), false)?;
        written.push(file.to_path_buf());
        Ok(written)
    }

    /// Open a project folder whose `project.toml` is damaged from its
    /// `project.toml.bak` (`bak`) and the rest of its files, as changed
    /// since it was saved, so that `:w` puts its project file right.
    pub(super) fn project_recover_folder(&mut self, bak: &Path) -> Result<Value> {
        let bak = std::path::absolute(bak)?;
        let dir = bak.parent().map(Path::to_path_buf).unwrap_or_default();
        let file = dir.join(PROJECT_FILE);
        let read = read_with(&DiskFiles, &self.home, &dir, &bak)?;
        let mut project = read.project;
        project
            .validate()
            .with_context(|| format!("{} cannot be recovered", bak.display()))?;
        let transport: super::Transport = if read.transport.is_null() {
            super::Transport::default()
        } else {
            serde_json::from_value(read.transport).unwrap_or_default()
        };
        self.find_media(&mut project, &file);
        self.replace_project(project, transport, Some(file));
        self.screen = read.screen;
        for problem in read.problems {
            self.doc.warnings.push(problem);
        }
        // It differs from what is on disk: the project file is damaged.
        self.doc.undo.touched = true;
        self.doc.undo.edits += 1;
        self.count_as_opening();
        Ok(Value::Null)
    }

    /// Save the project as a folder, at `path` (the folder or its
    /// `project.toml`). With `only`, only those of its files (by their path
    /// in the folder), and the project does not count as saved.
    pub(crate) fn project_save_folder(
        &mut self,
        path: &Path,
        only: Option<&BTreeSet<PathBuf>>,
    ) -> Result<(PathBuf, Committed)> {
        let file = std::path::absolute(project_file(path))?;
        let dir = file.parent().map(Path::to_path_buf).unwrap_or_default();
        if only.is_none() {
            self.adopt_recordings(&file)?;
        }
        self.capture_states();
        // What is saved is everything up to here and nothing after.
        self.checkpoint();
        // A project that was never named takes its folder's name.
        let named = (self.doc.project.name == Project::default().name)
            .then(|| dir.file_name().map(|s| s.to_string_lossy().into_owned()))
            .flatten()
            .filter(|name| !name.is_empty());
        let mut project = self.file_project(&file);
        if let Some(name) = &named {
            project.name = name.clone();
        }
        let transport = serde_json::to_value(&self.transport)?;
        let mut layout = layout(&project, &transport, self.screen.as_ref(), &dir, &self.home)?;
        self.add_media_file(&mut layout, &dir);
        let done = commit(&dir, &layout, only, &self.files_watch.own)?;
        // Its own writes are not changes made outside paw.
        self.files_there.forget();
        for rel in &done.written {
            let bytes = layout.files.get(rel).map(Vec::as_slice);
            self.files_watch.own.wrote(dir.join(rel), bytes);
        }
        for (from, to) in &done.moved {
            self.files_watch.own.wrote(dir.join(from), None);
            let bytes = layout.files.get(to).map(Vec::as_slice);
            self.files_watch.own.wrote(dir.join(to), bytes);
        }
        for rel in &done.unused {
            self.files_watch.own.wrote(dir.join(rel), None);
        }
        let renamed = self.path.as_ref() != Some(&file);
        self.path = Some(file.clone());
        if let Some(name) = named {
            // Not an edit to undo: the saved state is the named one.
            self.doc.project.name = name.clone();
            self.doc.undo.checkpoint.name = name;
            self.doc.undo.history.set_current_snapshot(self.doc.undo.checkpoint.clone());
            self.doc.dirty = true;
        }
        if only.is_none() {
            self.doc.undo.history.mark_saved(false);
        }
        self.remember_for_panic();
        if renamed || !done.written.is_empty() || !done.moved.is_empty() {
            // New folders, or a new place: watch them.
            let changed = std::mem::take(&mut self.files_watch.changed);
            self.watch_project_files();
            self.files_watch.changed = changed;
        }
        if only.is_none() {
            // The undo file keeps these files as the state saved.
            self.undo_file.saved_files = Some((self.doc.undo.history.current(), layout.files));
        }
        let saved = Saved {
            path: file.clone(),
            written: Some(done.written.clone()),
            unused: Some(done.unused.clone()),
            moved: Some(done.moved.clone()),
        };
        self.doc.emit(E::ProjectSaved(saved));
        Ok((file, done))
    }
}

#[cfg(test)]
#[expect(clippy::disallowed_methods, reason = "a measure of work in a test that prints times and asserts none")]
mod tests {
    use super::*;
    use crate::model::{Clip, ClipContent, Note, Project, Part};

    #[test]
    fn the_ids_of_a_parts_text_are_the_own_ids_of_the_walk_and_its_chain() {
        let part = crate::model::walk::tests::part_with_every_id();
        let mut walked = BTreeSet::new();
        part.ids(&mut |field, id| {
            if field.own {
                walked.insert(id);
            }
        });
        walked.extend(part.chain().iter().flat_map(|c| c.root.ids()).map(|id| id.get()));
        let mut read = BTreeSet::new();
        ids_in(&serde_json::to_value(&part).expect("json"), &mut read);
        assert_eq!(read, walked);
    }

    #[test]
    fn a_part_from_outside_gets_a_new_id_for_each_id_of_the_walk_that_the_project_has() {
        use crate::model::IdKind;
        let part = crate::model::walk::tests::part_with_every_id();
        let value = serde_json::to_value(&part).expect("json");
        let mut used = BTreeSet::new();
        ids_in(&value, &mut used);
        let old = used.clone();
        let mut value = value;
        renumber(&mut value, &mut used, false);
        let back: Part = serde_json::from_value(value).expect("a part");
        let mut owns = BTreeSet::new();
        back.ids(&mut |field, id| {
            if field.own {
                assert!(!old.contains(&id), "{field:?} {id} has a new id");
                owns.insert((field.kind, id));
            }
        });
        back.ids(&mut |field, id| match field.kind {
            IdKind::Device | IdKind::Take if !field.own => {
                assert!(owns.contains(&(field.kind, id)), "{field:?} {id} follows the thing it names");
            }
            IdKind::Node => {
                assert!(owns.contains(&(IdKind::Device, id)) || !old.contains(&id), "chain node {id} has a new id");
            }
            _ => {}
        });
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "paw-folder-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn clip(id: u64, name: &str, start: f64, seed: u64) -> Arc<Clip> {
        let notes: Vec<Note> = (0..12)
            .map(|i| Note {
                start: i as f64 / 3.0,
                length: 0.25,
                pitch: 48 + ((i * 7 + seed) % 24) as u8,
                velocity: crate::model::Velocity(64 + ((i * 13 + seed) % 63) as u8),
                meta: Map::new(),
                lyric: None,
                id: i + 1,
                attr: None,
            })
            .collect();
        let value = json!({
            "id": id, "name": name, "start": start, "length": 4.0, "muted": false,
            "content": { "kind": "midi", "notes": [] },
        });
        let mut clip: Clip = serde_json::from_value(value).unwrap();
        clip.content = ClipContent::Midi {
            notes: Notes::from(notes),
            controls: Vec::new(),
        };
        Arc::new(clip)
    }

    fn project(parts: u64, clips: u64) -> Project {
        let mut p = Project::default();
        let mut id = 1;
        for t in 0..parts {
            let mut part = Part::new(id);
            id += 1;
            part.name = format!("T{t}");
            for c in 0..clips {
                part
                    .clips
                    .push(clip(id, &format!("c{c}"), c as f64 * 4.0, t * 31 + c));
                id += 1;
            }
            p.parts.push(Arc::new(part));
        }
        p
    }

    fn notes_of(p: &Project) -> Vec<Vec<Note>> {
        p.all_parts()
            .flat_map(|t| &t.clips)
            .map(|c| match &c.content {
                ClipContent::Midi { notes, .. } => notes.to_vec(),
                _ => Vec::new(),
            })
            .collect()
    }

    fn custom(id: u64, name: &str, start: f64, content: Value) -> Arc<Clip> {
        let value = json!({
            "id": id, "name": name, "start": start, "length": 4.0, "muted": false,
            "content": content,
        });
        Arc::new(serde_json::from_value(value).unwrap())
    }

    #[test]
    fn a_change_of_one_modifier_value_is_one_changed_line_of_part_json() {
        let dir = scratch("modifiers");
        let part_json = |velocity: i64| {
            let mut p = project(1, 1);
            let part = Arc::make_mut(&mut p.parts[0]);
            let clip = Arc::make_mut(&mut part.clips[0]);
            clip.stack = serde_json::from_value(json!([
                { "kind": "transpose", "params": { "semitones": 3 } },
                { "kind": "velocity", "params": { "add": velocity }, "off": true },
            ]))
            .unwrap();
            let files = layout(&p, &json!({}), None, &dir, &Home::default()).unwrap().files;
            let text = files.into_iter().find(|(f, _)| f.ends_with("T0/lanes/Notes/takes/1/take.json")).unwrap().1;
            String::from_utf8(text).unwrap()
        };
        let (before, after) = (part_json(-10), part_json(-20));
        assert!(
            before.contains("\"modifiers\": [\n") && !before.contains("overrides"),
            "{before}"
        );
        let changed: Vec<_> = before.lines().zip(after.lines()).filter(|(a, b)| a != b).collect();
        assert_eq!(before.lines().count(), after.lines().count());
        assert_eq!(changed, [("            \"add\": -10", "            \"add\": -20")]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn custom_clips_save_their_data_in_one_canonical_form() {
        let dir = scratch("custom");
        let data = json!({ "zeta": 1.5, "alpha": [3, 2], "cue": { "text": "one" } });
        let signals = json!([
            { "at": 1.0, "to": { "kind": "kernel", "body": { "b": 1000.0, "a": 0 } } },
            { "at": 2.0, "to": { "kind": "osc", "port": "qlc", "address": "/go", "args": [1, 0.5, "x"] } },
        ]);
        let video = json!({
            "kind": "custom", "type": "video", "data": { "json": data }, "signals": signals,
            "media": [
                { "role": "source", "path": "media/film.mp4" },
                { "role": "proxy", "path": "media/derived/video-3f9a.flac", "derived": true },
            ],
            "sound": { "kind": "midi", "notes": [
                { "start": 0.5, "length": 1.0, "pitch": 60, "velocity": 90, "id": 1 }] },
        });
        let lyrics = json!({
            "kind": "custom", "type": "lyrics", "version": 2, "timeline": "seconds",
            "data": { "text": { "ext": "lrc", "text": "[00:01.00]one\n[00:02.00]two" } },
        });
        let mut part = Part::new(1);
        part.name = "Show".into();
        part.clips = vec![
            custom(2, "intro", 0.0, video.clone()),
            // A split keeps the data: both halves name one data file.
            custom(3, "intro", 4.0, video),
            custom(4, "verse", 8.0, lyrics),
        ]
        .into();
        let mut p = Project::default();
        p.parts.push(Arc::new(part));
        let first = layout(&p, &json!({}), None, &dir, &Home::default()).unwrap();
        let lanes = Path::new("parts/Show/lanes");
        let names: Vec<_> = first
            .files
            .keys()
            .filter_map(|f| f.strip_prefix(lanes).ok())
            .map(|f| f.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            names,
            [
                "lyrics/lane.json",
                "lyrics/takes/1/take.json",
                "lyrics/takes/1/verse.lyrics.lrc",
                "video/lane.json",
                "video/takes/1/intro.signals.json",
                "video/takes/1/intro.sound.midi2",
                "video/takes/1/intro.video.json",
                "video/takes/1/take.json",
            ],
            "a lane for each kind"
        );
        let clips = lanes.join("video/takes/1");
        // Pretty, with the keys sorted: one field is one line.
        let text = String::from_utf8(first.files[&clips.join("intro.video.json")].clone()).unwrap();
        assert_eq!(
            text,
            "{\n  \"alpha\": [\n    3,\n    2\n  ],\n  \"cue\": {\n    \"text\": \"one\"\n  },\n  \"zeta\": 1.5\n}\n"
        );
        let saved: Value = serde_json::from_slice(&first.files[&clips.join("intro.signals.json")]).unwrap();
        assert_eq!(saved[0]["to"]["body"], json!({ "a": 0, "b": 1000.0 }), "a body is JSON, not a string");
        assert_eq!(first.files[&lanes.join("lyrics/takes/1/verse.lyrics.lrc")], b"[00:01.00]one\n[00:02.00]two");
        assert_eq!(first.clip_files[&2], first.clip_files[&3], "the halves share a data file");
        commit(&dir, &first, None, &OwnWrites::default()).unwrap();
        // Read it back, with no kind defined anywhere: the same value, and
        // saved again as the same bytes.
        let read = read(&Home::default(), &dir).unwrap();
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        let ClipContent::Custom(video) = &read.project.parts[0].clips[0].content else {
            panic!("a custom clip");
        };
        assert_eq!(video.data, KindData::Json(data.into()));
        let again = super::layout(&read.project, &json!({}), None, &dir, &Home::default()).unwrap();
        assert_eq!(again.files, first.files);
        let ClipContent::Custom(c) = &read.project.parts[0].clips[2].content else {
            panic!("a custom clip");
        };
        assert_eq!((c.version.get(), c.timeline), (2, crate::model::Timeline::Seconds));
        assert!(commit(&dir, &again, None, &OwnWrites::default()).unwrap().written.is_empty());
        // A data file that is not JSON is said with its name and the place.
        std::fs::write(dir.join(clips).join("intro.video.json"), "{\n  \"a\": }").unwrap();
        let err = format!("{:#}", read_err(&dir));
        assert!(err.contains("intro.video.json") && err.contains("line 2 column 8"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn read_err(dir: &Path) -> anyhow::Error {
        read(&Home::default(), dir).err().expect("the data file is not JSON")
    }

    /// The demo song of tests/fixtures.
    fn demo() -> Project {
        let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/demo-song.json");
        let file: Value = serde_json::from_slice(&std::fs::read(fixture).unwrap()).unwrap();
        serde_json::from_value(file["project"].clone()).unwrap()
    }

    /// The demo song with only the parts Lead and Reverb, its clip
    /// `melody` (30) linked, and a second instance (40) after it that
    /// plays the notes 3 semitones up.
    fn linked_song() -> Project {
        let mut song = demo();
        song.parts.retain(|t| matches!(t.name.as_str(), "Lead" | "Reverb"));
        let lead = song.parts.iter().position(|t| t.name == "Lead").expect("the part Lead");
        let part = Arc::make_mut(&mut song.parts[lead]);
        let mut copy = (*part.clips[0]).clone();
        (copy.id, copy.start) = (40, copy.start + copy.length);
        copy.stack = serde_json::from_value(json!([{ "kind": "transpose", "params": { "semitones": 3 } }])).unwrap();
        part.clips.push(Arc::new(copy));
        assert!(song.link_by_names(&[(30, "melody".into()), (40, "melody".into())]).is_empty());
        song
    }

    /// Two parts of the demo song: a synth with two linked clips, a lane of
    /// automation and a send, and the effect part that the send feeds.
    #[test]
    fn a_project_folder_has_the_files_of_the_golden_file() {
        let mut song = linked_song();
        song.meta.insert("composer".into(), json!("paw"));
        let transport = serde_json::to_value(crate::session::Transport::default()).unwrap();
        let screen = json!({ "tabs": [{ "view": "arrange" }] });
        let dir = tempfile::tempdir().unwrap();
        let layout = layout(&song, &transport, Some(&screen), dir.path(), &Home::default()).unwrap();
        commit(dir.path(), &layout, None, &OwnWrites::default()).unwrap();
        crate::golden::settings(dir.path()).bind(|| {
            insta::assert_snapshot!(crate::golden::folder_text(dir.path()));
        });
    }

    #[test]
    fn a_lane_and_its_wire_come_back_from_the_folder() {
        use crate::session::project_files::MemoryFiles;
        let song = demo();
        let dir = scratch("lanes");
        let files = layout(&song, &json!({}), None, &dir, &Home::default()).unwrap().files;
        let memory = files.iter().map(|(k, v)| (k.clone(), Arc::from(v.as_slice()))).collect();
        let back = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).unwrap().project;
        let lead = back.part(28).unwrap();
        assert_eq!(lead.lane_target(31), Some(crate::model::Target::Volume), "the wire of the lane feeds the gain of the head");
        assert_eq!(lead.lanes.iter().map(|lane| lane.name()).collect::<Vec<_>>(), ["Notes", "Volume"], "the lanes in their order");
    }

    #[test]
    fn a_save_and_an_open_keep_the_links_and_the_stack_of_each_instance() {
        use crate::session::project_files::MemoryFiles;
        let song = linked_song();
        let dir = scratch("linked");
        let files = layout(&song, &json!({}), None, &dir, &Home::default()).unwrap().files;
        assert!(files.contains_key(Path::new("linked/notes/melody.midi2")), "{:?}", files.keys());
        let memory = files.iter().map(|(k, v)| (k.clone(), Arc::from(v.as_slice()))).collect();
        let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).unwrap();
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        let back = &read.project;
        back.validate().unwrap();
        let (first, second) = (back.clip(30).unwrap(), back.clip(40).unwrap());
        assert_eq!((back.link_name(first), back.link_name(second)), (Some("melody"), Some("melody")));
        assert_eq!(first.link, second.link, "one definition");
        assert!(first.stack.is_empty());
        assert_eq!(serde_json::to_value(&second.stack).unwrap(), json!([{ "kind": "transpose", "params": { "semitones": 3 } }]));
        let again = layout(back, &json!({}), None, &dir, &Home::default()).unwrap().files;
        assert_eq!(again, files, "the same project gives the same bytes");
    }

    /// A folder of before keeps the notes of a link in `linked/<link>.midi2`:
    /// its clips come back linked, and the next save writes the notes in
    /// `linked/notes/`.
    #[test]
    fn a_link_of_a_folder_of_before_comes_back_linked() {
        use crate::session::project_files::MemoryFiles;
        let dir = scratch("old-link");
        let mut files = layout(&linked_song(), &json!({}), None, &dir, &Home::default()).unwrap().files;
        let notes = files.remove(Path::new("linked/notes/melody.midi2")).unwrap();
        files.insert("linked/melody.midi2".into(), notes);
        let take = Path::new("parts/Lead/lanes/Notes/takes/1/take.json");
        let text = String::from_utf8(files[take].clone()).unwrap().replace("linked/notes/melody.midi2", "linked/melody.midi2");
        files.insert(take.into(), text.into_bytes());
        let memory = files.iter().map(|(k, v)| (k.clone(), Arc::from(v.as_slice()))).collect();
        let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).unwrap();
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        assert_eq!(read.project.link_count(read.project.clip(30).unwrap().link.as_ref().unwrap().of), 2);
        let again = layout(&read.project, &json!({}), None, &dir, &Home::default()).unwrap().files;
        assert!(again.contains_key(Path::new("linked/notes/melody.midi2")));
    }

    #[test]
    fn a_project_comes_back_from_its_folder() {
        let dir = scratch("round");
        let p = project(3, 4);
        let layout = layout(&p, &json!({}), None, &dir, &Home::default()).unwrap();
        commit(&dir, &layout, None, &OwnWrites::default()).unwrap();
        let read = read(&Home::default(), &dir).unwrap();
        assert_eq!(read.project.parts.len(), 3);
        let mut named = read.project.clone();
        named.name_notes(&Project::default());
        assert!(notes_of(&named) == notes_of(&p), "the notes differ");
        // The same project, the same bytes, and nothing written again.
        let again = super::layout(&read.project, &json!({}), None, &dir, &Home::default()).unwrap();
        assert_eq!(again.files, layout.files);
        let done = commit(&dir, &again, None, &OwnWrites::default()).unwrap();
        assert!(done.written.is_empty(), "{:?}", done.written);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A project with a part kind, a group of three levels and a sung note,
    /// written and read in memory.
    fn kinds_round_trip(p: &Project) -> (Project, BTreeMap<PathBuf, Vec<u8>>) {
        use crate::session::project_files::MemoryFiles;
        let dir = scratch("kinds");
        let layout = layout(p, &json!({}), None, &dir, &Home::default()).unwrap();
        let files: BTreeMap<_, _> = layout.files.into_iter().collect();
        let memory = files.iter().map(|(k, v)| (k.clone(), Arc::from(v.as_slice()))).collect();
        let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).unwrap();
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        (read.project, files)
    }

    #[test]
    fn a_part_kind_a_group_tree_and_a_lyric_come_back_from_the_folder() {
        let mut p = project(4, 1);
        let ids: Vec<u64> = p.parts.iter().map(|t| t.id()).collect();
        for (i, part) in p.parts.iter_mut().enumerate().skip(1) {
            Arc::make_mut(part).parent = Some(ids[i - 1]);
        }
        let vocal = Arc::make_mut(&mut p.parts[3]);
        vocal.kind = Some("vocal".parse().unwrap());
        let ClipContent::Midi { notes, .. } = &mut Arc::make_mut(&mut vocal.clips[0]).content else { unreachable!() };
        notes[0].lyric = Some("la".into());
        let (read, files) = kinds_round_trip(&p);
        assert_eq!(canonical(&read), canonical(&p));
        let deepest = &read.parts[3];
        assert_eq!((deepest.kind.as_ref().map(ToString::to_string), deepest.parent), (Some("vocal".into()), Some(ids[2])));
        let text: String = files.values().map(|f| String::from_utf8_lossy(f).into_owned()).collect();
        assert!(text.contains("\"kind\": \"vocal\"") && text.contains("\"parent\""), "the part files name the fields");
    }

    #[test]
    fn an_open_moves_the_old_keys_of_meta_to_their_fields_and_a_save_writes_only_the_fields() {
        let mut old = project(2, 1);
        let group = old.parts[0].id();
        let part = Arc::make_mut(&mut old.parts[1]);
        part.meta.insert("kind".into(), json!("vocal"));
        part.meta.insert("group".into(), json!(group));
        part.meta.insert("color_of_user".into(), json!("kept"));
        let ClipContent::Midi { notes, .. } = &mut Arc::make_mut(&mut part.clips[0]).content else { unreachable!() };
        notes[0].meta.insert("lyric".into(), json!("la"));
        notes[1].meta.insert("lyric".into(), json!(7));
        let (read, _) = kinds_round_trip(&old);
        let part = &read.parts[1];
        assert_eq!(part.kind.as_ref().map(ToString::to_string), Some("vocal".into()));
        assert_eq!(part.parent, Some(group));
        assert_eq!(part.meta.keys().collect::<Vec<_>>(), ["color_of_user"], "an undeclared key stays");
        let ClipContent::Midi { notes, .. } = &part.clips[0].content else { unreachable!() };
        assert_eq!((notes[0].lyric.as_deref(), notes[0].meta.get("lyric")), (Some("la"), None));
        assert_eq!(notes[1].meta.get("lyric"), Some(&json!(7)), "a lyric that is no text stays in meta");
        let (_, files) = kinds_round_trip(&read);
        let text: String = files.values().map(|f| String::from_utf8_lossy(f).into_owned()).collect();
        assert!(!text.contains("\"group\""), "the next save writes no old key");
    }

    #[test]
    fn the_takes_of_a_clip_come_back_from_their_own_clip_files() {
        let mut p = project(1, 1);
        let clip = Arc::make_mut(&mut Arc::make_mut(&mut p.parts[0]).clips[0]);
        clip.new_take("take 1", "take 2");
        let ClipContent::Midi { notes, .. } = &mut clip.content else { unreachable!() };
        let first: Vec<u8> = notes.iter().map(|n| n.pitch).collect();
        notes.assign(notes.iter().map(|n| crate::model::Note { pitch: n.pitch + 12, ..n.clone() }).collect());
        let (read, files) = kinds_round_trip(&p);
        let clip = &read.parts[0].clips[0];
        let takes = clip.takes.as_deref().expect("the clip has its takes");
        assert_eq!((takes.active, takes.list.len()), (1, 2), "take 2 of two plays");
        let ClipContent::Midi { notes, .. } = clip.take_content(0).unwrap() else { unreachable!() };
        assert_eq!(notes.iter().map(|n| n.pitch).collect::<Vec<_>>(), first, "take 1 keeps its notes");
        let names: Vec<String> = files.keys().filter_map(|k| Some(k.file_name()?.to_str()?.to_owned())).collect();
        assert!(names.iter().any(|n| n.ends_with(" take 1.midi2")), "take 1 has a clip file: {names:?}");
    }

    #[test]
    fn a_derived_take_keeps_its_provenance_and_stays_fresh_after_a_save_and_an_open() {
        use crate::model::provenance::{Freshness, Provenance, inputs_hash};
        let mut p = project(2, 1);
        let source = p.parts[0].clips[0].id;
        let made = Provenance {
            producer: "voice.sing".parse().unwrap(),
            version: 2.try_into().unwrap(),
            params: json!({ "style": "soft" }).as_object().unwrap().clone(),
            inputs: vec![source],
            source: inputs_hash(&p, &[source]).unwrap(),
            seed: Some(7),
        };
        let clip = Arc::make_mut(&mut Arc::make_mut(&mut p.parts[1]).clips[0]);
        clip.new_take("sung", "s1");
        Arc::make_mut(clip.takes.as_mut().unwrap()).list[1].provenance = Some(made.clone());
        let (read, _) = kinds_round_trip(&p);
        let takes = read.parts[1].clips[0].takes.as_deref().expect("the clip has its takes");
        assert_eq!(takes.list[1].provenance.as_ref(), Some(&made), "the same record");
        assert_eq!(made.freshness(&read, true), Freshness::Fresh, "the same notes after the open");
    }

    #[test]
    fn an_open_leaves_out_the_recipe_of_an_older_paw_and_says_so() {
        use crate::session::project_files::MemoryFiles;
        let mut p = project(1, 1);
        Arc::make_mut(&mut Arc::make_mut(&mut p.parts[0]).clips[0]).new_take("sung", "s1");
        let dir = scratch("old-recipe");
        let layout = layout(&p, &json!({}), None, &dir, &Home::default()).unwrap();
        let memory = layout
            .files
            .into_iter()
            .map(|(k, v)| {
                if k.extension().is_none_or(|e| e != "json") {
                    return (k, Arc::from(v.as_slice()));
                }
                let text = String::from_utf8_lossy(&v).replace(
                    "\"name\": \"s1\"",
                    "\"name\": \"s1\", \"seed\": 7, \"recipe\": { \"producer\": \"sing\", \"source\": 1, \"stamp\": 2 }",
                );
                (k, Arc::from(text.as_bytes()))
            })
            .collect();
        let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).expect("the project opens");
        let takes = read.project.parts[0].clips[0].takes.as_deref().expect("the takes stay");
        assert!(takes.list[1].provenance.is_none(), "a source take");
        assert_eq!(read.problems.len(), 1, "{:?}", read.problems);
        assert!(read.problems[0].contains("take s1 keeps the recipe of an older paw"), "{}", read.problems[0]);
    }

    #[test]
    fn a_missing_take_file_leaves_out_that_take_and_the_project_opens() {
        use crate::session::project_files::MemoryFiles;
        let mut p = project(1, 1);
        let clip = Arc::make_mut(&mut Arc::make_mut(&mut p.parts[0]).clips[0]);
        clip.new_take("take 1", "take 2");
        let dir = scratch("lost-take");
        let layout = layout(&p, &json!({}), None, &dir, &Home::default()).unwrap();
        let memory = layout
            .files
            .into_iter()
            .filter(|(k, _)| !k.to_string_lossy().ends_with(" take 1.midi2"))
            .map(|(k, v)| (k, Arc::from(v.as_slice())))
            .collect();
        let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).expect("the project opens");
        assert!(read.project.parts[0].clips[0].takes.is_none(), "one take left is a clip with no takes");
        assert_eq!(read.problems.len(), 1, "{:?}", read.problems);
        assert!(read.problems[0].contains("take 1 is left out"), "{}", read.problems[0]);
    }

    #[test]
    fn a_lane_keeps_its_mute_and_its_arm_when_the_project_is_saved_and_opened() {
        use crate::model::arm::{Arm, LaneInput};
        use crate::model::MidiInput;
        use crate::session::project_files::MemoryFiles;
        let mut p = project(1, 1);
        let mut next_id = p.max_id() + 1;
        p.fit_lanes(None, &mut next_id);
        let part = Arc::make_mut(&mut p.parts[0]);
        let lane = Arc::make_mut(part.clip_lanes_mut().next().expect("a lane"));
        lane.mute = true;
        lane.arm = Arm {
            armed: true,
            monitor: true,
            input: Some(LaneInput::Midi(MidiInput { port: Some("Keys".into()), channel: Some(2) })),
        };
        let saved = lane.clone();
        let dir = scratch("lane-arm");
        let layout = layout(&p, &json!({}), None, &dir, &Home::default()).unwrap();
        let memory = layout.files.into_iter().map(|(k, v)| (k, Arc::from(v.as_slice()))).collect();
        let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).expect("the project opens");
        let lane = read.project.parts[0].clip_lanes().next().expect("a lane");
        assert_eq!((lane.mute, &lane.arm), (true, &saved.arm), "the mute and the arm of the lane");
        assert!(read.problems.is_empty(), "{:?}", read.problems);
    }

    #[test]
    fn a_lane_that_holds_an_arm_it_cannot_have_opens_with_the_arm_at_rest_and_a_problem() {
        use crate::model::arm::{Arm, LaneInput};
        use crate::session::project_files::MemoryFiles;
        let mut p = project(1, 1);
        let mut next_id = p.max_id() + 1;
        p.fit_lanes(None, &mut next_id);
        let part = Arc::make_mut(&mut p.parts[0]);
        let name = part.name.clone();
        let lane = Arc::make_mut(part.clip_lanes_mut().next().expect("a lane"));
        lane.arm = Arm { armed: true, input: Some(LaneInput::Audio("1".parse().unwrap())), ..Arm::default() };
        let dir = scratch("bad-arm");
        let layout = layout(&p, &json!({}), None, &dir, &Home::default()).unwrap();
        let memory = layout.files.into_iter().map(|(k, v)| (k, Arc::from(v.as_slice()))).collect();
        let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).expect("the project opens");
        let lane = read.project.parts[0].clip_lanes().next().expect("a lane");
        assert!(lane.arm.is_rest(), "the arm is at rest: {:?}", lane.arm);
        assert_eq!(read.problems, [format!(
            "{name}/{0}: lane {0} records MIDI: give it a port and a channel: its arm is left out",
            lane.name
        )]);
    }

    #[test]
    fn an_open_tells_of_a_lyric_with_no_note_in_a_clip_file() {
        use crate::session::project_files::MemoryFiles;
        let dir = scratch("stray-lyric");
        let layout = layout(&project(1, 1), &json!({}), None, &dir, &Home::default()).unwrap();
        let mut files: BTreeMap<PathBuf, Vec<u8>> = layout.files.into_iter().collect();
        let (path, clip) = files.iter_mut().find(|(p, _)| p.extension().is_some_and(|e| e == "midi2")).unwrap();
        let path = path.clone();
        // A lyric one tick after the last message, where no note starts,
        // then End of Clip again.
        let end = clip.split_off(clip.len() - 16);
        for w in [0x0040_0001u32, 0xD000_0201, 0x6C61_0000, 0, 0] {
            clip.extend_from_slice(&w.to_be_bytes());
        }
        clip.extend(end);
        let memory = files.iter().map(|(k, v)| (k.clone(), Arc::from(v.as_slice()))).collect();
        let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).unwrap();
        assert_eq!(read.problems, [format!("{}: left out 1 lyrics with no note that starts with them", dir.join(path).display())]);
    }

    /// Save the project of the folder `from` into the folder `to`.
    fn save_as(from: &Path, to: &Path) -> Committed {
        let read = read(&Home::default(), from).unwrap();
        let layout = layout(&read.project, &read.transport, None, to, &Home::default()).unwrap();
        commit(to, &layout, None, &OwnWrites::default()).unwrap()
    }

    /// The files of an extension that is not there, and a template of the
    /// project, are saved with the same bytes in another folder and in
    /// their own; one the project no longer has goes to `unused/`.
    #[test]
    fn sections_of_an_absent_extension_are_saved_with_the_same_bytes() {
        let dir = scratch("sections");
        let again = scratch("sections-again");
        let p = project(1, 1);
        commit(&dir, &layout(&p, &json!({}), None, &dir, &Home::default()).unwrap(), None, &OwnWrites::default()).unwrap();
        let files: [(&str, &[u8]); 4] = [
            ("ext/gone/state.bin", &[0, 159, 146, 150, 255, 13, 10]),
            ("ext/gone/deep/notes.txt", b"no newline at the end"),
            ("ext/gone/.hidden", b"x"),
            ("templates/export/mine.json", b"{\"data\": \"stems\"}\n"),
        ];
        for (rel, bytes) in files {
            std::fs::create_dir_all(dir.join(rel).parent().unwrap()).unwrap();
            std::fs::write(dir.join(rel), bytes).unwrap();
        }
        save_as(&dir, &again);
        for (rel, bytes) in files {
            assert_eq!(std::fs::read(again.join(rel)).unwrap(), bytes, "{rel} in the other folder");
        }
        let done = save_as(&dir, &dir);
        assert!(done.written.is_empty() && done.unused.is_empty(), "a save in its own folder writes nothing: {done:?}");
        let mut read = read(&Home::default(), &dir).unwrap();
        read.project.sections.set(RelPath::parse("ext/gone/state.bin").unwrap(), None).unwrap();
        let layout = layout(&read.project, &read.transport, None, &dir, &Home::default()).unwrap();
        let done = commit(&dir, &layout, None, &OwnWrites::default()).unwrap();
        assert_eq!(done.unused, [PathBuf::from("ext/gone/state.bin")]);
        assert_eq!(std::fs::read(dir.join("unused/ext/gone/state.bin")).unwrap(), files[0].1);
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&again);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_a_section_folder_stays_where_it_is_on_a_save() {
        let dir = scratch("section-link");
        let outside = scratch("section-link-target");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("shared.json"), b"{}").unwrap();
        let p = project(1, 1);
        commit(&dir, &layout(&p, &json!({}), None, &dir, &Home::default()).unwrap(), None, &OwnWrites::default()).unwrap();
        std::fs::create_dir_all(dir.join("templates/export")).unwrap();
        let link = dir.join("templates/export/shared.json");
        std::os::unix::fs::symlink(outside.join("shared.json"), &link).unwrap();
        assert!(managed_files(&dir).iter().all(|f| f.as_os_str() != "templates/export/shared.json"));
        let done = save_as(&dir, &dir);
        assert!(done.unused.is_empty(), "{done:?}");
        assert!(link.symlink_metadata().unwrap().is_symlink());
        assert!(!dir.join("unused").exists());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&outside);
    }

    /// The project as canonical text, its notes named as an open names them,
    /// and its clips on lanes as a save puts them.
    fn canonical(project: &Project) -> String {
        let mut named = project.with_lanes_fitted().into_owned();
        named.name_notes(&Project::default());
        serde_json::to_string(&named).unwrap()
    }

    #[test]
    fn a_project_comes_back_from_its_files_in_memory() {
        use crate::session::project_files::MemoryFiles;
        let mut show = Project::default();
        let mut part = Part::new(1);
        part.clips = vec![custom(
            2,
            "verse",
            0.0,
            json!({ "kind": "custom", "type": "lyrics", "data": { "text": { "ext": "lrc", "text": "[00:01.00]one" } } }),
        )]
        .into();
        show.parts.push(Arc::new(part));
        // Nothing is on the disk: every file comes from the map.
        let dir = scratch("memory");
        for p in [demo(), project(3, 4), show, chains(), interleaved()] {
            let layout = layout(&p, &json!({ "tempo": 1 }), Some(&json!({ "tabs": [] })), &dir, &Home::default()).unwrap();
            let files = layout.files.into_iter().map(|(k, v)| (k, Arc::from(v))).collect();
            let read = read_from(&MemoryFiles::new(&dir, files), &Home::default(), &dir).unwrap();
            assert!(read.problems.is_empty(), "{:?}", read.problems);
            assert_eq!(canonical(&read.project), canonical(&p));
            assert_eq!((read.transport, read.screen), (json!({ "tempo": 1 }), Some(json!({ "tabs": [] }))));
        }
        assert!(!dir.exists());
    }

    /// A part whose clips of two kinds take turns: MIDI, lyrics, MIDI.
    fn interleaved() -> Project {
        let midi = |id: u64, start: f64| custom(id, &format!("riff {id}"), start, json!({ "kind": "midi", "notes": [] }));
        let lyrics = json!({ "kind": "custom", "type": "lyrics", "data": { "text": { "ext": "lrc", "text": "[00:01.00]one" } } });
        let mut part = Part::new(1);
        part.name = "Keys".into();
        part.clips = vec![midi(2, 0.0), custom(3, "verse", 4.0, lyrics), midi(4, 8.0)].into();
        let mut p = Project::default();
        p.parts.push(Arc::new(part));
        p
    }

    fn clip_names(p: &Project) -> Vec<String> {
        p.parts[0].clips.iter().map(|c| c.name.clone()).collect()
    }

    /// A folder that paw wrote before parts had lanes: `part.json` lists
    /// the clips, and their files are in `clips/`.
    #[test]
    fn a_folder_with_the_clips_in_part_json_opens_and_comes_back_on_lanes() {
        use crate::session::project_files::MemoryFiles;
        macro_rules! files {
            ($($path:literal),*) => {
                [$(($path, &include_bytes!(concat!("folder/testdata/old-clips/", $path))[..])),*]
            };
        }
        let given = files!("project.toml", "parts/Keys/part.json", "parts/Keys/clips/riff.midi2", "parts/Keys/clips/verse.lyrics.lrc");
        let dir = Path::new("/scratch/old");
        let files = given.iter().map(|(path, bytes)| (PathBuf::from(path), Arc::from(*bytes))).collect();
        let old = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir).unwrap();
        assert!(old.problems.is_empty(), "{:?}", old.problems);
        assert_eq!(clip_names(&old.project), ["riff", "verse", "riff 2"]);
        let saved = layout(&old.project, &old.transport, None, dir, &Home::default()).unwrap();
        let part_json: Value = serde_json::from_slice(&saved.files[Path::new("parts/Keys/part.json")]).unwrap();
        assert_eq!((part_json.get("clips"), &part_json["lanes"]), (None, &json!(["Notes", "lyrics"])));
        assert!(saved.files.contains_key(Path::new("parts/Keys/lanes/Notes/takes/1/riff.midi2")));
        let files = saved.files.into_iter().map(|(k, v)| (k, Arc::from(v))).collect();
        let again = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir).unwrap();
        assert_eq!(canonical(&again.project), canonical(&old.project), "the same clips, notes and order");
    }

    #[test]
    fn a_part_json_that_lists_its_lanes_of_clips_as_clip_lanes_is_refused_with_its_file() {
        let dir = Path::new("/scratch/clip-lanes");
        let mut files = layout(&interleaved(), &json!({}), None, dir, &Home::default()).unwrap().files;
        let part_json = files.get_mut(Path::new("parts/Keys/part.json")).expect("part.json");
        let mut value: Value = serde_json::from_slice(part_json).unwrap();
        let lanes = value.as_object_mut().and_then(|map| map.remove("lanes")).expect("the lanes");
        value["clip_lanes"] = lanes;
        *part_json = serde_json::to_vec(&value).unwrap();
        let files = files.into_iter().map(|(path, bytes)| (path, Arc::from(bytes))).collect();
        let err = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir).map(|_| ()).expect_err("refused");
        assert_eq!(
            format!("{err:#}"),
            "reading the part parts/Keys: /scratch/clip-lanes/parts/Keys/part.json: `clip_lanes` is the list of lanes of an older paw, which this paw does not read: it reads one list, `lanes`"
        );
    }

    #[test]
    fn a_save_refuses_a_clip_that_no_lane_can_hold() {
        let mut p = interleaved();
        let part = Arc::make_mut(&mut p.parts[0]);
        part.clips = vec![part.clips[0].clone()].into();
        let lane: crate::model::ClipLane = serde_json::from_value(json!({
            "id": 5, "name": "Notes", "kind": "midi", "takes": [{ "id": 6, "name": "1" }], "active": 7,
        }))
        .unwrap();
        part.lanes = vec![lane.into()];
        let err = layout(&p, &json!({}), None, &scratch("lost"), &Home::default()).err().expect("refused");
        assert_eq!(err.to_string(), "cannot save clip riff 2 of Keys: no lane of the part has its take 7");
    }

    /// A project with splits of several kinds, a macro and its link, taps
    /// and a linked rack with overrides, in the files that paw wrote before
    /// the chain had typed ids and before `devices.chain`: read and written
    /// again, the project file and the racks keep their bytes, and the
    /// files of `devices.chain` read back give the same files.
    #[test]
    fn the_files_of_a_chain_and_a_linked_rack_keep_their_bytes() {
        use crate::session::project_files::MemoryFiles;
        macro_rules! files {
            ($($path:literal),*) => {
                [$(($path, &include_bytes!(concat!("folder/testdata/chain/", $path))[..])),*]
            };
        }
        let given = files!(
            "project.toml",
            "racks.json",
            "master/devices.json",
            "master/part.json",
            "parts/T1/devices.json",
            "parts/T1/part.json",
            "parts/T2/devices.json",
            "parts/T2/part.json"
        );
        let dir = Path::new("/scratch/song");
        let files = given.iter().map(|(path, bytes)| (PathBuf::from(path), Arc::from(*bytes))).collect();
        let read = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir).unwrap();
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        let layout = layout(&read.project, &read.transport, None, dir, &Home::default()).unwrap();
        for (path, bytes) in &given[..2] {
            let written = layout.files.get(Path::new(path)).map(|b| String::from_utf8_lossy(b));
            assert_eq!(written.as_deref(), Some(&*String::from_utf8_lossy(bytes)), "{path}");
        }
        let names: Vec<String> = layout.files.keys().map(|p| p.display().to_string()).collect();
        let mut want = given.map(|(path, _)| path.replace("devices.json", "devices.chain"));
        want.sort();
        assert_eq!(names, want, "the same files");
        let files = layout.files.iter().map(|(path, bytes)| (path.clone(), Arc::from(&bytes[..]))).collect();
        let back = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir).unwrap();
        assert!(back.problems.is_empty(), "{:?}", back.problems);
        let again = super::layout(&back.project, &back.transport, None, dir, &Home::default()).unwrap();
        assert_eq!(again.files, layout.files, "devices.chain read back gives the same files");
    }

    /// Two parts whose chains hold the instances of a linked rack.
    fn chains() -> Project {
        use crate::model::ids::{NodeId, PartId};
        use crate::model::owner::OwnerRef;
        use crate::session::{Document, Place, WrapOpts};
        let mut doc = Document::default();
        doc.edit(|p| {
            for (part, device) in [(1, 11), (2, 21)] {
                let mut t = Part::new(part);
                t.name = format!("T{part}");
                let value = json!({ "id": device, "kind": "gain", "bypass": false, "params": { "gain": -2.0 } });
                t.devices_mut().unwrap().push(Arc::new(serde_json::from_value(value).unwrap()));
                p.parts.push(Arc::new(t));
            }
            Ok(())
        })
        .unwrap();
        doc.next_id = 100;
        let (one, two) = (OwnerRef::Part(PartId::new(1)), OwnerRef::Part(PartId::new(2)));
        let rack = doc.chain_wrap(one, &[NodeId::new(11)], "chain", WrapOpts::default()).unwrap();
        let def = doc.rack_define(one, rack, "Glue").unwrap();
        doc.rack_place(
            two,
            def,
            &Place {
                before: Some(NodeId::new(21)),
                ..Place::default()
            },
        )
        .unwrap();
        doc.project
    }

    /// A chain file in the home folder that the session gives is named
    /// `~/...` in `part.json`, and comes back as the same absolute path.
    /// With no home folder, the project names it by its absolute path.
    #[test]
    fn a_file_in_the_home_folder_is_named_from_it() {
        use crate::session::project_files::MemoryFiles;
        // Paths only: the files stay in memory and the chain file is not
        // there, so the test reads nothing of the machine.
        let dir = Path::new("/scratch/song");
        let chain = PathBuf::from("/scratch/home/chains/lead/devices.json");
        let mut part = Part::new(1);
        part.name = "part".into();
        part.chain_source = Some(chain.clone());
        let mut project = Project::default();
        project.parts.push(Arc::new(part));
        let check = |home: Home, named: &str| {
            let layout = layout(&project, &json!({}), None, dir, &home).unwrap();
            let entry: Value = serde_json::from_slice(&layout.files[Path::new("parts/part/part.json")]).unwrap();
            assert_eq!(entry["devices_file"], json!(named), "the name with {home:?}");
            let files = layout.files.into_iter().map(|(k, v)| (k, Arc::from(v))).collect();
            let read = read_from(&MemoryFiles::new(dir, files), &home, dir).unwrap();
            assert_eq!(read.project.parts[0].chain_source.as_ref(), Some(&chain), "read back with {home:?}");
        };
        check(Home::new(Some("/scratch/home".into())), "~/chains/lead/devices.json");
        check(Home::default(), "/scratch/home/chains/lead/devices.json");
    }

    /// `cargo test --release -p paw-core folder::tests::timing -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn timing() {
        let dir = scratch("timing");
        let p = project(100, 8);
        let layout = layout(&p, &json!({}), None, &dir, &Home::default()).unwrap();
        commit(&dir, &layout, None, &OwnWrites::default()).unwrap();
        let text = serde_json::to_string_pretty(&p).unwrap();
        let mut folder = Vec::new();
        let mut one = Vec::new();
        for _ in 0..15 {
            let t = std::time::Instant::now();
            let r = read(&Home::default(), &dir).unwrap();
            folder.push(t.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(r.project.parts.len(), 100);
            let t = std::time::Instant::now();
            let q: Project = serde_json::from_str(&text).unwrap();
            one.push(t.elapsed().as_secs_f64() * 1000.0);
            assert_eq!(q.parts.len(), 100);
        }
        folder.sort_by(f64::total_cmp);
        one.sort_by(f64::total_cmp);
        println!(
            "folder read: median {:.2} ms (min {:.2}, max {:.2}); one JSON parse: median {:.2} ms (min {:.2}, max {:.2})",
            folder[7], folder[0], folder[14], one[7], one[0], one[14]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A session on the null backend with the project that it starts with.
    pub(super) fn a_session() -> crate::session::Session {
        use paw_engine::Registry;
        use paw_engine::backend::{BackendChoice, BackendOptions};
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        crate::session::Session::new(&backend, Registry::with_builtins()).unwrap()
    }

    /// The song `chains()` written in a new folder: its parts T1 and T2 link a rack.
    fn song_with_a_rack(name: &str) -> PathBuf {
        let dir = scratch(name);
        let files = layout(&chains(), &json!({}), None, &dir, &Home::default()).unwrap();
        commit(&dir, &files, None, &crate::session::OwnWrites::default()).unwrap();
        dir
    }

    #[test]
    fn a_part_from_outside_keeps_the_chain_on_its_devices_when_only_one_device_id_is_taken() {
        use crate::model::ids::{DeviceId, NodeId};
        let mut node = 50;
        let chain = Chain::serial([DeviceId::new(5), DeviceId::new(8)], &mut || {
            node += 1;
            NodeId::new(node)
        });
        let mut part = json!({ "devices": [{ "id": 5 }, { "id": 8 }], "graph": serde_json::to_value(&chain).unwrap() });
        let mut used = BTreeSet::from([5]);
        renumber(&mut part, &mut used, false);
        let named: Chain = serde_json::from_value(part["graph"].clone()).unwrap();
        let ids = |list: Vec<DeviceId>| list.into_iter().map(DeviceId::get).collect::<Vec<_>>();
        let devices: Vec<u64> = part["devices"].as_array().unwrap().iter().map(|d| d["id"].as_u64().unwrap()).collect();
        assert_eq!(devices[1], 8, "the device whose id is free keeps it");
        assert_ne!(devices[0], 5, "the device whose id is taken gets a new one");
        assert_eq!(ids(named.devices()), devices, "the chain names the devices as the part has them");
    }

    #[test]
    fn a_part_folder_of_a_song_with_a_rack_brings_the_definition_and_the_song_opens_again() {
        let (other, dir) = (song_with_a_rack("rack-other"), scratch("rack-here"));
        let mut session = a_session();
        session
            .doc
            .edit(|p| {
                p.parts.push(Arc::new(Part::new(1)));
                p.parts.push(Arc::new(Part::new(11)));
                Ok(())
            })
            .unwrap();
        let id = session.part_import_folder(&other.join("parts/T2"), None).unwrap();
        let project = &session.doc.project;
        project.validate().expect("a valid project");
        let part = project.part(id).expect("the part, with the id that the import gave");
        let of = part.linked_racks()[0];
        let named = part.chain().map(|c| c.devices());
        assert_eq!(named, Some(part.device_ids()), "the chain names the devices of the part, the rack's one inside it");
        let chain = part.chain().expect("a chain");
        let instance = chain.root.split(chain.root.linked()[0].0).expect("the instance");
        assert_eq!(instance.devices().len(), 1, "the instance keeps its device");
        assert_eq!(project.rack(of).map(|r| r.name.as_str()), Some("Glue"), "the definition came along");
        assert_eq!(project.racks.iter().count(), 1);
        let files = layout(project, &json!({}), None, &dir, &Home::default()).unwrap();
        assert!(!files.files.contains_key(Path::new("racks.json")), "the part folder has the definition");
        commit(&dir, &files, None, &crate::session::OwnWrites::default()).unwrap();
        let back = read(&Home::default(), &dir).unwrap();
        back.project.validate().expect("the song opens again");
        assert_eq!(back.project.racks.iter().count(), 1, "the definition comes from the part folder");
        assert!(back.problems.is_empty(), "{:?}", back.problems);
        for d in [other, dir] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    /// The song `linked_song()` saved in a new folder: its part Lead has
    /// the clips of the link `melody`.
    fn linked_song_folder() -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let files = layout(&linked_song(), &json!({}), None, dir.path(), &Home::default()).unwrap();
        commit(dir.path(), &files, None, &crate::session::OwnWrites::default()).unwrap();
        dir
    }

    /// The name of the link of each clip of the part `id`, by start.
    fn links_of(project: &Project, id: u64) -> Vec<Option<String>> {
        let part = project.part(id).expect("the part");
        let mut clips: Vec<&Clip> = part.clips.iter().map(|c| &**c).collect();
        clips.sort_by(|a, b| a.start.total_cmp(&b.start));
        clips.iter().map(|c| project.link_name(c).map(str::to_owned)).collect()
    }

    #[test]
    fn a_part_folder_with_linked_clips_comes_in_linked_and_a_second_import_joins_the_link() {
        let song = linked_song_folder();
        let mut session = a_session();
        let first = session.part_import_folder(&song.path().join("parts/Lead"), None).unwrap();
        let second = session.part_import_folder(&song.path().join("parts/Lead"), None).unwrap();
        assert!(session.doc.warnings.iter().all(|w| !w.contains("link")), "{:?}", session.doc.warnings);
        let project = &session.doc.project;
        project.validate().expect("a valid project");
        let melody = vec![Some("melody".to_owned()); 2];
        assert_eq!((links_of(project, first), links_of(project, second)), (melody.clone(), melody));
        let of = project.part(first).unwrap().clips[0].link.as_ref().unwrap().of;
        assert_eq!(project.link_count(of), 4, "one definition for the clips of both parts");
        let transposed = project.part(second).unwrap().clips.iter().filter(|c| !c.stack.is_empty()).count();
        assert_eq!(transposed, 1, "the second instance keeps its stack");
    }

    #[test]
    fn a_part_folder_whose_link_has_no_notes_file_comes_in_with_plain_clips_and_says_so() {
        let song = linked_song_folder();
        std::fs::remove_file(song.path().join("linked/notes/melody.midi2")).unwrap();
        let mut session = a_session();
        let id = session.part_import_folder(&song.path().join("parts/Lead"), None).unwrap();
        let project = &session.doc.project;
        project.validate().expect("a valid project");
        assert_eq!(links_of(project, id), [None, None]);
        let left = session.doc.warnings.iter().filter(|w| w.ends_with("leaves the link")).count();
        assert_eq!(left, 2, "{:?}", session.doc.warnings);
    }

    /// A session whose song has Bus (1) and Lead (2), with the part T2 of
    /// `song_with_a_rack(name)` from outside, which takes a new id since
    /// Lead has 2. Gives the session, the other song's folder and T2's id.
    fn a_song_with_t2_from_outside(name: &str) -> (crate::session::Session, PathBuf, u64) {
        let other = song_with_a_rack(name);
        let mut session = a_session();
        let parts = |p: &mut Project| {
            for (id, name) in [(1, "Bus"), (2, "Lead")] {
                let mut t = Part::new(id);
                t.name = name.into();
                p.parts.push(Arc::new(t));
            }
            Ok(())
        };
        session.doc.edit(parts).unwrap();
        let id = session.part_import_folder(&other.join("parts/T2"), None).unwrap();
        session.doc.checkpoint(crate::clock::ScheduleTime::ZERO, 0.0);
        (session, other, id)
    }

    #[test]
    fn routes_to_a_part_from_outside_name_it_after_the_song_grows_and_opens_again() {
        let dir = scratch("stable-here");
        let (mut session, other, t2) = a_song_with_t2_from_outside("stable-other");
        assert_ne!(t2, 2, "T2 takes a new id");
        let route = |p: &mut Project| {
            p.set_sends(2, &[crate::model::Send { target: t2, level: -6.0, pre: false }]);
            Ok(())
        };
        session.doc.edit(route).unwrap();
        session.doc.checkpoint(crate::clock::ScheduleTime::ZERO, 0.0);
        let routed = layout(&session.doc.project, &json!({}), None, &dir, &Home::default()).unwrap();
        commit(&dir, &routed, None, &crate::session::OwnWrites::default()).unwrap();
        let grow = |p: &mut Project| {
            let next = p.max_id() + 1;
            for id in next..next + 3 {
                p.parts.push(Arc::new(Part::new(id)));
            }
            Ok(())
        };
        session.doc.edit(grow).unwrap();
        session.doc.checkpoint(crate::clock::ScheduleTime::ZERO, 0.0);
        let grown = layout(&session.doc.project, &json!({}), None, &dir, &Home::default()).unwrap();
        commit(&dir, &grown, None, &crate::session::OwnWrites::default()).unwrap();

        let back = read(&Home::default(), &dir).unwrap().project;

        back.validate().expect("the song opens again");
        let part = back.part(t2).expect("T2 has its id");
        assert_eq!((part.name.as_str(), part.source.is_some()), ("T2", true));
        assert_eq!(back.sends(2)[0].target, t2, "the send names T2");
        assert_eq!(layout(&back, &json!({}), None, &dir, &Home::default()).unwrap().files, grown.files);
        assert!(session.doc.undo(), "the growth is one step");
        let undone = layout(&session.doc.project, &json!({}), None, &dir, &Home::default()).unwrap();
        assert_eq!(undone.files, routed.files, "and the song is as it was");
        for d in [other, dir] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn a_part_from_outside_keeps_its_id_when_a_device_of_a_chain_file_needs_a_new_one() {
        let dir = scratch("chain-file-here");
        let (mut session, other, t2) = a_song_with_t2_from_outside("chain-file-other");
        let arrange = |p: &mut Project| {
            Arc::make_mut(p.parts.iter_mut().find(|t| t.id() == t2).context("T2")?).set_id(1000);
            let bus = p.part_mut(1).context("Bus")?;
            let gain = json!({ "id": 999, "kind": "gain", "bypass": false, "params": { "gain": -2.0 } });
            bus.devices_mut().unwrap().push(Arc::new(serde_json::from_value(gain)?));
            p.set_sends(2, &[crate::model::Send { target: 1000, level: -6.0, pre: false }]);
            Ok(())
        };
        session.doc.edit(arrange).unwrap();
        let library = scratch("chain-file-library");
        std::fs::create_dir_all(&library).unwrap();
        let chain = library.join("devices.json");
        session.chain_write(1, &chain).unwrap();
        session.part_chain_file(2, &chain, true).unwrap();
        session.doc.checkpoint(crate::clock::ScheduleTime::ZERO, 0.0);
        let files = layout(&session.doc.project, &json!({}), None, &dir, &Home::default()).unwrap();
        commit(&dir, &files, None, &crate::session::OwnWrites::default()).unwrap();

        let read = read(&Home::default(), &dir).unwrap();

        let back = read.project;
        back.validate().expect("the song opens again");
        assert_eq!(back.part(1000).map(|t| (t.name.as_str(), t.source.is_some())), Some(("T2", true)), "T2 keeps its id");
        assert_eq!(back.sends(2)[0].target, 1000, "the send names T2");
        let lead_device = back.part(2).unwrap().devices()[0].id;
        assert!(![999, 1000].contains(&lead_device), "the device of the chain file takes a free id, not {lead_device}");
        assert_eq!(layout(&back, &json!({}), None, &dir, &Home::default()).unwrap().files, files.files);
        for d in [other, dir, library] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn a_part_from_outside_whose_id_the_song_gives_another_part_takes_a_new_one_and_says_so() {
        let dir = scratch("taken-id-here");
        let (session, other, t2) = a_song_with_t2_from_outside("taken-id-other");
        let files = layout(&session.doc.project, &json!({}), None, &dir, &Home::default()).unwrap();
        commit(&dir, &files, None, &crate::session::OwnWrites::default()).unwrap();
        let toml = dir.join(PROJECT_FILE);
        let text = std::fs::read_to_string(&toml).unwrap();
        let changed = text.replace(&format!("id = {t2} }}"), "id = 1 }");
        assert_ne!(changed, text, "the parts list names T2 with its id: {text}");
        std::fs::write(&toml, changed).unwrap();

        let read = read(&Home::default(), &dir).unwrap();

        read.project.validate().expect("the song opens");
        assert_eq!(read.project.part(1).map(|t| t.name.as_str()), Some("Bus"), "Bus keeps its id");
        let t2 = read.project.parts.iter().find(|t| t.name == "T2").expect("T2");
        assert_ne!(t2.id(), 1, "T2 takes a new id");
        assert!(read.problems.iter().any(|p| p.contains("parts/T2") && p.contains("takes a new id")), "{:?}", read.problems);
        for d in [other, dir] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn an_edit_of_a_rack_that_only_a_part_from_outside_links_makes_the_part_the_songs_own() {
        let dir = scratch("rack-edit-here");
        let (mut session, other, t2) = a_song_with_t2_from_outside("rack-edit-other");
        let of = session.doc.project.part(t2).unwrap().linked_racks()[0];
        let rename = |p: &mut Project| {
            let mut def = (**p.rack(of).context("the definition")?).clone();
            def.name = "Glued".into();
            p.racks.replace(def);
            Ok(())
        };
        session.doc.edit(rename).unwrap();
        session.doc.checkpoint(crate::clock::ScheduleTime::ZERO, 0.0);
        let part = session.doc.project.part(t2).unwrap();
        assert_eq!((part.source.as_ref(), part.origin.as_ref()), (None, Some(&other.join("parts/T2"))), "T2 is the song's own");
        let files = layout(&session.doc.project, &json!({}), None, &dir, &Home::default()).unwrap();
        commit(&dir, &files, None, &crate::session::OwnWrites::default()).unwrap();

        let back = read(&Home::default(), &dir).unwrap().project;

        back.validate().expect("the song opens again");
        assert_eq!(back.rack(of).map(|r| r.name.as_str()), Some("Glued"), "the edit is kept");
        assert_eq!(layout(&back, &json!({}), None, &dir, &Home::default()).unwrap().files, files.files);
        assert!(session.doc.undo(), "the edit is one step");
        assert!(session.doc.project.part(t2).unwrap().source.is_some(), "and T2 refers to its folder again");
        for d in [other, dir] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn a_part_folder_of_a_song_without_its_rack_is_refused_and_a_song_that_names_it_plays_a_copy() {
        let (other, dir) = (song_with_a_rack("rack-lost"), scratch("rack-lost-here"));
        let mut session = a_session();
        session.part_import_folder(&other.join("parts/T2"), None).unwrap();
        let files = layout(&session.doc.project, &json!({}), None, &dir, &Home::default()).unwrap();
        commit(&dir, &files, None, &crate::session::OwnWrites::default()).unwrap();
        std::fs::remove_file(other.join("racks.json")).unwrap();
        let mut fresh = a_session();
        let before = fresh.doc.project.parts.len();
        let error = fresh.part_import_folder(&other.join("parts/T2"), None).unwrap_err();
        assert!(
            format!("{error:#}").starts_with("the part T2 links the rack ") && format!("{error:#}").contains("has no racks.json"),
            "{error:#}"
        );
        assert_eq!(fresh.doc.project.parts.len(), before, "nothing was added");
        let back = read(&Home::default(), &dir).unwrap();
        back.project.validate().expect("the song still opens");
        assert!(back.problems.iter().any(|p| p.contains("plays as a copy")), "{:?}", back.problems);
        let part = back.project.parts.iter().find(|t| t.name == "T2").expect("T2");
        assert!(part.linked_racks().is_empty(), "the part keeps its devices and links nothing");
        assert!(!part.devices().is_empty());
        for d in [other, dir] {
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    /// The files of the folder `dir` of the corpus of the render gate, by
    /// path, in memory.
    fn corpus_files(dir: &Path) -> BTreeMap<PathBuf, Arc<[u8]>> {
        fn walk(root: &Path, at: &Path, files: &mut BTreeMap<PathBuf, Arc<[u8]>>) {
            for entry in std::fs::read_dir(at).expect("a folder of the corpus") {
                let path = entry.expect("an entry of the corpus").path();
                if path.is_dir() {
                    walk(root, &path, files);
                } else {
                    let rel = path.strip_prefix(root).expect("a file in the folder").to_path_buf();
                    files.insert(rel, Arc::from(std::fs::read(&path).expect("a file of the corpus")));
                }
            }
        }
        let mut files = BTreeMap::new();
        walk(dir, dir, &mut files);
        files
    }

    fn corpus_dir(song: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/render-gate/folders").join(song).canonicalize().unwrap()
    }

    #[test]
    fn a_folder_is_saved_and_read_back_as_a_folder_with_no_head() {
        let mut project = Project::default();
        let mut drums = Part::new(1);
        drums.name = "Drums".into();
        drums.drop_head();
        let mut kick = Part::new(2);
        kick.name = "Kick".into();
        kick.parent = Some(1);
        project.parts.push(Arc::new(drums));
        project.parts.push(Arc::new(kick));
        let dir = scratch("folder-part");
        let layout = layout(&project, &json!({}), None, &dir, &Home::default()).unwrap();
        let files: BTreeMap<PathBuf, Arc<[u8]>> = layout.files.into_iter().map(|(k, v)| (k, Arc::from(v))).collect();
        let read = read_from(&MemoryFiles::new(&dir, files), &Home::default(), &dir).unwrap();
        assert!(read.problems.is_empty(), "{:?}", read.problems);
        let part = |name: &str| read.project.all_parts().find(|t| t.name == name).unwrap();
        assert!(part("Drums").is_folder(), "Drums has no head after the read");
        assert_eq!(part("Kick").parent, Some(1), "and holds Kick");
        assert_eq!(canonical(&read.project), canonical(&project));
    }

    #[test]
    fn a_folder_in_a_file_opens_without_the_fields_of_a_head_and_the_routes_into_it_and_says_so() {
        let dir = corpus_dir("mix-3-sends");
        let mut files = corpus_files(&dir);
        let path = Path::new("parts").join("Keyboards").join("part.json");
        let mut value: Value = serde_json::from_slice(&files[&path]).unwrap();
        value["meta"] = json!({ "folder": true });
        value["volume"] = json!(-3.0);
        files.insert(path, Arc::from(serde_json::to_vec(&value).unwrap()));
        let read = read_from(&MemoryFiles::new(&dir, files), &Home::default(), &dir).unwrap();
        assert_eq!(
            read.problems,
            [
                "Keyboards is a folder, and a folder has no devices, fader: they are left out",
                "Lead: a send goes to Keyboards, a folder with no strip to take it: it is left out",
                "Keys: its output goes to Keyboards, a folder with no strip to take it: it is left out",
                "Pad: its output goes to Keyboards, a folder with no strip to take it: it is left out",
            ]
        );
        let part = |name: &str| read.project.all_parts().find(|t| t.name == name).unwrap();
        assert!(part("Keyboards").is_folder(), "Keyboards opens as a folder");
        assert!(read.project.validate_mix(&[]).is_ok(), "and every edit of the routing can be made");
    }

    #[test]
    fn a_wire_that_breaks_the_rules_of_the_mix_and_the_strip_fields_of_a_vca_are_left_out_at_load_and_said() {
        let dir = corpus_dir("mix-2-vca");
        let mut files = corpus_files(&dir);
        let mut edit = |part: &str, change: &dyn Fn(&mut Value)| {
            let path = Path::new("parts").join(part).join("part.json");
            let mut value: Value = serde_json::from_slice(&files[&path]).unwrap();
            change(&mut value);
            files.insert(path, Arc::from(serde_json::to_vec(&value).unwrap()));
        };
        edit("Kick", &|v| v["meta"]["vcas"] = json!([99]));
        edit("Bass", &|v| v["meta"]["vcas"] = json!([20]));
        edit("Rhythm", &|v| {
            v["pan"] = json!(0.5);
            v["automation"] = json!("touch");
            v["meta"]["vcas"] = json!([35]);
        });
        edit("Lead", &|v| v["meta"]["vca"] = json!(true));
        edit("Keys", &|v| v["output"] = json!(40));
        let read = read_from(&MemoryFiles::new(&dir, files), &Home::default(), &dir).unwrap();
        assert_eq!(
            read.problems,
            [
                "Lead is a VCA, and a VCA has no pan, devices: they are left out",
                "Rhythm is a VCA, and a VCA has no pan, automation mode: they are left out",
                "Kick is under #99, which is not a VCA: it is left out",
                "Bass is under #20, which is not a VCA: it is left out",
                "Rhythm is a VCA, and a VCA cannot be put under a VCA: #35 is left out",
                "Keys -> Rhythm: Rhythm is a VCA, and a VCA takes no sound: it is left out",
            ]
        );
        let part = |name: &str| read.project.all_parts().find(|t| t.name == name).unwrap();
        assert_eq!(part("Kick").vcas().count(), 0, "the wire from a node that is gone is left out");
        assert_eq!(part("Keys").vcas().collect::<Vec<_>>(), [40], "the other wires stay");
        assert!(read.project.validate_mix(&[]).is_ok(), "and every edit of the routing can be made");
    }
}
