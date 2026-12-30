//! The layout: a project as the bytes of each file of its folder. It
//! reads no disk: what it needs of the folder is in [`SaveFolder`].

use std::borrow::Cow;

use super::*;
use super::nests::UnusedNests;
use super::left_out::KeptEntry;

/// The folder that a layout is for, as the layout needs it.
pub(crate) struct SaveFolder<'a> {
    pub dir: &'a Path,
    pub home: &'a Home,
    /// The nest folders that are in `unused/nests/` now.
    pub unused_nests: UnusedNests,
    /// The parts that the open left out: `project.toml` keeps their
    /// places, no other part takes a folder of theirs, and the other files
    /// keep what they name in them.
    pub left_out: Cow<'a, LeftOutParts>,
}

impl<'a> SaveFolder<'a> {
    /// The folder `dir` with nothing in its `unused/nests/`.
    pub(crate) fn new(dir: &'a Path, home: &'a Home) -> Self {
        Self { dir, home, unused_nests: UnusedNests::default(), left_out: Cow::default() }
    }

    /// The folder `dir` as it is on the disk now.
    pub(crate) fn on_disk(dir: &'a Path, home: &'a Home) -> Self {
        Self { dir, home, unused_nests: UnusedNests::on_disk(dir), left_out: Cow::default() }
    }

    /// The folder, with the parts that the open of it left out.
    #[must_use]
    pub(crate) fn with_left_out(self, left_out: &'a LeftOutParts) -> Self {
        Self { left_out: Cow::Borrowed(left_out), ..self }
    }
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
    /// The files that name each file that a clip entry names: the
    /// `take.json` of the take, or the `part.json` of a cue. A file of
    /// linked notes and a file that clips of two takes share have more
    /// than one. [`Layout::parents`] gives the parents of the other files
    /// from their paths.
    pub namers: BTreeMap<PathBuf, BTreeSet<PathBuf>>,
}

impl Layout {
    /// The files of the layout that name the file at `rel`: none for
    /// `project.toml` and for a file that no file of the layout names.
    pub(crate) fn parents(&self, rel: &Path) -> Vec<PathBuf> {
        match self.namers.get(rel) {
            Some(namers) => namers.iter().cloned().collect(),
            None => parent_file(rel).into_iter().collect(),
        }
    }

    /// How many files name the file at `rel` in turn, by the longest
    /// chain of parents: 0 for `project.toml`. A file has a larger depth
    /// than each file that names it.
    pub(crate) fn naming_depth(&self, rel: &Path, depths: &mut HashMap<PathBuf, usize>) -> usize {
        if let Some(depth) = depths.get(rel) {
            return *depth;
        }
        let depth = self.parents(rel).iter().map(|parent| self.naming_depth(parent, depths) + 1).max().unwrap_or(0);
        depths.insert(rel.to_path_buf(), depth);
        depth
    }

    fn named_by(&mut self, files: Vec<PathBuf>, namer: &Path) {
        for file in files {
            self.namers.entry(file).or_default().insert(namer.to_path_buf());
        }
    }
}

pub(super) fn pretty(value: &Value) -> Vec<u8> {
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text.into_bytes()
}

/// `value` as TOML, without the nulls TOML has no word for.
pub(super) fn to_toml(value: &Value) -> Option<toml::Value> {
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

/// A clip as `part.json` holds it: everything but its notes, which are in
/// the file it names as its `file`, not as its source.
fn clip_entry(clip: &Clip, file: Option<&Path>) -> Result<Value> {
    let mut bare = clip.clone();
    if let ClipContent::Midi { notes, controls } = &mut bare.content {
        *notes = Notes::new();
        controls.clear();
    }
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

pub(super) struct Writer<'a> {
    pub layout: Layout,
    /// The file that holds each set of clip bytes already written in the
    /// part folder of now: repeats in a part share one. A part shares no
    /// clip file in its folder with another part, so that a write of the
    /// files of one part changes no file of another part.
    written: HashMap<Vec<u8>, PathBuf>,
    /// The files in the folder that the clip entry of now names, for
    /// [`Layout::namers`].
    naming: Vec<PathBuf>,
    pub dir: &'a Path,
    pub home: &'a Home,
    /// The nest folders that are in `unused/nests/` now.
    pub unused_nests: &'a UnusedNests,
    /// How the `devices.chain` of a part names the other parts.
    paths: &'a chain_file::Paths,
    /// The definitions that linked clips name.
    links: &'a Defs<NotesDef>,
}

impl Writer<'_> {
    /// Write `part` in `folder`: its `part.json`, its `devices.chain`, the
    /// state files of its devices, its lanes and its cues. A chain kept in
    /// a file outside the folder is named, not written, and the folder of
    /// the part says which nest it belongs to.
    pub(super) fn part(&mut self, part: &Part, folder: &Path) -> Result<()> {
        self.layout
            .part_folders
            .insert(part.id(), folder.to_path_buf());
        self.written.clear();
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
        let cue_files = folder.join(CUES_DIR);
        for clip in &part.cues {
            cues.push(self.clip(clip, &cue_files, &mut taken)?);
        }
        let naming = std::mem::take(&mut self.naming);
        self.layout.named_by(naming, &folder.join(PART_FILE));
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
        for key in ["source", "chain_source", "nest"] {
            map.remove(key);
        }
        if let Some(parent) = self.paths.parent(part.id()) {
            map.insert("parent".into(), json!(parent));
        }
        if let Some(chain) = &outside_chain {
            map.insert("devices_file".into(), json!(chain));
        }
        self.layout
            .files
            .insert(folder.join(PART_FILE), pretty(&value));
        let text = chain_file::write(part, self.paths, &device_files, outside_chain.is_none());
        self.layout.files.insert(folder.join(CHAIN_FILE), text.into_bytes());
        Ok(())
    }

    /// Write parts in order, each in `<root>/parts/<name>`, and give the
    /// list of their folders' names as `project.toml` and `nest.toml` keep
    /// it: a part folder outside the project is named by its path, the id of
    /// its part and the links of the part ([`chain_file::OutsideLinks`]). The
    /// entries `kept` of the parts left out are in the list, and their folders
    /// are not written.
    pub(super) fn parts<'t>(
        &mut self,
        parts: impl Iterator<Item = &'t Arc<Part>>,
        root: &Path,
        kept: Vec<KeptEntry>,
        mut cache: Option<&mut PartCache>,
    ) -> Result<Vec<PartListEntry>> {
        let mut folders = left_out::names_of(&kept);
        let mut order = Vec::new();
        for part in parts {
            if let Some(source) = &part.source {
                for clip in part.clips.iter().chain(&part.cues) {
                    if let Some(file) = &clip.source {
                        self.layout.clip_files.insert(clip.id, file.clone());
                    }
                }
                let folder = self.home.outside_name(source, self.dir).to_string_lossy().into_owned();
                order.push(PartListEntry::Outside { folder, id: part.id(), links: self.paths.outside_links(part), since: None });
                continue;
            }
            let name = unique(&mut folders, &file_name(&part.name), "");
            let folder = root.join(PARTS_DIR).join(&name);
            match cache.as_deref_mut() {
                Some(cache) => cache.part(self, part, &folder)?,
                None => self.part(part, &folder)?,
            }
            order.push(PartListEntry::Name(name));
        }
        place_in(&mut order, kept);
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
            let path = self.clip_file(files, taken, &stem, &format!(" take {}", i + 1), CLIP_EXT, bytes);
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
                let name = unique(taken, &stem, &format!(".{CLIP_EXT}"));
                let path = files.join(name);
                self.written.insert(bytes.clone(), path.clone());
                self.layout.files.insert(path.clone(), bytes);
                path
            }
        };
        self.layout.clip_files.insert(clip.id, path.clone());
        self.naming.push(path.clone());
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
            let lane_dir = folder.join(LANES_DIR).join(&lane_name);
            let value = match lane {
                PartLane::Clips(lane) => self.clip_lane(part, lane, &lane_dir, &mut written)?,
                PartLane::Curve(lane) => serde_json::to_value(&**lane)?,
            };
            self.layout.files.insert(lane_dir.join(LANE_FILE), pretty(&value));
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
            let take_dir = lane_dir.join(TAKES_DIR).join(&take_name);
            let mut taken = BTreeSet::new();
            let mut clips = Vec::new();
            for clip in part.clips.iter().filter(|c| c.take == Some(take.id)) {
                written.push(clip.id);
                let mut entry = self.clip(clip, &take_dir, &mut taken)?;
                let naming = std::mem::take(&mut self.naming);
                self.layout.named_by(naming, &take_dir.join(TAKE_FILE));
                entry.as_object_mut().map(|e| e.remove("take"));
                clips.push(entry);
            }
            let value = json!({ "id": take.id, "name": take.name, "clips": clips });
            self.layout.files.insert(take_dir.join(TAKE_FILE), pretty(&value));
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
    /// the notes and the controller moves only. A definition that has the
    /// name of a file of a part left out has another file
    /// ([`kept`](super::kept)), and the entry names it by that one.
    fn linked_clip(&mut self, clip: &Clip, def: &NotesDef) -> Result<Value> {
        let name = self.paths.link_file(def);
        let path = Path::new(LINKED_DIR).join(LINKED_NOTES_DIR).join(format!("{name}.{CLIP_EXT}"));
        if !self.layout.files.contains_key(&path) {
            let bytes = clipfile::encode(def.notes.iter(), &def.controls, 0.0)
                .with_context(|| format!("writing the linked clip {}", def.name))?;
            self.layout.files.insert(path.clone(), bytes);
        }
        self.layout.clip_files.insert(clip.id, path.clone());
        self.naming.push(path.clone());
        let mut entry = clip_entry(clip, Some(&path))?;
        entry["link"] = json!(name);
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
            let name = unique(&mut states, &file_name(&format!("{}-{}", i + 1, device.kind)), &format!(".{STATE_EXT}"));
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
        let path = files.join(unique(taken, &stem, EDITS_SUFFIX));
        self.layout.files.insert(path.clone(), pretty(&edits));
        self.naming.push(path.clone());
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
        let mut key = format!("{middle}{ext}\0").into_bytes();
        key.extend_from_slice(&bytes);
        if let Some(path) = self.written.get(&key) {
            self.naming.push(path.clone());
            return path.clone();
        }
        let name = unique(taken, &format!("{stem}{middle}"), &ext);
        let path = files.join(name);
        self.written.insert(key, path.clone());
        self.layout.files.insert(path.clone(), bytes);
        self.naming.push(path.clone());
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
            KindData::Text(KindText { ext, text }) => {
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
            let path = self.clip_file(files, taken, &stem, ".sound", CLIP_EXT, bytes);
            content.insert("sound".into(), json!({ "kind": "midi", "file": path }));
        }
        Ok(value)
    }
}

/// The files of a project in the folder `folder`. Its media paths are
/// already as the folder names them (see `media::for_file`).
pub(crate) fn layout(project: &Project, transport: &Value, screen: Option<&Value>, folder: &SaveFolder<'_>) -> Result<Layout> {
    lay_out(project, transport, screen, folder, None)
}

/// The files of each part laid out alone, kept from one [`layout_cached`]
/// to the next: states of the undo tree share most of their parts. A part
/// laid out alone shares no file with another part, so its files stay
/// true whatever the other parts become.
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
    namers: Vec<(PathBuf, BTreeSet<PathBuf>)>,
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
                let mut alone = Writer {
                    layout: Layout::default(),
                    written: HashMap::new(),
                    naming: Vec::new(),
                    dir: w.dir,
                    home: w.home,
                    unused_nests: w.unused_nests,
                    paths: w.paths,
                    links: w.links,
                };
                alone.part(part, folder)?;
                CachedPart {
                    _part: Arc::clone(part),
                    paths,
                    files: alone.layout.files.into_iter().collect(),
                    namers: alone.layout.namers.into_iter().collect(),
                }
            }
        };
        for (path, bytes) in &entry.files {
            w.layout.files.insert(path.clone(), bytes.clone());
        }
        for (path, namers) in &entry.namers {
            w.layout.namers.entry(path.clone()).or_default().extend(namers.iter().cloned());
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
    folder: &SaveFolder<'_>,
    cache: &mut PartCache,
) -> Result<Layout> {
    cache.before = std::mem::take(&mut cache.now);
    lay_out(project, transport, screen, folder, Some(cache))
}

fn lay_out(
    project: &Project,
    transport: &Value,
    screen: Option<&Value>,
    folder: &SaveFolder<'_>,
    mut cache: Option<&mut PartCache>,
) -> Result<Layout> {
    let cached = cache.is_some();
    let project = &*project.with_lanes_fitted();
    let paths = chain_file::Paths::of(project, &folder.left_out);
    let mut w = Writer {
        layout: Layout::default(),
        written: HashMap::new(),
        naming: Vec::new(),
        dir: folder.dir,
        home: folder.home,
        unused_nests: &folder.unused_nests,
        paths: &paths,
        links: &project.linked_notes,
    };
    let order = w.parts(project.song_parts(), Path::new(""), folder.left_out.entries(project), cache.as_deref_mut())?;
    match cache {
        Some(cache) => cache.part(&mut w, &project.master, Path::new(MASTER_DIR))?,
        None => w.part(&project.master, Path::new(MASTER_DIR))?,
    }
    let nests = w.nests(project, &folder.left_out.nests(project))?;
    let mut bare = project.clone();
    bare.master = Arc::new(Part::new(0));
    bare.parts = Vec::new();
    bare.nests = BTreeMap::new();
    bare.meta = Map::new();
    bare.racks = Default::default();
    bare.linked_notes = Default::default();
    let clips = || project.all_parts().flat_map(|part| part.clips.iter().chain(&part.cues));
    bare.meta_times = project.meta_times.only(|key| clips().any(|clip| clip.meta.contains_key(key)));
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
    let loops = folder.left_out.loops(paths.kept());
    if !loops.is_empty() {
        map.insert(super::read::LOOPS_KEY.into(), json!(loops));
    }
    map.insert("transport".into(), transport.clone());
    let head = to_toml(&head).context("a project")?;
    let mut text = toml::to_string_pretty(&head).context("writing project.toml")?;
    if !text.ends_with('\n') {
        text.push('\n');
    }
    w.layout.files.insert(PROJECT_FILE.into(), text.into_bytes());
    if !project.meta.is_empty() {
        w.layout.files.insert(
            META_FILE.into(),
            pretty(&Value::Object(project.meta.clone())),
        );
    }
    let racks = project.racks_of_the_song();
    if !racks.is_empty() {
        w.layout.files.insert(RACKS_FILE.into(), pretty(&serde_json::to_value(&racks)?));
    }
    if let Some(screen) = screen {
        w.layout.files.insert(SCREEN_FILE.into(), pretty(screen));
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

/// The files of a chain file of `part` outside the project: the files
/// beside the chain file that its devices name (each name and its bytes),
/// and the bytes of the chain file (a `devices.json`).
pub(crate) fn chain_file_bytes(part: &Part) -> Result<(StateFiles, Vec<u8>)> {
    let (names, beside) = chain_files(part)?;
    let devices = part.devices().iter().zip(names).map(|(d, names)| device_json(d, names)).collect::<Result<Vec<_>>>()?;
    Ok((beside, pretty(&Value::Array(devices))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_layout_needs_no_disk_and_gives_the_bytes_of_each_file() {
        let mut project = Project::default();
        let mut keys = Part::new(1);
        keys.name = "Keys".into();
        project.parts.push(Arc::new(keys));
        let home = Home::default();
        let folder = SaveFolder::new(Path::new("/a/folder/that/is/not/there"), &home);
        let layout = layout(&project, &json!({ "tempo": 1 }), None, &folder).expect("a layout");
        let paths: Vec<&str> = layout.files.keys().filter_map(|path| path.to_str()).collect();
        assert_eq!(paths, ["master/devices.chain", "master/part.json", "parts/Keys/devices.chain", "parts/Keys/part.json", "project.toml"]);
        let head = String::from_utf8_lossy(&layout.files[Path::new(PROJECT_FILE)]).into_owned();
        assert_eq!(head, "name = \"untitled\"\nparts = [\"Keys\"]\nsig_den = 4\nsig_num = 4\ntempo = 120.0\nversion = 2\n\n[transport]\ntempo = 1\n");
        let part = String::from_utf8_lossy(&layout.files[Path::new("parts/Keys/part.json")]).into_owned();
        assert_eq!(part, "{\n  \"color\": null,\n  \"id\": 1,\n  \"meta\": {},\n  \"name\": \"Keys\"\n}\n", "the mix of the part is in its devices.chain");
    }
}
