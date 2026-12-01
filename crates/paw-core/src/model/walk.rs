//! One walk of every id of a part and of every reference to one.
//!
//! The ids of parts, devices, chain nodes, automation lanes, clips, clip
//! lanes, takes, nests, rack definitions and definitions of linked notes
//! are in the project's one space of ids. Each piece of code that counts, checks, moves or renews
//! ids walks them here, so a new id field is one change of [`walk_part!`]
//! or [`walk_device!`]. The two exceptions are `ids_in` and `renumber` in
//! `session/folder.rs`, which work on the text of a `part.json` before
//! its clips' files are read; a test there checks both against this walk.

use std::collections::HashMap;
use std::sync::Arc;

use super::graph::{Body, End, moved_node, owner_of};
use super::ids::NodeId;

use super::linked::Defs;
use super::{Chain, ClipContent, Id, NestPlay, NotesDef, Part, PartLane, Project, RackDef};

/// The kind of thing that an id names.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) enum IdKind {
    Part,
    Device,
    /// A node of a chain: a split, a branch, a macro, a modulator, or a device in its
    /// place, so the same number as the device.
    Node,
    /// An automation lane.
    Lane,
    Clip,
    ClipLane,
    Take,
    Nest,
    /// A definition of a linked rack.
    Rack,
    /// A definition of linked notes.
    Notes,
}

/// One id field: the kind it names, and whether the thing that holds the
/// field is the thing (`own`) or refers to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct IdField {
    pub kind: IdKind,
    pub own: bool,
}

const fn own(kind: IdKind) -> IdField {
    IdField { kind, own: true }
}

const fn to(kind: IdKind) -> IdField {
    IdField { kind, own: false }
}

macro_rules! by_mut {
    ($e:expr) => {
        &mut $e
    };
}

macro_rules! by_ref {
    ($e:expr) => {
        &$e
    };
}

macro_rules! arc_mut {
    ($e:expr) => {
        Arc::make_mut($e)
    };
}

macro_rules! arc_ref {
    ($e:expr) => {
        &**$e
    };
}

/// The walk of a device, in a part or in a rack definition, in the mode
/// of [`walk_part!`].
macro_rules! walk_device {
    ($d:expr, $f:expr, $r:ident, $opt:ident, $values:ident) => {{
        let d = $d;
        let f = &mut *$f;
        f(own(IdKind::Device), $r!(d.id));
        if let Some(s) = d.sidechain.$opt() {
            f(to(IdKind::Part), s);
        }
        for o in d.outputs.$values() {
            f(to(IdKind::Part), o);
        }
    }};
}

/// The walk of [`Part::ids_mut`] and [`Part::ids`], written once: `$r`
/// borrows a field, `$arc` opens an `Arc`, `$iter`, `$opt`, `$values` and
/// `$raw` are the methods of the mode, and `$meta`, `$chain` and `$lanes`
/// walk the wires of the part graph, its chain and the wires of its lanes.
macro_rules! walk_part {
    ($t:expr, $f:expr, $r:ident, $arc:ident, $iter:ident, $opt:ident, $values:ident, $raw:ident, $meta:path, $chain:path, $lanes:path, $devices:ident, $chainf:ident) => {{
        let t = $t;
        let f = $f;
        f(own(IdKind::Part), $r!(t.id));
        if let Some(n) = t.nest.$opt() {
            f(to(IdKind::Nest), $r!(n.0));
        }
        if let Some(p) = t.parent.$opt() {
            f(to(IdKind::Part), p);
        }
        $meta(t, f);
        $lanes(t, f);
        for d in t.$devices().$iter() {
            walk_device!($arc!(d), f, $r, $opt, $values);
        }
        $chain(t.$chainf(), f);
        for l in t.lanes.$iter() {
            let PartLane::Curve(l) = l else { continue };
            let l = $arc!(l);
            f(own(IdKind::Lane), $r!(l.id));
        }
        for l in t.lanes.$iter() {
            let PartLane::Clips(l) = l else { continue };
            let l = $arc!(l);
            f(own(IdKind::ClipLane), l.id.$raw());
            f(to(IdKind::Take), l.active.$raw());
            for take in l.takes.$iter() {
                f(own(IdKind::Take), take.id.$raw());
            }
        }
        for c in t.clips.$iter().chain(t.cues.$iter()) {
            let c = $arc!(c);
            f(own(IdKind::Clip), $r!(c.id));
            if let Some(take) = c.take.$opt() {
                f(to(IdKind::Take), take.$raw());
            }
            if let Some(link) = c.link.$opt() {
                f(to(IdKind::Notes), link.of.$raw());
            }
            if let ClipContent::Nest { nest, play, .. } = $r!(c.content) {
                f(to(IdKind::Nest), $r!(nest.0));
                if let NestPlay::Part(part) = play {
                    f(to(IdKind::Part), part);
                }
            }
            if let Some(takes) = c.takes.$opt() {
                for take in $arc!(takes).list.$iter() {
                    if let Some(ClipContent::Nest { nest, play, .. }) = take.content.$opt() {
                        f(to(IdKind::Nest), $r!(nest.0));
                        if let NestPlay::Part(part) = play {
                            f(to(IdKind::Part), part);
                        }
                    }
                }
            }
        }
    }};
}

/// The ends of the wires of the part graph at the heads, sends and
/// outputs of other parts, each as the part that owns it.
fn wires_mut(part: &mut Part, f: &mut impl FnMut(IdField, &mut Id)) {
    for node in part.outside_ends_mut() {
        let was = owner_of(*node);
        let mut id = was;
        f(to(IdKind::Part), &mut id);
        *node = moved_node(*node, was, id);
    }
    if !part.graph.lane_feeds.is_empty() {
        let graph = Arc::make_mut(&mut part.graph);
        graph.lane_feeds = std::mem::take(&mut graph.lane_feeds)
            .into_iter()
            .map(|(mut lane, strip)| {
                f(to(IdKind::ClipLane), lane.raw_mut());
                (lane, strip)
            })
            .collect();
    }
    if part.graph.producers().next().is_none() {
        return;
    }
    for node in Arc::make_mut(&mut part.graph).nodes.values_mut() {
        if let Body::Producer(producer) = &mut node.body {
            for end in producer.reads.iter_mut().chain(producer.store.as_mut()) {
                f(to(IdKind::ClipLane), end.lane.raw_mut());
            }
        }
    }
}

fn wires_ref(part: &Part, f: &mut impl FnMut(IdField, &Id)) {
    for node in part.outside_ends() {
        f(to(IdKind::Part), &owner_of(node));
    }
    for (_, producer) in part.graph.producers() {
        for end in producer.reads.iter().chain(producer.store.as_ref()) {
            f(to(IdKind::ClipLane), end.lane.raw());
        }
    }
    for lane in part.graph.lane_feeds.keys() {
        f(to(IdKind::ClipLane), lane.raw());
    }
}

/// The kind of the node that the wire of a lane ends at: `None` for a
/// node of the part graph (the head or a send), which follows the id of
/// the part, `Node` for a macro of the chain, else `Device`.
fn lane_end_kind(part: &Part, node: NodeId) -> Option<IdKind> {
    if part.graph.nodes.contains_key(&node) {
        return None;
    }
    let is_macro = part.chain().is_some_and(|chain| chain.is_macro(node));
    Some(if is_macro { IdKind::Node } else { IdKind::Device })
}

/// The lane and the end of the wire of each lane of the part, to change.
fn lane_wires_mut(part: &mut Part, f: &mut impl FnMut(IdField, &mut Id)) {
    if part.graph.lane_wires.is_empty() {
        return;
    }
    let kinds: Vec<Option<IdKind>> = part.graph.lane_wires.iter().map(|w| lane_end_kind(part, w.to.end.node())).collect();
    let graph = Arc::make_mut(&mut part.graph);
    for (wire, kind) in graph.lane_wires.iter_mut().zip(kinds) {
        f(to(IdKind::Lane), &mut wire.lane);
        let Some(kind) = kind else { continue };
        let (End::Node(node) | End::Param(node, _)) = &mut wire.to.end;
        let mut id = node.get();
        f(to(kind), &mut id);
        *node = NodeId::new(id);
    }
}

fn lane_wires_ref(part: &Part, f: &mut impl FnMut(IdField, &Id)) {
    for wire in &part.graph.lane_wires {
        f(to(IdKind::Lane), &wire.lane);
        if let Some(kind) = lane_end_kind(part, wire.to.end.node()) {
            f(to(kind), &wire.to.end.node().get());
        }
    }
}

fn chain_mut(chain: Option<&mut Arc<Chain>>, f: &mut impl FnMut(IdField, &mut Id)) {
    let Some(chain) = chain else { return };
    let chain = Arc::make_mut(chain);
    chain.map_ids(&mut |node| {
        let mut id = node.get();
        f(to(IdKind::Node), &mut id);
        id.into()
    });
    chain.root.each_split_mut(&mut |split| {
        if let Some(linked) = &mut split.linked {
            f(to(IdKind::Rack), linked.of.raw_mut());
            let ids = std::mem::take(&mut linked.overrides.ids);
            linked.overrides.ids = ids
                .into_iter()
                .map(|(of, here)| {
                    let mut id = of.get();
                    f(to(IdKind::Node), &mut id);
                    (id.into(), here)
                })
                .collect();
        }
    });
}

fn chain_ref(chain: Option<&Arc<Chain>>, f: &mut impl FnMut(IdField, &Id)) {
    let Some(chain) = chain else { return };
    chain.each_id(&mut |node| f(to(IdKind::Node), &node.get()));
    chain.root.each_split(&mut |split| {
        if let Some(linked) = &split.linked {
            f(to(IdKind::Rack), linked.of.raw());
            for of in linked.overrides.ids.keys() {
                f(to(IdKind::Node), &of.get());
            }
        }
    });
}

fn racks_mut(racks: &mut Defs<RackDef>, f: &mut impl FnMut(IdField, &mut Id)) {
    let old = std::mem::take(racks);
    for rack in old.iter() {
        let mut rack = (**rack).clone();
        f(own(IdKind::Rack), rack.id.raw_mut());
        rack.split.map_ids(&mut |node| {
            let mut id = node.get();
            f(to(IdKind::Node), &mut id);
            id.into()
        });
        for d in rack.devices.iter_mut() {
            walk_device!(Arc::make_mut(d), f, by_mut, as_mut, values_mut);
        }
        racks.push(rack);
    }
}

fn notes_mut(defs: &mut Defs<NotesDef>, f: &mut impl FnMut(IdField, &mut Id)) {
    for def in std::mem::take(defs).iter() {
        let mut def = (**def).clone();
        f(own(IdKind::Notes), def.id.raw_mut());
        defs.push(def);
    }
}

fn racks_ref(racks: &Defs<RackDef>, f: &mut impl FnMut(IdField, &Id)) {
    for rack in racks.iter() {
        f(own(IdKind::Rack), rack.id.raw());
        rack.split.each_id(&mut |node| f(to(IdKind::Node), &node.get()));
        for d in &rack.devices {
            walk_device!(&**d, f, by_ref, as_ref, values);
        }
    }
}

impl Part {
    /// Give `f` each id field of the part, to change: its own ids and its
    /// references to ids, its devices', chain's, lanes', clip lanes',
    /// takes', clips' and cues'. Each `Arc` it passes is made the part's
    /// own.
    pub(crate) fn ids_mut(&mut self, f: &mut impl FnMut(IdField, &mut Id)) {
        let was = self.id;
        walk_part!(&mut *self, f, by_mut, arc_mut, iter_mut, as_mut, values_mut, raw_mut, wires_mut, chain_mut, lane_wires_mut, devices_in_place_mut, chain_in_place_mut);
        self.follow_id(was);
    }

    /// Give `f` each id field of the part, as [`Part::ids_mut`] does,
    /// to read.
    pub(crate) fn ids(&self, f: &mut impl FnMut(IdField, Id)) {
        let f = &mut |field, id: &Id| f(field, *id);
        walk_part!(self, f, by_ref, arc_ref, iter, as_ref, values, raw, wires_ref, chain_ref, lane_wires_ref, devices, chain);
    }

    /// Give each own id of a kind that `renew` takes a new id from
    /// `next_id`, and move each reference of the part to it.
    pub(crate) fn renew_ids(&mut self, renew: impl Fn(IdKind) -> bool, next_id: &mut impl FnMut() -> Id) {
        let mut moved: HashMap<(IdKind, Id), Id> = HashMap::new();
        self.ids_mut(&mut |field, id| {
            if field.own && renew(field.kind) {
                let new = next_id();
                moved.insert((field.kind, *id), new);
                *id = new;
            }
        });
        self.ids_mut(&mut |field, id| {
            if !field.own
                && let Some(&new) = moved.get(&(field.kind, *id))
            {
                *id = new;
            }
        });
    }
}

impl Project {
    /// Give `f` each id field of every part, of every nest (its id and
    /// its master) and of every rack definition, to read.
    pub(crate) fn ids(&self, f: &mut impl FnMut(IdField, Id)) {
        for part in self.all_parts() {
            part.ids(f);
        }
        self.outer_ids(f);
    }

    /// Give `f` each id field of the project that no part holds: of its
    /// nests, of the parts of its marks and of its rack definitions.
    pub(crate) fn outer_ids(&self, f: &mut impl FnMut(IdField, Id)) {
        for part in self.markings.marks.iter().filter_map(|m| m.part) {
            f(to(IdKind::Part), part);
        }
        for nest in self.nests.values() {
            f(own(IdKind::Nest), nest.id.0);
            f(to(IdKind::Part), nest.master);
            for part in nest.markings.marks.iter().filter_map(|m| m.part) {
                f(to(IdKind::Part), part);
            }
        }
        racks_ref(&self.racks, &mut |field, id: &Id| f(field, *id));
        for def in self.linked_notes.iter() {
            f(own(IdKind::Notes), *def.id.raw());
        }
    }

    /// Give `f` each id field of the project, as [`Project::ids`] does,
    /// to change.
    pub(crate) fn ids_mut(&mut self, f: &mut impl FnMut(IdField, &mut Id)) {
        for part in self.parts.iter_mut().chain(std::iter::once(&mut self.master)) {
            Arc::make_mut(part).ids_mut(f);
        }
        for part in self.markings.marks.iter_mut().filter_map(|m| m.part.as_mut()) {
            f(to(IdKind::Part), part);
        }
        self.nests = std::mem::take(&mut self.nests)
            .into_values()
            .map(|nest| {
                let mut nest = (*nest).clone();
                f(own(IdKind::Nest), &mut nest.id.0);
                f(to(IdKind::Part), &mut nest.master);
                for part in nest.markings.marks.iter_mut().filter_map(|m| m.part.as_mut()) {
                    f(to(IdKind::Part), part);
                }
                (nest.id, Arc::new(nest))
            })
            .collect();
        racks_mut(&mut self.racks, f);
        notes_mut(&mut self.linked_notes, f);
    }

    /// Every own id of the project: of parts, devices, automation lanes,
    /// clips, clip lanes, takes, nests and rack definitions.
    pub(crate) fn own_ids(&self) -> Vec<Id> {
        let mut out = Vec::new();
        self.ids(&mut |field, id| {
            if field.own {
                out.push(id);
            }
        });
        out
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::collections::BTreeSet;

    use serde_json::{Map, Value, json};

    use super::*;
    use crate::model::chain::{BuiltinModulator, BuiltinSplit, Link, Macro, Modulator, Node, Split, Tap};
    use crate::model::ids::{DefId, DeviceId, LaneId, NodeId, TakeId};
    use crate::model::lanes::Take;
    use crate::model::linked::Linked;
    use crate::model::nest::tests::add_nest;
    use crate::model::{Clip, ClipLane, DeviceInst, Lane, LaneBase, NestId, Send, Target};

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
    pub(crate) fn part_with_every_id() -> Part {
        let mut part = Part::new(100);
        (part.parent, part.nest) = (Some(102), Some(NestId(103)));
        part.hold_routes(
            Some(101),
            &[Send { target: 104, level: 0.0, pre: false }, Send { target: 106, level: 0.0, pre: false }],
        );
        let mut part = part.with_vcas(&[105, 107]);
        part.devices_mut().unwrap().push(device(110, 111, json!({ "1": 112, "2": 108 })));
        part.devices_mut().unwrap().push(device(115, 111, json!({})));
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
        *part.chain_mut().unwrap() = Some(Arc::new(chain));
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
    fn project_with_every_id() -> Project {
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

    fn numbers(value: &Value, out: &mut Vec<u64>) {
        match value {
            Value::Number(n) => out.extend(n.as_u64()),
            Value::Array(list) => list.iter().for_each(|v| numbers(v, out)),
            Value::Object(map) => {
                out.extend(map.keys().filter_map(|k| k.parse::<u64>().ok()));
                map.values().for_each(|v| numbers(v, out));
            }
            _ => {}
        }
    }

    fn ids_in_json(value: &Value) -> BTreeSet<u64> {
        let mut written = Vec::new();
        numbers(value, &mut written);
        written.into_iter().filter(|n| *n >= 100).collect()
    }

    #[test]
    fn the_walk_sees_every_id_field_of_a_part_and_of_a_project() {
        let part = part_with_every_id();
        let mut seen = Vec::new();
        part.ids(&mut |field, id| seen.push((field, id)));
        let fields: BTreeSet<u64> = seen.iter().map(|(_, id)| *id).collect();
        assert_eq!(fields, ids_in_json(&serde_json::to_value(&part).expect("json")), "each id of the part's file is walked");
        let owns: BTreeSet<(IdKind, u64)> = seen.iter().filter(|(f, _)| f.own).map(|(f, id)| (f.kind, *id)).collect();
        assert_eq!(
            owns,
            BTreeSet::from([
                (IdKind::Part, 100),
                (IdKind::Device, 110),
                (IdKind::Device, 115),
                (IdKind::Lane, 120),
                (IdKind::Lane, 121),
                (IdKind::Lane, 122),
                (IdKind::ClipLane, 130),
                (IdKind::Take, 131),
                (IdKind::Take, 132),
                (IdKind::Clip, 140),
                (IdKind::Clip, 141),
                (IdKind::Clip, 142),
            ])
        );
        let p = project_with_every_id();
        let mut all = BTreeSet::new();
        p.ids(&mut |_, id| {
            all.insert(id);
        });
        all.retain(|id| *id >= 100);
        assert_eq!(all, ids_in_json(&serde_json::to_value(&p).expect("json")), "each id of the project's file is walked");
        let mut outer = BTreeSet::new();
        p.outer_ids(&mut |field, id| {
            if field.own {
                outer.insert((field.kind, id));
            }
        });
        assert_eq!(
            outer,
            BTreeSet::from([(IdKind::Nest, 103), (IdKind::Rack, 160), (IdKind::Device, 163), (IdKind::Notes, 170)])
        );
    }

    #[test]
    fn the_read_walk_of_a_chain_sees_what_its_map_changes_in_the_same_order() {
        let part = part_with_every_id();
        let chain = part.chain().map(|c| &**c).expect("a chain");
        let mut read = Vec::new();
        chain.each_id(&mut |id| read.push(id));
        let mut mapped = Vec::new();
        chain.clone().map_ids(&mut |id| {
            mapped.push(id);
            id
        });
        assert_eq!(read, mapped);
        let mut read = Vec::new();
        part.ids(&mut |field, id| read.push((field, id)));
        let mut changed = Vec::new();
        part.clone().ids_mut(&mut |field, id| changed.push((field, *id)));
        assert_eq!(read, changed, "the two modes of the part's walk agree");
    }

    #[test]
    fn a_shift_moves_each_id_and_each_reference_by_the_same_amount() {
        let mut p = project_with_every_id();
        let master_id = p.master.id;
        let walk = |p: &Project| {
            let mut out = Vec::new();
            p.ids(&mut |field, id| out.push((field, id)));
            out
        };
        let resolved = |walked: &[(IdField, u64)]| -> Vec<bool> {
            let owns: BTreeSet<(IdKind, u64)> = walked.iter().filter(|(f, _)| f.own).map(|(f, id)| (f.kind, *id)).collect();
            walked
                .iter()
                .filter(|(f, _)| !f.own)
                .map(|&(f, id)| (f.kind == IdKind::Part && id == master_id) || owns.contains(&(f.kind, id)))
                .collect()
        };
        let master = |f: IdField, id: u64| f.kind == IdKind::Part && id == master_id;
        let before = walk(&p);
        p.ids_mut(&mut |field, id| {
            if !master(field, *id) {
                *id += 1000;
            }
        });
        let after = walk(&p);
        let moved: Vec<(IdField, u64)> = before.iter().map(|&(f, id)| (f, if master(f, id) { id } else { id + 1000 })).collect();
        assert_eq!(after, moved);
        assert_eq!(resolved(&after), resolved(&before), "each reference names what it named");
        assert_eq!(p.nests.keys().copied().collect::<Vec<_>>(), [NestId(1103)], "a nest is kept by its new id");
        assert_eq!(p.racks.iter().map(|r| r.id.get()).collect::<Vec<_>>(), [1160], "and a rack definition");
    }

    #[test]
    fn renewing_takes_moves_the_clips_and_the_playing_take_with_them() {
        let mut part = part_with_every_id();
        let mut next = 500;
        part.renew_ids(|k| matches!(k, IdKind::ClipLane | IdKind::Take), &mut || {
            next += 1;
            next
        });
        let lane = part.clip_lanes().next().expect("a lane");
        let takes: Vec<u64> = lane.takes.iter().map(|t| t.id.get()).collect();
        assert_eq!((lane.id.get(), takes, lane.active.get()), (501, vec![502, 503], 502));
        let takes: Vec<Option<u64>> = part.clips.iter().chain(&part.cues).map(|c| c.take.map(TakeId::get)).collect();
        assert_eq!(takes, [Some(502), None, Some(503)], "the clip, the nest clip and the cue");
        assert_eq!(part.clips[0].id, 140, "the clips keep their ids");
    }
}
