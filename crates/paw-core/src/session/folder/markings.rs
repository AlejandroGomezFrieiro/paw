//! Tests of the marks, the regions and the key changes in a project
//! folder: `project.toml` keeps those of the song, and `nest.toml` those
//! of each nest.

use serde_json::json;

use super::*;
use crate::model::nest::tests::{add_nest, song};
use crate::model::{KeyChange, Mark, Markings, NestId, Region};
use crate::session::project_files::MemoryFiles;

/// `p` written as a folder and read back, in memory, with the files.
fn round_trip(p: &Project) -> (Read, BTreeMap<PathBuf, Vec<u8>>) {
    let dir = std::env::temp_dir().join("paw-markings");
    let layout = layout(p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).expect("a layout");
    let memory = layout.files.iter().map(|(k, v)| (k.clone(), Arc::from(v.as_slice()))).collect();
    let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).expect("read back");
    (read, layout.files)
}

fn text(files: &BTreeMap<PathBuf, Vec<u8>>, path: &str) -> String {
    String::from_utf8(files[Path::new(path)].clone()).expect("text")
}

fn letter(text: &str) -> Option<crate::model::marks::Letter> {
    Some(text.to_string().try_into().expect("a letter"))
}

/// A mark with each field, an unknown kind and a table in `meta`.
fn full_mark() -> Mark {
    let mut meta = Map::new();
    meta.insert("video".into(), json!({ "frame": 1320, "take": "B" }));
    Mark {
        name: Some("Hit".into()),
        letter: letter("s"),
        part: Some(1),
        color: Some("#ff8800".into()),
        note: Some("door slam\nsecond line".into()),
        kind: Some("whoosh".into()),
        seconds: Some(22.0),
        meta,
        ..Mark::new(5, 44.0)
    }
}

#[test]
fn the_marks_regions_and_key_changes_of_the_song_and_a_nest_come_back_from_the_folder() {
    let mut p = song(10);
    add_nest(&mut p, 10, "Bridge", Vec::new());
    p.markings = Markings {
        marks: vec![full_mark(), Mark { letter: letter("A"), ..Mark::new(6, 8.0) }],
        regions: vec![Region { id: 1, beat: 0.0, length: 32.0, name: Some("Intro".into()), color: None, key: Some("E minor".into()) }],
        key_changes: vec![KeyChange { beat: 16.0, key: "D minor".into() }],
    };
    let bridge = Markings {
        marks: vec![Mark { letter: letter("s"), ..Mark::new(1, 2.0) }],
        regions: Vec::new(),
        key_changes: vec![KeyChange { beat: 4.0, key: "F major".into() }],
    };
    p.nest_mut(NestId(10)).expect("Bridge").markings = bridge.clone();
    p.validate().expect("a valid project");

    let (read, files) = round_trip(&p);

    assert!(read.problems.is_empty(), "{:?}", read.problems);
    assert_eq!(read.project.markings, p.markings, "the song's lists");
    assert_eq!(read.project.nests[&NestId(10)].markings, bridge, "the nest's lists");
    let head = text(&files, PROJECT_FILE);
    assert!(head.contains("[[marks]]") && head.contains("[[regions]]") && head.contains("[[key_changes]]"), "{head}");
    assert!(head.contains("kind = \"whoosh\""), "an unknown kind stays as it is: {head}");
    assert!(text(&files, "nests/Bridge/nest.toml").contains("[[key_changes]]"));
    assert!(!files.contains_key(Path::new("meta.json")), "the song's meta is empty");
}

#[test]
fn a_folder_with_a_letter_twice_opens_with_the_first_mark_of_each_and_says_which_went() {
    let mut p = song(10);
    add_nest(&mut p, 10, "Bridge", Vec::new());
    p.markings.marks = vec![Mark { letter: letter("a"), ..Mark::new(1, 0.0) }, Mark { letter: letter("a"), ..Mark::new(2, 4.0) }];
    p.markings.marks.push(Mark { letter: letter("B"), ..Mark::new(3, 8.0) });
    p.nest_mut(NestId(10)).expect("Bridge").markings.marks = vec![
        Mark { letter: letter("a"), ..Mark::new(1, 0.0) },
        Mark { letter: letter("B"), ..Mark::new(2, 1.0) },
    ];

    let (read, _) = round_trip(&p);

    assert_eq!(
        read.problems,
        [
            "the letter a was on two marks of the song: the mark 2 lost it",
            "the letter B was on two marks of the subproject Bridge: the mark 2 lost it",
        ]
    );
    let letters = |marks: &[Mark]| marks.iter().map(|m| m.letter.map(String::from)).collect::<Vec<_>>();
    assert_eq!(letters(&read.project.markings.marks), [Some("a".into()), None, Some("B".into())]);
    assert_eq!(letters(&read.project.nests[&NestId(10)].markings.marks), [Some("a".into()), None]);
    read.project.validate().expect("it opens");
}

#[test]
fn the_old_markers_of_a_folder_and_of_its_nest_open_as_typed_lists() {
    let mut p = song(10);
    add_nest(&mut p, 10, "Bridge", Vec::new());
    p.meta.insert("markers".into(), json!([{ "id": 4, "beat": 8.0, "name": "Drop", "color": "red" }, { "id": 5, "beat": 16.0, "name": "key D minor" }]));
    let bridge = p.nest_mut(NestId(10)).expect("Bridge");
    bridge.meta.insert("markers".into(), json!([{ "id": 2, "beat": 0.0, "length": 4.0, "name": "Lift" }]));

    let (read, _) = round_trip(&p);

    let song = &read.project.markings;
    assert_eq!(song.marks.iter().map(|m| (m.id, m.color.as_deref())).collect::<Vec<_>>(), [(4, Some("red"))]);
    assert_eq!(song.key_changes, [KeyChange { beat: 16.0, key: "D minor".into() }]);
    assert_eq!(read.project.nests[&NestId(10)].markings.regions.iter().map(|r| r.id).collect::<Vec<_>>(), [2]);
    assert!(read.project.meta.is_empty());
}
