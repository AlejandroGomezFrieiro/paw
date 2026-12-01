use std::sync::Arc;

use serde_json::{Value, json};

use super::*;
use crate::model::walk::IdKind;
use crate::model::{LaneBase, LaneId};
use paw_types::stream::{Join, Prop, StreamType};
use crate::model::{AutoMode, DeviceInst, MidiOutput, Part, Project, Send};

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
fn a_part_with_devices_lane_strips_or_under_a_vca_does_not_become_a_vca() {
    let Err(error) = part(1, "Bass").with_devices(vec![Arc::new(device(10))]).set_role(Role::Vca) else {
        panic!("a part with devices became a VCA")
    };
    assert_eq!(error.to_string(), "Bass has devices, and a VCA has none: remove them first");
    let Err(error) = part(2, "Kick").with_vcas(&[1]).set_role(Role::Vca) else { panic!("a member became a VCA") };
    assert_eq!(error.to_string(), "Kick is in a VCA, and a VCA cannot be put under a VCA");
    let Err(error) = part(3, "Rhythm").with_role(Role::Vca).add_vca(NodeId::new(1)) else { panic!("a VCA went under a VCA") };
    assert_eq!(error.to_string(), "Rhythm is a VCA, and a VCA cannot be put under a VCA");
    let mut duo = part(4, "Duo");
    duo.give_lane_strip(crate::model::LaneId::new(9)).expect("a place");
    let Err(error) = duo.set_role(Role::Vca) else { panic!("a part with a lane strip became a VCA") };
    assert_eq!(error.to_string(), "Duo has lane strips, and a VCA plays no lanes: `:lane.strip off` takes them away");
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
    PartGraph::clone(&project.all_parts().find(|t| t.id == id).unwrap().graph)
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
    assert!(node.mute, "the head is muted");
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
fn the_head_of_a_root_part_is_the_master_and_a_part_keeps_the_role_of_its_head() {
    let p = project(vec![
        part(1, "Rhythm").with_volume(-3.0).with_solo(true).with_role(Role::Vca),
        part(2, "Drums").with_role(Role::Bus),
        part(3, "Keys"),
        Part { parent: Some(3), ..part(4, "Piano") },
    ]);
    let roles: Vec<&str> = [0, 1, 2, 3].iter().map(|id| head(&p, *id).body.role()).collect();
    assert_eq!(roles, ["master", "VCA", "bus", "strip"], "master, vca, bus, a strip with a child");
    assert_eq!(head(&p, 1).body, Body::Vca(Vca { gain_db: -3.0, solo: true }));
}

#[test]
fn arm_input_monitor_and_frozen_stay_on_the_lanes_and_change_no_graph() {
    let plain = project(vec![part(1, "Vocal")]);
    let mut vocal = Part { meta: json!({ "frozen": { "file": "a.wav" } }).as_object().unwrap().clone(), ..part(1, "Vocal") };
    let mut ids = 50..;
    let (lane, _) = vocal.lane_for(crate::model::arm::Records::Audio, &mut || ids.next().unwrap());
    lane.arm = crate::model::arm::Arm { armed: true, monitor: true, input: Some(crate::model::arm::LaneInput::Audio("1/2".parse().unwrap())) };
    let held = project(vec![vocal]);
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

#[test]
fn a_further_output_of_a_device_into_a_vca_is_left_out_with_a_line() {
    let mut kit = device(20);
    kit.outputs.insert(2, 2);
    kit.outputs.insert(3, 3);
    let mut p = project(vec![
        part(1, "Kit").with_devices(vec![Arc::new(kit)]),
        part(2, "Rhythm").with_role(Role::Vca),
        part(3, "Toms"),
    ]);
    assert_eq!(
        p.keep_the_mix_rules(),
        ["Kit: output pair 2 of device 20 plays into Rhythm, a VCA, which takes no sound: it is left out"]
    );
    let outputs = p.part(1).unwrap().devices()[0].outputs.clone();
    assert_eq!(outputs.into_iter().collect::<Vec<_>>(), [(3, 3)], "the output into a strip stays");
    assert!(p.validate_mix(&[]).is_ok());
}

#[test]
fn the_master_of_a_subproject_that_a_file_gives_a_bus_is_a_master_with_a_line() {
    let mut p = project(vec![part(1, "Bass")]);
    crate::model::nest::tests::add_nest(&mut p, 10, "Drums", Vec::new());
    let at = p.parts.iter().position(|t| t.id() == 11).unwrap();
    p.parts[at] = Arc::new({
        let mut t = (*p.parts[at]).clone();
        t.make_root(false);
        t.with_role(Role::Bus)
    });
    let problems = p.settle_routes();
    assert_eq!(problems, ["Master is a master, and a master is not a bus: it is a master now"]);
    assert_eq!(p.part(11).and_then(|t| t.role()), Some(Role::Master));
}

fn with_channels(mut part: Part, channels: u32) -> Part {
    part.set_channels(Channels::new(channels).unwrap());
    part
}

fn with_audio_lane(mut part: Part, lane: u64, props: &[(&str, Prop)]) -> Part {
    let mut clips = crate::model::ClipLane::new(LaneId::new(lane), crate::model::TakeId::new(lane), "audio".parse().unwrap());
    clips.name = "Room".into();
    for (key, value) in props {
        clips.props.insert(*key, value.clone());
    }
    part.lanes.push(clips.into());
    part
}

#[test]
fn each_built_in_kind_gives_its_lanes_a_type_with_the_defaults_of_its_stream() {
    let streams = ClipStreams::default();
    let lane = |kind: &str| crate::model::ClipLane::new(LaneId::new(1), crate::model::TakeId::new(1), kind.parse().unwrap());
    let ty = |kind: &str| streams.lane_type(&lane(kind)).expect("a type");
    assert_eq!((ty("midi").base.as_str(), ty("midi").prop("lyrics")), ("midi", Some(Prop::Flag(false))));
    assert_eq!((ty("audio").base.as_str(), ty("audio").prop("channels")), ("audio", Some(Prop::Count(2))));
    assert_eq!(ty("nest").base.as_str(), "audio", "a subproject clip gives sound");
    for base in [LaneBase::Curve, LaneBase::State] {
        let ty = StreamType::of(base.word().parse().unwrap());
        assert!(ty.prop("channels").is_none() && ty.prop("lyrics").is_none(), "{} has no property", base.word());
    }
    let film = ClipStreams::new([("film".to_owned(), "video".to_owned())]);
    assert_eq!(film.lane_type(&lane("film")).unwrap().base.as_str(), "video", "a kind of an extension gives its stream");
}

#[test]
fn a_feed_between_heads_of_two_counts_of_channels_takes_a_converter_or_is_refused_with_the_property() {
    let mono = with_channels(part(2, "Mono bus").with_role(Role::Bus), 1);
    let wide = with_channels(part(3, "Surround").with_role(Role::Bus), 6);
    let p = project(vec![part(1, "Lead"), mono, wide]);
    let converter = |from, to| match p.feed_join(from, to) {
        Some(Join::Convert(converter)) => Some(converter.kind),
        _ => None,
    };
    assert_eq!((converter(1, 2), converter(2, 1)), (Some("mono"), Some("stereo")));
    assert!(p.check_feed(1, 2).is_ok(), "the converter joins them");
    let refused = p.check_feed(1, 3).unwrap_err().to_string();
    assert_eq!(refused, "Surround needs audio with channels=6, and Lead gives channels=2, and paw has no converter");
}

#[test]
fn a_change_of_channels_checks_the_lanes_and_the_feeds_of_the_part() {
    let streams = ClipStreams::default();
    let stereo = with_audio_lane(with_channels(part(1, "Mono").with_role(Role::Bus), 1), 10, &[]);
    let p = project(vec![stereo, routed(part(2, "Lead"), Some(1), &[])]);
    assert!(p.check_types_of(1, &streams).is_ok(), "a stereo lane and a stereo part into a mono bus take the converter mono");
    let wide = with_audio_lane(part(3, "Pad"), 11, &[("channels", Prop::Count(6))]);
    let p = project(vec![wide]);
    assert_eq!(
        p.check_types_of(3, &streams).unwrap_err().to_string(),
        "Pad needs audio with channels=2, and \"Room\" gives channels=6, and paw has no converter"
    );
}

#[test]
fn a_feed_into_the_master_is_checked_as_any_other_and_so_is_a_change_of_the_channels_of_the_master() {
    let streams = ClipStreams::default();
    let mut p = project(vec![with_channels(part(2, "Surround").with_role(Role::Bus), 6), part(3, "Lead")]);
    let master = p.master.id();
    assert_eq!(
        p.check_types_of(2, &streams).unwrap_err().to_string(),
        "Master needs audio with channels=2, and Surround gives channels=6, and paw has no converter",
        "the default output of a bus into the master"
    );
    assert!(p.check_all_types(&streams).is_err(), "the check of the whole project finds it");
    p.part_in(2).unwrap().set_channels(Channels::MONO);
    assert!(p.check_all_types(&streams).is_ok(), "one channel into the master takes the converter stereo");
    let refused = p.check_types_after(master, &streams, |t| {
        t.set_channels(Channels::new(6)?);
        Ok(())
    });
    assert_eq!(
        refused.unwrap_err().to_string(),
        "Master needs audio with channels=6, and Surround gives channels=1, and paw has no converter",
        "a master of six channels refuses what plays into it"
    );
}
