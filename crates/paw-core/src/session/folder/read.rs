//! The read: a project put together again from the files of its folder,
//! the disk's or those in memory ([`ProjectFiles`]).

use std::borrow::Cow;

use anyhow::{Error, anyhow};

use super::*;

/// A project folder read back.
pub struct Read {
    pub project: Project,
    pub transport: Value,
    pub screen: Option<Value>,
    /// The file each MIDI clip's notes were read from, by clip id.
    pub clip_files: HashMap<u64, PathBuf>,
    /// What could not be read, said once each.
    pub problems: Vec<String>,
    /// The files of the folder that the read read, by their path in it.
    pub known: KnownFiles,
    /// The files in the folders of the parts, the nests and the links that
    /// no file of the project names, so that the read did not read them.
    pub orphans: Vec<Orphan>,
    /// The parts of the song that the read left out, because it could not
    /// read them ([`BrokenPart::LeaveOut`]).
    pub(crate) left_out: LeftOutParts,
}

/// Files in the folders that paw manages that no file of the project
/// names, so that the open did not read them: the files of a save cut
/// short, or of a change from outside paw. `paw.api.project_orphans`
/// lists them.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
pub struct Orphan {
    /// Their place in the project folder: the folder of a part, a lane, a
    /// take or a subproject that holds no file that the open read, or one
    /// file.
    pub path: PathBuf,
    /// The count of files there.
    pub files: usize,
    /// For a lane folder with its `lane.json` in the folder of a part that
    /// the open read, the part: `paw.api.lane_adopt` reads the lane into
    /// it.
    pub part: Option<u64>,
}

/// The bytes of a file that the project names.
///
/// # Errors
///
/// The file cannot be read. One that is not there says what to do.
fn read_there<'a>(fs: &'a dyn ProjectFiles, path: &Path) -> Result<Cow<'a, [u8]>> {
    fs.read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => anyhow!("{} is missing: put the file back, from a backup or from git, and open the project again", path.display()),
        _ => Error::new(e).context(format!("reading {}", path.display())),
    })
}

pub(super) fn read_json(fs: &dyn ProjectFiles, path: &Path) -> Result<Value> {
    let text = read_there(fs, path)?;
    serde_json::from_slice(&text).with_context(|| format!("parsing {}", path.display()))
}

pub(super) fn from_toml(value: toml::Value) -> Value {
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

/// The JSON of a part from its folder, its clips' files still to read:
/// (part, the files its MIDI clips name by the clips' place).
fn read_part(
    fs: &dyn ProjectFiles,
    home: &Home,
    dir: &Path,
    folder: &Path,
    problems: &mut Vec<String>,
) -> Result<(Value, chain_file::Links)> {
    let base = dir.join(folder);
    let mut part = read_json(fs, &base.join(PART_FILE))?;
    if let Some(what) = older::in_part(&part) {
        return Err(older::refused(&base.join(PART_FILE), &what));
    }
    let chain_file::Read { mut fields, role, links, problems: lines } = read_graph(fs, &base, &part)?;
    problems.extend(lines);
    let chain_source = part
        .as_object_mut()
        .and_then(|t| t.remove("devices_file"))
        .and_then(|v| v.as_str().map(|s| home.resolve(Path::new(s), &base)));
    let mut chain = match fields.remove("devices") {
        Some(Value::Array(devices)) => devices,
        _ => Vec::new(),
    };
    match &chain_source {
        Some(file) => {
            chain = read_chain(fs, home, file, problems).unwrap_or_else(|e| {
                problems.push(format!("{e:#}: the part has no devices until it is there"));
                Vec::new()
            });
        }
        None => {
            for device in &mut chain {
                load_device_files(fs, home, &base, device, problems);
            }
        }
    }
    if let Some(map) = part.as_object_mut() {
        map.extend(fields);
        if let Some(role) = role {
            let meta = map.entry("meta").or_insert_with(|| json!({}));
            meta[role] = json!(true);
        }
    }
    let (lanes, mut clips) = read_lanes(fs, &base, &part)?;
    name_lane_wires(&mut part, &lanes, &base, problems);
    let map = part.as_object_mut().context("a part")?;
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
/// the part does not have is left out, with a problem.
fn name_lane_wires(part: &mut Value, lanes: &[Value], base: &Path, problems: &mut Vec<String>) {
    let Some(Value::Array(wires)) = part.get_mut(chain_file::LANE_WIRES) else { return };
    wires.retain_mut(|wire| {
        let name = wire.get("lane").and_then(Value::as_str).unwrap_or_default().to_owned();
        let id = lanes.iter().find(|lane| lane.get("name").and_then(Value::as_str) == Some(&name)).and_then(|lane| lane.get("id").cloned());
        match id {
            Some(id) => {
                wire["lane"] = id;
                true
            }
            None => {
                problems.push(format!("{}: a wire from the lane \"{name}\", which the part does not have: it is left out", base.join(CHAIN_FILE).display()));
                false
            }
        }
    });
}

/// The records of the parts of a folder, the record of its master, and the
/// links of each record read from a `devices.chain`, by its place (the
/// master is after the parts).
type ReadParts = (Vec<Value>, Value, Vec<(usize, chain_file::Links)>);

/// The part graph of the part folder `base` from its `devices.chain`.
/// `part` is its `part.json`: an older paw kept the mix there.
fn read_graph(fs: &dyn ProjectFiles, base: &Path, part: &Value) -> Result<chain_file::Read> {
    let file = base.join(CHAIN_FILE);
    if !fs.exists(&file)
        && let Some(what) = older::mix_in_part(part)
    {
        return Err(older::refused(&base.join(PART_FILE), &what));
    }
    let bytes = read_there(fs, &file)?;
    let text = std::str::from_utf8(&bytes).with_context(|| format!("reading {}", file.display()))?;
    chain_file::read(text, &file)
}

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
        let lane_dir = base.join(LANES_DIR).join(&lane_name);
        let mut lane = read_json(fs, &lane_dir.join(LANE_FILE))?;
        if is_curve_lane(&lane) {
            lanes.push(lane);
            continue;
        }
        let mut takes = Vec::new();
        for take_name in names(&lane, "takes") {
            let take_file = lane_dir.join(TAKES_DIR).join(&take_name).join(TAKE_FILE);
            let mut take = read_json(fs, &take_file)?;
            if let Some(what) = take.get("clips").and_then(Value::as_array).into_iter().flatten().find_map(older::in_clip) {
                return Err(older::refused(&take_file, &what));
            }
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
    let base = crate::session::folder::dir_of(file);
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
pub(super) fn part_root(folder: &Path) -> PathBuf {
    match folder.parent() {
        Some(parts) if parts.file_name().is_some_and(|n| n == PARTS_DIR) => {
            crate::session::folder::dir_of(parts)
        }
        _ => folder.to_path_buf(),
    }
}

/// A part folder outside a project, read as a part that refers to it:
/// with the id `id` that the project gave it (when `None`, its id in the
/// folder, or a new one when the project has that), the other ids the
/// project does not have (`used`), and played into the master with no
/// sends, no group and no VCAs, because the parts of its folder's song
/// that they name are not here. A lane of a send there moves nothing. The
/// project's own links of the part are in its list of parts
/// ([`OutsideLinks`]).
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
        if let Some(Value::Array(wires)) = map.get_mut(chain_file::LANE_WIRES) {
            wires.retain(|wire| !chain_file::is_into_send(wire));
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

/// Take the file a clip's entry names out of it, leaving an empty note
/// list to fill.
pub(super) fn take_clip_file(
    fs: &dyn ProjectFiles,
    home: &Home,
    clip: &mut Value,
    files: &mut Vec<(u64, PathBuf)>,
    dir: &Path,
    problems: &mut Vec<String>,
) -> Result<()> {
    let id = clip.get("id").and_then(Value::as_u64).unwrap_or(0);
    let Some(content) = clip.get_mut("content") else {
        return Ok(());
    };
    if content.get("kind").and_then(Value::as_str) == Some("custom") {
        return take_custom_files(fs, home, content, dir);
    }
    if content.get("kind").and_then(Value::as_str) == Some("audio") {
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
    read_with(fs, home, dir, &dir.join(PROJECT_FILE), BrokenPart::Refuse)
}

/// Read a project folder with `head_path` in place of its `project.toml`
/// (its `.bak`, for one that is damaged). The read knows the files that it
/// read and the files at the top that paw manages (`media.json` is read
/// apart, by `session/media.rs`). It does not know the files of a part
/// that it left out, so that no save moves one of them.
pub(crate) fn read_with(fs: &dyn ProjectFiles, home: &Home, dir: &Path, head_path: &Path, broken: BrokenPart) -> Result<Read> {
    let recorded = Recorded::new(fs);
    let mut read = read_at(&recorded, home, dir, head_path, 0, broken)?;
    let is_left_out = |rel: &Path| read.left_out.list.iter().any(|part| rel.starts_with(&part.folder));
    read.known = recorded.read_in(&tidy(dir));
    read.known.retain(|rel, _| !is_left_out(rel) && !rel.starts_with(UNUSED_DIR));
    for name in top_managed_files().map(PathBuf::from) {
        if !read.known.contains_key(&name) && let Ok(bytes) = fs.read(&dir.join(&name)) {
            read.known.insert(name, Contents::of(&bytes));
        }
    }
    read.orphans = orphans(fs, dir, &read.known);
    read.orphans.retain(|orphan| !is_left_out(&orphan.path));
    Ok(read)
}

/// The files under the folders of the parts, the nests and the links that
/// are not in `known` (the files that a read read), by their place: the
/// highest folder of a part, a lane, a take or a nest that holds no known
/// file, or the file itself.
fn orphans(fs: &dyn ProjectFiles, dir: &Path, known: &KnownFiles) -> Vec<Orphan> {
    let known_dirs: BTreeSet<&Path> = known.keys().flat_map(|rel| rel.ancestors().skip(1)).collect();
    let mut places: BTreeMap<PathBuf, usize> = BTreeMap::new();
    for top in [PARTS_DIR, MASTER_DIR, NESTS_DIR, LINKED_DIR] {
        for file in fs.files_under(&dir.join(top)) {
            let Ok(rel) = file.strip_prefix(dir) else { continue };
            if known.contains_key(rel) || !is_paws(rel) {
                continue;
            }
            *places.entry(orphan_place(rel, &known_dirs)).or_default() += 1;
        }
    }
    places.into_iter().map(|(path, files)| Orphan { part: lane_part(fs, dir, &path, known), path, files }).collect()
}

/// The id of the part whose folder holds the lane folder `path`, when
/// the folder has its `lane.json` and the read read the `part.json` of
/// the part.
fn lane_part(fs: &dyn ProjectFiles, dir: &Path, path: &Path, known: &KnownFiles) -> Option<u64> {
    let lanes = path.parent().filter(|lanes| lanes.file_name().is_some_and(|name| name == LANES_DIR))?;
    let part_file = lanes.parent()?.join(PART_FILE);
    if !known.contains_key(&part_file) || !fs.exists(&dir.join(path).join(LANE_FILE)) {
        return None;
    }
    read_json(fs, &dir.join(part_file)).ok()?.get("id")?.as_u64()
}

/// The place of the file `rel` that no read read: see [`orphans`].
fn orphan_place(rel: &Path, known_dirs: &BTreeSet<&Path>) -> PathBuf {
    let holds_one = |folder: &Path| {
        folder.file_name().is_some_and(|name| name == MASTER_DIR)
            || folder.parent().and_then(Path::file_name).is_some_and(|name| [PARTS_DIR, LANES_DIR, TAKES_DIR, NESTS_DIR].iter().any(|d| name == *d))
    };
    let mut place = rel;
    for folder in rel.ancestors().skip(1).take_while(|folder| !folder.as_os_str().is_empty() && !known_dirs.contains(folder)) {
        if holds_one(folder) {
            place = folder;
        }
    }
    place.to_path_buf()
}

/// [`read_with`] for a project folder that `depth` songs refer to as a
/// subproject (`nests::adopt_references`).
pub(super) fn read_at(fs: &dyn ProjectFiles, home: &Home, dir: &Path, head_path: &Path, depth: usize, broken: BrokenPart) -> Result<Read> {
    let Head { fields: mut head, parts: mut order, nests, loops, transport } = read_head(fs, head_path)?;
    let left_out = match broken {
        BrokenPart::Refuse => Vec::new(),
        BrokenPart::LeaveOut => leave_out(fs, home, dir, &mut order),
    };
    let absent = (!left_out.is_empty()).then(|| kept::absent_of(&left_out));
    let roots = nests::roots(fs, dir, &nests, &order);
    let mut problems = Vec::new();
    let mut files = Vec::new();
    let mut entries: Vec<PartEntry> = order.iter().map(|name| PartEntry::of(name, Path::new(""), None)).collect();
    let mut references = Vec::new();
    let mut nests = nests::read_heads(fs, dir, &roots, &mut entries, &mut references, &mut problems)?;
    let (mut parts, mut master, links) = read_all_parts(fs, home, dir, &entries, &mut files, &mut problems)?;
    let mut records: Vec<&mut Value> = parts.iter_mut().chain(std::iter::once(&mut master)).collect();
    let ends = chain_file::settle(&mut records, links, chain_file::Missing { parts: absent.as_deref(), loops: &loops }, &mut problems);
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
    let meta = match read_json(fs, &dir.join(META_FILE)) {
        Ok(v) => v,
        Err(_) if !fs.exists(&dir.join(META_FILE)) => json!({}),
        Err(e) => return Err(e),
    };
    if let Some(what) = older::in_meta(&meta) {
        return Err(older::refused(&dir.join(META_FILE), &what));
    }
    map.insert("meta".into(), meta);
    if fs.exists(&dir.join(RACKS_FILE)) {
        map.insert("racks".into(), read_json(fs, &dir.join(RACKS_FILE))?);
    }
    let screen = read_json(fs, &dir.join(SCREEN_FILE)).ok();
    let links = take_link_names(&mut head);
    let mut project: Project =
        serde_json::from_value(head).with_context(|| format!("reading {}", dir.display()))?;
    project.sections = read_sections(fs, dir, &mut problems)?;
    nests.give_sections(&mut project);
    nests::drop_unplayed(&mut project, &order);
    let clip_files = fill_clips(fs, &mut project, &files, &mut problems, dir);
    problems.extend(project.link_by_names(&links));
    for part in project.all_parts() {
        part.check_lanes().with_context(|| format!("reading {}", dir.display()))?;
    }
    problems.extend(project.drop_bad_takes());
    problems.extend(project.take_route_problems());
    bring_outside_racks(fs, &mut project, &mut problems);
    nests::adopt_references(fs, home, dir, &mut project, references, &mut problems, depth)?;
    problems.extend(project.take_double_letters());
    let left_out = LeftOutParts::new(fs, dir, &project, left_out, ends, loops);
    Ok(Read {
        project,
        transport,
        screen,
        clip_files,
        problems,
        known: KnownFiles::new(),
        orphans: Vec::new(),
        left_out,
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

pub(super) fn take_links_of_part(part: &mut Value, names: &mut Vec<(u64, String)>) {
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
pub(super) fn read_sections(fs: &dyn ProjectFiles, dir: &Path, problems: &mut Vec<String>) -> Result<Sections> {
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

/// The key of `project.toml` for the links of the files that the project
/// does not have, because they make a loop ([`chain_file::PartLink`]).
pub(super) const LOOPS_KEY: &str = "loops";

/// The head of a project folder (`project.toml`).
struct Head {
    /// The head as JSON without the fields below.
    fields: Value,
    parts: Vec<PartListEntry>,
    nests: Vec<String>,
    loops: Vec<chain_file::PartLink>,
    transport: Value,
}

fn read_head(fs: &dyn ProjectFiles, head_path: &Path) -> Result<Head> {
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
    let parts = map.remove("parts").map(|parts| PartListEntry::list(parts, head_path)).transpose()?.unwrap_or_default();
    let loops = match map.remove(LOOPS_KEY) {
        Some(v) => serde_json::from_value(v).context("project.toml: loops is a list of { part, link } entries, which can be deleted")?,
        None => Vec::new(),
    };
    let nests: Vec<String> = match map.remove("nests") {
        Some(v) => {
            serde_json::from_value(v).context("project.toml: nests is a list of folder names")?
        }
        None => Vec::new(),
    };
    let transport = map.remove("transport").unwrap_or(Value::Null);
    Ok(Head { fields: head, parts, nests, loops, transport })
}

/// The linked rack definitions of the song that has the folder `root`:
/// its `racks.json`, or none when it has no such file.
pub(super) fn read_song_racks(fs: &dyn ProjectFiles, root: &Path) -> Result<crate::model::linked::Defs<crate::model::RackDef>> {
    let file = root.join(RACKS_FILE);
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
pub(super) struct PartEntry {
    /// The folder in the project (`parts/Bass`, `nests/Bridge/master`), or
    /// the path of one outside it as the list names it.
    pub folder: PathBuf,
    pub outside: bool,
    pub nest: Option<u64>,
    /// The nest's master part (`nests/<name>/master`).
    pub master: bool,
    /// The id that the project gives the part of a folder outside it.
    pub id: Option<u64>,
    /// What changed since the files of a part that was left out.
    pub since: Option<Since>,
    /// The links that the list gives for a folder outside the project.
    pub links: OutsideLinks,
}

impl PartEntry {
    /// An entry of a list of parts (`project.toml`'s, a `nest.toml`'s)
    /// whose folders are in `<root>/parts`.
    pub(super) fn of(entry: &PartListEntry, root: &Path, nest: Option<u64>) -> Self {
        let outside = |folder: &str, id, links, since| Self { folder: PathBuf::from(folder), outside: true, nest, master: false, id, since, links };
        let inside = |name: &str, since| Self { folder: root.join(PARTS_DIR).join(name), outside: false, nest, master: false, id: None, since, links: OutsideLinks::default() };
        match entry {
            PartListEntry::Outside { folder, id, links, since } => outside(folder, Some(*id), links.clone(), since.clone()),
            PartListEntry::Name(name) if is_outside_entry(name) => outside(name, None, OutsideLinks::default(), None),
            PartListEntry::Name(name) => inside(name, None),
            PartListEntry::Since { folder, since } => inside(folder, Some(since.clone())),
        }
    }
}

/// Read every part and the master, outside parts included. The clips'
/// files that the parts name are collected in `files`.
///
/// The ids that the project gave its parts from outside are reserved
/// before a part with a chain file or a part from outside takes new ids,
/// so that nothing else takes them. An id that a part of the project has
/// (a file changed by hand) is not given, and `problems` says so. The
/// project's own parts are read first: their ids are the project's.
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
    let mut read_parts: Vec<Option<Value>> = Vec::new();
    let mut used = BTreeSet::new();
    for entry in entries {
        if entry.outside {
            read_parts.push(None);
            continue;
        }
        let (part, mut own) = read_part(fs, home, dir, &entry.folder, problems)
            .with_context(|| format!("reading the part {}", entry.folder.display()))?;
        ids_in(&part, &mut used);
        own.since.clone_from(&entry.since);
        links.push((read_parts.len(), own));
        read_parts.push(Some(part));
    }
    let mut master = if fs.exists(&dir.join(MASTER_DIR).join(PART_FILE)) {
        let (master, own) = read_part(fs, home, dir, Path::new(MASTER_DIR), problems)?;
        links.push((entries.len(), own));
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
        let folder = home.resolve(&entry.folder, dir);
        let mut part = read_outside_part(fs, home, &folder, id, &mut used, problems)?;
        part["parent"] = json!(entry.links.parent);
        let mut own = chain_file::Links::from(entry.links.clone());
        own.since.clone_from(&entry.since);
        links.push((parts.len(), own));
        parts.push(fix(part, files, &part_root(&folder), problems)?);
    }
    let master = fix(master, files, dir, problems)?;
    Ok((parts, master, links))
}

/// Whether the part of `entry` is in a folder outside the project.
pub(super) fn is_outside(entry: &PartEntry) -> bool {
    entry.outside
}

/// Read the part of `entry` alone, as the open reads it.
///
/// # Errors
///
/// What stops the open of a project with the part.
pub(super) fn check_part(fs: &dyn ProjectFiles, home: &Home, dir: &Path, entry: &PartEntry) -> Result<()> {
    let mut problems = Vec::new();
    let (mut parts, mut master, links) = read_all_parts(fs, home, dir, std::slice::from_ref(entry), &mut Vec::new(), &mut problems)?;
    let mut records: Vec<&mut Value> = parts.iter_mut().chain(std::iter::once(&mut master)).collect();
    chain_file::settle(&mut records, links, chain_file::Missing::default(), &mut problems);
    for mut part in parts {
        take_links_of_part(&mut part, &mut Vec::new());
        let part: Part = serde_json::from_value(part).with_context(|| format!("reading the part {}", entry.folder.display()))?;
        part.check_lanes().with_context(|| format!("reading the part {}", entry.folder.display()))?;
    }
    Ok(())
}

/// Give the clips of the project their notes from the clips' files, each
/// file read once however many clips share it, and the clips that name one
/// file (the clips of a link, the halves of a split clip) share its notes.
/// A file outside the folder, or one that is missing, stays the source of
/// its clip. Returns each clip's file.
fn fill_clips(
    fs: &dyn ProjectFiles,
    project: &mut Project,
    files: &[(u64, PathBuf)],
    problems: &mut Vec<String>,
    dir: &Path,
) -> HashMap<u64, PathBuf> {
    let unique: Vec<PathBuf> = files
        .iter()
        .map(|(_, p)| p.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let decoded = read_clips(fs, &unique);
    left_out(&unique, &decoded, problems);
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
pub(super) fn left_out(paths: &[PathBuf], read: &[Result<clipfile::Clip>], problems: &mut Vec<String>) {
    for (path, clip) in paths.iter().zip(read) {
        if let Ok(clip) = clip
            && !clip.skipped.is_empty()
        {
            problems.push(format!("{}: left out {}", path.display(), clip.skipped.join(", ")));
        }
    }
}

/// Read and decode clip files, in parallel.
pub(super) fn read_clips(fs: &dyn ProjectFiles, paths: &[PathBuf]) -> Vec<Result<clipfile::Clip>> {
    let one = |path: &PathBuf| -> Result<clipfile::Clip> {
        let bytes = fs.read(path).with_context(|| format!("reading {}", path.display()))?;
        clipfile::decode(&bytes)
    };
    let threads = super::FILE_THREADS;
    if paths.len() < 64 {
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

/// A lane folder that no `part.json` names, read for the part of its part
/// folder.
pub(crate) struct LaneFolder {
    /// The lanes of the folder: one, with each of its takes.
    pub lanes: Vec<PartLane>,
    /// The clips of its takes, each the project's own (no `source`).
    pub clips: Vec<Arc<Clip>>,
    /// The files that the read read, by their path in the project folder.
    pub read: KnownFiles,
    /// What could not be read, said once each.
    pub problems: Vec<String>,
}

/// The files of a part folder with a `part.json` that names only the lane
/// `lane` and a `devices.chain` with no device in place of its own: the
/// reader of a part folder then reads that lane only.
struct OneLane<'a> {
    fs: &'a dyn ProjectFiles,
    part_file: PathBuf,
    part: Vec<u8>,
    chain_file: PathBuf,
    chain: Vec<u8>,
}

impl ProjectFiles for OneLane<'_> {
    fn read(&self, path: &Path) -> std::io::Result<Cow<'_, [u8]>> {
        if path == self.part_file {
            Ok(Cow::Borrowed(&self.part))
        } else if path == self.chain_file {
            Ok(Cow::Borrowed(&self.chain))
        } else {
            self.fs.read(path)
        }
    }

    fn exists(&self, path: &Path) -> bool {
        path == self.part_file || path == self.chain_file || self.fs.exists(path)
    }

    fn files_under(&self, folder: &Path) -> Vec<PathBuf> {
        self.fs.files_under(folder)
    }
}

/// Read the lane folder `<part_folder>/lanes/<lane>` of the project folder
/// `dir`: its lane, its takes and their clips, each id that `used` has
/// with a new one, now in `used`. Refuses a lane of points, whose wire the
/// `devices.chain` of the part keeps.
pub(crate) fn read_lane_folder(fs: &dyn ProjectFiles, home: &Home, dir: &Path, part_folder: &Path, lane: &str, used: &mut BTreeSet<u64>) -> Result<LaneFolder> {
    let base = dir.join(part_folder);
    let empty = Part::new(0);
    let one = OneLane {
        fs,
        part_file: base.join(PART_FILE),
        part: serde_json::to_vec(&json!({ "id": 0, "name": "", "lanes": [lane] }))?,
        chain_file: base.join(CHAIN_FILE),
        chain: chain_file::write(&empty, &chain_file::Paths::default(), &[], true).into_bytes(),
    };
    let recorded = Recorded::new(&one);
    let OutsidePart { part, problems, .. } = read_part_folder(&recorded, home, &base, used)?;
    if part.lanes.iter().any(|lane| matches!(lane, PartLane::Curve(_))) {
        bail!("{} holds a lane of points: paw reads only a lane of clips into a part", part_folder.join(LANES_DIR).join(lane).display());
    }
    let mut read = recorded.read_in(&tidy(dir));
    read.remove(&part_folder.join(PART_FILE));
    read.remove(&part_folder.join(CHAIN_FILE));
    let clips = part
        .clips
        .iter()
        .map(|clip| {
            let mut clip = (**clip).clone();
            clip.source = None;
            Arc::new(clip)
        })
        .collect();
    Ok(LaneFolder { lanes: part.lanes, clips, read, problems })
}

/// A part folder outside the project, read for an import.
pub(crate) struct OutsidePart {
    /// The part, which refers to the folder, with the notes of its clips.
    pub part: Part,
    /// The clips of the part that are linked: (clip id, name of the link).
    pub links: Vec<(u64, String)>,
    /// The definitions of the linked racks that the chain of the part
    /// names, from the song that the folder is in.
    pub racks: Defs<RackDef>,
    /// What could not be read, said once each.
    pub problems: Vec<String>,
}

/// Read the part folder `folder` outside the project for an import: each
/// id that `used` has gets a new one, now in `used`. A clip whose file
/// cannot be read stays empty and leaves its link.
pub(crate) fn read_part_folder(fs: &dyn ProjectFiles, home: &Home, folder: &Path, used: &mut BTreeSet<u64>) -> Result<OutsidePart> {
    let mut problems = Vec::new();
    let mut value = read_outside_part(fs, home, folder, None, used, &mut problems)?;
    let mut links = Vec::new();
    take_links_of_part(&mut value, &mut links);
    let root = part_root(folder);
    let mut files = Vec::new();
    for key in ["clips", "cues"] {
        if let Some(Value::Array(clips)) = value.get_mut(key) {
            for clip in clips {
                take_clip_file(fs, home, clip, &mut files, &root, &mut problems)?;
            }
        }
    }
    let part: Part = serde_json::from_value(value).with_context(|| format!("reading {}", folder.display()))?;
    let mut part = Arc::new(part);
    problems.extend(part.drop_bad_takes());
    let mut part = Arc::unwrap_or_clone(part);
    let unique: Vec<PathBuf> = files.iter().map(|(_, p)| p.clone()).collect::<BTreeSet<_>>().into_iter().collect();
    let read = read_clips(fs, &unique);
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
        read_song_racks(fs, &part_root(folder))?
    };
    Ok(OutsidePart { part, links, racks, problems })
}

/// The devices of the chain file `file` (a `devices.json` and the files
/// beside it that it names): each id that `used` has gets a new one, now
/// in `used`.
pub(crate) fn read_chain_file(
    fs: &dyn ProjectFiles,
    home: &Home,
    file: &Path,
    used: &mut BTreeSet<u64>,
    problems: &mut Vec<String>,
) -> Result<Vec<Arc<DeviceInst>>> {
    let chain = read_chain(fs, home, file, problems)?;
    let mut value = json!({ "devices": chain });
    renumber(&mut value, used, true);
    serde_json::from_value(value["devices"].take()).with_context(|| format!("reading {}", file.display()))
}
