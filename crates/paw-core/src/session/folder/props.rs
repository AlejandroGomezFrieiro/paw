//! Property tests of the project folder: a project saved as a folder in
//! memory and read again.

use std::sync::Arc;

use proptest::collection::vec;
use proptest::prelude::*;
use serde_json::json;

use super::tests::{canonical, files_of};
use super::{Home, read_from};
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

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    /// A project saved as a folder reads back with no problem as the same
    /// project, and a save of what was read gives the same bytes.
    #[test]
    fn a_project_comes_back_from_its_folder_and_saves_the_same_bytes(project in project()) {
        project.validate().expect("the generator makes a valid project");
        let dir = std::path::Path::new("/song");
        let files = files_of(&project, dir);
        let read = read_from(&MemoryFiles::new(dir, files.clone()), &Home::default(), dir).expect("the folder reads");
        prop_assert!(read.problems.is_empty(), "{:?}", read.problems);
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
