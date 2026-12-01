//! The part graph: the nodes of the mix that a part owns, and the wires
//! that end in the part (ADR 0024, ADR 0051).
//!
//! Each part has at most one head node: the node that the row of the part
//! and its column in the mixer control. A strip is the head of a part that
//! plays, a bus the head of a group or a return, a VCA the head of a VCA
//! part, and the master the head of a root part. A part with no head is a
//! folder.
//!
//! A wire is kept in the part of its `to` end, so a part that reads
//! another changes no data of the other. A wire names the nodes of other
//! parts by id: the ids of nodes, devices and parts are one space, so a
//! device of the inserts of a strip is also a node, by the same number
//! (`model/ids.rs`).
//!
//! Each [`Part`](super::Part) keeps its part graph: its head, with the
//! role of the head (strip, bus or VCA), the fader, pan, mute, solo,
//! inserts, automation mode and attribute map, its send nodes and its MIDI
//! output, and the wires that end in it: the control wires from the VCAs
//! to the gain of the head, and the outputs and sends of other parts into
//! the head (`graph/routes.rs`). The head of a root part is the master
//! ([`Project::mark_roots`](super::Project::mark_roots)). A side-chain and
//! a further output of a device are fields of the device in the inserts,
//! and a lane feeds the head of its part with no wire, unless it has a
//! strip of its own (`graph/lane_strips.rs`). `sync/compose.rs` composes the project graph from
//! the part graphs. `graph/validate.rs` holds the rules of the wires.

use std::collections::BTreeMap;
use std::sync::Arc;

use paw_types::kinds::{KindId, ProducerFamily};
use paw_types::stream::{Prop, StreamType};
use serde_json::{Map, Value};

use super::ids::{NodeId, ParamKey};
use super::{AutoMode, Chain, DeviceInst, Id, LaneId, MidiOutput};
use crate::attr_map::AttrMap;

mod head;
mod lane_strips;
mod paths;
mod producers;
mod routes;
#[cfg(test)]
mod tests;
mod types;
mod validate;

pub(crate) use paths::{Local, PartPaths, local_word, made_word};
pub(crate) use lane_strips::{LaneStripRecord, lane_strip_place};
pub(crate) use producers::{LaneName, ProducerRecord, producer_place};
pub(crate) use types::ClipStreams;
pub(crate) use routes::{MAX_LANE_STRIPS, MAX_SENDS, Made, Routes, lane_strip_id, made_of, midi_out_id, moved_node, owner_of, producer_id, send_id};

/// The nodes of the mix that one part owns, and the wires that end in it.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PartGraph {
    /// The node that the row of the part controls: one of `nodes`, or
    /// `None` for a folder.
    pub head: Option<NodeId>,
    pub nodes: BTreeMap<NodeId, Node>,
    /// Each wire whose `to` end is in this part.
    pub wires: Vec<Wire>,
    /// The wire of each curve or state lane of the part: from the lane to
    /// a parameter, or to the state port, of a node of the part. No rule
    /// of the routes of sound reads them (`model/curves.rs`).
    pub lane_wires: Vec<LaneWire>,
    /// The strip that each clip lane with a strip of its own feeds, in
    /// place of the head: one of `nodes`, a lane strip (`lane_strips.rs`).
    /// A lane that is not here feeds the head.
    pub lane_feeds: BTreeMap<LaneId, NodeId>,
    /// The lines of wires that the file of the part gives and that name no
    /// node of the project: they play nothing, and the file keeps them as
    /// it read them.
    pub unresolved: Vec<String>,
    /// The names of the lanes that the file of the part gives a lane strip
    /// and that are no audio lane of the part, until the read of the
    /// project takes them as problems ([`Project::take_lost_lane_strips`]).
    pub lost_lanes: Vec<String>,
}

impl PartGraph {
    /// A graph with one node, `head`, as its head.
    pub(crate) fn with_head(head: Node) -> Self {
        let id = head.id;
        Self { head: Some(id), nodes: BTreeMap::from([(id, head)]), wires: Vec::new(), lane_wires: Vec::new(), lane_feeds: BTreeMap::new(), unresolved: Vec::new(), lost_lanes: Vec::new() }
    }

    /// A graph with one strip at 0 dB, centered, as its head: the graph of
    /// a new part.
    pub(crate) fn strip_head(id: NodeId) -> Self {
        Self::with_head(Node { id, name: String::new(), mute: false, body: Body::Strip(Strip::default()) })
    }

    /// Whether `end` is a node of the graph or a parameter of one.
    pub(crate) fn owns(&self, end: &PortRef) -> bool {
        self.nodes.contains_key(&end.end.node())
    }

    /// The head node, when the part has one.
    pub(crate) fn head_node(&self) -> Option<&Node> {
        self.head.and_then(|id| self.nodes.get(&id))
    }
}

/// One node of a part graph.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Node {
    pub id: NodeId,
    /// The name of the node. The head of a part in the graph of the part
    /// has no name of its own: it takes the name of its part.
    pub name: String,
    /// A muted node passes no sound. A muted VCA mutes its members.
    pub mute: bool,
    pub body: Body,
}

/// What a node does, with the fields of its role.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Body {
    /// Sums the lanes and nodes that feed it, and runs its inserts, its
    /// fader and its pan.
    Strip(Strip),
    /// A strip that groups or returns other strips. It runs as a strip.
    Bus(Strip),
    /// The strip at the end of a root part: the song's, or a nest's. The
    /// solo of the master of the song does nothing.
    Master(Strip),
    /// A level from a strip or a bus to another node.
    Send(SendNode),
    /// A fader, mute and solo over other strips and buses, with no sound.
    Vca(Vca),
    /// A port to the outside.
    Io(Io),
    /// Makes a stream from the lanes that it reads, out of the live graph.
    /// Its store wire gives the result to a lane: a derived lane.
    Producer(ProducerNode),
}

/// The fields of a producer node, with the wires between it and the lanes
/// of its part.
///
/// The wires of a producer end at lanes of its own part, so the node keeps
/// them. A lane end is not an end of [`Wire`]: the routes between parts
/// read only node ends.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ProducerNode {
    /// The kind of producer (`paw.producers.define`). A kind that no
    /// extension defines stays, and its lane keeps what it holds.
    pub kind: KindId<ProducerFamily>,
    /// The values that the producer reads, as its spec takes them.
    pub params: Map<String, Value>,
    pub seed: Option<u64>,
    /// The lanes that it reads, in order: the wires `"Notes" -> #p1`.
    pub reads: Vec<LaneEnd>,
    /// The lane that keeps its result: the store wire `#p1 => "Voicing"`.
    pub store: Option<LaneEnd>,
}

/// A lane of the part at one end of a wire of a producer, and the port of
/// the producer at the other end (`None` for its main port).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LaneEnd {
    pub lane: LaneId,
    pub port: Option<String>,
}

impl PartGraph {
    /// The producer nodes of the graph, with their ids, in order.
    pub(crate) fn producers(&self) -> impl Iterator<Item = (NodeId, &ProducerNode)> {
        self.nodes.iter().filter_map(|(id, node)| match &node.body {
            Body::Producer(producer) => Some((*id, producer)),
            _ => None,
        })
    }

    /// The producer whose store wire feeds lane `lane`: the lane is a
    /// derived lane.
    pub(crate) fn store_of(&self, lane: LaneId) -> Option<(NodeId, &ProducerNode)> {
        self.producers().find(|(_, producer)| producer.store.as_ref().is_some_and(|end| end.lane == lane))
    }
}

/// The role of a head node: what its part is for in the mix.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Role {
    Master,
    Vca,
    Bus,
    Strip,
}

impl Role {
    /// The role of a head with the body `body`; `None` for a body that is
    /// not a head.
    pub(crate) fn of(body: &Body) -> Option<Self> {
        match body {
            Body::Master(_) => Some(Role::Master),
            Body::Vca(_) => Some(Role::Vca),
            Body::Bus(_) => Some(Role::Bus),
            Body::Strip(_) => Some(Role::Strip),
            Body::Send(_) | Body::Io(_) | Body::Producer(_) => None,
        }
    }

    /// Whether the heads of the child parts feed a head of this role when
    /// no wire leaves them.
    pub(crate) fn takes_children(self) -> bool {
        matches!(self, Role::Bus | Role::Strip)
    }
}

/// The fields of a strip, a bus and a master.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Strip {
    /// The fader, in dB.
    pub gain_db: f64,
    /// -1 (left) to 1 (right).
    pub pan: f64,
    pub solo: bool,
    pub inserts: Inserts,
    /// How the MIDI 2.0 attributes of its notes reach an instrument that
    /// does not take them.
    pub attr_map: Option<AttrMap>,
    /// What a move of the fader, the pan or a parameter writes while the
    /// song plays, and whether the lanes play.
    pub automation: AutoMode,
    /// The channels of the sound that the node takes and gives: the
    /// property `channels` of the type of its ports.
    pub channels: Channels,
}

/// A count of channels of sound, from 1 to [`Channels::MAX`]. Two by
/// default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Channels(u8);

impl Channels {
    pub(crate) const STEREO: Self = Self(2);
    pub(crate) const MONO: Self = Self(1);
    /// The most channels that a node takes, as the stream kind `audio`
    /// declares them.
    pub(crate) const MAX: u32 = 64;

    /// The count `count`, or an error for 0 or a count over [`Self::MAX`].
    pub(crate) fn new(count: u32) -> anyhow::Result<Self> {
        match u8::try_from(count) {
            Ok(n) if (1..=Self::MAX).contains(&count) => Ok(Self(n)),
            _ => anyhow::bail!("a node takes 1 to {} channels, not {count}", Self::MAX),
        }
    }

    /// The count that a text gives as a number, or an error for a number
    /// that is not a whole count from 1 to [`Self::MAX`].
    pub(crate) fn of_number(value: f64) -> anyhow::Result<Self> {
        let count = (1..=Self::MAX).find(|n| (f64::from(*n) - value).abs() < f64::EPSILON);
        count.map_or_else(|| anyhow::bail!("a node takes 1 to {} channels, not {value}", Self::MAX), Self::new)
    }

    pub(crate) fn get(self) -> u32 {
        u32::from(self.0)
    }

    pub(crate) fn is_stereo(&self) -> bool {
        *self == Self::STEREO
    }

    /// The type of the sound of this count of channels.
    pub(crate) fn audio(self) -> StreamType {
        StreamType::with("audio", "channels", Prop::Count(self.get()))
    }
}

impl Default for Channels {
    fn default() -> Self {
        Self::STEREO
    }
}

impl serde::Serialize for Channels {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.0)
    }
}

impl<'de> serde::Deserialize<'de> for Channels {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let count = u32::deserialize(deserializer)?;
        Self::new(count).map_err(serde::de::Error::custom)
    }
}

/// The devices of a strip, and the chain that says how they play.
///
/// Two inserts are equal when they hold the same instances: the model
/// shares each device that did not change between two snapshots, so an
/// edit of a device makes a new instance.
#[derive(Clone, Debug, Default)]
pub(crate) struct Inserts {
    /// Each device, in signal order when there is no chain.
    pub devices: Vec<Arc<DeviceInst>>,
    /// The splits and branches over `devices`; `None` plays them in series.
    pub chain: Option<Arc<Chain>>,
}

impl PartialEq for Inserts {
    fn eq(&self, other: &Self) -> bool {
        let same_chain = match (&self.chain, &other.chain) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        same_chain
            && self.devices.len() == other.devices.len()
            && self.devices.iter().zip(&other.devices).all(|(a, b)| Arc::ptr_eq(a, b))
    }
}

/// The fields of a send.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct SendNode {
    /// The level, in dB.
    pub level_db: f64,
    /// Taken after the inserts and before the fader, pan and mute of the
    /// node that feeds it.
    pub pre: bool,
}

/// The fields of a VCA. Its control wires go to the gain of each member.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Vca {
    /// Added to the fader of each member, in dB.
    pub gain_db: f64,
    /// Solos each member.
    pub solo: bool,
}

/// A port to the outside.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Io {
    pub kind: IoKind,
}

/// The kinds of port to the outside.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum IoKind {
    /// A MIDI output port: what the node that feeds it plays.
    MidiOut(MidiOutput),
}

/// A connection from one port to another.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Wire {
    pub from: PortRef,
    pub to: PortRef,
    pub arrow: Arrow,
}

/// A live wire from a curve or state lane of a part to a parameter, or to
/// the state port, of a node of the same part.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct LaneWire {
    /// The id of the lane.
    pub lane: Id,
    pub to: PortRef,
}

/// One end of a wire: a lane, a node or a parameter, and a port of it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct PortRef {
    pub end: End,
    /// `None` for the main port of the end: `out` of a node it leaves, `in`
    /// of a node it enters.
    pub port: Option<Port>,
}

/// What a wire ends at.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum End {
    /// A node of a part graph, or a device of the inserts of a strip.
    Node(NodeId),
    /// A parameter of a node: the gain of a strip that a VCA controls.
    Param(NodeId, ParamKey),
}

impl End {
    /// The node of the end, or the node whose parameter it is.
    pub(crate) fn node(&self) -> NodeId {
        match self {
            End::Node(id) | End::Param(id, _) => *id,
        }
    }
}

/// A named port of a node or a device.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Port {
    /// The MIDI input of a strip: the notes of its lanes.
    Notes,
    /// The sound of a strip after its inserts, before its fader.
    Pre,
    /// The MIDI that a strip plays: its notes and its MIDI input.
    Midi,
    /// The side-chain input of a device.
    Key,
    /// A further output pair of a device: 2 for its second pair.
    Pair(u32),
    /// The state of a device, which a state lane gives.
    State,
}

/// What a wire carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrow {
    /// A signal that the engine or the turn computes.
    Live,
    /// A result that a lane keeps. Compose leaves it out: it carries no
    /// sound.
    #[cfg_attr(not(test), expect(dead_code, reason = "the lanes of results make store wires"))]
    Store,
}

/// The parameter of a strip that a VCA controls.
pub(crate) fn gain_param() -> ParamKey {
    ParamKey::from("gain")
}

/// The control wire from the VCA `vca` to the gain of the head `member`.
pub(crate) fn vca_wire(vca: NodeId, member: NodeId) -> Wire {
    Wire {
        from: PortRef { end: End::Node(vca), port: None },
        to: PortRef { end: End::Param(member, gain_param()), port: None },
        arrow: Arrow::Live,
    }
}

/// The part whose head the head of `part` feeds when no wire leaves the
/// head: the nearest ancestor whose head takes children
/// ([`Body::takes_children`]), else `root`, the root part of its place.
/// `parent_of` gives the parent of a part that exists. The walk stops
/// after `parts` steps, so a cycle of parents in a file ends at `root`.
pub(crate) fn default_feed(
    part: Id,
    parts: usize,
    parent_of: impl Fn(Id) -> Option<Id>,
    takes_children: impl Fn(Id) -> bool,
    root: Id,
) -> Id {
    let mut at = parent_of(part);
    for _ in 0..parts {
        let Some(parent) = at else { break };
        if takes_children(parent) {
            return parent;
        }
        at = parent_of(parent);
    }
    root
}
