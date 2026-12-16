//! A part and a project with each id field filled, for the tests of the
//! walks and of the project folder.

use std::sync::Arc;

use serde_json::{Map, Value, json};

use crate::model::chain::{BuiltinModulator, BuiltinSplit, Chain, Link, Macro, Modulator, Node, Split, Tap};
use crate::model::ids::{DefId, DeviceId, LaneId, NodeId, TakeId};
use crate::model::lanes::Take;
use crate::model::linked::Linked;
use crate::model::nest::fixtures::add_nest;
use crate::model::{
    Clip, ClipContent, ClipLane, DeviceInst, Id, Lane, LaneBase, NestId, NestPlay, NotesDef, Part, Project, RackDef, Send, Target,
};

fn device(id: Id, sidechain: Id, outputs: Value) -> Arc<DeviceInst> {
    Arc::new(
        serde_json::from_value(json!({
            "id": id, "kind": "gain", "bypass": false, "params": {},
            "sidechain": sidechain, "outputs": outputs,
        }))
        .expect("a device"),
    )
}

/// A part with each id field filled, each id its own number from 100:
/// two of each list, a chain with a macro, a modulator, links, a tap and a linked
/// rack, a lane of each target, a lane with two takes, a clip and a
/// cue on takes, and a nest clip.
pub fn part_with_every_id() -> Part {
    let mut part = Part::new(100);
    (part.parent, part.nest) = (Some(102), Some(NestId(103)));
    part.hold_routes(
        Some(101),
        &[Send { target: 104, level: 0.0, pre: false }, Send { target: 106, level: 0.0, pre: false }],
    );
    let mut part = part.with_vcas(&[105, 107]);
    part.devices_mut().expect("a part has devices").push(device(110, 111, json!({ "1": 112, "2": 108 })));
    part.devices_mut().expect("a part has devices").push(device(115, 111, json!({})));
    let mut node = 112;
    let mut next = || {
        node += 1;
        NodeId::new(node)
    };
    let mut chain = Chain::serial([DeviceId::new(110), DeviceId::new(115)], &mut next);
    chain.root.macros.push(Macro { id: NodeId::new(116), name: "Drive".into(), value: 0.0 });
    chain.root.links.push(Link { source: NodeId::new(116), device: DeviceId::new(110), param: "gain".into(), depth: 1.0 });
    let lfo = BuiltinModulator::Lfo.kind();
    chain.root.modulators.push(Modulator { id: NodeId::new(119), kind: lfo, name: "LFO".into(), values: Map::new() });
    chain.root.links.push(Link { source: NodeId::new(119), device: DeviceId::new(115), param: "gain".into(), depth: 0.5 });
    chain.taps.push(Tap { device: DeviceId::new(115), from: Some(NodeId::new(113)) });
    let mut rack = Split::new(BuiltinSplit::CHAIN.kind(), Map::new(), 1, &mut || {
        node += 1;
        NodeId::new(node + 2)
    });
    let mut linked: Linked<RackDef> = Linked::new(DefId::new(160));
    linked.overrides.ids.insert(NodeId::new(161), rack.id);
    rack.linked = Some(linked);
    chain.root.branches[0].nodes.push(Node::Split(Box::new(rack)));
    *part.chain_mut().expect("a part has a chain") = Some(Arc::new(chain));
    for (id, target) in [
        (120, Target::Param { device: 110, param: "gain".into() }),
        (121, Target::State { device: 115 }),
        (122, Target::Macro { node: 116 }),
    ] {
        part.add_lane(Lane::new(id, LaneBase::Curve), &target);
    }
    let mut lane = ClipLane::new(LaneId::new(130), TakeId::new(131), "midi".parse().expect("a kind"));
    lane.takes.push(Take { id: TakeId::new(132), name: "2".into() });
    part.lanes.push(lane.into());
    let notes = ClipContent::Midi { notes: Default::default(), controls: Vec::new() };
    part.clips.push(Arc::new(Clip {
        take: Some(TakeId::new(131)),
        link: Some(Linked::new(DefId::new(170))),
        ..Clip::new(140, notes.clone())
    }));
    part.cues.push(Arc::new(Clip { take: Some(TakeId::new(132)), ..Clip::new(141, notes) }));
    let nest = ClipContent::Nest { nest: NestId(103), offset: 0.0, play: NestPlay::Part(150) };
    part.clips.push(Arc::new(Clip::new(142, nest)));
    part
}

/// A project with the part of [`part_with_every_id`], its nest 103
/// (master 104, a part 105), a rack definition 160 and a definition of
/// linked notes 170.
pub fn project_with_every_id() -> Project {
    let mut p = Project::default();
    p.parts.push(Arc::new(part_with_every_id()));
    add_nest(&mut p, 103, "Fill", Vec::new());
    let mut node = 160;
    let split = Split::new(BuiltinSplit::CHAIN.kind(), Map::new(), 1, &mut || {
        node += 1;
        NodeId::new(node)
    });
    p.racks.push(RackDef { id: DefId::new(160), name: "Rack".into(), split, devices: vec![device(163, 105, json!({ "1": 104 }))] });
    p.linked_notes.push(NotesDef { id: DefId::new(170), name: "riff".into(), notes: Default::default(), controls: Vec::new() });
    p
}
