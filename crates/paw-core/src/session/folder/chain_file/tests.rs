use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::model::graph::Role;
use crate::model::{AutoMode, DeviceInst, MidiOutput, Part, Project, Send};
use crate::session::folder::{Home, SaveFolder, layout, read_from};
use crate::session::project_files::MemoryFiles;

fn part(id: u64, name: &str) -> Part {
    let mut part = Part::new(id);
    part.name = name.into();
    part
}

fn device(json: Value) -> Arc<DeviceInst> {
    Arc::new(serde_json::from_value(json).expect("a device"))
}

/// The files that `project` saves, by path.
fn saved(project: &Project, dir: &Path) -> BTreeMap<PathBuf, Arc<[u8]>> {
    let layout = layout(project, &json!({}), None, &SaveFolder::on_disk(dir, &Home::default())).expect("the project is laid out");
    layout.files.into_iter().map(|(path, bytes)| (path, Arc::from(bytes))).collect()
}

/// The `devices.chain` of each part in `files`, each after its path.
fn chain_texts(files: &BTreeMap<PathBuf, Arc<[u8]>>) -> String {
    files
        .iter()
        .filter(|(path, _)| path.ends_with(crate::session::folder::CHAIN_FILE))
        .map(|(path, bytes)| format!("=== {}\n{}", path.display(), String::from_utf8_lossy(bytes)))
        .collect()
}

/// A song with each field that a `devices.chain` keeps.
fn song() -> Project {
    let synth = device(json!({
        "id": 20, "kind": "clap:com.example.Synth", "name": "Example Synth", "bypass": true, "offline": true,
        "params": { "cutoff": 0.25, "bypass": 1.0, "out2": 3.0 }, "meta": { "colour": "red" },
        "state": "AAEC", "files": { "ara": "AwQ=" }, "loaded": 2, "param_ids": { "cutoff": "7" },
        "outputs": { "2": 4 }
    }));
    let compressor = device(json!({
        "id": 21, "kind": "compressor", "bypass": false, "params": { "ratio": 4.0 }, "sidechain": 3, "sidechain_pre": true
    }));
    let gate = device(json!({ "id": 22, "kind": "gate", "bypass": false, "params": {} }));
    let chain = serde_json::from_value(json!({
        "root": {
            "id": 30, "kind": "chain",
            "branches": [{ "id": 31, "nodes": [
                { "device": 20 },
                { "split": {
                    "id": 32, "kind": "band", "name": "Bands", "mix": 0.5, "gain": -1.5,
                    "values": { "xover": [120.0, 2000.0], "flag": "on", "count": 3, "whole": 2.0 },
                    "branches": [
                        { "id": 33, "name": "Low", "gain": -3.0, "pan": 0.25, "mute": true, "solo": true, "zone": { "low": 36, "high": 48 }, "nodes": [{ "device": 21 }] },
                        { "id": 34, "nodes": [{ "device": 22 }] }
                    ],
                    "macros": [{ "id": 35, "name": "Drive", "value": 0.4 }],
                    "links": [{ "source": 35, "device": 22, "param": "threshold", "depth": -0.5 }]
                } }
            ] }],
            "modulators": [{ "id": 36, "kind": "lfo", "values": { "sync": "1/4", "shape": "sine" } }],
            "links": [{ "source": 36, "device": 20, "param": "cutoff", "depth": 0.2 }]
        },
        "taps": [{ "device": 22, "from": 20 }]
    }))
    .expect("a chain");
    let mut lead = part(2, "Lead")
        .with_volume(-2.5)
        .with_pan(-0.5)
        .with_mute(true)
        .with_solo(true)
        .with_automation(AutoMode::Touch)
        .with_devices(vec![synth, compressor, gate])
        .with_chain(Some(Arc::new(chain)))
        .with_vcas(&[6]);
    lead.set_midi_output(Some(MidiOutput { port: "Out 1".into(), channel: Some(3), form: crate::model::OutForm::Mpe, members: Some(7) }));
    lead.hold_routes(Some(5), &[Send { target: 3, level: -9.0, pre: true }, Send { target: 4, level: 0.0, pre: false }]);
    let mut project = Project::default();
    project.parts.extend(
        [
            lead,
            part(3, "Kick"),
            part(4, "Hall").with_role(Role::Bus),
            part(5, "Drums").with_role(Role::Bus),
            part(6, "Rhythm").with_role(Role::Vca).with_volume(-4.0),
            part(7, "Kick"),
        ]
        .into_iter()
        .map(Arc::new),
    );
    assert_eq!(project.settle_routes(), Vec::<String>::new(), "each route has its target");
    project
}

#[test]
fn a_part_graph_with_each_field_is_saved_as_the_text_of_the_snapshot_and_read_back_as_it_was() {
    let dir = Path::new("/song");
    let files = saved(&song(), dir);
    assert!(!files.keys().any(|path| path.ends_with("devices.json")), "no devices.json");
    insta::assert_snapshot!(chain_texts(&files));
    let read = read_from(&MemoryFiles::new(dir, files.clone()), &Home::default(), dir).expect("the song reads");
    assert_eq!(read.problems, Vec::<String>::new());
    same_files(&saved(&read.project, dir), &files, "the song");
}

/// Each file of `got` is the file of `want` at its path, and no file is
/// more or less.
fn same_files(got: &BTreeMap<PathBuf, Arc<[u8]>>, want: &BTreeMap<PathBuf, Arc<[u8]>>, what: &str) {
    for (path, bytes) in want {
        let text = got.get(path).map(|b| String::from_utf8_lossy(b).into_owned());
        assert_eq!(text, Some(String::from_utf8_lossy(bytes).into_owned()), "{what}: {}", path.display());
    }
    assert_eq!(got.keys().collect::<Vec<_>>(), want.keys().collect::<Vec<_>>(), "{what}: the same files");
}

fn corpus_dir(song: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/render-gate/folders").join(song).canonicalize().expect("the corpus")
}

/// The files of the folder `dir` of the corpus, by path.
fn corpus_files(dir: &Path) -> BTreeMap<PathBuf, Arc<[u8]>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(at) = folders.pop() {
        for entry in std::fs::read_dir(&at).expect("a folder of the corpus") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let rel = path.strip_prefix(dir).expect("a file in the folder").to_path_buf();
                files.insert(rel, Arc::from(std::fs::read(&path).expect("a file of the corpus")));
            }
        }
    }
    files
}

#[test]
fn each_song_of_the_corpus_is_converted_to_the_files_of_its_snapshot_and_saved_again_as_the_same_bytes() {
    let mut songs: Vec<String> =
        std::fs::read_dir(corpus_dir("")).expect("the corpus").map(|e| e.expect("a song").file_name().to_string_lossy().into_owned()).collect();
    songs.sort();
    assert_eq!(songs.len(), 11, "the songs of the corpus");
    let mix_keys = ["volume", "pan", "mute", "solo", "output", "sends", "graph", "devices"];
    for song in &songs {
        let dir = corpus_dir(song);
        let old = read_from(&MemoryFiles::new(&dir, corpus_files(&dir)), &Home::default(), &dir).expect("the old folder reads");
        assert_eq!(old.problems, Vec::<String>::new(), "{song}");
        let new = saved(&old.project, &dir);
        insta::assert_snapshot!(format!("corpus_{song}"), chain_texts(&new));
        for (path, bytes) in new.iter().filter(|(path, _)| path.ends_with("part.json")) {
            let part: Value = serde_json::from_slice(bytes).expect("a part");
            let left: Vec<&str> = mix_keys.iter().copied().filter(|key| part.get(key).is_some()).collect();
            assert_eq!(left, Vec::<&str>::new(), "{song}: {} keeps no key of the mix", path.display());
        }
        let read = read_from(&MemoryFiles::new(&dir, new.clone()), &Home::default(), &dir).expect("the new folder reads");
        assert_eq!(read.problems, Vec::<String>::new(), "{song}");
        assert_eq!(read.project.validate_mix(&[]).map_err(|e| e.to_string()), Ok(()), "{song}: the mix obeys its rules");
        same_files(&saved(&read.project, &dir), &new, song);
    }
}

#[test]
fn a_devices_chain_with_an_error_is_refused_with_its_line() {
    let dir = Path::new("/song");
    let mut files = saved(&song(), dir);
    files.insert(PathBuf::from("parts/Hall/devices.chain"), Arc::from(&b"chain 2 \"Hall\"\nbus #4 gain=\n"[..]));
    let Err(error) = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir) else { panic!("the song read") };
    assert!(format!("{error:#}").contains("/song/parts/Hall/devices.chain:2:"), "{error:#}");
}

#[test]
fn a_wire_whose_path_names_no_part_or_two_stays_in_the_file_plays_nothing_and_is_said() {
    let dir = Path::new("/song");
    let mut files = saved(&song(), dir);
    let text = "chain 2 \"Hall\"\nbus #4\n@\"Nobody\" -> #4\n@\"Kick\" -> #4\nsend #s1 level=-3dB\n";
    files.insert(PathBuf::from("parts/Hall/devices.chain"), Arc::from(text.as_bytes()));
    let read = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir).expect("the song reads");
    assert_eq!(
        read.problems,
        [
            "Hall: a wire from @\"Nobody\" names no part of the project: it stays in the file and plays nothing",
            "Hall: a wire from @\"Kick\" names no part of the project: it stays in the file and plays nothing",
            "Lead: the send #s2 goes to no part: it is left out",
            "Hall: the send #s1 goes to no part: it is left out",
        ]
    );
    let lead = read.project.part(2).expect("Lead");
    assert_eq!(read.project.routes_of_parts()[&lead.id()].1.len(), 1, "the send of Lead into Kick stays");
    let again = saved(&read.project, dir);
    let hall = String::from_utf8_lossy(&again[Path::new("parts/Hall/devices.chain")]).into_owned();
    assert!(hall.ends_with("@\"Nobody\" -> #4\n@\"Kick\" -> #4\n"), "the next save keeps the wires:\n{hall}");
    let part_json = String::from_utf8_lossy(&again[Path::new("parts/Hall/part.json")]).into_owned();
    assert!(!part_json.contains("Nobody"), "part.json does not keep the lines:\n{part_json}");
    let mut fixed = again;
    fixed.insert(PathBuf::from("parts/Hall/devices.chain"), Arc::from(hall.replace("@\"Nobody\" -> #4\n@\"Kick\" -> #4\n", "").as_bytes()));
    let read = read_from(&MemoryFiles::new(dir, fixed), &Home::default(), dir).expect("the song reads");
    let hall = read.project.all_parts().find(|part| part.name == "Hall").expect("Hall");
    assert_eq!(hall.graph.unresolved, Vec::<String>::new(), "the lines deleted from devices.chain are gone");
}

#[test]
fn a_split_with_no_branches_and_a_parameter_whose_key_ends_in_json_come_back_as_they_were() {
    let dir = Path::new("/song");
    let synth = device(json!({ "id": 20, "kind": "synth", "bypass": false, "params": { "drive.json": 0.5, "branches": 2.0 } }));
    let chain = serde_json::from_value(json!({
        "root": {
            "id": 30, "kind": "chain",
            "branches": [{ "id": 31, "nodes": [
                { "device": 20 },
                { "split": { "id": 32, "kind": "band", "values": { "xover": [120.0, 2000.0], "branches": 2 }, "branches": [] } }
            ] }]
        }
    }))
    .expect("a chain");
    let mut project = Project::default();
    project.parts.push(Arc::new(part(2, "Lead").with_devices(vec![synth]).with_chain(Some(Arc::new(chain)))));
    let files = saved(&project, dir);
    let text = String::from_utf8_lossy(&files[Path::new("parts/Lead/devices.chain")]).into_owned();
    assert!(text.contains("  band #32 branches.json=\"2\" xover=120,2000 branches=0\n"), "{text}");
    assert!(text.contains("param.drive.json=0.5"), "{text}");
    let read = read_from(&MemoryFiles::new(dir, files.clone()), &Home::default(), dir).expect("the song reads");
    assert_eq!(read.problems, Vec::<String>::new());
    let lead = read.project.part(2).expect("Lead");
    assert_eq!(lead.devices().len(), 1, "no device in place of the split");
    assert_eq!(lead.devices()[0].params.get("drive.json"), Some(&0.5));
    same_files(&saved(&read.project, dir), &files, "the song");
}

#[test]
fn an_id_or_a_count_that_is_not_a_whole_number_is_left_out_and_said() {
    let text = "chain 2 \"Lead\"\nstrip #2 chain.root=-1 chain.branch=1.5\nio midi-out #midi channel=2.5\n#2.midi -> #midi.notes\n";
    let read = super::read(text, Path::new("devices.chain")).expect("the text parses");
    assert_eq!(
        read.problems,
        [
            "devices.chain:2: the field `chain.root` of a strip: it is left out",
            "devices.chain:2: the field `chain.branch` of a strip: it is left out",
            "devices.chain:3: the field `channel` of a MIDI output: it is left out",
        ]
    );
}

#[test]
fn a_vca_over_a_part_from_outside_is_kept_by_the_file_of_the_vca() {
    let text = "chain 2 \"Rhythm\"\nvca #5\n#5 -> @\"T2#12.gain\"\n#5 -> @\"Nobody#9.gain\"\n";
    let read = super::read(text, Path::new("devices.chain")).expect("the text parses");
    assert_eq!(read.problems, Vec::<String>::new());
    let (mut rhythm, mut t2) = (json!({ "id": 5, "name": "Rhythm", "meta": { "vca": true } }), json!({ "id": 12, "name": "T2" }));
    let mut problems = Vec::new();
    super::settle(&mut [&mut rhythm, &mut t2], vec![(0, read.links)], &mut problems);
    assert_eq!(t2["meta"]["vcas"], json!([5]), "T2 is under the VCA");
    assert_eq!(problems, ["Rhythm: a wire to @\"Nobody#9.gain\" names no part of the project: it stays in the file and plays nothing"]);
    assert_eq!(rhythm["unresolved"], json!(["#5 -> @\"Nobody#9.gain\""]), "the record keeps the line");
}

#[test]
fn a_rename_writes_the_new_path_in_the_files_that_name_the_part_at_the_next_save() {
    let dir = Path::new("/song");
    let mut project = Project::default();
    project.parts.push(Arc::new(part(2, "Bass")));
    project.parts.push(Arc::new(part(3, "Reverb")));
    project.set_sends(2, &[Send { target: 3, level: -9.0, pre: false }]);
    let mut cache = crate::session::folder::PartCache::default();
    let reverb = |project: &Project, cache: &mut crate::session::folder::PartCache| {
        let layout = crate::session::folder::layout_cached(project, &json!({}), None, &SaveFolder::on_disk(dir, &Home::default()), cache).expect("a layout");
        String::from_utf8_lossy(&layout.files[Path::new("parts/Reverb/devices.chain")]).into_owned()
    };
    assert!(reverb(&project, &mut cache).contains("@\"Bass#s1\" -> #3\n"), "the path before the rename");
    Arc::make_mut(&mut project.parts[0]).name = "Low".into();
    assert!(reverb(&project, &mut cache).contains("@\"Low#s1\" -> #3\n"), "the path after the rename");
}

#[test]
fn a_producer_and_its_lane_wires_are_saved_in_devices_chain_and_read_back_as_they_were() {
    use crate::model::graph::{LaneName, ProducerRecord};
    use crate::model::{ClipLane, LaneId, TakeId};
    let dir = Path::new("/song");
    let mut lead = part(2, "Lead");
    for (id, name) in [(40, "Notes"), (42, "Voicing")] {
        let mut lane = ClipLane::new(LaneId::new(id), TakeId::new(id + 1), "midi".parse().expect("a kind"));
        lane.name = name.into();
        lead.lanes.push(lane.into());
    }
    let lane = |name: &str| LaneName { lane: name.into(), port: None };
    let record = ProducerRecord {
        place: 0,
        kind: "drop2".parse().expect("a kind"),
        params: json!({ "spread": 2 }).as_object().cloned().expect("an object"),
        seed: Some(7),
        reads: vec![lane("Notes")],
        store: Some(lane("Voicing")),
    };
    assert_eq!(lead.set_producers(vec![record.clone()]), Vec::<String>::new(), "each lane is found");
    let mut project = Project::default();
    project.parts.push(Arc::new(lead));
    let files = saved(&project, dir);
    let text = String::from_utf8_lossy(&files[Path::new("parts/Lead/devices.chain")]).into_owned();
    assert!(text.contains("producer drop2 #p1 spread=2 seed=7\n\"Notes\" -> #p1\n#p1 => \"Voicing\"\n"), "{text}");
    let part_json = String::from_utf8_lossy(&files[Path::new("parts/Lead/part.json")]).into_owned();
    assert!(!part_json.contains("drop2"), "devices.chain keeps the producer, not part.json:\n{part_json}");
    let read = read_from(&MemoryFiles::new(dir, files.clone()), &Home::default(), dir).expect("the song reads");
    assert_eq!(read.problems, Vec::<String>::new());
    assert_eq!(read.project.part(2).expect("Lead").producer_records(), [record]);
    same_files(&saved(&read.project, dir), &files, "the song");
}

#[test]
fn a_lane_strip_and_its_lane_wire_are_saved_in_devices_chain_and_read_back_as_they_were() {
    use crate::model::graph::LaneStripRecord;
    use crate::model::{ClipLane, LaneId, TakeId};
    let dir = Path::new("/song");
    let mut duo = part(2, "Duo");
    for (id, name) in [(40, "Gtr"), (42, "Room")] {
        let mut lane = ClipLane::new(LaneId::new(id), TakeId::new(id + 1), "audio".parse().expect("a kind"));
        lane.name = name.into();
        duo.lanes.push(lane.into());
    }
    let record = LaneStripRecord { place: 0, lanes: vec!["Room".into()], gain: -3.0, pan: 0.0, mute: true, solo: false };
    assert_eq!(duo.set_lane_strips(vec![record.clone()]), Vec::<String>::new(), "the lane is found");
    let mut project = Project::default();
    project.parts.push(Arc::new(duo));
    let files = saved(&project, dir);
    let text = String::from_utf8_lossy(&files[Path::new("parts/Duo/devices.chain")]).into_owned();
    assert!(text.contains("strip #l1 gain=-3dB mute=on\n") && text.contains("\"Room\" -> #l1\n"), "{text}");
    let read = read_from(&MemoryFiles::new(dir, files.clone()), &Home::default(), dir).expect("the song reads");
    assert_eq!(read.problems, Vec::<String>::new());
    assert_eq!(read.project.part(2).expect("Duo").lane_strip_records(), [record]);
    same_files(&saved(&read.project, dir), &files, "the song");
}

#[test]
fn a_split_of_the_kind_outs_opens_as_its_first_branch_in_series_and_is_said() {
    let dir = Path::new("/song");
    let mut files = saved(&song(), dir);
    let text = "chain 2 \"Lead\"\nstrip #1 chain.root=100 chain.branch=101\n  synth #20\n  outs #30\n    | Kick #31\n      eq #21\n    | Snare #32\n      eq #22\n";
    files.insert(PathBuf::from("parts/Lead/devices.chain"), Arc::from(text.as_bytes()));
    let read = read_from(&MemoryFiles::new(dir, files), &Home::default(), dir).expect("the song reads");
    let said: Vec<&String> = read.problems.iter().filter(|line| line.contains("outs")).collect();
    assert_eq!(said.len(), 1, "{:?}", read.problems);
    assert!(said[0].starts_with("Lead: the split #30 of the kind `outs` is gone"), "{}", said[0]);
    assert!(said[0].contains("the devices of the other branches, Snare (#22), play in series on the part now"), "{}", said[0]);
    assert!(said[0].contains("out2=@\"<part>\""), "{}", said[0]);
    let lead = read.project.part(2).expect("Lead");
    let kinds: Vec<&str> = lead.devices().iter().map(|d| d.kind.as_str()).collect();
    assert_eq!(kinds, ["synth", "eq", "eq"], "the first branch stays in series, and the devices of the other stay in the list");
    assert!(lead.chain().is_none_or(|chain| !chain.root.devices().is_empty()), "the chain still holds devices");
}
