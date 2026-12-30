use super::*;
use crate::session::project_files::MemoryFiles;
use crate::model::{Clip, ClipContent, Note, Project, Part};
use paw_test_support::scratch;

#[test]
fn the_ids_of_a_parts_text_are_the_own_ids_of_the_walk_and_its_chain() {
    let part = crate::model::walk::fixtures::part_with_every_id();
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
    let part = crate::model::walk::fixtures::part_with_every_id();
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
    commit(&dir, &first, CommitScope::default(), &OwnWrites::default()).unwrap();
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
    assert!(commit(&dir, &again, CommitScope::default(), &OwnWrites::default()).unwrap().written.is_empty());
    // A data file that is not JSON is said with its name and the place.
    std::fs::write(dir.join(clips).join("intro.video.json"), "{\n  \"a\": }").unwrap();
    let err = format!("{:#}", read_err(&dir));
    assert!(err.contains("intro.video.json") && err.contains("line 2 column 8"), "{err}");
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
pub(super) fn linked_song() -> Project {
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

/// Give the first clip of the first part a mark over beat 1 under the key
/// `score`, which declares its times, as `plain`, which no clip has, does.
fn mark_melody(song: &mut Project) {
    let list = json!({ "marks": { "at": "at", "to": "to", "own": ["wrote"] } });
    song.meta_times = serde_json::from_value(json!({ "score": list, "plain": list })).unwrap();
    let clip = Arc::make_mut(&mut Arc::make_mut(&mut song.parts[0]).clips[0]);
    clip.meta.insert("score".into(), json!({ "marks": [{ "kind": "slur", "at": 0, "to": 2 }] }));
}

/// A project that is read knows the times that an extension declared, with
/// no extension: a cut moves the marks.
#[test]
fn the_files_of_a_project_keep_the_times_that_the_keys_of_its_clips_declare() {
    let mut song = linked_song();
    mark_melody(&mut song);
    let dir = tempfile::tempdir().unwrap();
    let first = layout(&song, &json!({}), None, &SaveFolder::on_disk(dir.path(), &Home::default())).unwrap();
    commit(dir.path(), &first, CommitScope::default(), &OwnWrites::default()).unwrap();
    let read = read(&Home::default(), dir.path()).unwrap().project;
    let clip = &read.parts[0].clips[0];
    let right = read.meta_times.piece(&clip.meta, (1.0, clip.length), clip.length);
    assert_eq!(right["score"], json!({ "marks": [{ "kind": "slur", "at": -1, "to": 1 }] }));
    assert!(read.meta_times.get("plain").is_none(), "a key that no clip has");
}

/// Two parts of the demo song: a synth with two linked clips, a lane of
/// automation and a send, and the effect part that the send feeds.
#[test]
fn a_project_folder_has_the_files_of_the_golden_file() {
    let mut song = linked_song();
    song.meta.insert("composer".into(), json!("paw"));
    mark_melody(&mut song);
    let transport = serde_json::to_value(crate::session::Transport::default()).unwrap();
    let screen = json!({ "tabs": [{ "view": "arrange" }] });
    let dir = tempfile::tempdir().unwrap();
    let layout = layout(&song, &transport, Some(&screen), &SaveFolder::on_disk(dir.path(), &Home::default())).unwrap();
    commit(dir.path(), &layout, CommitScope::default(), &OwnWrites::default()).unwrap();
    crate::golden::settings(dir.path()).bind(|| {
        insta::assert_snapshot!(crate::golden::folder_text(dir.path()));
    });
}

/// A full save moves to `unused/` only a file that the session knows: a
/// lane folder that no `part.json` names stays where it is, and the read
/// lists it.
#[test]
fn a_save_leaves_a_lane_folder_that_no_part_json_names_in_its_place() {
    let dir = scratch("orphan-lane");
    let p = project(1, 1);
    commit(&dir, &layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap(), CommitScope::default(), &OwnWrites::default()).unwrap();
    let (notes, old) = (dir.join("parts/T0/lanes/Notes"), dir.join("parts/T0/lanes/Old"));
    for rel in ["lane.json", "takes/1/take.json", "takes/1/c0.midi2"] {
        std::fs::create_dir_all(old.join(rel).parent().unwrap()).unwrap();
        std::fs::copy(notes.join(rel), old.join(rel)).unwrap();
    }
    let read = read(&Home::default(), &dir).unwrap();
    assert_eq!(read.orphans, [Orphan { path: "parts/T0/lanes/Old".into(), files: 3, part: Some(1) }]);
    let again = layout(&read.project, &read.transport, None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    let done = commit(&dir, &again, CommitScope { only: None, known: Some(&read.known), ..CommitScope::default() }, &OwnWrites::default()).unwrap();
    assert_eq!(done.unused, Vec::<PathBuf>::new());
    assert!(old.join("takes/1/c0.midi2").is_file(), "the lane folder stays");
}

/// A save writes over a file that the session knows. A file that it does
/// not know goes to `unused/` first.
#[test]
fn a_save_moves_a_file_that_it_does_not_know_to_unused_before_it_writes_over_it() {
    let clip_file = PathBuf::from("parts/T0/lanes/Notes/takes/1/c0.midi2");
    for (knows_the_read, unused) in [(true, vec![]), (false, vec![clip_file.clone()])] {
        let dir = scratch("unknown-file");
        let mut p = project(1, 1);
        commit(&dir, &layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap(), CommitScope::default(), &OwnWrites::default()).unwrap();
        let known = if knows_the_read { read(&Home::default(), &dir).unwrap().known } else { KnownFiles::new() };
        let ClipContent::Midi { notes, .. } = &mut first_clip(&mut p, 0).content else { panic!("a MIDI clip") };
        notes.assign(Vec::new());
        let changed = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
        let done = commit(&dir, &changed, CommitScope { only: None, known: Some(&known), ..CommitScope::default() }, &OwnWrites::default()).unwrap();
        assert_eq!(done.unused, unused, "the session knows the files of the read: {knows_the_read}");
        assert_eq!(dir.join(UNUSED_DIR).join(&clip_file).is_file(), !knows_the_read);
    }
}

/// A save that would write over a file that changed outside paw writes no
/// file at all, and names the way out for its scope. It writes over the
/// file when it is told to, and when paw itself wrote the file.
#[test]
fn a_save_over_a_file_that_changed_outside_paw_writes_nothing_until_it_is_told_to() {
    let clip_file = PathBuf::from("parts/T0/lanes/Notes/takes/1/c0.midi2");
    let one = BTreeSet::from([clip_file.clone()]);
    for (only, outside, paw_wrote_it, refusal) in [
        (None, ChangedOutside::Refuse, false, Some("`:wa!` writes over it")),
        (Some(&one), ChangedOutside::Refuse, false, Some("`:w!` writes over it")),
        (None, ChangedOutside::WriteOver, false, None),
        (None, ChangedOutside::Refuse, true, None),
    ] {
        let dir = scratch("changed-outside");
        let mut p = project(2, 1);
        commit(&dir, &layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap(), CommitScope::default(), &OwnWrites::default()).unwrap();
        let known = read(&Home::default(), &dir).unwrap().known;
        for part in 0..2 {
            let ClipContent::Midi { notes, .. } = &mut first_clip(&mut p, part).content else { panic!("a MIDI clip") };
            notes.assign(Vec::new());
        }
        let own = OwnWrites::default();
        let bytes = b"written in another program";
        if paw_wrote_it {
            own.write_file(&dir.join(&clip_file), bytes, false).unwrap();
        } else {
            std::fs::write(dir.join(&clip_file), bytes).unwrap();
        }
        let held = || managed_files(&dir).into_iter().map(|rel| (std::fs::read(dir.join(&rel)).unwrap(), rel)).collect::<Vec<_>>();
        let before = held();
        let changed = layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
        let done = commit(&dir, &changed, CommitScope { only, known: Some(&known), outside }, &own);
        let Some(way_out) = refusal else {
            let over = if paw_wrote_it { vec![] } else { vec![clip_file.clone()] };
            assert_eq!(done.unwrap().over, over);
            assert_ne!(std::fs::read(dir.join(&clip_file)).unwrap(), bytes);
            continue;
        };
        let said = done.unwrap_err().to_string();
        assert!(said.contains("c0.midi2 changed outside paw") && said.contains(way_out), "{said}");
        assert!(held() == before, "no file of the folder is written");
    }
}

/// Save the project of the folder `from` into the folder `to`.
fn save_as(from: &Path, to: &Path) -> Committed {
    let read = read(&Home::default(), from).unwrap();
    let layout = layout(&read.project, &read.transport, None, &SaveFolder::on_disk(to, &Home::default())).unwrap();
    commit(to, &layout, CommitScope::default(), &OwnWrites::default()).unwrap()
}

/// The files of an extension that is not there, and a template of the
/// project, are saved with the same bytes in another folder and in
/// their own; one the project no longer has goes to `unused/`.
#[test]
fn sections_of_an_absent_extension_are_saved_with_the_same_bytes() {
    let dir = scratch("sections");
    let again = scratch("sections-again");
    let p = project(1, 1);
    commit(&dir, &layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap(), CommitScope::default(), &OwnWrites::default()).unwrap();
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
    let done = commit(&dir, &layout, CommitScope::default(), &OwnWrites::default()).unwrap();
    assert_eq!(done.unused, [PathBuf::from("ext/gone/state.bin")]);
    assert_eq!(std::fs::read(dir.join("unused/ext/gone/state.bin")).unwrap(), files[0].1);
}

#[cfg(unix)]
#[test]
fn a_link_in_a_section_folder_stays_where_it_is_on_a_save() {
    let dir = scratch("section-link");
    let outside = scratch("section-link-target");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("shared.json"), b"{}").unwrap();
    let p = project(1, 1);
    commit(&dir, &layout(&p, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap(), CommitScope::default(), &OwnWrites::default()).unwrap();
    std::fs::create_dir_all(dir.join("templates/export")).unwrap();
    let link = dir.join("templates/export/shared.json");
    std::os::unix::fs::symlink(outside.join("shared.json"), &link).unwrap();
    assert!(managed_files(&dir).iter().all(|f| f.as_os_str() != "templates/export/shared.json"));
    let done = save_as(&dir, &dir);
    assert!(done.unused.is_empty(), "{done:?}");
    assert!(link.symlink_metadata().unwrap().is_symlink());
    assert!(!dir.join("unused").exists());
}

/// The project as canonical text, its notes named as an open names them,
/// and its clips on lanes as a save puts them.
pub(super) fn canonical(project: &Project) -> String {
    let mut named = project.with_lanes_fitted().into_owned();
    named.name_notes(&Project::default());
    serde_json::to_string(&named).unwrap()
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

/// A project with splits of several kinds, a macro and its link, taps
/// and a linked rack with overrides: read and written again, each file
/// keeps its bytes.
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
        "master/devices.chain",
        "master/part.json",
        "parts/T1/devices.chain",
        "parts/T1/part.json",
        "parts/T2/devices.chain",
        "parts/T2/part.json"
    );
    let dir = Path::new("/scratch/song");
    let files = given.iter().map(|(path, bytes)| (PathBuf::from(path), Arc::from(*bytes))).collect();
    let read = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir).unwrap();
    assert!(read.problems.is_empty(), "{:?}", read.problems);
    let layout = layout(&read.project, &read.transport, None, &SaveFolder::on_disk(dir, &Home::default())).unwrap();
    let written: Vec<(String, String)> =
        layout.files.iter().map(|(path, bytes)| (path.display().to_string(), String::from_utf8_lossy(bytes).into_owned())).collect();
    let mut want: Vec<(String, String)> = given.iter().map(|(path, bytes)| ((*path).to_owned(), String::from_utf8_lossy(bytes).into_owned())).collect();
    want.sort();
    assert_eq!(written, want, "the same files with the same bytes");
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

/// The node ids of the linked rack instance in part 2, in the chain order.
fn instance_ids(project: &Project) -> Vec<u64> {
    let chain = project.parts[1].chain().expect("part 2 has a chain");
    chain.root.ids().into_iter().map(|id| id.get()).collect()
}

#[test]
fn the_ids_of_a_linked_rack_instance_are_the_same_in_each_run() {
    let first = instance_ids(&chains());
    for run in 1..64 {
        assert_eq!(instance_ids(&chains()), first, "run {run}");
    }
}

/// The linked song with a subproject (a master and one part inside it)
/// and a block that plays it.
fn nested_song() -> Project {
    let mut song = linked_song();
    let part = |id: u64, name: &str| -> Part {
        let mut part = Part::new(id);
        part.name = name.into();
        part.nest = Some(crate::model::NestId(60));
        part
    };
    song.parts.push(Arc::new(part(61, "Inner master")));
    song.parts.push(Arc::new(part(62, "Inner keys")));
    let nest = json!({ "id": 60, "name": "Verse", "length": 4.0, "master": 61 });
    song.nests.insert(crate::model::NestId(60), Arc::new(serde_json::from_value(nest).unwrap()));
    let block: Clip = serde_json::from_value(json!({ "id": 63, "name": "", "start": 0.0, "length": 4.0,
        "muted": false, "content": { "kind": "nest", "nest": 60, "play": { "part": 62 } } }))
    .unwrap();
    Arc::make_mut(&mut song.parts[0]).clips.push(Arc::new(block));
    song
}

/// The bytes of every file that saving `project` makes.
fn saved_bytes(project: &Project) -> BTreeMap<PathBuf, Vec<u8>> {
    let transport = serde_json::to_value(crate::session::Transport::default()).unwrap();
    layout(project, &transport, None, &SaveFolder::on_disk(Path::new("/scratch/song"), &Home::default())).unwrap().files
}

/// The std hash order changes in each map that a run makes, so a walk of a
/// hash map that reaches a saved id or a saved order gives other bytes in
/// some run. Each project here has racks, sends or subprojects.
#[test]
fn the_files_of_a_project_have_the_same_bytes_in_each_run() {
    let made = || [("racks", chains()), ("sends", linked_song()), ("subprojects", nested_song())];
    let first = made().map(|(what, project)| (what, saved_bytes(&project)));
    for run in 1..48 {
        for ((what, project), (_, want)) in made().into_iter().zip(&first) {
            assert_eq!(&saved_bytes(&project), want, "{what}, run {run}");
        }
    }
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

/// A session on the null backend with the project that it starts with.
pub(super) fn a_session() -> crate::session::Session {
    crate::session::Session::for_test(paw_engine::backend::BackendChoice::Null, paw_engine::Registry::with_builtins())
}

/// The song `chains()` written in a new folder: its parts T1 and T2 link a rack.
fn song_with_a_rack(name: &str) -> paw_test_support::Scratch {
    let dir = scratch(name);
    let files = layout(&chains(), &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    commit(&dir, &files, CommitScope::default(), &crate::session::OwnWrites::default()).unwrap();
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
    commit(&dir, &files, CommitScope::default(), &crate::session::OwnWrites::default()).unwrap();
    let back = read(&Home::default(), &dir).unwrap();
    back.project.validate().expect("the song opens again");
    assert_eq!(back.project.racks.iter().count(), 1, "the definition comes from the part folder");
    assert!(back.problems.is_empty(), "{:?}", back.problems);
}

/// The song `linked_song()` saved in a new folder: its part Lead has
/// the clips of the link `melody`.
fn linked_song_folder() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let files = layout(&linked_song(), &json!({}), None, &SaveFolder::on_disk(dir.path(), &Home::default())).unwrap();
    commit(dir.path(), &files, CommitScope::default(), &crate::session::OwnWrites::default()).unwrap();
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
fn a_song_with_t2_from_outside(name: &str) -> (crate::session::Session, paw_test_support::Scratch, u64) {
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
    let (mut session, _other, t2) = a_song_with_t2_from_outside("stable-other");
    assert_ne!(t2, 2, "T2 takes a new id");
    let route = |p: &mut Project| {
        p.set_sends(2, &[crate::model::Send { target: t2, level: -6.0, pre: false }]);
        Ok(())
    };
    session.doc.edit(route).unwrap();
    session.doc.checkpoint(crate::clock::ScheduleTime::ZERO, 0.0);
    let routed = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    commit(&dir, &routed, CommitScope::default(), &crate::session::OwnWrites::default()).unwrap();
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
    commit(&dir, &grown, CommitScope::default(), &crate::session::OwnWrites::default()).unwrap();

    let back = read(&Home::default(), &dir).unwrap().project;

    back.validate().expect("the song opens again");
    let part = back.part(t2).expect("T2 has its id");
    assert_eq!((part.name.as_str(), part.source.is_some()), ("T2", true));
    assert_eq!(back.sends(2)[0].target, t2, "the send names T2");
    assert_eq!(layout(&back, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files, grown.files);
    assert!(session.doc.undo(), "the growth is one step");
    let undone = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    assert_eq!(undone.files, routed.files, "and the song is as it was");
}

#[test]
fn a_part_from_outside_keeps_its_id_when_a_device_of_a_chain_file_needs_a_new_one() {
    let dir = scratch("chain-file-here");
    let (mut session, _other, t2) = a_song_with_t2_from_outside("chain-file-other");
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
    commit(&dir, &files, CommitScope::default(), &crate::session::OwnWrites::default()).unwrap();

    let read = read(&Home::default(), &dir).unwrap();

    let back = read.project;
    back.validate().expect("the song opens again");
    assert_eq!(back.part(1000).map(|t| (t.name.as_str(), t.source.is_some())), Some(("T2", true)), "T2 keeps its id");
    assert_eq!(back.sends(2)[0].target, 1000, "the send names T2");
    let lead_device = back.part(2).unwrap().devices()[0].id;
    assert!(![999, 1000].contains(&lead_device), "the device of the chain file takes a free id, not {lead_device}");
    assert_eq!(layout(&back, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files, files.files);
}

#[test]
fn a_part_from_outside_whose_id_the_song_gives_another_part_takes_a_new_one_and_says_so() {
    let dir = scratch("taken-id-here");
    let (session, _other, t2) = a_song_with_t2_from_outside("taken-id-other");
    let files = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    commit(&dir, &files, CommitScope::default(), &crate::session::OwnWrites::default()).unwrap();
    let toml = dir.join(PROJECT_FILE);
    let text = std::fs::read_to_string(&toml).unwrap();
    let changed = text.replace(&format!("id = {t2},"), "id = 1,");
    assert_ne!(changed, text, "the parts list names T2 with its id: {text}");
    std::fs::write(&toml, changed).unwrap();

    let read = read(&Home::default(), &dir).unwrap();

    read.project.validate().expect("the song opens");
    assert_eq!(read.project.part(1).map(|t| t.name.as_str()), Some("Bus"), "Bus keeps its id");
    let t2 = read.project.parts.iter().find(|t| t.name == "T2").expect("T2");
    assert_ne!(t2.id(), 1, "T2 takes a new id");
    assert!(read.problems.iter().any(|p| p.contains("parts/T2") && p.contains("takes a new id")), "{:?}", read.problems);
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
    commit(&dir, &files, CommitScope::default(), &crate::session::OwnWrites::default()).unwrap();

    let back = read(&Home::default(), &dir).unwrap().project;

    back.validate().expect("the song opens again");
    assert_eq!(back.rack(of).map(|r| r.name.as_str()), Some("Glued"), "the edit is kept");
    assert_eq!(layout(&back, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap().files, files.files);
    assert!(session.doc.undo(), "the edit is one step");
    assert!(session.doc.project.part(t2).unwrap().source.is_some(), "and T2 refers to its folder again");
}

#[test]
fn a_part_folder_of_a_song_without_its_rack_is_refused_and_a_song_that_names_it_plays_a_copy() {
    let (other, dir) = (song_with_a_rack("rack-lost"), scratch("rack-lost-here"));
    let mut session = a_session();
    session.part_import_folder(&other.join("parts/T2"), None).unwrap();
    let files = layout(&session.doc.project, &json!({}), None, &SaveFolder::on_disk(&dir, &Home::default())).unwrap();
    commit(&dir, &files, CommitScope::default(), &crate::session::OwnWrites::default()).unwrap();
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
}

/// The files of the folder `dir` of the corpus of the render gate, by
/// path, in memory.
pub(super) fn corpus_files(dir: &Path) -> BTreeMap<PathBuf, Arc<[u8]>> {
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

/// The problems of `read`, with the folder `dir` written `[dir]`.
fn problems_in(read: &Read, dir: &Path) -> Vec<String> {
    read.problems.iter().map(|p| p.replace(&dir.display().to_string(), "[dir]")).collect()
}

pub(super) fn corpus_dir(song: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/render-gate/folders").join(song).canonicalize().unwrap()
}

/// Each saved field of a part and of its lanes comes back from the
/// folder, and from a project in one file. The part from outside is out
/// of the folder test: the folder writes only its path, and the read
/// takes the part from that folder.
#[test]
fn each_field_of_a_part_and_of_its_lanes_comes_back_from_the_folder_and_from_one_file() {
    use crate::model::record::full::{full_json, project};
    use crate::session::project_files::MemoryFiles;
    let whole = project(true);
    let one_file: Project = serde_json::from_value(serde_json::to_value(&whole).unwrap()).unwrap();
    assert_eq!(full_json(&one_file), full_json(&whole), "one file");
    let inside = project(false);
    let dir = Path::new("/scratch/full");
    let files = layout(&inside, &json!({}), None, &SaveFolder::on_disk(dir, &Home::default())).unwrap().files;
    let memory = files.into_iter().map(|(path, bytes)| (path, Arc::from(bytes))).collect();
    let read = read_from(&MemoryFiles::new(dir, memory), &Home::default(), dir).unwrap();
    assert_eq!(read.problems, ["Full: a VCA from @\"Gone\" names no part of the project: it stays in the file and plays nothing"]);
    assert_eq!(full_json(&read.project), full_json(&inside), "the folder");
}


pub(super) type Files = BTreeMap<PathBuf, Arc<[u8]>>;

/// The files that `layout` gives for `project` in the folder `dir`, in memory.
pub(super) fn files_of(project: &Project, dir: &Path) -> Files {
    let layout = layout(project, &json!({ "tempo": 1 }), Some(&json!({ "tabs": [] })), &SaveFolder::on_disk(dir, &Home::default())).unwrap();
    layout.files.into_iter().map(|(path, bytes)| (path, Arc::from(bytes))).collect()
}

fn with_part(project: &mut Project, at: usize) -> &mut Part {
    Arc::make_mut(&mut project.parts[at])
}

fn first_clip(project: &mut Project, part: usize) -> &mut Clip {
    Arc::make_mut(&mut with_part(project, part).clips[0])
}

/// One part with lyrics in a custom clip.
fn show() -> Project {
    let mut p = Project::default();
    let mut part = Part::new(1);
    let lyrics = json!({ "kind": "custom", "type": "lyrics", "data": { "text": { "ext": "lrc", "text": "[00:01.00]one" } } });
    part.clips = vec![custom(2, "verse", 0.0, lyrics)].into();
    p.parts.push(Arc::new(part));
    p
}

/// Four parts, each in the one before, the last of the kind `vocal`
/// with a sung note.
fn group_tree_with_a_vocal() -> Project {
    let mut p = project(4, 1);
    let ids: Vec<u64> = p.parts.iter().map(|t| t.id()).collect();
    for (i, part) in p.parts.iter_mut().enumerate().skip(1) {
        Arc::make_mut(part).parent = Some(ids[i - 1]);
    }
    with_part(&mut p, 3).kind = Some("vocal".parse().unwrap());
    let ClipContent::Midi { notes, .. } = &mut first_clip(&mut p, 3).content else { unreachable!() };
    notes[0].lyric = Some("la".into());
    p
}

/// A clip with two takes whose notes differ.
fn two_takes() -> Project {
    let mut p = project(1, 1);
    let clip = first_clip(&mut p, 0);
    clip.new_take("take 1", "take 2");
    let ClipContent::Midi { notes, .. } = &mut clip.content else { unreachable!() };
    notes.assign(notes.iter().map(|n| Note { pitch: n.pitch + 12, ..n.clone() }).collect());
    p
}

/// A take made from the clip of another part, with its record.
fn derived_take() -> Project {
    use crate::model::provenance::{Provenance, inputs_hash};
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
    let clip = first_clip(&mut p, 1);
    clip.new_take("sung", "s1");
    Arc::make_mut(clip.takes.as_mut().unwrap()).list[1].provenance = Some(made);
    p
}

/// A lane that is muted and armed to record from a MIDI port.
fn armed_lane() -> Project {
    use crate::model::MidiInput;
    use crate::model::arm::{Arm, LaneInput};
    let mut p = project(1, 1);
    let mut next_id = p.max_id() + 1;
    p.fit_lanes(None, &mut next_id);
    let lane = Arc::make_mut(with_part(&mut p, 0).clip_lanes_mut().next().expect("a lane"));
    lane.mute = true;
    lane.arm = Arm { armed: true, monitor: true, input: Some(LaneInput::Midi(MidiInput { port: Some("Keys".into()), channel: Some(2) })) };
    p
}

/// Two parts: the first sends to the second, and has a lane of the level
/// of its send and a lane of its mute.
pub(super) fn send_and_mute_lanes() -> Project {
    use crate::model::{Lane, LaneBase, SendParam, Target};
    let mut p = project(2, 1);
    let (from, to) = (p.parts[0].id(), p.parts[1].id());
    p.set_sends(from, &[crate::model::Send { target: to, level: -6.0, pre: false }]);
    let first = p.max_id() + 1;
    let part = with_part(&mut p, 0);
    let (node, _) = part.send_nodes().next().expect("a send node");
    for (id, (points, target)) in (first..).zip([
        (vec![(0.0, -30.0), (4.0, 0.0)], Target::Send { node, param: SendParam::Level }),
        (vec![(0.0, 0.0), (4.0, 1.0), (8.0, 0.0)], Target::Mute),
    ]) {
        part.add_lane(Lane { points, ..Lane::new(id, LaneBase::Curve) }, &target);
    }
    p
}

/// A folder part with no head that holds a part.
fn folder_with_no_head() -> Project {
    let mut project = Project::default();
    let mut drums = Part::new(1);
    drums.name = "Drums".into();
    drums.drop_head();
    let mut kick = Part::new(2);
    kick.name = "Kick".into();
    kick.parent = Some(1);
    project.parts.push(Arc::new(drums));
    project.parts.push(Arc::new(kick));
    project
}

/// Each project of the table is written as a folder in memory and read
/// back: no problem, the same project, the transport and the screen, and
/// a second save gives the same bytes. Nothing is on the disk. A read
/// gives each link a new id, so the row of a song with links checks the
/// links by name.
#[test]
fn each_project_comes_back_from_its_folder_and_saves_the_same_bytes() {
    use crate::model::provenance::Freshness;
    type Check = fn(&Project, &Files);
    let none: Check = |_, _| {};
    let cases: [(&str, Project, Check); 11] = [
        ("the demo song with a lane of automation", demo(), |back, _| {
            assert_eq!(back.part(28).unwrap().lane_target(31), Some(crate::model::Target::Volume), "the wire of the lane");
        }),
        ("custom clips", show(), none),
        ("chains with a linked rack", chains(), none),
        ("clips of two kinds that take turns", interleaved(), none),
        ("linked clips, one with a stack", linked_song(), |back, files| {
            assert!(files.contains_key(Path::new("linked/notes/melody.midi2")), "one notes file for the link");
            let (first, second) = (back.clip(30).unwrap(), back.clip(40).unwrap());
            assert_eq!((back.link_name(first), back.link_name(second)), (Some("melody"), Some("melody")));
            assert_eq!(first.link, second.link, "one definition");
            assert!(first.stack.is_empty());
            assert_eq!(serde_json::to_value(&second.stack).unwrap(), json!([{ "kind": "transpose", "params": { "semitones": 3 } }]));
        }),
        ("a kind, a group tree and a lyric", group_tree_with_a_vocal(), |_, files| {
            let text: String = files.values().map(|f| String::from_utf8_lossy(f).into_owned()).collect();
            assert!(text.contains("\"kind\": \"vocal\"") && text.contains("\"parent\""), "the part files name the fields");
        }),
        ("two takes", two_takes(), |_, files| {
            assert!(files.keys().any(|k| k.to_string_lossy().ends_with(" take 1.midi2")), "take 1 has a clip file");
        }),
        ("a derived take", derived_take(), |back, _| {
            let takes = back.parts[1].clips[0].takes.as_deref().unwrap();
            let made = takes.list[1].provenance.as_ref().unwrap();
            assert_eq!(made.freshness(back, true), Freshness::Fresh, "the same notes after the open");
        }),
        ("a muted and armed lane", armed_lane(), none),
        ("a send level lane and a mute lane", send_and_mute_lanes(), |back, _| {
            use crate::model::Target;
            let part = &back.parts[0];
            let targets: Vec<Option<Target>> = part.curve_lanes().map(|l| part.lane_target(l.id)).collect();
            let node = part.send_nodes().next().map(|(node, _)| node).expect("a send node");
            assert_eq!(targets, [Some(Target::Send { node, param: crate::model::SendParam::Level }), Some(Target::Mute)], "the wires of the lanes");
        }),
        ("a folder with no head", folder_with_no_head(), |back, _| {
            assert!(back.part(1).unwrap().is_folder(), "Drums has no head after the read");
        }),
    ];
    let root = scratch("round");
    let dir = root.join("song");
    for (name, project, check) in cases {
        let files = files_of(&project, &dir);
        let read = read_from(&MemoryFiles::new(&dir, files.clone()), &Home::default(), &dir).unwrap();
        assert!(read.problems.is_empty(), "{name}: {:?}", read.problems);
        if project.linked_notes.is_empty() {
            assert_eq!(canonical(&read.project), canonical(&project), "{name}");
        }
        assert_eq!((&read.transport, &read.screen), (&json!({ "tempo": 1 }), &Some(json!({ "tabs": [] }))), "{name}");
        assert_eq!(files_of(&read.project, &dir), files, "{name}: the same project gives the same bytes");
        check(&read.project, &files);
    }
    assert!(!dir.exists(), "the reads take nothing from the disk");
}

enum Opens {
    With(&'static [&'static str]),
    Refused(&'static str),
}

/// Each folder that a save of paw does not make: it opens with the
/// problems that it names and a project whose mix can be edited, or it is
/// refused with its message. `[dir]` is the folder.
#[test]
fn each_bad_folder_opens_with_its_problems_or_is_refused() {
    use crate::model::arm::{Arm, LaneInput};
    let edit = |files: &mut Files, path: &str, change: &dyn Fn(String) -> String| {
        let text = change(String::from_utf8_lossy(&files[Path::new(path)]).into_owned());
        files.insert(path.into(), Arc::from(text.as_bytes()));
    };
    let song = Path::new("/song");
    let midi_file = |files: &Files| files.keys().find(|p| p.extension().is_some_and(|e| e == "midi2")).unwrap().clone();
    let cases: Vec<(&str, PathBuf, Files, Opens)> = vec![
        ("a take file is missing", song.into(), {
            let mut files = files_of(&two_takes(), song);
            files.retain(|k, _| !k.to_string_lossy().ends_with(" take 1.midi2"));
            files
        }, Opens::With(&["clip c0: take 1 is left out: reading [dir]/parts/T0/lanes/Notes/takes/1/c0 take 1.midi2: [dir]/parts/T0/lanes/Notes/takes/1/c0 take 1.midi2: not in the files in memory"])),
        ("a lane holds an arm that it cannot have", song.into(), {
            let mut p = armed_lane();
            let lane = Arc::make_mut(with_part(&mut p, 0).clip_lanes_mut().next().unwrap());
            lane.arm = Arm { armed: true, input: Some(LaneInput::Audio("1".parse().unwrap())), ..Arm::default() };
            files_of(&p, song)
        }, Opens::With(&["T0/Notes: lane Notes records MIDI: give it a port and a channel: its arm is left out"])),
        ("a lyric with no note in a clip file", song.into(), {
            let mut files = files_of(&project(1, 1), song);
            let path = midi_file(&files);
            let mut clip = files[&path].to_vec();
            let end = clip.split_off(clip.len() - 16);
            for word in [0x0040_0001u32, 0xD000_0201, 0x6C61_0000, 0, 0] {
                clip.extend_from_slice(&word.to_be_bytes());
            }
            clip.extend(end);
            files.insert(path, Arc::from(clip));
            files
        }, Opens::With(&["[dir]/parts/T0/lanes/Notes/takes/1/c0.midi2: left out 1 lyrics with no note that starts with them"])),
        ("a part with no chain file", song.into(), {
            let mut files = files_of(&project(1, 0), song);
            files.remove(Path::new("parts/T0/devices.chain"));
            files
        }, Opens::Refused("reading the part parts/T0: /song/parts/T0/devices.chain is missing: put the file back, from a backup or from git, and open the project again")),
        ("a part with no part file", song.into(), {
            let mut files = files_of(&project(1, 0), song);
            files.remove(Path::new("parts/T0/part.json"));
            files
        }, Opens::Refused("reading the part parts/T0: /song/parts/T0/part.json is missing: put the file back, from a backup or from git, and open the project again")),
        ("a part of an older paw, with its mix in the part file", song.into(), {
            let mut files = files_of(&project(1, 0), song);
            files.remove(Path::new("parts/T0/devices.chain"));
            let path = Path::new("parts/T0/part.json");
            let mut record: Value = serde_json::from_slice(&files[path]).unwrap();
            record["volume"] = json!(-6.0);
            files.insert(path.into(), Arc::from(serde_json::to_vec(&record).unwrap()));
            files
        }, Opens::Refused("reading the part parts/T0: /song/parts/T0/part.json was saved by an older paw (the part \"T0\" has `volume`): open it with the paw that saved it, save it, and open it here again")),
        ("a part file with an old key", song.into(), {
            let mut files = files_of(&project(1, 0), song);
            let path = "parts/T0/part.json";
            let mut record: Value = serde_json::from_slice(&files[Path::new(path)]).unwrap();
            record["clip_lanes"] = json!([]);
            files.insert(path.into(), Arc::from(serde_json::to_vec(&record).unwrap()));
            files
        }, Opens::Refused("reading the part parts/T0: /song/parts/T0/part.json was saved by an older paw (the part \"T0\" has `clip_lanes`): open it with the paw that saved it, save it, and open it here again")),
        ("a send into a folder in a file", corpus_dir("mix-3-sends"), {
            let mut files = corpus_files(&corpus_dir("mix-3-sends"));
            edit(&mut files, "parts/Keyboards/devices.chain", &|_| "chain 2 \"Keyboards\"\n@\"Lead#s3\" -> #58\n".to_owned());
            files
        }, Opens::With(&[
            "[dir]/parts/Keyboards/devices.chain:2: the wire @\"Lead#s3\" -> #58 goes into a folder, which takes no sound. Send the sound to a part in the folder or to a group: it is left out",
            "Lead: the send #s3 goes to no part: it is left out",
        ])),
        ("wires that break the rules of the mix, and strip fields of a VCA", corpus_dir("mix-2-vca"), {
            let mut files = corpus_files(&corpus_dir("mix-2-vca"));
            edit(&mut files, "parts/Kick/devices.chain", &|t| t + "@\"Gone\" -> #20.gain\n");
            edit(&mut files, "parts/Bass/devices.chain", &|t| t.replace("@\"Rhythm\" -> #25.gain", "@\"Kick\" -> #25.gain"));
            edit(&mut files, "parts/Rhythm/devices.chain", &|t| {
                t.replace("vca #40 gain=-3dB", "vca #40 gain=-3dB pan=0.5 automation=touch") + "@\"Lead\" -> #40.gain\n@\"Keys\" -> #40\n"
            });
            edit(&mut files, "parts/Lead/devices.chain", &|_| "chain 2 \"Lead\"\nvca #35 gain=-10dB pan=-0.4\n".to_owned());
            files
        }, Opens::With(&[
            "[dir]/parts/Lead/devices.chain:2: the field `pan` of a vca: it is left out",
            "[dir]/parts/Rhythm/devices.chain:2: the field `pan` of a vca: it is left out",
            "[dir]/parts/Rhythm/devices.chain:2: the field `automation` of a vca: it is left out",
            "Kick: a VCA from @\"Gone\" names no part of the project: it stays in the file and plays nothing",
            "Bass is under #20, which is not a VCA: it is left out",
            "Rhythm is a VCA, and a VCA cannot be put under a VCA: #35 is left out",
            "Keys -> Rhythm: Rhythm is a VCA, and a VCA takes no sound: it is left out",
        ])),
    ];
    for (name, dir, files, opens) in cases {
        match (read_from(&MemoryFiles::new(&dir, files), &Home::default(), &dir), opens) {
            (Ok(read), Opens::With(problems)) => {
                assert_eq!(problems_in(&read, &dir), problems, "{name}");
                assert!(read.project.validate_mix(&[]).is_ok(), "{name}: every edit of the routing can be made");
                let kept_takes = read.project.parts.iter().flat_map(|part| part.clips.iter()).filter(|clip| clip.takes.is_some()).count();
                assert_eq!(kept_takes, 0, "{name}: no clip of these folders keeps takes, and one take left is a clip with no takes");
            }
            (Err(error), Opens::Refused(message)) => assert_eq!(format!("{error:#}"), message, "{name}"),
            (Ok(read), Opens::Refused(_)) => panic!("{name}: the folder opened with {:?}", read.problems),
            (Err(error), Opens::With(_)) => panic!("{name}: refused with {error:#}"),
        }
    }
}

#[test]
fn a_save_refuses_a_clip_that_no_lane_can_hold() {
    let mut p = interleaved();
    let part = with_part(&mut p, 0);
    part.clips = vec![part.clips[0].clone()].into();
    let lane: crate::model::ClipLane = serde_json::from_value(json!({
        "id": 5, "name": "Notes", "kind": "midi", "takes": [{ "id": 6, "name": "1" }], "active": 7,
    }))
    .unwrap();
    part.lanes = vec![lane.into()];
    let err = layout(&p, &json!({}), None, &SaveFolder::on_disk(&scratch("lost"), &Home::default())).err().expect("refused");
    assert_eq!(err.to_string(), "cannot save clip riff 2 of Keys: no lane of the part has its take 7");
}

/// The curves of the fades of an audio clip are saved, read back, and
/// saved again as the same bytes.
#[test]
fn a_curved_fade_saves_loads_and_saves_the_same_bytes() {
    let dir = Path::new("/scratch/fades");
    let mut part = Part::new(1);
    part.name = "Guitar".into();
    let take: Clip = serde_json::from_value(json!({ "id": 2, "name": "take", "start": 0.0, "length": 8.0, "muted": false,
        "content": { "kind": "audio", "file": "/scratch/fades/media/take.wav", "offset": 0.0, "gain": 0.0 },
        "fade_in": 2.0, "fade_out": 1.0, "fade_in_curve": 0.5, "fade_out_curve": -0.75 }))
    .unwrap();
    part.clips = vec![Arc::new(take)].into();
    let mut project = Project::default();
    project.parts.push(Arc::new(part));
    let first = files_of(&project, dir);
    let read = read_from(&MemoryFiles::new(dir, first.clone()), &Home::default(), dir).unwrap();
    let clip = &read.project.parts[0].clips[0];
    assert_eq!((clip.fade_in_curve, clip.fade_out_curve), (0.5, -0.75), "the curves come back");
    assert_eq!(files_of(&read.project, dir), first, "the same bytes");
}
