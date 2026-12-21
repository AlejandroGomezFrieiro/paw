use paw_test_support::assert_close;
use std::sync::Arc;

use serde_json::{Value, json};

use super::*;
use crate::model::walk::IdKind;
use crate::model::{LaneBase, LaneId};
use paw_types::stream::{Join, Prop, StreamType};
use crate::model::{DeviceInst, Part, Project, Send};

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
    assert_close!(bass.volume(), -6.0, 1e-6);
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
    crate::model::nest::fixtures::add_nest(&mut p, 10, "Drums", Vec::new());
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
    let streams = ClipStreams::new([("nest".to_owned(), "audio".to_owned())]);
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

/// Each row breaks a rule of the roles of a part in the model: the
/// message of the refusal.
#[test]
fn each_part_that_breaks_a_rule_of_the_roles_is_refused_by_name() {
    let vca_head = || {
        let mut low = part(1, "Low");
        let vca = Node { id: NodeId::new(1), name: String::new(), mute: false, body: Body::Vca(Vca { gain_db: 0.0, solo: false }) };
        low.graph = Arc::new(PartGraph::with_head(vca));
        low
    };
    type BreakIt = Box<dyn Fn() -> anyhow::Result<()>>;
    let cases: [(&str, BreakIt, &str); 5] = [
        ("a device on a VCA", Box::new(move || vca_head().devices_mut().map(drop)), "Low is a VCA, and a VCA has no devices"),
        ("a part with devices becomes a VCA", Box::new(|| part(1, "Bass").with_devices(vec![Arc::new(device(10))]).set_role(Role::Vca).map(drop)),
            "Bass has devices, and a VCA has none: remove them first"),
        ("a member of a VCA becomes a VCA", Box::new(|| part(2, "Kick").with_vcas(&[1]).set_role(Role::Vca).map(drop)),
            "Kick is in a VCA, and a VCA cannot be put under a VCA"),
        ("a VCA goes under a VCA", Box::new(|| part(3, "Rhythm").with_role(Role::Vca).add_vca(NodeId::new(1)).map(drop)),
            "Rhythm is a VCA, and a VCA cannot be put under a VCA"),
        ("a part with a lane strip becomes a VCA", Box::new(|| {
            let mut duo = part(4, "Duo");
            duo.give_lane_strip(LaneId::new(9)).expect("a place");
            duo.set_role(Role::Vca).map(drop)
        }), "Duo has lane strips, and a VCA plays no lanes: `:lane.strip off` takes them away"),
    ];
    for (what, break_it, message) in cases {
        assert_eq!(break_it().expect_err(what).to_string(), message, "{what}");
    }
    let mut low = vca_head();
    low.retain_devices(|_| false);
    assert!(low.devices().is_empty(), "a VCA keeps no device");
}
