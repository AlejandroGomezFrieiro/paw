use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::model::graph::{Arrow, End, PortRef, Role, Wire};
use crate::model::nest::tests::{add_nest, nest_clip, song};
use crate::model::{AutoMode, DeviceInst, Send};

fn part(id: Id, name: &str) -> Part {
    with(Part::new(id), |p| p.name = name.into())
}

fn with(mut part: Part, change: impl FnOnce(&mut Part)) -> Part {
    change(&mut part);
    part
}

/// A song of 200 parts: 20 groups of 8 parts, 10 returns that the first
/// part of each group sends to, and 10 VCAs over the second part of each
/// group.
fn big_song() -> Project {
    let mut parts = Vec::new();
    for g in 0..20u64 {
        let group = 1000 + g;
        parts.push(part(group, "Group").with_role(Role::Bus));
        for m in 0..8u64 {
            let id = group * 10 + m;
            let mut member = with(part(id, "Member").with_volume(-3.0), |p| p.parent = Some(group));
            if m == 0 {
                member.hold_routes(None, &[Send { target: 3000 + g % 10, level: -9.0, pre: g % 2 == 0 }]);
            }
            if m == 1 {
                member = member.with_vcas(&[4000 + g % 10]);
            }
            parts.push(member);
        }
    }
    parts.extend((0..10).map(|r| part(3000 + r, "Return")));
    parts.extend((0..10).map(|v| part(4000 + v, "VCA").with_role(Role::Vca)));
    project(parts)
}

fn project(parts: Vec<Part>) -> Project {
    let mut project = Project::default();
    project.parts.extend(parts.into_iter().map(Arc::new));
    assert_eq!(project.settle_routes(), Vec::<String>::new(), "each route has its target");
    project
}

#[test]
fn on_200_parts_compose_reads_only_the_parts_that_changed() {
    let mut song = big_song();
    assert_eq!(song.parts.len(), 200);
    let first = compose(&song, None);
    assert_eq!(first.stats(), ComposeStats { parts: 201, order: true, mix: true }, "the first compose reads all");

    let same = compose(&song, Some(&first));
    assert_eq!(same.stats(), ComposeStats { parts: 0, order: false, mix: false }, "no change");

    song.part_mut(10_001).unwrap().set_volume(-6.0);
    let fader = compose(&song, Some(&same));
    assert_eq!(fader.stats(), ComposeStats { parts: 1, order: false, mix: true }, "a fader");

    song.set_output(10_002, Some(3005));
    let output = compose(&song, Some(&fader));
    assert_eq!(output.stats(), ComposeStats { parts: 1, order: true, mix: true }, "an output: its target, which holds the wire");
    assert_eq!(output, compose(&song, None), "and the same graph as one composed from nothing");
}

#[test]
fn a_nest_feeds_the_part_that_places_it_and_a_stem_its_own_row() {
    let mut p = song(10);
    add_nest(&mut p, 10, "Ballad", Vec::new());
    let mut stems = part(2, "Stems");
    stems.clips.push(nest_clip(3, 10, 32.0, json!({ "part": 12 })));
    p.parts.push(Arc::new(stems));
    let mut lost = part(20, "Lost");
    lost.nest = Some(NestId(10));
    lost.hold_routes(Some(1), &[]);
    p.parts.push(Arc::new(lost));
    p.settle_routes();
    let graph = compose(&p, None);
    let output_of = |part: Id| {
        graph.edges().iter().find_map(|e| match e {
            Edge::Output { from, to } if graph.part_of(*from) == Some(part) => Some(to.and_then(|n| graph.part_of(n))),
            _ => None,
        })
    };
    assert_eq!(output_of(11), Some(Some(1)), "the master of the nest plays into the row of its clip");
    assert_eq!(output_of(12), Some(Some(2)), "the stem plays into the row of its stem clip");
    assert_eq!(output_of(20), Some(Some(1)), "a nest part may play into a part of the song");
}

#[test]
fn a_wire_that_a_lane_keeps_plays_nothing() {
    let p = project(vec![part(1, "Bass"), part(2, "Pad")]);
    let graph = compose(&p, None);
    let mut piece = graph.pieces[&2].clone();
    let mut pad = (*piece.graph).clone();
    let head = |id: Id| PortRef { end: End::Node(graph.head_of(id).unwrap()), port: None };
    pad.wires.push(Wire { from: head(1), to: head(2), arrow: Arrow::Store });
    piece.read = Arc::new(Read::of(&piece.part, &pad, false));
    let mut pieces = graph.pieces.clone();
    pieces.insert(2, piece);
    let index = Index::of(&pieces, &graph.screen);
    let resolver = Resolver { pieces: &pieces, placements: &graph.placements, index: &index, master: graph.master() };
    let bass = graph.head_of(1).unwrap();
    let to_master = Edge::Output { from: bass, to: graph.head_of(0) };
    assert!(resolver.edges().contains(&to_master), "Bass still plays into the master: {:?}", resolver.edges());
}

#[test]
fn a_side_chain_and_a_further_output_are_edges_of_the_strips_of_their_devices() {
    let device = |id: Id, change: &dyn Fn(&mut DeviceInst)| {
        let mut d: DeviceInst =
            serde_json::from_value(json!({ "id": id, "kind": "compressor", "bypass": false, "params": {} })).unwrap();
        change(&mut d);
        Arc::new(d)
    };
    let p = project(vec![
        part(1, "Bass").with_devices(vec![device(10, &|d| d.sidechain = Some(2))]),
        part(2, "Kit").with_devices(vec![device(20, &|d| { d.outputs.insert(2, 3); })]),
        part(3, "Toms").with_devices(vec![device(30, &|d| d.sidechain = Some(0)), device(31, &|d| d.sidechain = Some(3))]),
    ]);
    let graph = compose(&p, None);
    let head = |id: Id| graph.head_of(id).unwrap();
    let edges = graph.edges();
    let keyed = |device: Id| edges.iter().any(|e| matches!(e, Edge::Key { device: d, .. } if d.get() == device));
    assert!(!keyed(30) && !keyed(31), "a key from the master or from the part itself is no edge: {edges:?}");
    assert!(edges.contains(&Edge::Key { from: head(2), device: NodeId::new(10), to: head(1), pre: false }), "{edges:?}");
    assert!(edges.contains(&Edge::Out { from: head(2), device: NodeId::new(20), pair: 2, to: head(3) }), "{edges:?}");
}

#[test]
fn the_master_of_a_subproject_keys_a_device_of_the_song_and_plays_a_further_output() {
    let device = |id: Id, change: &dyn Fn(&mut DeviceInst)| {
        let mut d: DeviceInst =
            serde_json::from_value(json!({ "id": id, "kind": "compressor", "bypass": false, "params": {} })).unwrap();
        change(&mut d);
        Arc::new(d)
    };
    let mut p = project(vec![
        part(1, "Bass").with_devices(vec![device(30, &|d| d.sidechain = Some(11))]),
        part(2, "Drums"),
        part(3, "Reverb"),
    ]);
    add_nest(&mut p, 10, "Drums", Vec::new());
    let drums = p.parts.iter().position(|t| t.id() == 2).unwrap();
    Arc::make_mut(&mut p.parts[drums]).clips.push(nest_clip(5, 10, 0.0, json!("master")));
    let nest_master = p.parts.iter().position(|t| t.id() == 11).unwrap();
    let master = (*p.parts[nest_master]).clone().with_devices(vec![device(40, &|d| { d.outputs.insert(3, 3); })]);
    p.parts[nest_master] = Arc::new(master);
    p.mark_roots();
    assert_eq!(p.part(11).and_then(|t| t.role()), Some(Role::Master), "the master of the subproject has a master head");
    let graph = compose(&p, None);
    let head = |id: Id| graph.head_of(id).unwrap();
    let edges = graph.edges();
    assert!(edges.contains(&Edge::Key { from: head(11), device: NodeId::new(30), to: head(1), pre: false }), "{edges:?}");
    assert!(edges.contains(&Edge::Out { from: head(11), device: NodeId::new(40), pair: 3, to: head(3) }), "{edges:?}");
    insta::assert_snapshot!(graph_text(&graph));
}

/// The composed graph as text, one line for each node of the order, edge
/// and fader: a head is named by its part, another node by its id.
fn graph_text(graph: &ProjectGraph) -> String {
    use std::fmt::Write as _;
    let name = |node: NodeId| match graph.part_of(node).and_then(|id| graph.part(id)) {
        Some(part) if graph.head_of(part.id()) == Some(node) => part.name.clone(),
        _ => format!("#{}", node.get() & 0xfff),
    };
    let mut out = String::from("order\n");
    for node in graph.order().iter() {
        let _ = writeln!(out, "  {}", name(*node));
    }
    out.push_str("edges\n");
    for edge in graph.edges().iter() {
        let _ = match edge {
            Edge::Output { from, to } => writeln!(out, "  {} -> {}", name(*from), to.map_or("nowhere".into(), name)),
            Edge::Send { from, to, level_db, pre, .. } => {
                writeln!(out, "  {} -> {} send {level_db} dB{}", name(*from), name(*to), if *pre { " pre" } else { "" })
            }
            Edge::Key { from, device, to, pre } => {
                writeln!(out, "  {} -> {} key of device {}{}", name(*from), name(*to), device.get(), if *pre { " pre" } else { "" })
            }
            Edge::Out { from, device, pair, to } => {
                writeln!(out, "  {} -> {} pair {pair} of device {}", name(*from), name(*to), device.get())
            }
        };
    }
    out.push_str("faders\n");
    for (node, mix) in graph.mix().iter() {
        let flags = [(mix.mute, " mute"), (mix.quiet, " quiet")].iter().filter(|(on, _)| *on).map(|(_, f)| *f).collect::<String>();
        let _ = writeln!(out, "  {} {} dB pan {}{flags}", name(*node), mix.gain_db, mix.pan);
    }
    out.push_str("inserts\n");
    for piece in graph.pieces.values() {
        let Some(strip) = piece.graph.head_node().and_then(|node| node.body.strip()) else { continue };
        let devices = strip.inserts.devices.iter().map(|d| format!(" {} {}", d.kind, d.id)).collect::<String>();
        let chain = if strip.inserts.chain.is_some() { " chain" } else { "" };
        let _ = writeln!(out, "  {}{devices}{chain} automation {:?}", piece.part.name, strip.automation);
    }
    out
}

#[test]
fn a_song_with_a_group_a_vca_a_return_a_key_and_a_solo_composes_the_graph_of_the_snapshot() {
    let device = |id: Id, change: &dyn Fn(&mut DeviceInst)| {
        let mut d: DeviceInst =
            serde_json::from_value(json!({ "id": id, "kind": "compressor", "bypass": false, "params": {} })).unwrap();
        change(&mut d);
        Arc::new(d)
    };
    let p = project(vec![
        part(1, "Drums").with_volume(-2.0).with_role(Role::Bus),
        with(part(2, "Kit").with_devices(vec![device(10, &|d| { d.outputs.insert(2, 3); })]), |p| p.parent = Some(1)),
        with(part(3, "Toms").with_vcas(&[9]), |p| p.parent = Some(1)),
        with(part(4, "Bass").with_volume(-1.0).with_vcas(&[9]), |p| p.hold_routes(None, &[Send { target: 5, level: -12.0, pre: true }])),
        part(5, "Reverb"),
        part(6, "Pad").with_devices(vec![device(20, &|d| d.sidechain = Some(2))]).with_solo(true).with_automation(AutoMode::Touch),
        part(9, "Low").with_volume(-6.0).with_mute(false).with_role(Role::Vca),
    ]);
    let graph = compose(&p, None);
    insta::assert_snapshot!(graph_text(&graph));
}

/// The folders of the songs of the mix of the render gate, as paw saved
/// them before the part graph was the truth (`tests/render-gate/folders`).
fn corpus_folders() -> Vec<std::path::PathBuf> {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/render-gate/folders");
    let mut folders: Vec<_> = std::fs::read_dir(&root)
        .expect("the folders of the corpus")
        .map(|entry| entry.expect("a folder of the corpus").path())
        .collect();
    folders.sort();
    folders
}

#[test]
fn each_song_of_the_corpus_composes_the_graph_of_its_snapshot() {
    let folders = corpus_folders();
    assert_eq!(folders.len(), 11, "the songs of the mix of the render gate");
    for folder in folders {
        let song = folder.file_name().and_then(|n| n.to_str()).expect("a song name").to_owned();
        let read = crate::session::folder::read(&crate::session::folder::Home::default(), &folder)
            .unwrap_or_else(|e| panic!("{song} reads: {e:#}"));
        assert_eq!(read.project.validate_mix(&[]).map_err(|e| e.to_string()), Ok(()), "{song}: the mix obeys its rules");
        let graph = compose(&read.project, None);
        insta::assert_snapshot!(format!("corpus_{song}"), graph_text(&graph));
    }
}

fn song_with_master_id(id: Id) -> Project {
    let mut song = project(vec![part(1, "Bass"), part(2, "Lead")]);
    Arc::make_mut(&mut song.master).ids_mut(&mut |field, old| {
        if field.own && field.kind == crate::model::walk::IdKind::Part {
            *old = id;
        }
    });
    song
}

#[test]
fn a_song_whose_master_has_another_id_is_valid_survives_a_file_and_composes_with_that_master_last() {
    let song = song_with_master_id(900);
    assert_eq!(song.master.id(), 900);
    song.validate().unwrap();

    let file = serde_json::to_value(&song).unwrap();
    let again: Project = serde_json::from_value(file).unwrap();
    assert_eq!(again.master.id(), 900, "the load keeps the id of the master");
    again.validate().unwrap();

    let graph = compose(&again, None);
    assert_eq!(graph.master(), 900);
    assert_eq!(graph.screen(), [1, 2, 900]);
    assert!(graph.master_head().is_some(), "the master has a head that plays");
}
