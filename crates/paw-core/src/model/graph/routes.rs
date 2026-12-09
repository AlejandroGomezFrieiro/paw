//! The outputs, the sends and the MIDI output of the parts, as the nodes
//! and wires of their part graphs (ADR 0051, ADR 0054).
//!
//! - An output is a wire from the head of a part into the head of its
//!   target, kept in the part graph of the target. A part keeps no wire
//!   for the output that equals its default ([`default_feed`]).
//! - A send is a send node in the part graph of its part, a wire from the
//!   head into the send node, and a wire from the send node into the head
//!   of its target, kept in the part graph of the target.
//! - The MIDI output is an `io` node in the part graph of its part, and a
//!   wire from the `midi` port of the head into it.
//!
//! The send and MIDI output nodes take their ids from the id of their
//! part and their place in it ([`made_id`]), so the same part gives the
//! same ids, and no id of the project's space is taken.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use super::{Arrow, Body, End, Io, IoKind, Node, Port, PortRef, Role, SendNode, Wire, default_feed};
use crate::model::ids::NodeId;
use crate::model::{Id, MidiOutput, Part, Project, Send};

/// The bit that marks the id of a node that a part makes for its sends and
/// its MIDI output: the highest bit that a number of Lua keeps exactly, so
/// that scripts can name the node.
const MADE: u64 = 1 << 52;
/// The bits of the place of a made node in its part.
const PLACE_BITS: u32 = 12;
/// The place of the MIDI output.
const MIDI_OUT_PLACE: u64 = (1 << PLACE_BITS) - 1;
/// The place of the first producer node: the places under it are of sends
/// and lane strips.
const PRODUCER_PLACE: u64 = 1 << (PLACE_BITS - 1);
/// The place of the first lane strip: the places under it are of sends.
const LANE_STRIP_PLACE: u64 = 1 << (PLACE_BITS - 2);
/// The most sends that a part has: the places from 1 up to the first lane
/// strip.
pub(crate) const MAX_SENDS: usize = (LANE_STRIP_PLACE - 1) as usize;
/// The most lane strips that a part has: the places from the first lane
/// strip up to the first producer.
pub(crate) const MAX_LANE_STRIPS: usize = (PRODUCER_PLACE - LANE_STRIP_PLACE) as usize;
/// The most producers that a part has: the places from the first producer
/// up to the MIDI output.
pub(crate) const MAX_PRODUCERS: usize = (MIDI_OUT_PLACE - PRODUCER_PLACE) as usize;

/// The end of a wire held by [`Part::hold_routes`] for an output into the
/// root part of the place, whichever part that is: no part makes it.
pub(crate) const ROOT_END: NodeId = NodeId::new(MADE);

/// The id of the node at `place` of part `part`.
fn made_id(part: Id, place: u64) -> NodeId {
    NodeId::new(MADE | (part << PLACE_BITS) | place)
}

/// The id of the node of send `index` of part `part`.
pub(crate) fn send_id(part: Id, index: usize) -> NodeId {
    made_id(part, index as u64 + 1)
}

/// The id of the node of producer `index` of part `part`.
pub(crate) fn producer_id(part: Id, index: usize) -> NodeId {
    made_id(part, PRODUCER_PLACE + index as u64)
}

/// The id of the node of lane strip `index` of part `part`.
pub(crate) fn lane_strip_id(part: Id, index: usize) -> NodeId {
    made_id(part, LANE_STRIP_PLACE + index as u64)
}

/// The id of the MIDI output node of part `part`.
pub(crate) fn midi_out_id(part: Id) -> NodeId {
    made_id(part, MIDI_OUT_PLACE)
}

/// The part that owns node `node`: the part of a made node, else the part
/// whose head it is (ADR 0070).
pub(crate) fn owner_of(node: NodeId) -> Id {
    let raw = node.get();
    if raw & MADE == 0 { raw } else { (raw & !MADE) >> PLACE_BITS }
}

/// Node `node` with its part `was` changed to `now`: a made node of `was`
/// moves to `now`, the head `was` becomes `now`, another node stays.
pub(crate) fn moved_node(node: NodeId, was: Id, now: Id) -> NodeId {
    if node == ROOT_END {
        return node;
    }
    let raw = node.get();
    match raw & MADE {
        0 if raw == was => NodeId::new(now),
        0 => node,
        _ if owner_of(node) == was => made_id(now, raw & ((1 << PLACE_BITS) - 1)),
        _ => node,
    }
}

/// Whether `node` is a node that a part makes for a send or its MIDI output.
pub(crate) fn is_made(node: NodeId) -> bool {
    node.get() & MADE != 0
}

/// What a node that a part makes is for, by its place: send `index`, or
/// the MIDI output. `None` for a node that no part makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Made {
    Send(usize),
    MidiOut,
    /// A producer node, by its place among the producers of the part.
    Producer(usize),
    /// A strip that clip lanes of the part feed in place of the head, by
    /// its place among the lane strips of the part.
    LaneStrip(usize),
}

/// What the made node `node` is for ([`Made`]).
pub(crate) fn made_of(node: NodeId) -> Option<Made> {
    if !is_made(node) || node == ROOT_END {
        return None;
    }
    match node.get() & MIDI_OUT_PLACE {
        MIDI_OUT_PLACE => Some(Made::MidiOut),
        0 => None,
        place if place >= PRODUCER_PLACE => usize::try_from(place - PRODUCER_PLACE).ok().map(Made::Producer),
        place if place >= LANE_STRIP_PLACE => usize::try_from(place - LANE_STRIP_PLACE).ok().map(Made::LaneStrip),
        place => usize::try_from(place - 1).ok().map(Made::Send),
    }
}

fn node(id: NodeId, port: Option<Port>) -> PortRef {
    PortRef { end: End::Node(id), port }
}

pub(super) fn live(from: PortRef, to: PortRef) -> Wire {
    Wire { from, to, arrow: Arrow::Live }
}

/// The wire of an output from the head `from` into the head `to`.
pub(crate) fn output_wire(from: NodeId, to: NodeId) -> Wire {
    live(node(from, None), node(to, None))
}

/// The node of the part that a wire into a head comes from, when it is an
/// output (from a head) or a send (from a send node).
pub(super) fn feed_of(wire: &Wire, head: NodeId) -> Option<NodeId> {
    match (&wire.from, &wire.to) {
        (PortRef { end: End::Node(from), port: None }, PortRef { end: End::Node(to), port: None })
            if *to == head && *from != head =>
        {
            Some(*from)
        }
        _ => None,
    }
}

/// The target that a wire held by [`Part::hold_routes`] names: a wire from
/// a node of the part graph `nodes` into a head that is not of it, or into
/// the head itself.
fn held(wire: &Wire, nodes: &std::collections::BTreeMap<NodeId, Node>) -> Option<NodeId> {
    match (&wire.from.end, &wire.to.end) {
        (End::Node(from), End::Node(to)) if nodes.contains_key(from) && (from == to || !nodes.contains_key(to)) => Some(*to),
        _ => None,
    }
}

/// Where the outputs and the sends of the project go, read once from all
/// the part graphs.
#[derive(Debug, Default)]
pub(crate) struct Routes {
    /// The part that the head of each part feeds through a wire.
    outputs: HashMap<Id, Id>,
    /// The part that each send node feeds.
    sends: HashMap<NodeId, Id>,
}

impl Routes {
    pub(crate) fn of(project: &Project) -> Self {
        let mut routes = Self::default();
        for part in project.all_parts() {
            let Some(head) = part.graph.head else { continue };
            for from in part.graph.wires.iter().filter_map(|w| feed_of(w, head)) {
                if is_made(from) {
                    routes.sends.insert(from, part.id());
                } else {
                    routes.outputs.insert(owner_of(from), part.id());
                }
            }
        }
        routes
    }

    /// The part that the head of part `id` feeds through a wire.
    pub(crate) fn output_wire(&self, id: Id) -> Option<Id> {
        self.outputs.get(&id).copied()
    }

    /// The sends of `part`, in their order. A send node with no target is
    /// left out.
    pub(crate) fn sends(&self, part: &Part) -> Vec<Send> {
        part.send_nodes()
            .filter_map(|(id, send)| {
                Some(Send { target: *self.sends.get(&id)?, level: send.level_db, pre: send.pre })
            })
            .collect()
    }

    /// How many send nodes of the parts of `project` feed part `id`.
    pub(crate) fn sends_into(&self, project: &Project, id: Id) -> usize {
        project.parts.iter().flat_map(|part| part.send_nodes()).filter(|&(node, _)| self.send_target(node) == Some(id)).count()
    }

    /// The part that send node `node` feeds.
    pub(crate) fn send_target(&self, node: NodeId) -> Option<Id> {
        self.sends.get(&node).copied()
    }
}

impl Part {
    /// The send nodes of the part, in their order.
    pub(crate) fn send_nodes(&self) -> impl Iterator<Item = (NodeId, &SendNode)> + '_ {
        self.graph.nodes.values().filter_map(|node| match &node.body {
            Body::Send(send) => Some((node.id, send)),
            _ => None,
        })
    }

    /// The MIDI output port that the part sends what it plays to, and on
    /// which channel.
    pub(crate) fn midi_output(&self) -> Option<&MidiOutput> {
        self.graph.nodes.values().find_map(|node| match &node.body {
            Body::Io(Io { kind: IoKind::MidiOut(out) }) => Some(out),
            _ => None,
        })
    }

    /// Give the part the MIDI output `output`, or none.
    pub(crate) fn set_midi_output(&mut self, output: Option<MidiOutput>) {
        if self.midi_output() == output.as_ref() {
            return;
        }
        let id = midi_out_id(self.id());
        let head = self.graph.head;
        let graph = Arc::make_mut(&mut self.graph);
        graph.nodes.remove(&id);
        graph.wires.retain(|w| !w.touches(id));
        let (Some(output), Some(head)) = (output, head) else { return };
        let name = output.port.clone();
        graph.nodes.insert(id, Node { id, name, mute: false, body: Body::Io(Io { kind: IoKind::MidiOut(output) }) });
        graph.wires.push(live(node(head, Some(Port::Midi)), node(id, Some(Port::Notes))));
    }

    /// Remove the send nodes that `gone` takes, with the wires from the
    /// head into them.
    fn drop_send_nodes(&mut self, gone: impl Fn(NodeId) -> bool) {
        let ids: Vec<NodeId> = self.send_nodes().map(|(id, _)| id).filter(|id| gone(*id)).collect();
        if ids.is_empty() {
            return;
        }
        let graph = Arc::make_mut(&mut self.graph);
        for id in &ids {
            graph.nodes.remove(id);
        }
        graph.wires.retain(|w| !ids.iter().any(|id| w.touches(*id)));
    }

    /// Give the part the send nodes of `sends`, with the wires from the
    /// head into them, in place of the ones that it has. The wires out of
    /// them are the business of the parts of their targets. A send after
    /// the first [`MAX_SENDS`] gets no node.
    fn put_send_nodes(&mut self, sends: &[Send]) {
        self.drop_send_nodes(|_| true);
        let Some(head) = self.graph.head else { return };
        let part = self.id();
        let graph = Arc::make_mut(&mut self.graph);
        for (index, send) in sends.iter().take(MAX_SENDS).enumerate() {
            let id = send_id(part, index);
            let body = Body::Send(SendNode { level_db: send.level, pre: send.pre });
            graph.nodes.insert(id, Node { id, name: String::new(), mute: false, body });
            graph.wires.push(live(node(head, None), node(id, None)));
        }
    }
}

impl Wire {
    /// Whether an end of the wire is node `id` or a parameter of it.
    pub(crate) fn touches(&self, id: NodeId) -> bool {
        [&self.from.end, &self.to.end].into_iter().any(|end| end.node() == id)
    }
}

impl Project {
    /// The root part of the place of part `id`: the master of its nest, or
    /// of the song.
    pub(crate) fn root_of(&self, id: Id) -> Id {
        let nest = self.part(id).and_then(|t| t.nest);
        nest.and_then(|n| self.nest(n)).map_or(self.master.id, |nest| nest.master)
    }

    /// Whether part `id` is the root part of a place.
    pub(crate) fn is_root(&self, id: Id) -> bool {
        id == self.master.id || self.nests.values().any(|nest| nest.master == id)
    }

    /// Give the head of each root part the master, and a strip to a part
    /// with a master that is no longer a root part: after a file is read,
    /// or after an edit that makes or moves a nest. The master of the song
    /// and of each subproject is always a master. Gives a line for each
    /// root part whose head was a bus or a VCA, for the problems of the
    /// reading: that role is left out.
    pub(crate) fn mark_roots(&mut self) -> Vec<String> {
        let roots: BTreeSet<Id> = std::iter::once(self.master.id).chain(self.nests.values().map(|nest| nest.master)).collect();
        let parts = self.parts.iter_mut().chain(std::iter::once(&mut self.master));
        let mut problems = Vec::new();
        for part in parts {
            let root = roots.contains(&part.id());
            if root && part.is_folder() {
                problems.push(format!("{} is a master, and a master is not a folder: it is a master now", part.name));
                let part = Arc::make_mut(part);
                let Ok(()) = part.give_head(Role::Strip) else { continue };
                part.make_root(true);
                continue;
            }
            let role = part.role();
            if (role == Some(Role::Master)) != root && part.graph.head.is_some() {
                if root && let Some(was @ (Role::Bus | Role::Vca)) = role {
                    let was = if was == Role::Bus { "bus" } else { "VCA" };
                    problems.push(format!("{} is a master, and a master is not a {was}: it is a master now", part.name));
                }
                Arc::make_mut(part).make_root(root);
            }
        }
        problems
    }

    /// The part that the head of part `id` feeds when no wire leaves it.
    pub(crate) fn default_output(&self, id: Id) -> Id {
        let takes = |part: Id| self.part(part).and_then(|t| t.role()).is_some_and(Role::takes_children);
        default_feed(id, self.parts.len(), |at| self.part(at).and_then(|t| t.parent), takes, self.root_of(id))
    }

    /// The part that the head of part `id` feeds, `None` for the root part
    /// of its place: the target of its output wire, else its default.
    pub(crate) fn output(&self, id: Id) -> Option<Id> {
        self.output_with(&Routes::of(self), id)
    }

    /// [`Project::output`], with the routes read once.
    pub(crate) fn output_with(&self, routes: &Routes, id: Id) -> Option<Id> {
        if self.is_root(id) {
            return None;
        }
        let to = routes.output_wire(id).unwrap_or_else(|| self.default_output(id));
        (to != self.root_of(id)).then_some(to)
    }

    /// The parts of the project whose output or sends differ from those
    /// of the same part in `before`, an earlier state: for each, `output`,
    /// `sends` or both, as `part_get` names the fields. A change of a
    /// parent or of a role can change the output of other parts, and so can
    /// a part that goes.
    pub(crate) fn rerouted_since(&self, before: &Project) -> BTreeMap<Id, BTreeSet<&'static str>> {
        if !self.can_reroute_since(before) {
            return BTreeMap::new();
        }
        let (now, was) = (self.routes_of_parts(), before.routes_of_parts());
        let mut changed: BTreeMap<Id, BTreeSet<&'static str>> = BTreeMap::new();
        for (id, (output, sends)) in &now {
            let Some((output_was, sends_was)) = was.get(id) else { continue };
            if output != output_was {
                changed.entry(*id).or_default().insert("output");
            }
            if sends != sends_was {
                changed.entry(*id).or_default().insert("sends");
            }
        }
        changed
    }

    /// Whether a route can differ from `before`: a part or the master of a
    /// nest came or went, or a part graph (with its role), a parent or a
    /// nest of a part changed. A note edit changes none of them. A fader
    /// move changes the graph of its part, so the parts are then compared
    /// in full.
    fn can_reroute_since(&self, before: &Project) -> bool {
        let same_part = |now: &Arc<Part>, was: &Arc<Part>| {
            Arc::ptr_eq(now, was)
                || (now.id() == was.id()
                    && Arc::ptr_eq(&now.graph, &was.graph)
                    && now.parent == was.parent
                    && now.nest == was.nest)
        };
        let masters = |project: &Project| project.nests.values().map(|nest| nest.master).collect::<Vec<_>>();
        self.parts.len() != before.parts.len()
            || masters(self) != masters(before)
            || !self.all_parts().zip(before.all_parts()).all(|(now, was)| same_part(now, was))
    }

    /// The part that part `id` plays into, the root part of its place
    /// included.
    pub(crate) fn output_or_root(&self, id: Id) -> Id {
        self.output(id).unwrap_or_else(|| self.root_of(id))
    }

    /// The sends of part `id`, in their order.
    pub(crate) fn sends(&self, id: Id) -> Vec<Send> {
        self.part(id).map_or_else(Vec::new, |t| Routes::of(self).sends(t))
    }

    /// Make the head of part `id` feed `to`, `None` for the root part of
    /// its place. An output that equals the default keeps no wire.
    pub(crate) fn set_output(&mut self, id: Id, to: Option<Id>) {
        let Some(head) = self.part(id).and_then(|t| t.graph.head) else { return };
        self.remove_wires(|wire, holder| feed_of(wire, NodeId::new(holder)) == Some(head));
        let to = to.unwrap_or_else(|| self.root_of(id));
        if to == id || to == self.default_output(id) {
            return;
        }
        let Some(target) = self.part_mut(to) else { return };
        let Some(into) = target.graph.head else { return };
        Arc::make_mut(&mut target.graph).wires.push(output_wire(head, into));
    }

    /// Drop the output wire of part `id` when it equals the default, as a
    /// change of its group can make it.
    pub(crate) fn tidy_output(&mut self, id: Id) {
        if self.wires_the_default(&Routes::of(self), id) {
            self.set_output(id, Some(self.default_output(id)));
        }
    }

    /// Whether part `id` keeps an output wire into the part that it feeds
    /// by default.
    fn wires_the_default(&self, routes: &Routes, id: Id) -> bool {
        routes.output_wire(id) == Some(self.default_output(id))
    }

    /// Drop each output wire that now goes where the default output goes,
    /// after a group went or changed its role: the graph keeps no wire for
    /// the default.
    pub(crate) fn tidy_outputs(&mut self) {
        let routes = Routes::of(self);
        let tidy: Vec<Id> = self
            .all_parts()
            .map(|t| t.id())
            .filter(|id| self.wires_the_default(&routes, *id))
            .collect();
        for id in tidy {
            self.set_output(id, Some(self.default_output(id)));
        }
    }

    /// Give part `id` the sends `sends`, in place of the ones that it has.
    pub(crate) fn set_sends(&mut self, id: Id, sends: &[Send]) {
        let Some(part) = self.part(id) else { return };
        let old: Vec<NodeId> = part.send_nodes().map(|(node, _)| node).collect();
        if !old.is_empty() {
            self.remove_wires(|wire, _| old.iter().any(|node| matches!(wire.from.end, End::Node(n) if n == *node)));
        }
        let Some(part) = self.part_mut(id) else { return };
        part.put_send_nodes(sends);
        let nodes: Vec<NodeId> = part.send_nodes().map(|(node, _)| node).collect();
        for (node, send) in nodes.into_iter().zip(sends) {
            if let Some(target) = self.part_mut(send.target)
                && let Some(into) = target.graph.head
            {
                Arc::make_mut(&mut target.graph).wires.push(output_wire(node, into));
            }
        }
    }

    /// Remove from each part graph the wires that `gone` takes, given the
    /// wire and the id of the part that keeps it.
    fn remove_wires(&mut self, gone: impl Fn(&Wire, Id) -> bool) {
        let parts = self.parts.iter_mut().chain(std::iter::once(&mut self.master));
        for part in parts {
            let id = part.id();
            if part.graph.wires.iter().any(|w| gone(w, id)) {
                Arc::make_mut(&mut Arc::make_mut(part).graph).wires.retain(|w| !gone(w, id));
            }
        }
    }

    /// Remove the wires that part `id`, which the project no longer has,
    /// sent into the other parts, and the send nodes whose targets went
    /// with it.
    pub(crate) fn forget_wires_of(&mut self, id: Id) {
        self.remove_wires(|wire, _| {
            [&wire.from.end, &wire.to.end].into_iter().any(|end| owner_of(end.node()) == id)
        });
        self.drop_dangling_sends();
    }

    /// Remove each send node that feeds no part.
    pub(crate) fn drop_dangling_sends(&mut self) {
        let routes = Routes::of(self);
        let parts = self.parts.iter_mut().chain(std::iter::once(&mut self.master));
        for part in parts {
            if part.send_nodes().any(|(node, _)| routes.send_target(node).is_none()) {
                Arc::make_mut(part).drop_send_nodes(|node| routes.send_target(node).is_none());
            }
        }
    }

    /// Put each wire that a part read from its file holds
    /// ([`Part::hold_routes`]) into the part graph of its target, and drop
    /// an output wire that equals the default. Gives a line for each output
    /// or send to the part itself or to a part that the project does not
    /// have, for each route of a root part other than its own root, and for
    /// each output or send of a VCA, for the problems of the reading: they
    /// are left out, and such an output is the default output. Each root
    /// part gets the master first ([`Project::mark_roots`]).
    pub(crate) fn settle_routes(&mut self) -> Vec<String> {
        let marked = self.mark_roots();
        let mut moving: Vec<(Id, Wire)> = Vec::new();
        let parts = self.parts.iter_mut().chain(std::iter::once(&mut self.master));
        for part in parts {
            if !part.holds_routes() {
                continue;
            }
            let from = part.id();
            let graph = Arc::make_mut(&mut Arc::make_mut(part).graph);
            let (away, keep): (Vec<Wire>, Vec<Wire>) =
                std::mem::take(&mut graph.wires).into_iter().partition(|w| held(w, &graph.nodes).is_some());
            graph.wires = keep;
            moving.extend(away.into_iter().map(|w| (from, w)));
        }
        let mut problems = marked;
        for (from, wire) in moving {
            let (End::Node(source), End::Node(to)) = (&wire.from.end, &wire.to.end) else { continue };
            let is_output = !is_made(*source);
            let name = self.part(from).map_or_else(String::new, |t| t.name.clone());
            let what = if is_output { "its output" } else { "a send" };
            let root = self.is_root(from);
            if root && *to == ROOT_END {
                continue;
            }
            let named = if *to == ROOT_END { self.root_of(from) } else { owner_of(*to) };
            let target = named;
            if self.part(target).is_none() || target == from || root {
                problems.push(format!("{name}: {what} goes to part {named}, which it cannot: it is left out"));
                continue;
            }
            if is_output && target == self.default_output(from) {
                continue;
            }
            if self.part(from).and_then(|t| t.role()) == Some(Role::Vca) {
                problems.push(format!("{name} is a VCA, and a VCA plays no sound: {what} is left out"));
                continue;
            }
            if let Some(folder) = self.part(target).filter(|t| t.is_folder()) {
                problems.push(format!("{name}: {what} goes to {}, a folder with no strip to take it: it is left out", folder.name));
                continue;
            }
            if let Some(part) = self.part_mut(target)
                && let Some(into) = part.graph.head
            {
                Arc::make_mut(&mut part.graph).wires.push(output_wire(*source, into));
            }
        }
        self.drop_dangling_sends();
        problems
    }

    /// The parts that the head of each part feeds: its output and its
    /// sends.
    pub(crate) fn feeds(&self) -> HashMap<Id, Vec<Id>> {
        let routes = Routes::of(self);
        let feeds = |t: &Arc<Part>| {
            let sends = routes.sends(t).into_iter().map(|s| s.target);
            (t.id(), self.output_with(&routes, t.id()).into_iter().chain(sends).collect())
        };
        self.all_parts().map(feeds).collect()
    }

    /// The fields `output` and `sends` of each part, as the files of today
    /// keep them: `output` names the part that the head feeds, and is
    /// `None` for the root part of its place. A part that still holds its
    /// own ([`Part::hold_routes`]) gives those.
    pub(crate) fn routes_of_parts(&self) -> HashMap<Id, (Option<Id>, Vec<Send>)> {
        let routes = Routes::of(self);
        let of = |t: &Part| {
            if t.holds_routes() { t.held_routes() } else { (self.output_with(&routes, t.id()), routes.sends(t)) }
        };
        self.all_parts().map(|t| (t.id(), of(t))).collect()
    }

    /// A copy of the project in which each part holds its own output and
    /// sends ([`Part::hold_routes`]), as the files of today keep them.
    pub(crate) fn with_routes_held(&self) -> Project {
        let mut routes = self.routes_of_parts();
        let mut copy = self.clone();
        let parts = copy.parts.iter_mut().chain(std::iter::once(&mut copy.master));
        for part in parts {
            let (output, sends) = routes.remove(&part.id()).unwrap_or_default();
            Arc::make_mut(part).hold_routes(output, &sends);
        }
        copy
    }
}

impl Part {
    /// Keep in the part graph the wires of an output into `output` and of
    /// the sends `sends`, as a file of today gives them, until
    /// [`Project::settle_routes`] puts each into the part graph of its
    /// target. An output of `None` is a wire into [`ROOT_END`]: the root
    /// part of the place, which the part does not know.
    pub(crate) fn hold_routes(&mut self, output: Option<Id>, sends: &[Send]) {
        self.clear_routes();
        self.put_send_nodes(sends);
        let Some(head) = self.graph.head else { return };
        let nodes: Vec<NodeId> = self.send_nodes().map(|(node, _)| node).collect();
        let to = output.map_or(ROOT_END, NodeId::new);
        let graph = Arc::make_mut(&mut self.graph);
        graph.wires.push(output_wire(head, to));
        for (node, send) in nodes.into_iter().zip(sends) {
            graph.wires.push(output_wire(node, NodeId::new(send.target)));
        }
    }

    /// Whether the part holds its own output or sends
    /// ([`Part::hold_routes`]), until [`Project::settle_routes`].
    pub(crate) fn holds_routes(&self) -> bool {
        self.graph.wires.iter().any(|w| held(w, &self.graph.nodes).is_some())
    }

    /// The output and the sends that the part holds
    /// ([`Part::hold_routes`]), as a file of today keeps them: `None` for
    /// an output into the root part of the place, or for none held.
    pub(crate) fn held_routes(&self) -> (Option<Id>, Vec<Send>) {
        let held: HashMap<NodeId, NodeId> = self
            .graph
            .wires
            .iter()
            .filter_map(|w| match (&w.from.end, held(w, &self.graph.nodes)) {
                (End::Node(from), Some(to)) => Some((*from, to)),
                _ => None,
            })
            .collect();
        let output = self.graph.head.and_then(|head| held.get(&head)).filter(|to| **to != ROOT_END).map(|to| owner_of(*to));
        let sends = self
            .send_nodes()
            .filter_map(|(id, send)| Some(Send { target: owner_of(*held.get(&id)?), level: send.level_db, pre: send.pre }))
            .collect();
        (output, sends)
    }

    /// Take out of the part graph its send nodes, and the outputs and
    /// sends of other parts into the head: for a copy of the part in
    /// another place, which gets its routes from the parts of that place.
    pub(crate) fn clear_routes(&mut self) {
        self.drop_send_nodes(|_| true);
        let Some(head) = self.graph.head else { return };
        let gone = |w: &Wire, nodes: &std::collections::BTreeMap<NodeId, Node>| {
            feed_of(w, head).is_some() || held(w, nodes).is_some()
        };
        if self.graph.wires.iter().any(|w| gone(w, &self.graph.nodes)) {
            let graph = Arc::make_mut(&mut self.graph);
            let nodes = std::mem::take(&mut graph.nodes);
            graph.wires.retain(|w| !gone(w, &nodes));
            graph.nodes = nodes;
        }
    }
}
