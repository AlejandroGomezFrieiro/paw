//! The part graph of a part of today: the fields of the mix on
//! [`Part`] as nodes and wires, by the table "What moves" and the rules
//! "Old projects" of the design of the mix as nodes.
//!
//! - Each part has its stored head, with the id of the part (ADR 0070).
//!   The head of a root part is the master. A strip head is a bus when the
//!   part has children, or no lanes and a send that feeds it.
//! - The fader, pan, solo, mute, devices, chain, automation mode and
//!   attribute map go to the head.
//! - An output that equals the default ([`default_feed`]) is no wire.
//!   Another output is a wire from the head into the head of its target.
//! - A send is a send node that the head feeds, and a wire from the send
//!   node into the head of its target.
//! - A side-chain is a wire from the head of its source into the `key` of
//!   the device. A further output pair of a device is a wire from the
//!   device into the head of its target.
//! - The control wires from a VCA to the gain of the head are the stored
//!   wires of the part.
//! - The MIDI output is an `io` node that the head feeds.
//!
//! Arm, input and monitor stay on the part until lanes hold them, and
//! `meta.frozen` stays where it is. Today's routing drops a target that
//! does not exist, a side-chain from the master or from the part itself,
//! and a further output of the master: the converter writes no wire for
//! them.
//!
//! The send and MIDI output nodes are not stored yet: the converter names
//! each one from the id of its part ([`made_id`]), at the top of the space
//! of ids, so that the same part gives the same ids.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use super::{
    Arrow, Body, End, Inserts, Io, IoKind, Node, PartGraph, Port, PortRef, Role, SendNode, Strip, Vca, Wire,
    default_feed, gain_param, vca_wire,
};
use crate::model::ids::NodeId;
use crate::model::{DeviceInst, Id, MASTER_ID, Part, Project};

/// The ids of the nodes that the converter makes: the top bit, then the id
/// of the part, then the place of the node in the part.
const MADE: u64 = 1 << 63;
/// The bits of the place of a node in its part.
const PLACE_BITS: u32 = 12;
/// The place of the MIDI output.
const MIDI_OUT_PLACE: u64 = (1 << PLACE_BITS) - 1;

/// The id of the node at `place` of part `part`.
fn made_id(part: Id, place: u64) -> NodeId {
    NodeId::new(MADE | (part << PLACE_BITS) | place)
}

/// The id of the node of send `index` of part `part`.
fn send_id(part: Id, index: usize) -> NodeId {
    made_id(part, index as u64 + 1)
}

/// What the converter knows of the whole project: the role of each head,
/// and the wires that end in each part because of the fields of another.
pub(crate) struct Today<'p> {
    project: &'p Project,
    parts: HashMap<Id, &'p Part>,
    roles: HashMap<Id, Role>,
    incoming: HashMap<Id, Vec<Wire>>,
}

impl<'p> Today<'p> {
    pub(crate) fn of(project: &'p Project) -> Self {
        let parts: HashMap<Id, &Part> = project.all_parts().map(|t| (t.id, &**t)).collect();
        let with_children: HashSet<Id> = project.parts.iter().filter_map(|t| t.parent).collect();
        let fed_by_sends: HashSet<Id> = project.parts.iter().flat_map(|t| t.sends.iter().map(|s| s.target)).collect();
        let roles = parts
            .values()
            .map(|t| (t.id, role_of(project, t, with_children.contains(&t.id), fed_by_sends.contains(&t.id))))
            .collect();
        let mut today = Self { project, parts, roles, incoming: HashMap::new() };
        today.incoming = today.incoming_wires();
        today
    }

    /// The part graph of `part`, a part of the project.
    pub(crate) fn graph(&self, part: &Part) -> PartGraph {
        let head = head_of(part);
        let role = self.roles.get(&part.id).copied().unwrap_or(Role::Strip);
        let mut graph = PartGraph { head: Some(head), ..PartGraph::default() };
        graph.nodes.insert(head, head_node(part, head, role));
        if role != Role::Vca {
            self.lane_wires(part, head, &mut graph);
            self.sends(part, head, &mut graph);
            self.midi_output(part, head, &mut graph);
            self.keys(part, &mut graph);
        }
        self.vcas(part, head, &mut graph);
        graph.wires.extend(self.incoming.get(&part.id).into_iter().flatten().cloned());
        graph
    }

    fn exists(&self, id: Id) -> bool {
        self.parts.contains_key(&id)
    }

    /// The head of part `id`, a part of the project.
    fn head(&self, id: Id) -> NodeId {
        self.parts.get(&id).map_or(NodeId::new(id), |part| head_of(part))
    }

    /// The root part of the place of `part`: the master of its nest, or of
    /// the song.
    fn root_of(&self, part: &Part) -> Id {
        part.nest.and_then(|n| self.project.nest(n)).map_or(MASTER_ID, |nest| nest.master)
    }

    /// Whether `part` is the master of a nest or of the song.
    fn is_root(&self, part: &Part) -> bool {
        self.roles.get(&part.id) == Some(&Role::Master)
    }

    /// The part that the head of `part` feeds when no wire leaves it.
    fn default_of(&self, part: &Part) -> Id {
        default_feed(
            part.id,
            self.parts.len(),
            |id| self.parts.get(&id).and_then(|t| t.parent).filter(|p| self.exists(*p)),
            |id| self.roles.get(&id).is_some_and(|r| r.takes_children()),
            self.root_of(part),
        )
    }

    /// The wires that the output, the sends and the further outputs of
    /// each part put into the part of their target, in the order of the
    /// parts.
    fn incoming_wires(&self) -> HashMap<Id, Vec<Wire>> {
        let mut incoming: HashMap<Id, Vec<Wire>> = HashMap::new();
        for part in self.project.all_parts() {
            if self.is_root(part) || self.roles.get(&part.id) == Some(&Role::Vca) {
                continue;
            }
            let target = part.output.filter(|id| self.exists(*id) && *id != part.id).unwrap_or(self.root_of(part));
            if target != self.default_of(part) {
                incoming.entry(target).or_default().push(live(node(self.head(part.id), None), node(self.head(target), None)));
            }
            for (index, send) in part.sends.iter().enumerate() {
                if self.exists(send.target) && send.target != part.id {
                    let wire = live(node(send_id(part.id, index), None), node(self.head(send.target), None));
                    incoming.entry(send.target).or_default().push(wire);
                }
            }
        }
        for part in self.project.all_parts().filter(|t| t.id != MASTER_ID) {
            for device in part.devices() {
                for (&pair, &target) in &device.outputs {
                    if pair >= 2 && self.exists(target) && target != part.id {
                        let wire = live(node(NodeId::new(device.id), Some(Port::Pair(pair))), node(self.head(target), None));
                        incoming.entry(target).or_default().push(wire);
                    }
                }
            }
        }
        incoming
    }

    /// Each clip lane feeds the head: a MIDI lane its notes, another lane
    /// its sound.
    fn lane_wires(&self, part: &Part, head: NodeId, graph: &mut PartGraph) {
        for lane in &part.clip_lanes {
            let port = (lane.kind.as_str() == "midi").then_some(Port::Notes);
            graph.wires.push(live(PortRef { end: End::Lane(lane.id), port: None }, node(head, port)));
        }
    }

    fn sends(&self, part: &Part, head: NodeId, graph: &mut PartGraph) {
        for (index, send) in part.sends.iter().enumerate() {
            let id = send_id(part.id, index);
            let target = self.parts.get(&send.target).map_or("?", |t| t.name.as_str());
            graph.nodes.insert(
                id,
                Node {
                    id,
                    name: format!("To {target}"),
                    mute: false,
                    body: Body::Send(SendNode { level_db: send.level, pre: send.pre }),
                },
            );
            graph.wires.push(live(node(head, None), node(id, None)));
        }
    }

    fn midi_output(&self, part: &Part, head: NodeId, graph: &mut PartGraph) {
        let Some(output) = &part.midi_output else { return };
        let id = made_id(part.id, MIDI_OUT_PLACE);
        graph.nodes.insert(
            id,
            Node { id, name: output.port.clone(), mute: false, body: Body::Io(Io { kind: IoKind::MidiOut(output.clone()) }) },
        );
        graph.wires.push(live(node(head, Some(Port::Midi)), node(id, Some(Port::Notes))));
    }

    /// The side-chain of each device of the part, from the head of its
    /// source. A device that a tap of the chain feeds hears the tap, not
    /// its side-chain.
    fn keys(&self, part: &Part, graph: &mut PartGraph) {
        let tapped = |device: &DeviceInst| part.chain().is_some_and(|c| c.tap_of(device.id.into()).is_some());
        for device in part.devices().iter().filter(|d| !tapped(d)) {
            let Some(source) = device.sidechain.filter(|s| self.exists(*s) && *s != part.id && *s != MASTER_ID) else {
                continue;
            };
            let from = node(self.head(source), device.sidechain_pre.then_some(Port::Pre));
            graph.wires.push(live(from, node(NodeId::new(device.id), Some(Port::Key))));
        }
    }

    /// The control wire from each VCA that the part is in, in the order of
    /// the parts. A wire from a part that is not a VCA does nothing.
    fn vcas(&self, part: &Part, head: NodeId, graph: &mut PartGraph) {
        let wired: HashSet<NodeId> = part.graph.wires.iter().filter_map(|w| vca_of(w, head)).collect();
        for vca in &self.project.parts {
            if self.roles.get(&vca.id) == Some(&Role::Vca) && wired.contains(&head_of(vca)) {
                graph.wires.push(vca_wire(head_of(vca), head));
            }
        }
    }
}

/// The VCA that wire `wire` comes from, when it goes to the gain of `head`.
fn vca_of(wire: &Wire, head: NodeId) -> Option<NodeId> {
    match (&wire.from.end, &wire.to.end) {
        (End::Node(vca), End::Param(to, key)) if *to == head && *key == gain_param() => Some(*vca),
        _ => None,
    }
}

/// The head of `part`: the part keeps one with the id of the part.
fn head_of(part: &Part) -> NodeId {
    part.graph.head.unwrap_or(NodeId::new(part.id))
}

/// The role of the head of `part`, by rule 1 of "Old projects": the
/// master for a root part, else the role of its head, and a bus for a
/// strip with children or for a part with no lanes that sends feed.
fn role_of(project: &Project, part: &Part, has_children: bool, fed_by_sends: bool) -> Role {
    let is_nest_master = part.nest.and_then(|n| project.nest(n)).is_some_and(|nest| nest.master == part.id);
    let stored = part.head().and_then(|node| Role::of(&node.body)).unwrap_or(Role::Strip);
    if part.id == MASTER_ID || is_nest_master {
        Role::Master
    } else if stored != Role::Strip {
        stored
    } else if has_children || (part.clip_lanes.is_empty() && part.clips.is_empty() && fed_by_sends) {
        Role::Bus
    } else {
        Role::Strip
    }
}

/// The head node of `part` in the role `role`, with the fields of the mix.
fn head_node(part: &Part, id: NodeId, role: Role) -> Node {
    let strip = || Strip {
        gain_db: part.volume(),
        pan: part.pan(),
        solo: part.solo(),
        inserts: Inserts { devices: part.devices().to_vec(), chain: part.chain().cloned() },
        attr_map: part.attr_map().cloned(),
        automation: part.automation(),
    };
    let body = match role {
        Role::Master => Body::Master(strip()),
        Role::Vca => Body::Vca(Vca { gain_db: part.volume(), solo: part.solo() }),
        Role::Bus => Body::Bus(strip()),
        Role::Strip => Body::Strip(strip()),
    };
    Node { id, name: part.name.clone(), mute: part.is_muted(), body }
}

fn node(id: NodeId, port: Option<Port>) -> PortRef {
    PortRef { end: End::Node(id), port }
}

fn live(from: PortRef, to: PortRef) -> Wire {
    Wire { from, to, arrow: Arrow::Live }
}

/// The part graph of each part of `project`, in the order of the parts.
/// A graph equal to the one that `was` gives for the same part is that
/// one, so that a graph that did not change keeps its `Arc`. The graph of
/// a part reads of the other parts their ids, roles, parents, names and
/// nests, and the wires that they put into it: while none of these
/// changed since `before`, a part that did not change keeps its graph
/// with no conversion.
pub(crate) fn graphs<'p, 'w>(
    project: &'p Project,
    was: impl Fn(Id) -> Option<(&'w Arc<Part>, &'w Arc<PartGraph>)>,
    before: Option<&Context>,
) -> (Graphs<'p>, Context) {
    let today = Today::of(project);
    let read_the_same = |old: &Part, new: &Part| {
        old.parent == new.parent && old.name == new.name && old.nest == new.nest
    };
    let same_context = before.is_some_and(|b| b.roles == today.roles)
        && project.all_parts().all(|part| was(part.id).is_some_and(|(old, _)| Arc::ptr_eq(old, part) || read_the_same(old, part)));
    let graphs = project
        .all_parts()
        .map(|part| {
            let old = was(part.id);
            let unchanged = same_context
                && old.is_some_and(|(old, _)| Arc::ptr_eq(old, part))
                && before.is_some_and(|b| b.incoming.get(&part.id) == today.incoming.get(&part.id));
            if let (true, Some((_, graph))) = (unchanged, old) {
                return (part, graph.clone());
            }
            let graph = today.graph(part);
            let kept = old.map(|(_, g)| g).filter(|old| ***old == graph).cloned();
            (part, kept.unwrap_or_else(|| Arc::new(graph)))
        })
        .collect();
    let Today { roles, incoming, .. } = today;
    (graphs, Context { roles, incoming })
}

/// The graph of each part, beside the part.
pub(crate) type Graphs<'p> = Vec<(&'p Arc<Part>, Arc<PartGraph>)>;

/// What the graph of each part reads of the other parts, kept between two
/// conversions: the role of each head, and the wires that end in each part.
#[derive(Debug, Default)]
pub(crate) struct Context {
    roles: HashMap<Id, Role>,
    incoming: HashMap<Id, Vec<Wire>>,
}
