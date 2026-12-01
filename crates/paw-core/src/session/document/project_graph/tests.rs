use paw_engine::Registry;
use paw_engine::backend::{BackendChoice, BackendOptions};
use serde_json::{Value, json};

use crate::model::{Id, Send};
use crate::session::{LaneOpts, NodePatch, PartChange, PartOpts, Session, WireEnd};

/// A song of Bass, Reverb, the bus Drums with a compressor, and the VCA
/// Beat over Bass. Bass sends to Reverb.
struct Song {
    session: Session,
    bass: Id,
    reverb: Id,
    drums: Id,
    beat: Id,
    compressor: Id,
}

fn song() -> Song {
    let backend = BackendOptions { backend: BackendChoice::Step, ..Default::default() };
    let mut session = Session::new(&backend, Registry::with_builtins()).expect("a session");
    let mut add = |name: &str| session.doc.part_add(PartOpts { name: Some(name.into()), ..PartOpts::default() }).expect("a part");
    let (bass, reverb, drums, beat) = (add("Bass"), add("Reverb"), add("Drums"), add("Beat"));
    let role = |role: &str| serde_json::from_value::<NodePatch>(json!({ "role": role })).expect("a patch");
    session.doc.node_set(drums, role("bus")).expect("a bus");
    session.doc.node_set(beat, role("vca")).expect("a VCA");
    let compressor = session.device_add(drums, "compressor", Default::default()).expect("a compressor");
    session.doc.part_set(bass, PartChange::Sends(vec![Send { target: reverb, level: -9.0, pre: false }])).expect("a send");
    session.doc.wire_add(&end(json!({ "node": beat })), &end(json!({ "node": bass, "param": "gain" }))).expect("a VCA wire");
    Song { session, bass, reverb, drums, beat, compressor }
}

fn end(value: Value) -> WireEnd {
    serde_json::from_value(value).expect("an end")
}

/// The wires of the project graph as JSON, each as one line
/// `from -> to kind default kept_in`.
fn wires(session: &mut Session) -> Vec<String> {
    let view = serde_json::to_value(session.doc.graph_project()).expect("JSON");
    let end = |end: &Value| {
        let mut words = Vec::new();
        for key in ["node", "lane", "device", "param", "port"] {
            if let Some(value) = end.get(key) {
                words.push(format!("{key}={}", value.as_str().map_or_else(|| value.to_string(), str::to_owned)));
            }
        }
        words.join(",")
    };
    view["wires"]
        .as_array()
        .expect("wires")
        .iter()
        .map(|wire| {
            let kept = wire.get("kept_in").map_or_else(|| "-".to_owned(), Value::to_string);
            format!("{} -> {} {} default={} kept_in={kept}", end(&wire["from"]), end(&wire["to"]), wire["kind"].as_str().unwrap_or("?"), wire["default"])
        })
        .collect()
}

fn revision(session: &mut Session) -> u64 {
    serde_json::to_value(session.doc.graph_project()).expect("JSON")["revision"].as_u64().expect("a revision")
}

#[test]
fn the_project_graph_gives_each_wire_with_its_kind_the_defaults_and_the_part_that_keeps_it() {
    let Song { mut session, bass, reverb, drums, beat, .. } = song();
    let master = session.doc.project.master.id();
    let send = session.doc.project.part(bass).and_then(|t| t.send_nodes().next().map(|(id, _)| id.get())).expect("a send node");
    let got = wires(&mut session);
    for want in [
        format!("node={bass} -> node={master} audio default=true kept_in=-"),
        format!("node={bass} -> node={send} audio default=false kept_in={bass}"),
        format!("node={send} -> node={reverb} audio default=false kept_in={reverb}"),
        format!("node={drums} -> node={master} audio default=true kept_in=-"),
        format!("node={beat} -> node={bass},param=gain control default=false kept_in={bass}"),
    ] {
        assert!(got.contains(&want), "the wire {want} in\n{}", got.join("\n"));
    }
    assert!(!got.iter().any(|wire| wire.starts_with(&format!("node={beat} -> node={master}"))), "a VCA plays into nothing:\n{}", got.join("\n"));

    session.doc.wire_add(&end(json!({ "node": bass })), &end(json!({ "node": drums }))).expect("an output");
    let got = wires(&mut session);
    let want = format!("node={bass} -> node={drums} audio default=false kept_in={drums}");
    assert!(got.contains(&want), "the kept output {want} in\n{}", got.join("\n"));
}

#[test]
fn a_side_chain_is_a_key_wire_into_the_device_that_wire_add_makes_and_wire_remove_takes_away() {
    let Song { mut session, bass, drums, compressor, .. } = song();
    let key = end(json!({ "device": compressor, "port": "key" }));
    assert!(session.doc.wire_add(&end(json!({ "node": bass, "port": "pre" })), &key).expect("a side-chain"), "a new wire");
    let device = session.doc.project.device(compressor).expect("the compressor");
    assert_eq!((device.sidechain, device.sidechain_pre), (Some(bass), true), "the compressor listens to Bass before its fader");
    let want = format!("node={bass},port=pre -> device={compressor},port=key key default=false kept_in={drums}");
    assert!(wires(&mut session).contains(&want), "the key wire {want}");

    assert!(session.doc.wire_remove(&end(json!({ "node": bass, "port": "pre" })), &key).expect("a removal"), "the wire went");
    assert_eq!(session.doc.project.device(compressor).and_then(|d| d.sidechain), None, "no side-chain");
    assert!(!session.doc.wire_remove(&end(json!({ "node": bass })), &key).expect("a removal"), "no wire to remove");
}

#[test]
fn a_wire_that_makes_a_loop_is_refused_with_the_names_of_the_parts() {
    let Song { mut session, bass, reverb, .. } = song();
    let Err(error) = session.doc.wire_add(&end(json!({ "node": reverb })), &end(json!({ "node": bass }))) else { panic!("a loop was added") };
    assert_eq!(format!("{error:#}"), "Reverb into Bass makes a loop: Bass, Reverb, Bass");
}

#[test]
fn the_revision_changes_when_a_wire_comes_and_not_when_a_gain_changes() {
    let Song { mut session, bass, drums, .. } = song();
    let first = revision(&mut session);
    assert_eq!(revision(&mut session), first, "no change, the same revision");
    let gain = serde_json::from_value::<NodePatch>(json!({ "gain": -6.0 })).expect("a patch");
    session.doc.node_set(bass, gain).expect("a gain");
    assert_eq!(revision(&mut session), first, "a gain moves no wire");
    session.doc.wire_add(&end(json!({ "node": bass })), &end(json!({ "node": drums }))).expect("an output");
    assert_ne!(revision(&mut session), first, "a new wire");
}

#[test]
fn a_curve_lane_is_a_control_wire_from_the_lane_to_a_parameter_of_its_part() {
    let Song { mut session, bass, drums, compressor, .. } = song();
    let opts = |value: Value| serde_json::from_value::<LaneOpts>(value).expect("lane options");
    let volume = session.lane_add(bass, opts(json!({ "target": "volume" }))).expect("a volume lane");
    let threshold = session.lane_add(drums, opts(json!({ "target": "param", "device": compressor, "param": "threshold" }))).expect("a lane");
    let got = wires(&mut session);
    for want in [
        format!("lane={volume} -> node={bass},param=gain control default=false kept_in={bass}"),
        format!("lane={threshold} -> device={compressor},param=threshold control default=false kept_in={drums}"),
    ] {
        assert!(got.contains(&want), "the wire {want} in\n{}", got.join("\n"));
    }
}

#[test]
fn a_producer_reads_its_lane_and_its_store_wire_gives_the_derived_lane() {
    let Song { mut session, reverb, .. } = song();
    let spec = json!({ "title": "Drop 2", "tier": "bake" });
    session.doc.kinds.put("producer", "drop2", Some(spec), Some("paw.producers".into())).expect("a producer kind");
    session.clip_add(reverb, crate::session::ClipOpts { length: Some(4.0), ..Default::default() }).expect("a clip");
    let text = session.part_graph_text(reverb).expect("a text");
    let applied = session.part_graph_apply(reverb, &format!("{text}producer drop2 #p1\n\"Notes\" -> #p1\n#p1 => \"Voicing\"\n"), Default::default()).expect("an apply");
    assert!(applied.applied, "{applied:?}");
    let part = session.doc.project.part(reverb).expect("Reverb");
    let mut clip_lanes = part.clip_lanes().map(|lane| lane.id.get()).collect::<Vec<_>>().into_iter();
    let (notes, voicing) = (clip_lanes.next().expect("Notes"), clip_lanes.next().expect("Voicing"));
    let (producer, _) = part.graph.producers().next().expect("a producer");
    let producer = producer.get();
    let got = wires(&mut session);
    for want in [
        format!("lane={notes} -> node={producer} notes default=false kept_in={reverb}"),
        format!("node={producer} -> lane={voicing} notes default=false kept_in={reverb}"),
    ] {
        assert!(got.contains(&want), "the wire {want} in\n{}", got.join("\n"));
    }
    let view = serde_json::to_value(session.doc.graph_project()).expect("JSON");
    let stores: Vec<&Value> = view["wires"].as_array().expect("wires").iter().filter(|wire| wire.get("store").is_some()).collect();
    assert_eq!(stores.len(), 1, "one store wire");
    assert_eq!(stores[0]["to"]["lane"], json!(voicing), "it ends at the derived lane");
}

#[test]
fn each_further_output_pair_of_a_device_is_a_port_that_a_wire_takes_to_a_bus() {
    let Song { mut session, bass, reverb, drums, .. } = song();
    let kit = session.device_add(bass, "drums", Default::default()).expect("a kit");
    let port = |pair: u32| end(json!({ "device": kit, "port": format!("out{pair}") }));
    for (pair, bus) in [(2, drums), (3, reverb)] {
        assert!(session.doc.wire_add(&port(pair), &end(json!({ "node": bus }))).expect("a wire from a port"), "a new wire");
        assert_eq!(session.doc.project.device(kit).and_then(|d| d.outputs.get(&pair).copied()), Some(bus), "pair {pair} plays into its bus");
    }
    let got = wires(&mut session);
    for (pair, bus) in [(2, drums), (3, reverb)] {
        let want = format!("device={kit},port=out{pair} -> node={bus} audio default=false kept_in={bass}");
        assert!(got.contains(&want), "the wire {want} in\n{}", got.join("\n"));
    }
    assert!(!session.doc.wire_add(&port(2), &end(json!({ "node": drums }))).expect("the same wire"), "no change");
    assert!(session.doc.wire_remove(&port(2), &end(json!({ "node": drums }))).expect("a removal"), "the wire went");
    let outputs = session.doc.project.device(kit).map(|d| d.outputs.clone()).unwrap_or_default();
    assert_eq!(outputs.into_iter().collect::<Vec<_>>(), [(3, reverb)], "only the second port is wired now");
    assert!(!session.doc.wire_remove(&port(2), &end(json!({ "node": drums }))).expect("no wire"), "nothing to remove");
}

#[test]
fn a_wire_from_a_port_that_would_make_a_loop_or_play_into_its_own_part_is_refused() {
    let Song { mut session, bass, reverb, .. } = song();
    let kit = session.device_add(reverb, "drums", Default::default()).expect("a kit");
    let port = end(json!({ "device": kit, "port": "out2" }));
    let Err(own) = session.doc.wire_add(&port, &end(json!({ "node": reverb }))) else { panic!("a pair played into its own part") };
    assert!(format!("{own:#}").contains("own part"), "{own:#}");
    let Err(looped) = session.doc.wire_add(&port, &end(json!({ "node": bass }))) else { panic!("a loop was added") };
    assert!(format!("{looped:#}").contains("loop"), "{looped:#}");
    let Err(bad) = session.doc.wire_add(&end(json!({ "device": kit, "port": "main" })), &end(json!({ "node": bass }))) else { panic!("a bad port") };
    assert!(format!("{bad:#}").contains("further output pairs"), "{bad:#}");
}
