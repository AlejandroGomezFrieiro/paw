//! The project graph, composed from the part graphs (ADR 0024, ADR 0053).
//!
//! [`compose`] works in three steps:
//!
//! 1. For each part that `Arc::ptr_eq` finds the same as in `was`, with the
//!    same part graph, it keeps the piece of the part. Else it reads the
//!    piece again from the part graph.
//! 2. When the shape of a piece changed (its nodes, wires, devices, parent
//!    or nest), a part came or went, the order of the parts changed or a
//!    nest is placed elsewhere, it resolves the edges and the order again.
//!    When only the level of a send changed, it resolves the edges and
//!    keeps the order.
//! 3. When a fader, a pan, a mute, a solo or the shape changed, it makes
//!    the mix again: the gain of each slot with its VCAs, and what a solo
//!    leaves audible.
//!
//! The sync plans the slots, the mix and the schedule of the engine from
//! the graph. The golden snapshots of the corpus songs give the composed
//! graph of each (`session/folder/corpus.rs`), and a property test proves
//! that a compose that keeps the pieces of `was` gives the graph of a
//! compose from nothing (`project_graph/props.rs`).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use super::nest::Placed;
use crate::model::graph::{Arrow, Body, Channels, End, Inserts, PartGraph, Port, PortRef, Wire, default_feed, gain_param};
use crate::model::ids::NodeId;
use crate::model::{DeviceInst, Id, NestId, Part, Project};

#[cfg(test)]
mod props;
#[cfg(test)]
mod tests;
#[cfg(any(test, feature = "test-support"))]
pub mod fixtures;

/// The project graph: the piece of each part, the edges between the
/// nodes that have a slot, their order, and the mix.
#[derive(Clone, Debug)]
pub struct ProjectGraph {
    pieces: BTreeMap<Id, Piece>,
    /// The parts in the order of the screen, the master of the song last.
    screen: Arc<[Id]>,
    placements: Placements,
    index: Arc<Index>,
    edges: Arc<[Edge]>,
    /// The nodes that have a slot, each after the nodes that feed it, the
    /// master of the song last.
    order: Arc<[NodeId]>,
    mix: Arc<BTreeMap<NodeId, Mix>>,
    /// The parts whose piece was read again, in the order of the screen.
    changed: Vec<Id>,
    /// The parts of `was` that the project does not have any more.
    removed: Vec<Id>,
    stats: ComposeStats,
}

/// The work that one [`compose`] did, for the count tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ComposeStats {
    /// The pieces read again from their part graphs.
    pub parts: u32,
    /// The edges and the order were resolved again.
    pub order: bool,
    /// The mix was made again.
    pub mix: bool,
}

/// What a signal does between two nodes that have a slot.
#[derive(Clone, Debug, PartialEq)]
pub enum Edge {
    /// The sound of `from` after its fader goes into `to`, or nowhere
    /// (`None`: the master of a nest that the song does not place).
    Output { from: NodeId, to: Option<NodeId> },
    /// Send node `node` takes the sound of `from` into `to`.
    Send { from: NodeId, node: NodeId, to: NodeId, level_db: f64, pre: bool },
    /// The device `device` of the strip `to` listens to the sound of `from`.
    Key { from: NodeId, device: NodeId, to: NodeId, pre: bool },
    /// The further output pair `pair` of the device `device` of the strip
    /// `from` plays into `to`.
    Out { from: NodeId, device: NodeId, pair: u32, to: NodeId },
}

impl Edge {
    fn from(&self) -> NodeId {
        match self {
            Edge::Output { from, .. } | Edge::Send { from, .. } | Edge::Key { from, .. } | Edge::Out { from, .. } => {
                *from
            }
        }
    }

    fn to(&self) -> Option<NodeId> {
        match self {
            Edge::Output { to, .. } => *to,
            Edge::Send { to, .. } | Edge::Key { to, .. } | Edge::Out { to, .. } => Some(*to),
        }
    }

    /// Whether the edge carries the sound that a solo follows.
    fn carries_solo(&self) -> bool {
        matches!(self, Edge::Output { .. } | Edge::Send { .. })
    }
}

/// The fader of a node that has a slot, with its VCAs added.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mix {
    /// Its own fader and the fader of each of its VCAs, in dB.
    pub gain_db: f64,
    pub pan: f64,
    /// Muted by itself or by one of its VCAs.
    pub mute: bool,
    /// Silent because a solo elsewhere does not reach it.
    pub quiet: bool,
    /// The node takes one channel: the converter `mono` sums what plays
    /// into it (ADR 0028).
    pub mono: bool,
}

/// Where the clips of nests place them: the part that holds the first
/// clip of each nest, and of each stem.
#[derive(Clone, Debug, Default, PartialEq)]
struct Placements {
    hosts: BTreeMap<NestId, Id>,
    stems: BTreeMap<Id, Id>,
}

impl Placements {
    fn of(project: &Project) -> Self {
        let placed = Placed::of(project);
        Self { hosts: placed.hosts.into_iter().collect(), stems: placed.stems.into_iter().collect() }
    }
}

/// One part as compose reads it.
#[derive(Clone, Debug)]
struct Piece {
    part: Arc<Part>,
    graph: Arc<PartGraph>,
    read: Arc<Read>,
}

/// What compose reads of a part graph, by what each field changes.
#[derive(Debug, PartialEq)]
struct Read {
    shape: Shape,
    sends: Vec<(NodeId, f64, bool)>,
    faders: Vec<(NodeId, Fader)>,
}

/// What the edges and the order depend on.
#[derive(Debug, PartialEq)]
struct Shape {
    parent: Option<Id>,
    nest: Option<NestId>,
    head: Option<(NodeId, Role)>,
    /// The nodes that have a slot, and the VCAs, with their roles.
    nodes: Vec<(NodeId, Role)>,
    /// The send nodes.
    sends: Vec<NodeId>,
    /// Each device of the inserts of each strip, in order, and its strip.
    devices: Vec<(NodeId, NodeId)>,
    /// The live wires that end in the part.
    wires: Vec<Wire>,
}

/// The roles that compose tells apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Role {
    Strip,
    Bus,
    Master,
    Vca,
}

impl Role {
    fn of(body: &Body) -> Option<Role> {
        match body {
            Body::Strip(_) => Some(Role::Strip),
            Body::Bus(_) => Some(Role::Bus),
            Body::Master(_) => Some(Role::Master),
            Body::Vca(_) => Some(Role::Vca),
            Body::Send(_) | Body::Io(_) | Body::Producer(_) => None,
        }
    }

    fn has_slot(self) -> bool {
        self != Role::Vca
    }

    fn takes_children(self) -> bool {
        matches!(self, Role::Strip | Role::Bus)
    }
}

/// The fields of a node that the mix reads.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fader {
    gain_db: f64,
    pan: f64,
    mute: bool,
    solo: bool,
    mono: bool,
}

impl Read {
    fn of(part: &Part, graph: &PartGraph, song_master: bool) -> Self {
        let mut shape = Shape {
            parent: part.parent,
            nest: part.nest,
            head: graph.head_node().and_then(|n| Some((n.id, Role::of(&n.body)?))),
            nodes: Vec::new(),
            sends: Vec::new(),
            devices: Vec::new(),
            wires: graph.wires.iter().filter(|w| w.arrow == Arrow::Live).cloned().collect(),
        };
        let mut sends = Vec::new();
        let mut faders = Vec::new();
        for node in graph.nodes.values() {
            let fader = |gain_db, pan, solo, mono| Fader { gain_db, pan, mute: node.mute, solo, mono };
            match &node.body {
                Body::Strip(strip) | Body::Bus(strip) | Body::Master(strip) => {
                    faders.push((node.id, fader(strip.gain_db, strip.pan, strip.solo, strip.channels == Channels::MONO)));
                    shape.devices.extend(strip.inserts.devices.iter().map(|d| (NodeId::new(d.id), node.id)));
                    shape.wires.extend(device_wires(part.id(), &strip.inserts, song_master));
                }
                Body::Vca(vca) => faders.push((node.id, fader(vca.gain_db, 0.0, vca.solo, false))),
                Body::Send(send) => {
                    shape.sends.push(node.id);
                    sends.push((node.id, send.level_db, send.pre));
                }
                Body::Io(_) | Body::Producer(_) => {}
            }
            if let Some(role) = Role::of(&node.body) {
                shape.nodes.push((node.id, role));
            }
        }
        Self { shape, sends, faders }
    }
}

/// The wires that the devices of `inserts`, in part `part`, give by their
/// fields: the side-chain of each device from the head of its source, and
/// each further output pair into the head of its target. A device that a
/// tap of the chain feeds hears the tap, and the song master plays no
/// further output. The master of a subproject plays them as any part. A side-chain or an output to the part itself gives no wire.
fn device_wires(part: Id, inserts: &Inserts, song_master: bool) -> Vec<Wire> {
    let tapped = |device: &DeviceInst| inserts.chain.as_ref().is_some_and(|c| c.tap_of(device.id.into()).is_some());
    let end = |id: u64, port| PortRef { end: End::Node(NodeId::new(id)), port };
    let live = |from, to| Wire { from, to, arrow: Arrow::Live };
    let mut wires = Vec::new();
    for device in &inserts.devices {
        if let Some(source) = device.sidechain.filter(|s| *s != part && !tapped(device)) {
            wires.push(live(end(source, device.sidechain_pre.then_some(Port::Pre)), end(device.id, Some(Port::Key))));
        }
        if song_master {
            continue;
        }
        for (&pair, &target) in device.outputs.iter().filter(|(pair, target)| **pair >= 2 && **target != part) {
            wires.push(live(end(device.id, Some(Port::Pair(pair))), end(target, None)));
        }
    }
    wires
}

impl PartialEq for ProjectGraph {
    /// The same graph, whatever work made it: the stats are not compared.
    fn eq(&self, other: &Self) -> bool {
        self.pieces.len() == other.pieces.len()
            && self.pieces.iter().zip(&other.pieces).all(|((a_id, a), (b_id, b))| {
                a_id == b_id && Arc::ptr_eq(&a.part, &b.part) && a.graph == b.graph && a.read == b.read
            })
            && self.screen == other.screen
            && self.placements == other.placements
            && self.edges == other.edges
            && self.order == other.order
            && self.mix == other.mix
    }
}

impl ProjectGraph {
    pub fn stats(&self) -> ComposeStats {
        self.stats
    }

    pub fn edges(&self) -> &Arc<[Edge]> {
        &self.edges
    }

    pub fn order(&self) -> &Arc<[NodeId]> {
        &self.order
    }

    pub fn mix(&self) -> &Arc<BTreeMap<NodeId, Mix>> {
        &self.mix
    }

    /// The parts whose piece this compose read again.
    pub fn changed(&self) -> &[Id] {
        &self.changed
    }

    /// The parts of the graph before that the project does not have.
    pub fn removed(&self) -> &[Id] {
        &self.removed
    }

    /// The part that owns node `node`, when the node has a slot or is a
    /// VCA.
    pub fn part_of(&self, node: NodeId) -> Option<Id> {
        self.index.roles.get(&node).map(|(part, _)| *part)
    }

    /// The part `part`, as this graph read it.
    pub fn part(&self, part: Id) -> Option<&Arc<Part>> {
        self.pieces.get(&part).map(|p| &p.part)
    }

    /// The head node of part `part`.
    pub fn head_of(&self, part: Id) -> Option<NodeId> {
        self.pieces.get(&part).and_then(|p| p.graph.head)
    }

    /// The head node of part `part`, when the head has a slot.
    pub fn slot_head(&self, part: Id) -> Option<NodeId> {
        let (head, role) = self.pieces.get(&part)?.read.shape.head?;
        role.has_slot().then_some(head)
    }

    /// The nodes of part `part` that have a slot and are not its head: its
    /// lane strips, in the order of their ids.
    pub fn other_slots(&self, part: Id) -> impl Iterator<Item = NodeId> + '_ {
        let shape = self.pieces.get(&part).map(|p| &p.read.shape);
        let head = shape.and_then(|s| s.head).map(|(head, _)| head);
        shape.into_iter().flat_map(|s| &s.nodes).filter(move |(node, role)| role.has_slot() && Some(*node) != head).map(|(node, _)| *node)
    }

    /// The VCA nodes whose fader node `member` follows, in the order of
    /// their parts.
    pub fn vcas_of(&self, member: NodeId) -> &[NodeId] {
        self.index.vcas.get(&member).map_or(&[], Vec::as_slice)
    }

    /// The nodes that the VCA node `vca` controls.
    pub fn members_of(&self, vca: NodeId) -> &[NodeId] {
        self.index.members.get(&vca).map_or(&[], Vec::as_slice)
    }

    /// The parts in the order of the screen, the master of the song last.
    pub fn screen(&self) -> &[Id] {
        &self.screen
    }

    /// The master part of the song: the last part of the screen.
    pub fn master(&self) -> Id {
        song_master(&self.screen)
    }

    /// The head of the master of the song.
    pub fn master_head(&self) -> Option<NodeId> {
        self.slot_head(self.master())
    }

    /// With the nodes of `soloed` heard alone, the nodes that still sound
    /// (the rule of a solo in place).
    pub fn audible(&self, soloed: &HashSet<NodeId>) -> HashSet<NodeId> {
        audible(soloed, &self.edges)
    }
}

/// Compose the project graph of `project`, and keep what did not change
/// since `was`.
pub fn compose(project: &Project, was: Option<&ProjectGraph>) -> ProjectGraph {
    let screen: Arc<[Id]> = project.all_parts().map(|part| part.id()).collect();
    let placements = Placements::of(project);
    let mut stats = ComposeStats::default();
    let mut shape_changed = was.is_none_or(|w| w.screen != screen || w.placements != placements);
    let mut sends_changed = false;
    let mut faders_changed = false;
    let mut pieces = BTreeMap::new();
    let mut changed = Vec::new();
    for part in project.all_parts() {
        let graph = &part.graph;
        let old = was.and_then(|w| w.pieces.get(&part.id()));
        let piece = match old {
            Some(old) if Arc::ptr_eq(&old.part, part) && Arc::ptr_eq(&old.graph, graph) => old.clone(),
            _ => {
                stats.parts += 1;
                changed.push(part.id());
                let read = Read::of(part, graph, part.id() == project.master.id());
                let before = old.map(|o| &*o.read);
                shape_changed |= before.is_none_or(|b| b.shape != read.shape);
                sends_changed |= before.is_none_or(|b| b.sends != read.sends);
                faders_changed |= before.is_none_or(|b| b.faders != read.faders);
                Piece { part: part.clone(), graph: graph.clone(), read: Arc::new(read) }
            }
        };
        pieces.insert(part.id(), piece);
    }
    let removed: Vec<Id> = was.map_or_else(Vec::new, |w| w.pieces.keys().copied().filter(|id| !pieces.contains_key(id)).collect());
    let index = match was {
        Some(w) if !shape_changed => w.index.clone(),
        _ => Arc::new(Index::of(&pieces, &screen)),
    };
    let resolved = match was {
        Some(w) if !shape_changed && !sends_changed && !faders_changed => (w.edges.clone(), w.order.clone(), w.mix.clone()),
        _ => {
            let resolver = Resolver { pieces: &pieces, placements: &placements, index: &index, master: song_master(&screen) };
            let (edges, order) = match was {
                Some(w) if !shape_changed && !sends_changed => (w.edges.clone(), w.order.clone()),
                Some(w) if !shape_changed => (resolver.edges(), w.order.clone()),
                _ => {
                    stats.order = true;
                    let edges = resolver.edges();
                    let order = resolver.order(&edges);
                    (edges, order)
                }
            };
            let mix = match was {
                Some(w) if !shape_changed && !faders_changed => w.mix.clone(),
                _ => {
                    stats.mix = true;
                    Arc::new(resolver.mix(&edges))
                }
            };
            (edges, order, mix)
        }
    };
    let (edges, order, mix) = resolved;
    ProjectGraph { pieces, screen, placements, index, edges, order, mix, changed, removed, stats }
}

/// The master part of the song: the last part of `screen`, the parts of
/// a project in their order.
fn song_master(screen: &[Id]) -> Id {
    *screen.last().expect("a project has its master part")
}

/// The indexes over all pieces that depend only on their shapes, kept
/// while no shape changes.
#[derive(Debug, Default)]
struct Index {
    /// The place of each part on the screen.
    places: HashMap<Id, usize>,
    /// The part and the role of each node that has a slot, and of each VCA.
    roles: HashMap<NodeId, (Id, Role)>,
    /// The part of each send node.
    sends: HashMap<NodeId, Id>,
    /// The strip and the place in it of each device.
    devices: HashMap<NodeId, (NodeId, usize)>,
    /// The master of each nest, and of the song (`None`).
    masters: HashMap<Option<NestId>, Id>,
    /// The VCAs of each node that has a slot, once each, in the place of
    /// their parts.
    vcas: HashMap<NodeId, Vec<NodeId>>,
    /// The members of each VCA, in the place of their parts.
    members: HashMap<NodeId, Vec<NodeId>>,
}

impl Index {
    fn of(pieces: &BTreeMap<Id, Piece>, screen: &[Id]) -> Self {
        let mut index = Self { places: screen.iter().enumerate().map(|(i, id)| (*id, i)).collect(), ..Self::default() };
        for (id, piece) in pieces {
            let shape = &piece.read.shape;
            index.roles.extend(shape.nodes.iter().map(|(node, role)| (*node, (*id, *role))));
            index.sends.extend(shape.sends.iter().map(|node| (*node, *id)));
            let mut place: HashMap<NodeId, usize> = HashMap::new();
            for (device, strip) in &shape.devices {
                let at = place.entry(*strip).or_default();
                index.devices.insert(*device, (*strip, *at));
                *at += 1;
            }
            if let Some((_, Role::Master)) = shape.head {
                index.masters.entry(shape.nest).or_insert(*id);
            }
        }
        index.vcas = index.vcas_of(pieces);
        for (member, vcas) in &index.vcas {
            for vca in vcas {
                index.members.entry(*vca).or_default().push(*member);
            }
        }
        let mut members = std::mem::take(&mut index.members);
        for list in members.values_mut() {
            list.sort_by_key(|member| index.place(*member));
        }
        index.members = members;
        index
    }

    fn role(&self, node: NodeId) -> Option<Role> {
        self.roles.get(&node).map(|(_, role)| *role)
    }

    /// The part that owns node `node`, when it has a slot or is a VCA.
    fn owner(&self, node: NodeId) -> Option<Id> {
        self.roles.get(&node).map(|(part, _)| *part)
    }

    fn has_slot(&self, node: NodeId) -> bool {
        self.role(node).is_some_and(Role::has_slot)
    }

    /// The order of a node among the others: the place of its part on the
    /// screen, then its id.
    fn place(&self, node: NodeId) -> (usize, NodeId) {
        let part = self.roles.get(&node).map(|(part, _)| *part);
        (part.and_then(|p| self.places.get(&p).copied()).unwrap_or(usize::MAX), node)
    }

    /// The VCAs of each node that has a slot, once each, in the place of
    /// their parts: the control wires to its gain.
    fn vcas_of(&self, pieces: &BTreeMap<Id, Piece>) -> HashMap<NodeId, Vec<NodeId>> {
        let gain = gain_param();
        let mut vcas: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        for piece in pieces.values() {
            for wire in &piece.read.shape.wires {
                let (End::Node(vca), End::Param(member, param)) = (&wire.from.end, &wire.to.end) else { continue };
                if *param == gain && self.role(*vca) == Some(Role::Vca) && self.has_slot(*member) {
                    let list = vcas.entry(*member).or_default();
                    if !list.contains(vca) {
                        list.push(*vca);
                    }
                }
            }
        }
        for list in vcas.values_mut() {
            list.sort_by_key(|vca| self.place(*vca));
        }
        vcas
    }
}

/// The edges, the order and the mix, resolved from the pieces and their
/// index.
struct Resolver<'g> {
    pieces: &'g BTreeMap<Id, Piece>,
    placements: &'g Placements,
    index: &'g Index,
    /// The master part of the song.
    master: Id,
}

impl<'g> Resolver<'g> {
    fn piece(&self, part: Id) -> Option<&'g Piece> {
        self.pieces.get(&part)
    }

    /// The head of part `part`, when it has a slot.
    fn slot_head(&self, part: Id) -> Option<NodeId> {
        let (head, role) = self.piece(part)?.read.shape.head?;
        role.has_slot().then_some(head)
    }

    /// The root part of the place of `part`: the master of its nest, or of
    /// the song.
    fn root_of(&self, part: &Piece) -> Id {
        part.read.shape.nest.and_then(|n| self.index.masters.get(&Some(n)).copied()).unwrap_or(self.master)
    }

    /// Where the node `node` of `piece` goes: the wire that leaves a node
    /// that is not the head, else the head of its part; for the head, the
    /// row of the stem that the part is, the part that places the nest of
    /// a nest's master, the wire that leaves the node, or the default
    /// ([`default_feed`]).
    fn output_of(&self, piece: &Piece, node: NodeId, role: Role, wire: Option<NodeId>) -> Option<NodeId> {
        let shape = &piece.read.shape;
        let head = shape.head.filter(|(_, role)| role.has_slot()).map(|(head, _)| head);
        if head.is_some_and(|head| head != node) {
            return wire.or(head);
        }
        if let Some(head) = self.placements.stems.get(&piece.part.id()).and_then(|row| self.slot_head(*row)) {
            return Some(head);
        }
        if role == Role::Master {
            let host = shape.nest.and_then(|n| self.placements.hosts.get(&n));
            return host.and_then(|h| self.slot_head(*h));
        }
        if wire.is_some() {
            return wire;
        }
        let parent_of = |id: Id| self.piece(id).and_then(|p| p.read.shape.parent).filter(|p| self.pieces.contains_key(p));
        let takes_children = |id: Id| self.piece(id).and_then(|p| p.read.shape.head).is_some_and(|(_, r)| r.takes_children());
        let target = default_feed(piece.part.id(), self.pieces.len(), parent_of, takes_children, self.root_of(piece));
        self.slot_head(target).or_else(|| self.slot_head(self.master))
    }

    /// The edges of every node that has a slot, in the order of their
    /// sources: the place of the source, then its output, its sends, its
    /// keys and its further outputs, each in the order of its own place.
    fn edges(&self) -> Arc<[Edge]> {
        let mut outputs: HashMap<NodeId, NodeId> = HashMap::new();
        let mut send_from: HashMap<NodeId, NodeId> = HashMap::new();
        let mut send_to: HashMap<NodeId, NodeId> = HashMap::new();
        let mut keys = Vec::new();
        let mut outs = Vec::new();
        for piece in self.pieces.values() {
            for wire in &piece.read.shape.wires {
                let (End::Node(from), End::Node(to)) = (&wire.from.end, &wire.to.end) else { continue };
                let (from, to) = (*from, *to);
                match (wire.from.port, wire.to.port) {
                    (None, None) if self.index.has_slot(from) && self.index.sends.contains_key(&to) => {
                        send_from.insert(to, from);
                    }
                    (None, None) if self.index.sends.contains_key(&from) && self.index.has_slot(to) => {
                        send_to.insert(from, to);
                    }
                    (None, None) if self.index.has_slot(from) && self.index.has_slot(to) && from != to => {
                        outputs.entry(from).or_insert(to);
                    }
                    (None | Some(Port::Pre), Some(Port::Key))
                        if self.index.has_slot(from) && self.index.owner(from) != Some(self.master) =>
                    {
                        if let Some(&(strip, place)) = self.index.devices.get(&to) {
                            let pre = wire.from.port.is_some();
                            keys.push(((self.index.place(strip), place), Edge::Key { from, device: to, to: strip, pre }));
                        }
                    }
                    (Some(Port::Pair(pair)), None) if self.index.has_slot(to) => {
                        if let Some(&(strip, place)) = self.index.devices.get(&from) {
                            outs.push(((place, pair), Edge::Out { from: strip, device: from, pair, to }));
                        }
                    }
                    _ => {}
                }
            }
        }
        let mut edges = Vec::new();
        for piece in self.pieces.values().filter(|p| p.part.id() != self.master) {
            for (node, role) in piece.read.shape.nodes.iter().filter(|(_, role)| role.has_slot()) {
                let to = self.output_of(piece, *node, *role, outputs.get(node).copied());
                edges.push(Edge::Output { from: *node, to });
            }
            for (node, level_db, pre) in &piece.read.sends {
                if let (Some(&from), Some(&to)) = (send_from.get(node), send_to.get(node)) {
                    edges.push(Edge::Send { from, node: *node, to, level_db: *level_db, pre: *pre });
                }
            }
        }
        keys.sort_by_key(|(place, _)| *place);
        outs.sort_by_key(|(place, _)| *place);
        edges.extend(keys.into_iter().map(|(_, edge)| edge));
        edges.extend(outs.into_iter().map(|(_, edge)| edge));
        edges.sort_by_key(|edge| self.index.place(edge.from()));
        edges.into()
    }

    /// The nodes that have a slot, each after every node that feeds it:
    /// a walk from each node in its place, through what feeds it in the
    /// place of each source. The master of the song comes last.
    fn order(&self, edges: &[Edge]) -> Arc<[NodeId]> {
        let mut sources: Vec<NodeId> = self
            .index
            .roles
            .iter()
            .filter(|(_, (part, role))| role.has_slot() && *part != self.master)
            .map(|(node, _)| *node)
            .collect();
        sources.sort_by_key(|node| self.index.place(*node));
        let mut feeders: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
        for edge in edges {
            if let Some(to) = edge.to() {
                feeders.entry(to).or_default().push(edge.from());
            }
        }
        let mut seen = HashSet::new();
        let mut order = Vec::with_capacity(sources.len() + 1);
        for node in &sources {
            visit(*node, &feeders, &mut seen, &mut order);
        }
        order.extend(self.slot_head(self.master));
        order.into()
    }

    /// The fader of each node that has a slot, with its VCAs, and whether
    /// a solo leaves it quiet.
    fn mix(&self, edges: &[Edge]) -> BTreeMap<NodeId, Mix> {
        let faders: HashMap<NodeId, Fader> =
            self.pieces.values().flat_map(|p| p.read.faders.iter().copied()).collect();
        let vcas = &self.index.vcas;
        let in_vcas = |node: NodeId| vcas.get(&node).into_iter().flatten().filter_map(|v| faders.get(v));
        let song_master = self.slot_head(self.master);
        let slots: Vec<NodeId> = self.index.roles.iter().filter(|(_, (_, r))| r.has_slot()).map(|(n, _)| *n).collect();
        let soloed: HashSet<NodeId> = slots
            .iter()
            .copied()
            .filter(|n| Some(*n) != song_master)
            .filter(|n| faders.get(n).is_some_and(|f| f.solo) || in_vcas(*n).any(|v| v.solo))
            .collect();
        let audible = audible(&soloed, edges);
        slots
            .iter()
            .filter_map(|node| {
                let own = faders.get(node)?;
                let mix = Mix {
                    gain_db: own.gain_db + in_vcas(*node).map(|v| v.gain_db).sum::<f64>(),
                    pan: own.pan,
                    mute: own.mute || in_vcas(*node).any(|v| v.mute),
                    quiet: Some(*node) != song_master && !soloed.is_empty() && !audible.contains(node),
                    mono: own.mono,
                };
                Some((*node, mix))
            })
            .collect()
    }
}

/// Visit `node` after what feeds it, once.
fn visit(node: NodeId, feeders: &HashMap<NodeId, Vec<NodeId>>, seen: &mut HashSet<NodeId>, order: &mut Vec<NodeId>) {
    if !seen.insert(node) {
        return;
    }
    for feeder in feeders.get(&node).into_iter().flatten() {
        visit(*feeder, feeders, seen, order);
    }
    order.push(node);
}

/// With some node soloed, the nodes that still sound: the soloed nodes,
/// each node whose outputs lead to a soloed node, and each node that the
/// sound of all of these reaches through outputs and sends. The sends of
/// the parts in a soloed group reach their returns, as in the mix.
fn audible(soloed: &HashSet<NodeId>, edges: &[Edge]) -> HashSet<NodeId> {
    let mut down: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    let mut up: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for edge in edges.iter().filter(|e| e.carries_solo()) {
        let Some(to) = edge.to() else { continue };
        down.entry(edge.from()).or_default().push(to);
        if matches!(edge, Edge::Output { .. }) {
            up.entry(to).or_default().push(edge.from());
        }
    }
    let feeding = reach(soloed.iter().copied(), &up);
    reach(feeding, &down)
}

/// The nodes of `from`, and each node that `links` leads to from them, at
/// any depth.
fn reach(from: impl IntoIterator<Item = NodeId>, links: &HashMap<NodeId, Vec<NodeId>>) -> HashSet<NodeId> {
    let mut ahead: Vec<NodeId> = from.into_iter().collect();
    let mut seen = HashSet::new();
    while let Some(node) = ahead.pop() {
        if seen.insert(node) {
            ahead.extend(links.get(&node).into_iter().flatten());
        }
    }
    seen
}
