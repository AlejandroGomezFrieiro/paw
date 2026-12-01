use super::*;
use crate::session::project_files::MemoryFiles;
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
        let files = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files;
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
    let first = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let again = super::layout(&read.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let layout = layout(&song, &transport, Some(&screen), &SaveFolder::on_disk(dir.path(), &Home::default())).unwrap();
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
    let files = layout(&song, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files;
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
    let files = layout(&song, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files;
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
    let again = layout(back, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files;
    assert_eq!(again, files, "the same project gives the same bytes");
}

/// A folder of before keeps the notes of a link in `linked/<link>.midi2`:
/// its clips come back linked, and the next save writes the notes in
/// `linked/notes/`.
#[test]
fn a_link_of_a_folder_of_before_comes_back_linked() {
    use crate::session::project_files::MemoryFiles;
    let dir = scratch("old-link");
    let mut files = layout(&linked_song(), &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files;
    let notes = files.remove(Path::new("linked/notes/melody.midi2")).unwrap();
    files.insert("linked/melody.midi2".into(), notes);
    let take = Path::new("parts/Lead/lanes/Notes/takes/1/take.json");
    let text = String::from_utf8(files[take].clone()).unwrap().replace("linked/notes/melody.midi2", "linked/melody.midi2");
    files.insert(take.into(), text.into_bytes());
    let memory = files.iter().map(|(k, v)| (k.clone(), Arc::from(v.as_slice()))).collect();
    let read = read_from(&MemoryFiles::new(&dir, memory), &Home::default(), &dir).unwrap();
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    assert_eq!(read.project.link_count(read.project.clip(30).unwrap().link.as_ref().unwrap().of), 2);
    let again = layout(&read.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files;
    assert!(again.contains_key(Path::new("linked/notes/melody.midi2")));
}

#[test]
fn a_project_comes_back_from_its_folder() {
    let dir = scratch("round");
    let p = project(3, 4);
    let layout = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    commit(&dir, &layout, None, &OwnWrites::default()).unwrap();
    let read = read(&Home::default(), &dir).unwrap();
    assert_eq!(read.project.parts.len(), 3);
    let mut named = read.project.clone();
    named.name_notes(&Project::default());
    assert!(notes_of(&named) == notes_of(&p), "the notes differ");
    // The same project, the same bytes, and nothing written again.
    let again = super::layout(&read.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let layout = layout(p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let layout = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let layout = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let layout = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let layout = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let layout = layout(&project(1, 1), &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let layout = layout(&read.project, &read.transport, None, &SaveFolder::on_disk(to, &Home::default())).unwrap();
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
    commit(&dir, &layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap(), None, &OwnWrites::default()).unwrap();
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
    let layout = layout(&read.project, &read.transport, None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    commit(&dir, &layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap(), None, &OwnWrites::default()).unwrap();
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
        let layout = layout(&p, &json!({ "tempo": 1 }), Some(&json!({ "tabs": [] })), &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
            [$(($path, &include_bytes!(concat!("testdata/old-clips/", $path))[..])),*]
        };
    }
    let given = files!("project.toml", "parts/Keys/part.json", "parts/Keys/clips/riff.midi2", "parts/Keys/clips/verse.lyrics.lrc");
    let dir = Path::new("/scratch/old");
    let files = given.iter().map(|(path, bytes)| (PathBuf::from(path), Arc::from(*bytes))).collect();
    let old = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir).unwrap();
    assert!(old.problems.is_empty(), "{:?}", old.problems);
    assert_eq!(clip_names(&old.project), ["riff", "verse", "riff 2"]);
    let saved = layout(&old.project, &old.transport, None, &SaveFolder::on_disk(dir, &Home::default())).unwrap();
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
    let mut files = layout(&interleaved(), &json!({}), None, &SaveFolder::on_disk(dir, &Home::default())).unwrap().files;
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
    let err = layout(&p, &json!({}), None, &SaveFolder::on_disk(&scratch("lost"), &Home::default())).err().expect("refused");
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
            [$(($path, &include_bytes!(concat!("testdata/chain/", $path))[..])),*]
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
    let layout = layout(&read.project, &read.transport, None, &SaveFolder::on_disk(dir, &Home::default())).unwrap();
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
    let again = super::layout(&back.project, &back.transport, None, &SaveFolder::on_disk(dir, &Home::default())).unwrap();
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
        let layout = layout(&project, &json!({}), None, &SaveFolder::on_disk(dir, &home)).unwrap();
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
    let layout = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let files = layout(&chains(), &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let files = layout(project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let files = layout(&linked_song(), &json!({}), None, &SaveFolder::on_disk(dir.path(), &Home::default())).unwrap();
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
    let routed = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let grown = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    commit(&dir, &grown, None, &crate::session::OwnWrites::default()).unwrap();

    let back = read(&Home::default(), &dir).unwrap().project;

    back.validate().expect("the song opens again");
    let part = back.part(t2).expect("T2 has its id");
    assert_eq!((part.name.as_str(), part.source.is_some()), ("T2", true));
    assert_eq!(back.sends(2)[0].target, t2, "the send names T2");
    assert_eq!(layout(&back, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files, grown.files);
    assert!(session.doc.undo(), "the growth is one step");
    let undone = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let files = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    commit(&dir, &files, None, &crate::session::OwnWrites::default()).unwrap();

    let read = read(&Home::default(), &dir).unwrap();

    let back = read.project;
    back.validate().expect("the song opens again");
    assert_eq!(back.part(1000).map(|t| (t.name.as_str(), t.source.is_some())), Some(("T2", true)), "T2 keeps its id");
    assert_eq!(back.sends(2)[0].target, 1000, "the send names T2");
    let lead_device = back.part(2).unwrap().devices()[0].id;
    assert!(![999, 1000].contains(&lead_device), "the device of the chain file takes a free id, not {lead_device}");
    assert_eq!(layout(&back, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files, files.files);
    for d in [other, dir, library] {
        let _ = std::fs::remove_dir_all(&d);
    }
}

#[test]
fn a_part_from_outside_whose_id_the_song_gives_another_part_takes_a_new_one_and_says_so() {
    let dir = scratch("taken-id-here");
    let (session, other, t2) = a_song_with_t2_from_outside("taken-id-other");
    let files = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let files = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    commit(&dir, &files, None, &crate::session::OwnWrites::default()).unwrap();

    let back = read(&Home::default(), &dir).unwrap().project;

    back.validate().expect("the song opens again");
    assert_eq!(back.rack(of).map(|r| r.name.as_str()), Some("Glued"), "the edit is kept");
    assert_eq!(layout(&back, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files, files.files);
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
    let files = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
    let layout = layout(&project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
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
