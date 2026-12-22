//! Property tests of the project folder: a project saved as a folder in
//! memory and read again.

use std::collections::{BTreeSet, HashMap};
use std::path::PathBuf;
use std::sync::Arc;

use proptest::collection::vec;
use proptest::prelude::*;
use serde_json::json;

use super::tests::{canonical, files_of};
use super::{BASE64, CommitScope, Home, Layout, OwnWrites, PROJECT_FILE, Plan, SaveFolder, Step, commit, files_to_save, layout, read, read_from};
use base64::Engine as _;
use crate::model::{Clip, ClipContent, NestId, Note, Part, Project};
use crate::session::project_files::MemoryFiles;

/// A clip: its start in beats, its notes, and whether it has a second take
/// with each note an octave up.
type ClipPlan = (u8, Vec<Note>, bool);

/// A part: its name, volume, pan, mute, solo and clips.
type PartPlan = (String, f64, f64, bool, bool, Vec<ClipPlan>);

fn clip_plan() -> impl Strategy<Value = ClipPlan> {
    let note = crate::clipfile::strategies::note_on_ticks().prop_map(|(_, _, note)| note);
    (0u8..32, vec(note, 0..6), any::<bool>())
}

fn part_plan() -> impl Strategy<Value = PartPlan> {
    ("[A-Za-z][A-Za-z0-9 ]{0,7}", -60.0..6.0f64, -1.0..=1.0f64, any::<bool>(), any::<bool>(), vec(clip_plan(), 0..4))
}

/// A clip of `notes` as the session keeps them: by start, each with an id.
fn midi_clip(id: u64, (start, mut notes, second_take): ClipPlan) -> Arc<Clip> {
    notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    notes.iter_mut().zip(1..).for_each(|(note, id)| note.id = id);
    let mut clip: Clip = serde_json::from_value(json!({
        "id": id, "name": format!("clip {id}"), "start": f64::from(start), "length": 8.0, "muted": false,
        "content": { "kind": "midi", "notes": notes },
    }))
    .expect("a MIDI clip");
    if second_take {
        clip.new_take("take 1", "take 2");
        let ClipContent::Midi { notes, .. } = &mut clip.content else { unreachable!("a MIDI clip") };
        notes.assign(notes.iter().map(|n| Note { pitch: n.pitch.saturating_add(12).min(127), ..n.clone() }).collect());
    }
    Arc::new(clip)
}

/// A project of the song's parts and, when `nested` holds parts, a
/// subproject of them that a block on the first part of the song plays,
/// with the tempo of the song or a meter and a mark of its own.
pub(super) fn project() -> impl Strategy<Value = Project> {
    (vec(part_plan(), 1..4), vec(part_plan(), 0..3), prop::option::of((2u8..13, 0u8..32))).prop_map(|(song, nested, meter)| {
        let mut project = Project::default();
        let mut id = 1;
        let mut next = || {
            id += 1;
            id
        };
        let add = |project: &mut Project, (name, volume, pan, mute, solo, clips): PartPlan, nest: Option<NestId>, next: &mut dyn FnMut() -> u64| {
            let mut part = Part::new(next()).with_volume(volume).with_pan(pan).with_mute(mute).with_solo(solo);
            part.name = name;
            part.nest = nest;
            part.clips = clips.into_iter().map(|plan| midi_clip(next(), plan)).collect::<Vec<_>>().into();
            let id = part.id();
            project.parts.push(Arc::new(part));
            id
        };
        let song: Vec<u64> = song.into_iter().map(|plan| add(&mut project, plan, None, &mut next)).collect();
        if !nested.is_empty() {
            let nest = NestId(next());
            for plan in nested {
                add(&mut project, plan, Some(nest), &mut next);
            }
            let master = add(&mut project, ("Master".into(), 0.0, 0.0, false, false, Vec::new()), Some(nest), &mut next);
            let record = json!({ "id": nest.0, "name": "Verse", "length": 8.0, "master": master });
            let mut record: crate::model::Nest = serde_json::from_value(record).expect("a nest");
            if let Some((num, beat)) = meter {
                record.meter = serde_json::from_value(json!({ "mode": "own", "changes": [{ "beat": 0.0, "num": num, "den": 8 }] })).expect("a meter");
                record.markings.marks.push(crate::model::Mark { name: Some("Lift".into()), ..crate::model::Mark::new(1, f64::from(beat)) });
            }
            project.nests.insert(nest, Arc::new(record));
            let block: Clip = serde_json::from_value(json!({ "id": next(), "name": "", "start": 40.0, "length": 8.0,
                "muted": false, "content": { "kind": "nest", "nest": nest.0, "play": "master" } }))
            .expect("a block");
            let first = project.parts.iter_mut().find(|part| part.id() == song[0]).expect("the first part");
            Arc::make_mut(first).clips.push(Arc::new(block));
            project.mark_roots();
        }
        project
    })
}

/// A change of a project: a clip added to some of its parts, maybe a new
/// part of the song after the others, a part of the song removed or
/// renamed, the first clips of two parts linked, and a device with a state
/// on a part.
#[derive(Clone, Debug)]
struct Change {
    added: Vec<Option<ClipPlan>>,
    new_part: Option<PartPlan>,
    removed: Option<prop::sample::Index>,
    renamed: Option<(prop::sample::Index, String)>,
    linked: bool,
    state: Option<(prop::sample::Index, Vec<u8>)>,
}

fn change() -> impl Strategy<Value = Change> {
    let index = any::<prop::sample::Index>;
    (
        vec(prop::option::of(clip_plan()), 8),
        prop::option::of(part_plan()),
        prop::option::of(index()),
        prop::option::of((index(), "[A-Za-z][A-Za-z0-9 ]{0,7}")),
        any::<bool>(),
        prop::option::of((index(), vec(any::<u8>(), 1..16))),
    )
        .prop_map(|(added, new_part, removed, renamed, linked, state)| Change { added, new_part, removed, renamed, linked, state })
}

impl Change {
    /// The project after the change. The first part of the song plays the
    /// subproject, so the change does not remove it.
    fn apply(&self, before: &Project) -> Project {
        let mut after = before.clone();
        for ((part, plan), id) in after.parts.iter_mut().zip(&self.added).zip(1000..) {
            if let Some(plan) = plan.clone() {
                Arc::make_mut(part).clips.push(midi_clip(id, plan));
            }
        }
        if let Some((name, volume, pan, mute, solo, clips)) = self.new_part.clone() {
            let mut part = Part::new(2000).with_volume(volume).with_pan(pan).with_mute(mute).with_solo(solo);
            part.name = name;
            part.clips = clips.into_iter().zip(2001..).map(|(plan, id)| midi_clip(id, plan)).collect::<Vec<_>>().into();
            after.parts.push(Arc::new(part));
        }
        let song: Vec<usize> = (0..after.parts.len()).filter(|at| after.parts[*at].nest.is_none()).collect();
        if let Some((at, name)) = &self.renamed {
            Arc::make_mut(&mut after.parts[song[at.index(song.len())]]).name = name.clone();
        }
        if let Some((at, state)) = &self.state {
            let device = json!({ "id": 3000, "kind": "gain", "bypass": false, "params": {}, "state": BASE64.encode(state) });
            let part = Arc::make_mut(&mut after.parts[song[at.index(song.len())]]);
            part.devices_mut().expect("the devices of a part").push(Arc::new(serde_json::from_value(device).expect("a device")));
        }
        if self.linked {
            let firsts: Vec<(u64, String)> = after.parts.iter().filter_map(|part| part.clips.iter().find(|clip| matches!(clip.content, ClipContent::Midi { .. }))).take(2).map(|clip| (clip.id, "riff".to_owned())).collect();
            after.link_by_names(&firsts);
        }
        if let Some(at) = self.removed.filter(|_| song.len() > 1) {
            let at = song[1 + at.index(song.len() - 1)];
            after.parts.remove(at);
        }
        after
    }
}

/// Each part of `project`, the master and the masters of its nests too,
/// by id, as JSON that compares two reads of one part: a linked clip names
/// its link by the name of the link, as the folder does.
fn parts_by_id(project: &Project) -> std::collections::BTreeMap<u64, serde_json::Value> {
    let mut named = project.with_lanes_fitted().into_owned();
    named.name_notes(&Project::default());
    let as_json = |part: &Arc<Part>| {
        let mut value = serde_json::to_value(&**part).expect("a part as JSON");
        for (clip, entry) in part.clips.iter().zip(value["clips"].as_array_mut().into_iter().flatten()) {
            if let Some(link) = named.link_name(clip) {
                entry["link"] = json!(link);
            }
        }
        value
    };
    named.parts.iter().chain([&named.master]).map(|part| (part.id(), as_json(part))).collect()
}

/// The files of the windows of `parts` (each file of their part folders)
/// and, with `head`, `project.toml`: what `:w` in those windows asks to
/// save.
fn window_files(layout: &Layout, parts: &[u64], head: bool) -> Vec<PathBuf> {
    let folders: Vec<&PathBuf> = parts.iter().filter_map(|id| layout.part_folders.get(id)).collect();
    layout
        .files
        .keys()
        .filter(|rel| folders.iter().any(|folder| rel.starts_with(folder)) || (head && rel.as_os_str() == PROJECT_FILE))
        .cloned()
        .collect()
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    /// A save of the files of some windows writes a closed set: the folder
    /// reads back with each part as before the change or as after it, and
    /// a file of the project names each file that the save wrote.
    #[test]
    fn a_save_of_some_files_leaves_each_part_whole_and_each_file_it_wrote_named(
        before in project(),
        change in change(),
        windows in vec(any::<bool>(), 9),
        head in any::<bool>(),
    ) {
        let before = before.with_lanes_fitted().into_owned();
        let after = change.apply(&before);
        after.validate().expect("the change makes a valid project");
        let scratch = paw_test_support::scratch("save-some");
        let dir = scratch.path();
        let transport = json!({ "tempo": 1 });
        let lay = |project: &Project| layout(project, &transport, None, &SaveFolder::on_disk(dir, &Home::default())).expect("a layout");
        commit(dir, &lay(&before), CommitScope::default(), &OwnWrites::default()).expect("the first save");
        let later = lay(&after);
        let ids: Vec<u64> = after.parts.iter().chain([&after.master]).map(|part| part.id()).collect();
        let parts: Vec<u64> = ids.iter().zip(&windows).filter(|(_, window)| **window).map(|(id, _)| *id).collect();
        let only = files_to_save(dir, &later, &window_files(&later, &parts, head));
        let done = commit(dir, &later, CommitScope { only: Some(&only), known: None, ..CommitScope::default() }, &OwnWrites::default()).expect("the save of some files");
        let read = read(&Home::default(), dir).expect("the folder reads");
        prop_assert!(read.problems.is_empty(), "{:?}", read.problems);
        let (old, new) = (parts_by_id(&before), parts_by_id(&after));
        for (id, part) in parts_by_id(&read.project) {
            prop_assert!(old.get(&id) == Some(&part) || new.get(&id) == Some(&part), "part {id} is neither as before nor as after");
        }
        let named = lay(&read.project);
        for rel in done.written.iter().filter(|rel| rel.components().count() > 1) {
            prop_assert!(named.files.contains_key(rel), "{} is written, but no file of the folder names it", rel.display());
        }
    }

    /// A save cut short after any step, of some files or of all, leaves a
    /// folder that reads with each file that a file names, and each file
    /// that the save put in place named or listed as an orphan. Each file
    /// goes in place before each file of the layout that names it, and no
    /// file leaves its place before each file, the project file last, is in
    /// its place.
    #[test]
    fn a_save_cut_short_after_any_step_leaves_each_named_file_there_and_each_new_file_named_or_listed(
        before in project(),
        change in change(),
        windows in vec(any::<bool>(), 9),
        head in any::<bool>(),
        full in any::<bool>(),
        cut in any::<prop::sample::Index>(),
        outside in any::<Option<prop::sample::Index>>(),
    ) {
        let before = before.with_lanes_fitted().into_owned();
        let after = change.apply(&before);
        after.validate().expect("the change makes a valid project");
        let scratch = paw_test_support::scratch("save-cut");
        let dir = scratch.path();
        let transport = json!({ "tempo": 1 });
        let lay = |project: &Project| layout(project, &transport, None, &SaveFolder::on_disk(dir, &Home::default())).expect("a layout");
        commit(dir, &lay(&before), CommitScope::default(), &OwnWrites::default()).expect("the first save");
        let mut known = read(&Home::default(), dir).expect("the first save reads").known;
        let later = lay(&after);
        let ids: Vec<u64> = after.parts.iter().chain([&after.master]).map(|part| part.id()).collect();
        let parts: Vec<u64> = ids.iter().zip(&windows).filter(|(_, window)| **window).map(|(id, _)| *id).collect();
        let only = (!full).then(|| files_to_save(dir, &later, &window_files(&later, &parts, head)));
        let changed: Vec<&PathBuf> = later.files.iter()
            .filter(|(rel, _)| only.as_ref().is_none_or(|only| only.contains(*rel)))
            .filter(|(rel, bytes)| std::fs::read(dir.join(rel)).is_ok_and(|old| old != **bytes))
            .map(|(rel, _)| rel)
            .collect();
        let edited = outside.filter(|_| !changed.is_empty()).map(|at| changed[at.index(changed.len())].clone());
        let edited = edited.map(|rel| {
            known.remove(&rel);
            let bytes = std::fs::read(dir.join(&rel)).expect("the file of the first save");
            (rel, bytes)
        });
        let plan = Plan::new(dir, &later, CommitScope { only: only.as_ref(), known: Some(&known), ..CommitScope::default() });
        let at: HashMap<&PathBuf, usize> = plan.steps.iter().enumerate().filter_map(|(at, step)| match step {
            Step::Put(rel) => Some((rel, at)),
            _ => None,
        }).collect();
        for (rel, place) in &at {
            for parent in later.parents(rel) {
                prop_assert!(at.get(&parent).is_none_or(|of_parent| of_parent > place), "{} goes in place before {}", parent.display(), rel.display());
            }
        }
        let last_put = at.values().max().copied();
        for (place, step) in plan.steps.iter().enumerate() {
            if let Step::Drop(rel) | Step::Unused(rel) = step {
                prop_assert!(last_put.is_none_or(|last_put| last_put < place), "{} leaves before each file is in its place", rel.display());
            }
        }
        let own = OwnWrites::default();
        plan.write_beside(&own).expect("the files beside their places");
        let mut done = plan.committed();
        let steps = &plan.steps[..cut.index(plan.steps.len() + 1)];
        for step in steps {
            plan.run(step, &own, &mut done).expect("a step");
        }
        if let Some((rel, bytes)) = &edited {
            prop_assert!(dir.join(rel).is_file(), "{} that paw did not read is not at its path", rel.display());
            if steps.contains(&Step::Aside(rel.clone())) {
                prop_assert_eq!(&std::fs::read(dir.join("unused").join(rel)).ok(), &Some(bytes.clone()), "{} is kept in unused/", rel.display());
            }
        }
        let read = read(&Home::default(), dir).expect("the folder reads after the cut");
        prop_assert!(read.problems.is_empty(), "{:?}", read.problems);
        let new: BTreeSet<&PathBuf> = steps.iter().filter_map(|step| match step {
            Step::Put(rel) if !known.contains_key(rel) => Some(rel),
            _ => None,
        }).collect();
        for rel in new {
            prop_assert!(
                read.known.contains_key(rel) || read.orphans.iter().any(|orphan| rel.starts_with(&orphan.path)),
                "{} is in place, but no file names it and the read does not list it", rel.display()
            );
        }
    }

    /// A project saved as a folder reads back with no problem as the same
    /// project, and a save of what was read gives the same bytes.
    #[test]
    fn a_project_comes_back_from_its_folder_and_saves_the_same_bytes(project in project()) {
        project.validate().expect("the generator makes a valid project");
        let dir = std::path::Path::new("/song");
        let files = files_of(&project, dir);
        let read = read_from(&MemoryFiles::new(dir, files.clone()), &Home::default(), dir).expect("the folder reads");
        prop_assert!(read.problems.is_empty(), "{:?}", read.problems);
        prop_assert!(read.orphans.is_empty(), "the read reads each file of the save: {:?}", read.orphans);
        prop_assert_eq!(canonical(&read.project), canonical(&project));
        let text = |files: &super::tests::Files| -> Vec<(String, String)> {
            files.iter().map(|(path, bytes)| (path.display().to_string(), String::from_utf8_lossy(bytes).into_owned())).collect()
        };
        prop_assert_eq!(text(&files_of(&read.project, dir)), text(&files), "the same project gives the same bytes");
    }

    /// Each part of the song has a folder in `parts/`, and a subproject has
    /// `nests/Verse/` with its `nest.toml`, its master in `master/` and
    /// each other part in a folder of `parts/`.
    #[test]
    fn each_part_has_a_folder_in_the_folder_of_its_place(project in project()) {
        let files = files_of(&project, std::path::Path::new("/song"));
        let heads = |under: &str| files.keys().filter(|path| {
            path.strip_prefix(under).is_ok_and(|rest| rest.components().count() == 2 && rest.ends_with("part.json"))
        }).count();
        let in_nest = |nest: bool| project.parts.iter().filter(|part| part.nest.is_some() == nest).count();
        prop_assert_eq!(heads("parts"), in_nest(false), "the parts of the song");
        let nested = in_nest(true);
        prop_assert_eq!(files.contains_key(std::path::Path::new("nests/Verse/nest.toml")), nested > 0);
        prop_assert_eq!(files.contains_key(std::path::Path::new("nests/Verse/master/part.json")), nested > 0);
        prop_assert_eq!(heads("nests/Verse/parts"), nested.saturating_sub(1), "the parts of the subproject");
    }
}
