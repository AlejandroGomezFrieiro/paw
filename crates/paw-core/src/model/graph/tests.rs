use std::str::FromStr;
use std::sync::Arc;

use serde_json::{Value, json};

use super::today::Today;
use super::*;
use crate::model::walk::IdKind;
use crate::model::{AutoMode, ClipLane, DeviceInst, MidiOutput, Part, Project, Send};

fn part(id: Id, name: &str) -> Part {
    Part { name: name.into(), ..Part::new(id) }
}

#[test]
fn a_part_that_takes_a_new_id_in_a_walk_of_its_ids_gives_its_head_the_new_id() {
    let mut bass = part(1, "Bass").with_volume(-6.0);
    bass.ids_mut(&mut |field, id| {
        if field.own && field.kind == IdKind::Part {
            *id = 7;
        }
    });
    assert_eq!(bass.graph.head, Some(NodeId::new(7)));
    assert_eq!(bass.graph.nodes.keys().copied().collect::<Vec<_>>(), [NodeId::new(7)]);
    assert_eq!(bass.volume(), -6.0);
}

#[test]
fn a_part_whose_head_is_a_vca_refuses_a_device_and_keeps_none() {
    let mut low = part(1, "Low");
    let vca = Node { id: NodeId::new(1), name: String::new(), mute: false, body: Body::Vca(Vca { gain_db: 0.0, solo: false }) };
    low.graph = Arc::new(PartGraph::with_head(vca));
    let Err(error) = low.devices_mut() else { panic!("a VCA took a device") };
    assert_eq!(error.to_string(), "Low is a VCA, and a VCA has no devices");
    low.retain_devices(|_| false);
    assert!(low.devices().is_empty());
}

#[test]
fn the_marks_of_today_in_the_meta_of_a_part_are_the_role_and_the_vca_wires_of_its_head() {
    let mut value = serde_json::to_value(part(2, "Kick")).unwrap();
    value["meta"] = json!({ "vcas": [1], "group_head": true, "note": "kept" });
    let kick: Part = serde_json::from_value(value).unwrap();
    assert_eq!((kick.role(), kick.vcas().collect::<Vec<_>>()), (Some(Role::Bus), vec![1]));
    assert_eq!(Value::Object(kick.meta.clone()), json!({ "note": "kept" }), "the graph holds the marks");
    let saved = serde_json::to_value(&kick).unwrap();
    assert_eq!(saved["meta"], json!({ "group_head": true, "note": "kept", "vcas": [1] }));
}

#[test]
fn a_part_with_devices_or_under_a_vca_does_not_become_a_vca() {
    let Err(error) = part(1, "Bass").with_devices(vec![Arc::new(device(10))]).set_role(Role::Vca) else {
        panic!("a part with devices became a VCA")
    };
    assert_eq!(error.to_string(), "Bass has devices, and a VCA has none: remove them first");
    let Err(error) = part(2, "Kick").with_vcas(&[1]).set_role(Role::Vca) else { panic!("a member became a VCA") };
    assert_eq!(error.to_string(), "Kick is in a VCA, and a VCA cannot be put under a VCA");
    let Err(error) = part(3, "Rhythm").with_role(Role::Vca).add_vca(NodeId::new(1)) else { panic!("a VCA went under a VCA") };
    assert_eq!(error.to_string(), "Rhythm is a VCA, and a VCA cannot be put under a VCA");
}

#[test]
fn a_copy_with_a_new_id_has_a_head_of_its_own() {
    let source = part(1, "Bass");
    let mut copy = source.clone();
    copy.set_id(2);
    assert_eq!((source.graph.head, copy.graph.head), (Some(NodeId::new(1)), Some(NodeId::new(2))));
}

fn project(parts: Vec<Part>) -> Project {
    let mut project = Project::default();
    project.parts.extend(parts.into_iter().map(Arc::new));
    assert_eq!(project.settle_routes(), Vec::<String>::new(), "each route has its target");
    project
}

/// `part` with the output and the sends of a file.
fn routed(mut part: Part, output: Option<Id>, sends: &[Send]) -> Part {
    part.hold_routes(output, sends);
    part
}

fn device(id: Id) -> DeviceInst {
    serde_json::from_value(json!({ "id": id, "kind": "compressor", "bypass": false, "params": {} })).unwrap()
}

/// The part graph of part `id` of `project`.
fn graph_of(project: &Project, id: Id) -> PartGraph {
    let part = project.all_parts().find(|t| t.id == id).unwrap();
    Today::of(project).graph(part)
}

fn head(project: &Project, id: Id) -> Node {
    graph_of(project, id).head_node().unwrap().clone()
}

fn strip(node: &Node) -> &Strip {
    match &node.body {
        Body::Strip(strip) | Body::Bus(strip) | Body::Master(strip) => strip,
        other => panic!("not a strip: {other:?}"),
    }
}

fn node_end(id: NodeId, port: Option<Port>) -> PortRef {
    PortRef { end: End::Node(id), port }
}

fn wire(from: PortRef, to: PortRef) -> Wire {
    Wire { from, to, arrow: Arrow::Live }
}

#[test]
fn the_fader_pan_solo_and_mute_of_a_part_go_to_its_head_strip() {
    let p = project(vec![part(1, "Bass").with_volume(-6.0).with_pan(0.5).with_solo(true).with_mute(true)]);
    let node = head(&p, 1);
    assert_eq!((node.name.as_str(), node.mute), ("Bass", true));
    let Body::Strip(strip) = &node.body else { panic!("a strip: {:?}", node.body) };
    assert_eq!((strip.gain_db, strip.pan, strip.solo), (-6.0, 0.5, true));
}

#[test]
fn the_devices_chain_automation_mode_and_attribute_map_go_to_the_inserts_of_the_head() {
    let synth = Arc::new(device(10));
    let chain = Arc::new(crate::model::Chain::serial([], &mut || NodeId::new(99)));
    let attr_map: crate::attr_map::AttrMap = serde_json::from_value(json!({})).unwrap();
    let p = project(vec![part(1, "Bass").with_devices(vec![synth.clone()]).with_chain(Some(chain.clone())).with_automation(AutoMode::Latch).with_attr_map(Some(attr_map.clone()))]);
    let node = head(&p, 1);
    let strip = strip(&node);
    assert!(Arc::ptr_eq(&strip.inserts.devices[0], &synth), "the same device, with its state");
    assert!(strip.inserts.chain.as_ref().is_some_and(|c| Arc::ptr_eq(c, &chain)), "the same chain");
    assert_eq!((strip.automation, strip.attr_map.as_ref()), (AutoMode::Latch, Some(&attr_map)));
}

#[test]
fn an_output_to_the_default_is_no_wire_and_another_output_is_a_wire_in_its_target() {
    let drums = part(1, "Drums").with_role(Role::Bus);
    let kick = routed(Part { parent: Some(1), ..part(2, "Kick") }, Some(1), &[]);
    let snare = routed(Part { parent: Some(1), ..part(3, "Snare") }, None, &[]);
    let bass = routed(part(4, "Bass"), Some(1), &[]);
    let p = project(vec![drums, kick, snare, bass]);
    let to_drums = graph_of(&p, 1).wires;
    assert_eq!(
        to_drums,
        vec![wire(node_end(NodeId::new(4), None), node_end(NodeId::new(1), None))],
        "Kick goes to its group by default; Bass, outside the group, needs a wire"
    );
    let to_master = graph_of(&p, 0).wires;
    assert_eq!(
        to_master,
        vec![wire(node_end(NodeId::new(3), None), node_end(NodeId::new(0), None))],
        "Snare is in the group but plays into the master, as today"
    );
}

#[test]
fn a_send_is_a_send_node_that_the_head_feeds_and_a_wire_in_its_target() {
    let bass = routed(part(1, "Bass"), None, &[Send { target: 2, level: -9.0, pre: true }]);
    let p = project(vec![bass, part(2, "Reverb")]);
    let bass = graph_of(&p, 1);
    let (&send, node) = bass.nodes.iter().find(|(_, n)| matches!(n.body, Body::Send(_))).unwrap();
    assert_eq!(node.body, Body::Send(SendNode { level_db: -9.0, pre: true }));
    assert_eq!(bass.wires, vec![wire(node_end(NodeId::new(1), None), node_end(send, None))]);
    assert_eq!(graph_of(&p, 2).wires, vec![wire(node_end(send, None), node_end(NodeId::new(2), None))]);
}

#[test]
fn a_side_chain_is_a_wire_into_the_key_of_the_device_and_a_further_output_a_wire_into_its_target() {
    let mut comp = device(10);
    comp.sidechain = Some(2);
    comp.sidechain_pre = true;
    let mut kit = device(20);
    kit.outputs.insert(2, 3);
    let p = project(vec![
        part(1, "Bass").with_devices(vec![Arc::new(comp)]),
        part(2, "Kit").with_devices(vec![Arc::new(kit)]),
        part(3, "Toms"),
    ]);
    assert_eq!(
        graph_of(&p, 1).wires,
        vec![wire(node_end(NodeId::new(2), Some(Port::Pre)), node_end(NodeId::new(10), Some(Port::Key)))]
    );
    assert_eq!(
        graph_of(&p, 3).wires,
        vec![wire(node_end(NodeId::new(20), Some(Port::Pair(2))), node_end(NodeId::new(3), None))]
    );
}

#[test]
fn a_midi_output_is_an_io_node_that_the_head_feeds() {
    let out = MidiOutput { port: "Synth".into(), channel: Some(2), form: Default::default(), members: None };
    let mut lead = part(1, "Lead");
    lead.set_midi_output(Some(out.clone()));
    let p = project(vec![lead]);
    let lead = graph_of(&p, 1);
    let (&io, node) = lead.nodes.iter().find(|(_, n)| matches!(n.body, Body::Io(_))).unwrap();
    assert_eq!(node.body, Body::Io(Io { kind: IoKind::MidiOut(out) }));
    assert_eq!(lead.wires, vec![wire(node_end(NodeId::new(1), Some(Port::Midi)), node_end(io, Some(Port::Notes)))]);
}

#[test]
fn a_clip_lane_feeds_the_head_and_a_midi_lane_feeds_its_notes() {
    let lane = |id: u64, kind: &str| {
        Arc::new(ClipLane::new(LaneId::new(id), crate::model::TakeId::new(id + 1), FromStr::from_str(kind).unwrap()))
    };
    let p = project(vec![Part { clip_lanes: vec![lane(5, "midi"), lane(7, "audio")], ..part(1, "Bass") }]);
    let from = |id: u64| PortRef { end: End::Lane(LaneId::new(id)), port: None };
    assert_eq!(
        graph_of(&p, 1).wires,
        vec![wire(from(5), node_end(NodeId::new(1), Some(Port::Notes))), wire(from(7), node_end(NodeId::new(1), None))]
    );
}

#[test]
fn the_head_is_the_master_for_a_root_a_vca_for_a_vca_and_a_bus_for_a_group_or_a_return() {
    let p = project(vec![
        part(1, "Rhythm").with_volume(-3.0).with_solo(true).with_role(Role::Vca),
        part(2, "Drums").with_role(Role::Bus),
        part(3, "Keys"),
        Part { parent: Some(3), ..part(4, "Piano") },
        part(5, "Reverb"),
        routed(part(6, "Vocal"), None, &[Send { target: 5, level: 0.0, pre: false }]),
    ]);
    let roles: Vec<&str> = [0, 1, 2, 3, 5, 6]
        .iter()
        .map(|id| match head(&p, *id).body {
            Body::Master(_) => "master",
            Body::Vca(_) => "vca",
            Body::Bus(_) => "bus",
            Body::Strip(_) => "strip",
            Body::Send(_) | Body::Io(_) => "other",
        })
        .collect();
    assert_eq!(roles, ["master", "vca", "bus", "bus", "bus", "strip"], "master, vca, group, parent, return, strip");
    assert_eq!(head(&p, 1).body, Body::Vca(Vca { gain_db: -3.0, solo: true }));
}

#[test]
fn each_vca_of_a_part_is_a_control_wire_to_the_gain_of_its_head() {
    let p = project(vec![
        part(1, "Rhythm").with_role(Role::Vca),
        part(2, "Kick").with_vcas(&[1, 9]),
    ]);
    let to = PortRef { end: End::Param(NodeId::new(2), gain_param()), port: None };
    assert_eq!(graph_of(&p, 2).wires, vec![wire(node_end(NodeId::new(1), None), to)], "a VCA that is gone is no wire");
}

#[test]
fn arm_input_monitor_and_frozen_stay_on_the_part_and_change_no_graph() {
    let plain = project(vec![part(1, "Vocal")]);
    let held = project(vec![Part {
        armed: true,
        monitor: true,
        input: Some("1/2".parse().unwrap()),
        meta: json!({ "frozen": { "file": "a.wav" } }).as_object().unwrap().clone(),
        ..part(1, "Vocal")
    }]);
    assert_eq!(graph_of(&held, 1), graph_of(&plain, 1));
}

#[test]
fn the_nearest_ancestor_with_a_strip_or_a_bus_is_the_default_feed() {
    let parents = [(1, None), (2, Some(1)), (3, Some(2)), (4, Some(3))];
    let parent_of = |id: Id| parents.iter().find(|(p, _)| *p == id).and_then(|(_, parent)| *parent);
    assert_eq!(default_feed(4, 4, parent_of, |id| id == 1, 0), 1, "a folder in between is passed over");
    assert_eq!(default_feed(4, 4, parent_of, |id| id == 3, 0), 3);
    assert_eq!(default_feed(4, 4, parent_of, |_| false, 0), 0, "no group: the root");
    assert_eq!(default_feed(1, 4, parent_of, |_| true, 0), 0, "no parent: the root");
}
