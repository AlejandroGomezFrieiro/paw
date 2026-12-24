//! Nests (subprojects) in a project folder.
//!
//! ```text
//! song/
//! ├── project.toml            `nests = ["Bridge"]`: the nests the song plays
//! ├── nests/
//! │   └── Bridge/
//! │       ├── nest.toml       id, name, length, tempo, meter, kind, marks, the order of its parts
//! │       ├── meta.json       the data of extensions, if any
//! │       ├── ext/, templates/ its sections, as the song's (`model/sections.rs`)
//! │       ├── master/         its mix part, as a part folder
//! │       └── parts/<name>/  its parts, as part folders
//! └── unused/nests/<name>/    a nest that no clip places, as at save
//! ```
//!
//! A nest that refers to a project folder outside (`:import`) has a
//! `nest.toml` with its id, its name and the folder (`source`), and no
//! other file: the folder is read again when the song opens
//! (`model/nest/adopt.rs`). The nests that came with it are in the folder,
//! so the song does not list them.
//!
//! Nests are flat under `nests/`, also a nest inside a nest: moving a nest
//! clip changes one line. A nest that the song does not play (no clip
//! places it, or only clips of such nests) is written to `unused/nests/`
//! and is not read back. paw never deletes it: a folder there that holds
//! another nest is left as it is, and the nest takes the next free name.

use super::*;
use crate::model::{Nest, NestId};

impl Writer<'_> {
    /// Write every nest: in `nests/` those the song plays, in
    /// `unused/nests/` the others. Returns the folder names in `nests/`, as
    /// `project.toml` lists them. `used` gives the nests that go to `nests/`.
    pub(super) fn nests(&mut self, project: &Project, used: &BTreeSet<NestId>) -> Result<Vec<String>> {
        let references = project.references();
        let came_along: BTreeSet<NestId> = references
            .iter()
            .flat_map(|(top, group)| group.iter().filter(move |n| *n != top))
            .copied()
            .collect();
        let mut names = BTreeSet::new();
        let mut unused_names = BTreeSet::new();
        let mut listed = Vec::new();
        for nest in project.nests.values() {
            if used.contains(&nest.id) && references.contains_key(&nest.id) {
                let name = unique(&mut names, &file_name(&nest.name), "");
                self.reference(nest, &Path::new(NESTS_DIR).join(&name))?;
                listed.push(name);
                continue;
            }
            if used.contains(&nest.id) && came_along.contains(&nest.id) {
                continue;
            }
            let root = if used.contains(&nest.id) {
                let name = unique(&mut names, &file_name(&nest.name), "");
                let root = Path::new(NESTS_DIR).join(&name);
                listed.push(name);
                root
            } else {
                unused_folder(self.unused_nests, nest, &mut unused_names)
            };
            self.nest(project, nest, &root)?;
        }
        Ok(listed)
    }

    /// The folder of a nest that refers to a project folder: a `nest.toml`
    /// with its id, its name and the folder.
    fn reference(&mut self, nest: &Nest, root: &Path) -> Result<()> {
        let source = nest.source.as_deref().context("a subproject that refers to no folder")?;
        let mut head = toml::Table::new();
        head.insert("id".into(), toml::Value::Integer(i64::try_from(nest.id.0)?));
        head.insert("name".into(), toml::Value::String(nest.name.clone()));
        let source = self.home.outside_name(source, self.dir);
        head.insert("source".into(), toml::Value::String(source.to_string_lossy().into_owned()));
        let text = toml::to_string_pretty(&head).context("writing nest.toml")?;
        self.layout.files.insert(root.join(NEST_FILE), text.into_bytes());
        Ok(())
    }

    /// One nest's folder: `nest.toml`, `meta.json`, its sections,
    /// `master/`, `parts/`.
    fn nest(&mut self, project: &Project, nest: &Nest, root: &Path) -> Result<()> {
        let parts = project
            .nest_parts(nest.id)
            .filter(|t| t.id() != nest.master);
        let order = self.parts(parts, root, Vec::new(), None)?;
        let master = project
            .part(nest.master)
            .with_context(|| format!("the master part of the subproject {}", nest.name))?;
        self.part(master, &root.join(MASTER_DIR))?;
        let mut head = serde_json::to_value(nest)?;
        let map = head.as_object_mut().context("a subproject")?;
        map.remove("master");
        map.remove("meta");
        map.remove("sections");
        map.insert("parts".into(), json!(order));
        let head = to_toml(&head).context("a subproject")?;
        let mut text = toml::to_string_pretty(&head).context("writing nest.toml")?;
        if !text.ends_with('\n') {
            text.push('\n');
        }
        self.layout
            .files
            .insert(root.join(NEST_FILE), text.into_bytes());
        if !nest.meta.is_empty() {
            self.layout.files.insert(
                root.join(META_FILE),
                pretty(&Value::Object(nest.meta.clone())),
            );
        }
        for (path, bytes) in nest.sections.iter() {
            self.layout.files.insert(root.join(path.as_str()), bytes.to_vec());
        }
        Ok(())
    }
}

/// The nest folders that are in `unused/nests/` of a project folder: the
/// id that the `nest.toml` of each gives, by the name of the folder, or
/// `None` for one that gives no id.
#[derive(Debug, Default)]
pub(crate) struct UnusedNests(BTreeMap<String, Option<u64>>);

impl UnusedNests {
    /// The nest folders in `unused/nests/` of the folder `dir` on the disk.
    pub(super) fn on_disk(dir: &Path) -> Self {
        let Ok(entries) = std::fs::read_dir(dir.join(UNUSED_DIR).join(NESTS_DIR)) else {
            return Self::default();
        };
        let folders = entries
            .flatten()
            .filter(|entry| entry.path().exists())
            .filter_map(|entry| Some((entry.file_name().into_string().ok()?, id_in(&entry.path()))));
        Self(folders.collect())
    }

    /// Whether a nest with the id `id` can have the folder `name` in
    /// `unused/nests/`: no folder has that name, or the folder holds that nest.
    fn can_take(&self, name: &str, id: u64) -> bool {
        self.0.get(name).is_none_or(|held| *held == Some(id))
    }
}

impl FromIterator<(String, Option<u64>)> for UnusedNests {
    fn from_iter<I: IntoIterator<Item = (String, Option<u64>)>>(folders: I) -> Self {
        Self(folders.into_iter().collect())
    }
}

/// The folder in `unused/nests/` for a nest no clip places: its name, or
/// the next free one (`Bridge-2`) when a folder of that name holds another
/// nest, which stays as it is.
fn unused_folder(unused: &UnusedNests, nest: &Nest, taken: &mut BTreeSet<String>) -> PathBuf {
    let stem = file_name(&nest.name);
    let mut n = 1;
    loop {
        let name = if n == 1 {
            stem.clone()
        } else {
            format!("{stem}-{n}")
        };
        n += 1;
        if !taken.insert(name.to_lowercase()) {
            continue;
        }
        if unused.can_take(&name, nest.id.0) {
            return Path::new(UNUSED_DIR).join(NESTS_DIR).join(name);
        }
    }
}

/// The id that the `nest.toml` of a nest folder gives.
fn id_in(folder: &Path) -> Option<u64> {
    id_of(&std::fs::read_to_string(folder.join(NEST_FILE)).ok()?)
}

/// The id in the text of a `nest.toml`.
fn id_of(text: &str) -> Option<u64> {
    let head: toml::Value = toml::from_str(text).ok()?;
    head.get("id")?.as_integer()?.try_into().ok()
}

/// A nest that refers to a project folder, as its `nest.toml` names it.
pub(super) struct Reference {
    pub id: NestId,
    pub name: String,
    /// The folder, as the file has it: `~/lib/bridge`, or relative to the
    /// song's folder.
    pub source: PathBuf,
}

/// The nests of a project folder as [`read_heads`] reads them.
#[derive(Default)]
pub(super) struct Heads {
    /// Each nest's `nest.toml` and `meta.json`, as the project's JSON has
    /// a nest.
    pub heads: Vec<Value>,
    /// The sections of each nest that has any, which
    /// [`Heads::give_sections`] puts in the project once it is read.
    pub sections: Vec<(NestId, Sections)>,
}

impl Heads {
    /// Give each nest of `project` the sections read for it.
    pub(super) fn give_sections(&mut self, project: &mut Project) {
        for (id, sections) in std::mem::take(&mut self.sections) {
            if let Some(nest) = project.nest_mut(id) {
                nest.sections = sections;
            }
        }
    }
}

/// The folders of the nests of a project folder `dir`: the names in
/// `nests/` that `project.toml` lists, and the folders in `unused/nests/` of
/// the nests that a part of `parts` can play, when it was left out of the
/// save that moved them there ([`Since::nests`]).
pub(super) fn roots(fs: &dyn ProjectFiles, dir: &Path, names: &[String], parts: &[PartListEntry]) -> Vec<PathBuf> {
    names.iter().map(|name| Path::new(NESTS_DIR).join(name)).chain(unused_roots(fs, dir, &moved(parts))).collect()
}

/// The nests that a save moved to `unused/nests/` while a part of `parts` was
/// left out.
fn moved(parts: &[PartListEntry]) -> BTreeSet<u64> {
    let of_part = |entry: &PartListEntry| match entry {
        PartListEntry::Since { since, .. } => since.nests.clone(),
        PartListEntry::Name(_) | PartListEntry::Outside { .. } => BTreeSet::new(),
    };
    parts.iter().flat_map(of_part).collect()
}

/// Take the nests that [`roots`] found for the parts `parts` in
/// `unused/nests/` out of `project`, but for those that it plays: the user
/// deleted the others.
pub(super) fn drop_unplayed(project: &mut Project, parts: &[PartListEntry]) {
    let mut moved = moved(parts);
    if moved.is_empty() {
        return;
    }
    let in_use = project.nests_in_use();
    moved.retain(|id| !in_use.contains(&NestId(*id)));
    project.nests.retain(|id, _| !moved.contains(&id.0));
    project.parts.retain(|part| part.nest.is_none_or(|nest| !moved.contains(&nest.0)));
}

/// The folders in `unused/nests/` that hold the nests `ids`, one for each.
fn unused_roots(fs: &dyn ProjectFiles, dir: &Path, ids: &BTreeSet<u64>) -> Vec<PathBuf> {
    if ids.is_empty() {
        return Vec::new();
    }
    let unused = dir.join(UNUSED_DIR).join(NESTS_DIR);
    let mut found: BTreeMap<u64, PathBuf> = BTreeMap::new();
    for file in fs.files_under(&unused) {
        let root = file.parent().filter(|root| root.parent() == Some(&unused) && file.file_name().is_some_and(|name| name == NEST_FILE));
        let text = root.and_then(|_| String::from_utf8(fs.read(&file).ok()?.into_owned()).ok());
        if let (Some(root), Some(id)) = (root, text.and_then(|text| id_of(&text)).filter(|id| ids.contains(id))) {
            found.entry(id).or_insert_with(|| root.strip_prefix(dir).unwrap_or(root).to_path_buf());
        }
    }
    found.into_values().collect()
}

/// Read the `nest.toml`, `meta.json` and sections of each nest in the
/// folders `roots` of `dir`, and add the entries of its parts, then of its
/// master, to `entries`. A nest that refers to a project folder goes to
/// `references`.
pub(super) fn read_heads(
    fs: &dyn ProjectFiles,
    dir: &Path,
    roots: &[PathBuf],
    entries: &mut Vec<PartEntry>,
    references: &mut Vec<Reference>,
    problems: &mut Vec<String>,
) -> Result<Heads> {
    let mut out = Heads::default();
    for root in roots {
        let path = dir.join(root).join(NEST_FILE);
        let bytes = fs.read(&path).with_context(|| format!("reading {}", path.display()))?;
        let text = std::str::from_utf8(&bytes).with_context(|| format!("reading {}", path.display()))?;
        let head: toml::Value =
            toml::from_str(text).with_context(|| format!("parsing {}", path.display()))?;
        let mut head = from_toml(head);
        let map = head
            .as_object_mut()
            .with_context(|| format!("{} is not a table", path.display()))?;
        let id = map
            .get("id")
            .and_then(Value::as_u64)
            .with_context(|| format!("{} has no id", path.display()))?;
        if let Some(source) = map.get("source").and_then(Value::as_str) {
            let name = map.get("name").and_then(Value::as_str).unwrap_or_default();
            references.push(Reference { id: NestId(id), name: name.to_string(), source: source.into() });
            continue;
        }
        let order: Vec<PartListEntry> = match map.remove("parts") {
            Some(parts) => PartListEntry::list(parts, &path)?,
            None => Vec::new(),
        };
        let meta_file = dir.join(root).join(META_FILE);
        let meta = if fs.exists(&meta_file) {
            read_json(fs, &meta_file)?
        } else {
            json!({})
        };
        map.insert("meta".into(), meta);
        let sections = read_sections(fs, &dir.join(root), problems)?;
        if !sections.is_empty() {
            out.sections.push((NestId(id), sections));
        }
        entries.extend(order.iter().map(|t| PartEntry::of(t, root, Some(id))));
        entries.push(PartEntry {
            folder: root.join(MASTER_DIR),
            outside: false,
            nest: Some(id),
            master: true,
            id: None,
            since: None,
            links: OutsideLinks::default(),
        });
        out.heads.push(head);
    }
    Ok(out)
}

/// The project of the folder `folder` as a subproject that `depth` songs
/// refer to reads it: its sound files by their full path, since they are
/// named from that folder. A folder that refers to subprojects deeper than
/// a nest can be is refused: it refers to itself.
pub(in crate::session) fn read_nested(fs: &dyn ProjectFiles, home: &Home, folder: &Path, depth: usize) -> Result<Read> {
    if depth >= crate::model::MAX_DEPTH {
        bail!("{} refers to subprojects more than {} deep: does it refer to itself?", folder.display(), crate::model::MAX_DEPTH);
    }
    let mut read = read_at(fs, home, folder, &folder.join(PROJECT_FILE), depth + 1, BrokenPart::Refuse)?;
    crate::session::media::map_files(&mut read.project, |file| file.is_relative().then(|| tidy(&folder.join(file))));
    Ok(read)
}

/// Make each nest of `references` the project folder it refers to, read
/// again (`model/nest/adopt.rs`). A folder that cannot be read is told,
/// and its nest plays nothing but keeps the folder, so that the song
/// opens and a save keeps the reference.
pub(super) fn adopt_references(
    fs: &dyn ProjectFiles,
    home: &Home,
    dir: &Path,
    project: &mut Project,
    references: Vec<Reference>,
    problems: &mut Vec<String>,
    depth: usize,
) -> Result<()> {
    for r in references {
        let folder = home.resolve(&r.source, dir);
        let sub = match read_nested(fs, home, &folder, depth) {
            Ok(read) => {
                problems.extend(read.problems.into_iter().map(|p| format!("the subproject {}: {p}", r.name)));
                read.project
            }
            Err(e) => {
                problems.push(format!(
                    "the subproject {} refers to {}, which cannot be read ({e:#}): it plays nothing until it is there",
                    r.name,
                    folder.display()
                ));
                Project::default()
            }
        };
        project.adopt(sub, r.id, &r.name, &folder);
    }
    Ok(())
}

/// Tag each part read for a nest with it, and give each nest the id of
/// the part read from its `master/`.
pub(super) fn tag_parts(nests: &mut [Value], entries: &[PartEntry], parts: &mut [Value]) -> Result<()> {
    for (entry, part) in entries.iter().zip(parts.iter_mut()) {
        let Some(nest) = entry.nest else {
            continue;
        };
        part["nest"] = json!(nest);
        if entry.master {
            let head = nests
                .iter_mut()
                .find(|n| n.get("id").and_then(Value::as_u64) == Some(nest))
                .context("a subproject's master without its subproject")?;
            head["master"] = part.get("id").cloned().unwrap_or(Value::Null);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use paw_test_support::scratch;
    use crate::model::nest::fixtures::{add_amp_with_a_rack, add_nest, nest_clip, song};
    use crate::clock::ScheduleTime;
    use crate::model::{Note, NestId};

    fn save(p: &Project, dir: &Path) -> Layout {
        let files = layout(p, &Value::Null, None, &SaveFolder::on_disk(dir, &Home::default())).expect("a layout");
        commit(dir, &files, CommitScope::default(), &crate::session::OwnWrites::default()).expect("saved");
        files
    }

    /// The song plays nest Bridge (10) on its row; Bridge has Keys, with a
    /// MIDI clip, and Strings, and a meter of its own.
    fn ballad() -> Project {
        let mut p = song(10);
        add_nest(&mut p, 10, "Bridge", Vec::new());
        let notes = vec![Note { start: 0.0, length: 1.0, pitch: 60, velocity: crate::model::Velocity(90), meta: Map::new(), lyric: None, id: 1, attr: None }];
        let mut riff: Clip = serde_json::from_value(json!({
            "id": 30, "name": "riff", "start": 0.0, "length": 4.0, "muted": false,
            "content": { "kind": "midi", "notes": [] },
        }))
        .expect("a clip");
        riff.content = ClipContent::Midi { notes: Notes::from(notes), controls: Vec::new() };
        p.part_mut(12).expect("Keys").clips.push(Arc::new(riff));
        let mut strings = Part::new(31);
        strings.name = "Strings".into();
        strings.nest = Some(NestId(10));
        p.parts.push(Arc::new(strings));
        let bridge = p.nest_mut(NestId(10)).expect("Bridge");
        bridge.meter = serde_json::from_value(json!({ "mode": "own", "changes": [{ "beat": 0.0, "num": 6, "den": 8 }] }))
            .expect("a meter");
        bridge.markings.marks.push(crate::model::Mark { name: Some("Lift".into()), ..crate::model::Mark::new(1, 8.0) });
        p.validate().expect("a valid project");
        p
    }

    #[test]
    fn a_nest_no_clip_places_goes_to_unused_and_is_never_deleted() {
        let dir = scratch("unused");
        let mut p = ballad();
        save(&p, &dir);
        // The song's clip goes: Bridge is not played any more.
        p.part_mut(1).expect("Ballad").clips = Default::default();
        save(&p, &dir);
        assert!(!dir.join("nests/Bridge").exists());
        assert!(dir.join("unused/nests/Bridge/nest.toml").is_file());
        assert!(dir.join("unused/nests/Bridge/parts/Keys/lanes/Notes/takes/1/riff.midi2").is_file());
        assert!(!read(&Home::default(), &dir).expect("read").project.nests.contains_key(&NestId(10)));
        // Another unused nest of the same name keeps the first where it is.
        let mut other = song(40);
        other.part_mut(1).expect("Ballad").clips = Default::default();
        add_nest(&mut other, 40, "Bridge", Vec::new());
        save(&other, &dir);
        assert!(dir.join("unused/nests/Bridge/parts/Keys/lanes/Notes/takes/1/riff.midi2").is_file());
        assert_eq!(id_in(&dir.join("unused/nests/Bridge")), Some(10));
        assert_eq!(id_in(&dir.join("unused/nests/Bridge-2")), Some(40));
    }

    #[test]
    fn a_nest_no_clip_places_takes_the_folder_in_unused_that_no_other_nest_holds() {
        let mut p = song(40);
        p.part_mut(1).expect("Ballad").clips = Default::default();
        add_nest(&mut p, 40, "Bridge", Vec::new());
        let (dir, home) = (Path::new("/a/folder/that/is/not/there"), Home::default());
        let in_unused = |held: Option<u64>| {
            let folder = SaveFolder { dir, home: &home, unused_nests: [("Bridge".to_string(), held)].into_iter().collect(), left_out: Default::default() };
            let files = layout(&p, &Value::Null, None, &folder).expect("a layout").files;
            files.keys().filter(|path| path.ends_with(NEST_FILE)).cloned().collect::<Vec<_>>()
        };
        assert_eq!(in_unused(Some(10)), [PathBuf::from("unused/nests/Bridge-2/nest.toml")], "another nest holds Bridge");
        assert_eq!(in_unused(None), [PathBuf::from("unused/nests/Bridge-2/nest.toml")], "a folder with no nest holds Bridge");
        assert_eq!(in_unused(Some(40)), [PathBuf::from("unused/nests/Bridge/nest.toml")], "the nest holds its own folder");
        let empty = layout(&p, &Value::Null, None, &SaveFolder::new(dir, &home)).expect("a layout").files;
        assert!(empty.contains_key(Path::new("unused/nests/Bridge/nest.toml")), "nothing is in unused");
    }

    #[test]
    fn a_nest_that_only_a_take_of_a_block_places_is_saved_and_played_after_a_step() {
        let dir = scratch("take-nest");
        let mut p = ballad();
        add_nest(&mut p, 40, "Chorus", Vec::new());
        let block = Arc::make_mut(&mut p.part_mut(1).expect("Ballad").clips[0]);
        block.new_take("Bridge", "Chorus");
        block.content = ClipContent::Nest { nest: NestId(40), offset: 0.0, play: crate::model::NestPlay::Master };
        block.select_take(0).expect("Bridge plays");
        p.validate().expect("a valid project");
        save(&p, &dir);
        assert!(dir.join("nests/Chorus/nest.toml").is_file(), "the take keeps Chorus in use");
        let mut read = read(&Home::default(), &dir).expect("read back").project;
        let block = Arc::make_mut(&mut read.part_mut(1).expect("Ballad").clips[0]);
        block.select_take(1).expect("Chorus plays");
        read.validate().expect("the block plays Chorus, which is there");
    }

    #[test]
    fn a_nest_inside_a_nest_is_flat_under_nests() {
        let dir = scratch("flat");
        let mut p = song(10);
        add_nest(&mut p, 10, "Bridge", vec![nest_clip(20, 40, 0.0, json!("master"))]);
        add_nest(&mut p, 40, "Fill", Vec::new());
        save(&p, &dir);
        assert!(dir.join("nests/Fill/nest.toml").is_file());
        let head: toml::Value = toml::from_str(&std::fs::read_to_string(dir.join(PROJECT_FILE)).expect("project.toml"))
            .expect("TOML");
        assert_eq!(head["nests"], toml::Value::Array(vec!["Bridge".into(), "Fill".into()]));
    }

    #[test]
    fn a_nest_from_a_folder_is_saved_as_the_path_and_read_from_the_folder_again() {
        let (lib, dir) = (scratch("lib"), scratch("song"));
        // The folder: a song with a subproject of its own.
        save(&ballad(), &lib);
        let mut p = song(100);
        p.adopt(read(&Home::default(), &lib).expect("the folder").project, NestId(100), "Lib", &lib);
        p.validate().expect("a valid song");
        let first = save(&p, &dir);
        let head = std::fs::read_to_string(dir.join("nests/Lib/nest.toml")).expect("nest.toml");
        assert_eq!(head, format!("id = 100\nname = \"Lib\"\nsource = \"{}\"\n", lib.display()));
        assert_eq!(first.files.keys().filter(|f| f.starts_with("nests")).count(), 1, "no copy of it or of the nest inside");
        let back = read(&Home::default(), &dir).expect("read back").project;
        back.validate().expect("valid when read back");
        assert_eq!(layout(&back, &Value::Null, None, &SaveFolder::on_disk(&dir, &Home::default())).expect("a layout").files, first.files);
        assert_eq!(back.part(113).map(|t| (t.name.as_str(), t.nest)), Some(("Keys", Some(NestId(111)))), "with the folder's ids from its own");
        // The folder changes: the song plays what it has now.
        let mut changed = ballad();
        changed.part_mut(12).expect("Keys").name = "Piano".into();
        save(&changed, &lib);
        let again = read(&Home::default(), &dir).expect("read again").project;
        assert_eq!(again.part(113).map(|t| t.name.as_str()), Some("Piano"));
    }

    #[test]
    fn a_song_whose_lanes_have_the_ids_of_its_subproject_folders_lanes_opens_again() {
        let (lib, dir) = (scratch("same-lib"), scratch("same-song"));
        save(&ballad(), &lib);
        let sub = read(&Home::default(), &lib).expect("the folder").project;
        let keys = sub.part(12).expect("Keys");
        let (lane, take) = (keys.clip_lanes().next().expect("a lane").id, keys.clip_lanes().next().expect("a lane").active);
        let mut p = song(100);
        p.fit_lanes(None, &mut lane.get());
        assert_eq!((p.parts[0].clip_lanes().next().expect("a lane").id, p.parts[0].clip_lanes().next().expect("a lane").active), (lane, take), "the same ids");
        p.adopt(sub, NestId(100), "Lib", &lib);
        p.validate().expect("a valid song");
        save(&p, &dir);
        let back = read(&Home::default(), &dir).expect("the song opens");
        back.project.validate().expect("valid when read back");
        let keys = back.project.part(113).expect("Keys from the folder");
        assert_eq!(keys.clips[0].take, Some(keys.clip_lanes().next().expect("a lane").active));
    }

    #[test]
    fn the_rack_definitions_of_a_folder_are_in_the_folder_and_not_in_the_songs_file() {
        let (lib, dir) = (scratch("rack-lib"), scratch("rack-song"));
        let mut folder = Project::default();
        add_amp_with_a_rack(&mut folder);
        save(&folder, &lib);
        let mut p = song(100);
        add_amp_with_a_rack(&mut p);
        p.adopt(read(&Home::default(), &lib).expect("the folder").project, NestId(100), "Lib", &lib);
        p.validate().expect("a valid song");
        assert_eq!(p.racks.iter().count(), 2, "the song has its own definition and the folder's while it plays");
        let first = save(&p, &dir);
        let kept: Value = serde_json::from_slice(&first.files[Path::new("racks.json")]).expect("racks.json");
        assert_eq!(kept.as_array().map(Vec::len), Some(1), "the song's file keeps its own definition only");
        let back = read(&Home::default(), &dir).expect("read back").project;
        back.validate().expect("valid when read back");
        assert_eq!(back.racks.iter().count(), 2, "the folder's definition comes from the folder once");
        assert_eq!(layout(&back, &Value::Null, None, &SaveFolder::on_disk(&dir, &Home::default())).expect("a layout").files, first.files);
    }

    /// The bytes of a section that are not text, as an extension may keep.
    const STATE: [u8; 6] = [0, 159, 146, 150, 255, 10];

    /// `ballad` with a section of an extension and a template in the song,
    /// and a section of an extension in its nest Bridge.
    fn ballad_with_sections() -> Project {
        let mut p = ballad();
        let section = |text: &str| RelPath::parse(text).expect("a section path");
        p.sections.set(section("ext/score/state.bin"), Some(Arc::from(&STATE[..]))).expect("a section of the song");
        p.sections.set(section("templates/export/mine.json"), Some(Arc::from(&b"{}\n"[..]))).expect("a section of the song");
        let bridge = p.nest_mut(NestId(10)).expect("Bridge");
        bridge.sections.set(section("ext/drums/map.bin"), Some(Arc::from(&STATE[1..]))).expect("a section of Bridge");
        p
    }

    #[test]
    fn a_subproject_folder_made_the_songs_own_keeps_its_sections_through_save_open_and_undo() {
        let (lib, dir) = (scratch("sections-lib"), scratch("sections-song"));
        save(&ballad_with_sections(), &lib);
        let mut session = crate::session::folder::tests::a_session();
        let id = session.nest_import(&lib).expect("imported");
        let place = |p: &mut Project| {
            let mut row = Part::new(p.max_id() + 1);
            row.clips.push(nest_clip(p.max_id() + 2, id.0, 0.0, json!("master")));
            p.parts.push(Arc::new(row));
            Ok(())
        };
        session.doc.edit(place).expect("placed");
        session.doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let root = Path::new("nests").join(file_name(&session.doc.project.nest(id).expect("the subproject").name));
        let referred = save(&session.doc.project, &dir);
        assert!(!referred.files.keys().any(|f| f.starts_with(root.join("ext"))), "a reference writes no copy of the folder's sections");
        session.nest_own(id).expect("owned");
        session.doc.checkpoint(ScheduleTime::ZERO, 0.0);

        let owned = save(&session.doc.project, &dir);

        assert_eq!(std::fs::read(dir.join(&root).join("ext/score/state.bin")).expect("the section"), STATE);
        assert_eq!(std::fs::read(dir.join(&root).join("templates/export/mine.json")).expect("the template"), b"{}\n");
        assert_eq!(std::fs::read(dir.join("nests/Bridge/ext/drums/map.bin")).expect("the inner nest's section"), STATE[1..]);
        let back = read(&Home::default(), &dir).expect("read back").project;
        back.validate().expect("valid when read back");
        let sections_of = |p: &Project, id: NestId| p.nest(id).map(|n| n.sections.clone());
        assert_eq!(sections_of(&back, id), sections_of(&session.doc.project, id), "the song's copy has the folder's sections");
        assert_eq!(layout(&back, &Value::Null, None, &SaveFolder::on_disk(&dir, &Home::default())).expect("a layout").files, owned.files);
        assert!(session.doc.undo(), "the own is one step");
        assert_eq!(session.doc.project.nest(id).and_then(|n| n.source.as_deref()), Some(&*lib), "it refers to the folder again");
        assert_eq!(save(&session.doc.project, &dir).files, referred.files, "and writes only the reference");
        assert_eq!(std::fs::read(lib.join("ext/score/state.bin")).expect("the folder's section"), STATE, "the folder keeps its files");
    }

    #[test]
    fn a_section_of_a_nest_whose_name_paw_cannot_keep_stays_where_it_is() {
        let dir = scratch("sections-odd");
        save(&ballad_with_sections(), &dir);
        let odd = dir.join("nests/Bridge/ext/loose.bin");
        std::fs::write(&odd, b"kept").expect("written");
        let read = read(&Home::default(), &dir).expect("read");
        assert!(read.problems.iter().any(|p| p.contains("ext/loose.bin")), "{:?}", read.problems);
        save(&read.project, &dir);
        assert_eq!(std::fs::read(&odd).expect("still there"), b"kept");
    }

    #[test]
    fn a_song_whose_subproject_folder_is_gone_opens_and_keeps_the_path() {
        let (lib, dir) = (scratch("gone-lib"), scratch("gone-song"));
        save(&ballad(), &lib);
        let mut p = song(100);
        p.adopt(read(&Home::default(), &lib).expect("the folder").project, NestId(100), "Lib", &lib);
        let first = save(&p, &dir);
        std::fs::remove_dir_all(&lib).unwrap();
        let back = read(&Home::default(), &dir).expect("the song opens");
        back.project.validate().expect("valid");
        assert!(back.problems.iter().any(|p| p.contains("it plays nothing until it is there")), "{:?}", back.problems);
        let again = layout(&back.project, &Value::Null, None, &SaveFolder::on_disk(&dir, &Home::default())).expect("a layout");
        assert_eq!(again.files.get(Path::new("nests/Lib/nest.toml")), first.files.get(Path::new("nests/Lib/nest.toml")));
    }
}
