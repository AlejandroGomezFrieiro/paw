//! The project graph through `paw.api.graph_project` (ADR 0089): the nodes
//! of each part graph, and each wire of the composed graph, with the
//! default outputs that no part keeps.
//!
//! The kernel keeps the rule of the default output, so a view reads it
//! here and does not find it again.

use schemars::JsonSchema;
use serde::Serialize;

use super::Document;
use super::kinds::KindBook;
use super::graph::{NodeView, WireEnd};
use paw_types::stream::Join;

use crate::model::graph::{Body, ClipStreams, End, Wire, owner_of};
use crate::model::ids::NodeId;
use crate::model::{Id, LaneId, Part, Project};
use crate::sync::compose::{Edge, ProjectGraph, compose};

/// The project graph, as `paw.api.graph_project()` gives it.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "ProjectGraph")]
pub(crate) struct ProjectGraphView {
    /// Changes only when a node or a wire comes or goes, or the order of
    /// the parts changes: a view keeps its layout while it is the same.
    revision: u64,
    /// The parts in the order of the screen, the master of the song last.
    parts: Vec<Id>,
    /// Each node of each part graph, in the order of `parts`.
    nodes: Vec<NodeView>,
    wires: Vec<ProjectWire>,
    /// The nodes that have a slot, each after the nodes that feed it.
    order: Vec<Id>,
}

/// A wire of the project graph.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "ProjectWire")]
struct ProjectWire {
    from: WireEnd,
    to: WireEnd,
    kind: WireKind,
    /// The default output of a head or a lane, which no part keeps.
    default: bool,
    /// The part whose file keeps the wire; nil for a default.
    #[serde(skip_serializing_if = "Option::is_none")]
    kept_in: Option<Id>,
    /// A store wire: the lane at its `to` end keeps the result of the
    /// producer at its `from` end.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    store: bool,
    /// The converter that paw puts on the wire, because the types of its
    /// two ends differ: `mono` or `stereo`.
    #[serde(skip_serializing_if = "Option::is_none")]
    convert: Option<&'static str>,
}

/// What a wire carries.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum WireKind {
    Audio,
    Notes,
    /// A VCA to the gain of a member, or a curve or state lane to a
    /// parameter or the state of a node or a device of its part.
    Control,
    /// The sound that a device listens to: a side-chain.
    Key,
}

/// The composed graph of the last call, and its revision.
#[derive(Debug, Default)]
pub(super) struct Composed {
    graph: Option<ProjectGraph>,
    revision: u64,
}

fn node_end(node: NodeId, port: Option<&str>) -> WireEnd {
    WireEnd { node: Some(node.get()), port: port.map(str::to_owned), ..WireEnd::default() }
}

fn device_end(device: NodeId, port: String) -> WireEnd {
    WireEnd { device: Some(device.get()), port: Some(port), ..WireEnd::default() }
}

/// The ports of a pre-fader tap: `pre`, or the main port.
fn pre_port(pre: bool) -> Option<&'static str> {
    pre.then_some("pre")
}

impl Document {
    /// The project graph now: see [`ProjectGraphView`]. It composes only
    /// the parts that changed since the last call.
    pub(crate) fn graph_project(&mut self) -> ProjectGraphView {
        let graph = compose(&self.project, self.composed.graph.as_ref());
        if graph.stats().order {
            self.composed.revision += 1;
        }
        let view = View { graph: &graph, kinds: &self.kinds, streams: self.kinds.clip_streams() }.of(self.composed.revision);
        self.composed.graph = Some(graph);
        view
    }
}

/// Reads a composed graph into its view.
struct View<'a> {
    graph: &'a ProjectGraph,
    /// The kinds of clip, which give the stream of each lane.
    kinds: &'a KindBook,
    streams: ClipStreams,
}

impl View<'_> {
    fn of(&self, revision: u64) -> ProjectGraphView {
        let parts: Vec<&Part> = self.graph.screen().iter().filter_map(|id| self.graph.part(*id).map(|t| &**t)).collect();
        let nodes = parts.iter().flat_map(|part| part.graph.nodes.keys().filter_map(|id| NodeView::of(part, *id))).collect();
        let mut wires: Vec<ProjectWire> = parts.iter().flat_map(|part| self.lane_wires(part)).collect();
        wires.extend(self.graph.edges().iter().flat_map(|edge| self.edge_wires(edge)));
        wires.extend(parts.iter().flat_map(|part| self.vca_wires(part)));
        wires.extend(parts.iter().flat_map(|part| curve_wires(part)));
        wires.extend(parts.iter().flat_map(|part| self.producer_wires(part)));
        ProjectGraphView {
            revision,
            parts: self.graph.screen().to_vec(),
            nodes,
            wires,
            order: self.graph.order().iter().map(|id| id.get()).collect(),
        }
    }

    /// The part whose file keeps a wire from `from` into the node `to`:
    /// the part of `to`, when its graph has that wire.
    fn kept(&self, from: NodeId, to: NodeId) -> Option<Id> {
        let part = self.graph.part_of(to)?;
        let has = |wire: &Wire| wire.from.end == End::Node(from) && wire.to.end == End::Node(to);
        self.graph.part(part)?.graph.wires.iter().any(has).then_some(part)
    }

    fn edge_wires(&self, edge: &Edge) -> Vec<ProjectWire> {
        let audio = |from, to, kept_in: Option<Id>| ProjectWire { from, to, kind: WireKind::Audio, default: kept_in.is_none(), kept_in, store: false, convert: None };
        let converted = |wire: ProjectWire, from: NodeId, to: NodeId| ProjectWire { convert: self.converter(from, to), ..wire };
        match *edge {
            Edge::Output { from, to: Some(to) } => {
                vec![converted(audio(node_end(from, None), node_end(to, None), self.kept(from, to)), from, to)]
            }
            Edge::Output { to: None, .. } => Vec::new(),
            Edge::Send { from, node, to, pre, .. } => {
                let owner = crate::model::graph::owner_of(node);
                vec![
                    audio(node_end(from, pre_port(pre)), node_end(node, None), Some(owner)),
                    converted(audio(node_end(node, None), node_end(to, None), self.kept(node, to).or(Some(owner))), from, to),
                ]
            }
            Edge::Key { from, device, to, pre } => vec![ProjectWire {
                from: node_end(from, pre_port(pre)),
                to: device_end(device, "key".into()),
                kind: WireKind::Key,
                default: false,
                kept_in: self.graph.part_of(to),
                store: false,
                convert: None,
            }],
            Edge::Out { from, device, pair, to } => {
                vec![audio(device_end(device, format!("out{pair}")), node_end(to, None), self.graph.part_of(from))]
            }
        }
    }

    /// The wire from each lane of `part` that gives notes or sound into
    /// its head, when the head sums sound: no part keeps it. A lane with a
    /// strip of its own feeds that strip, and the part keeps the wire.
    fn lane_wires(&self, part: &Part) -> Vec<ProjectWire> {
        let sums = |node: &&crate::model::graph::Node| matches!(node.body, Body::Strip(_) | Body::Bus(_) | Body::Master(_));
        let Some(head) = part.graph.head_node().filter(sums) else { return Vec::new() };
        part.clip_lanes()
            .filter_map(|lane| {
                let stream = self.kinds.gives(&lane.kind).unwrap_or(lane.kind.as_str());
                let (kind, port) = match stream {
                    "midi" => (WireKind::Notes, Some("notes")),
                    "audio" => (WireKind::Audio, None),
                    _ => return None,
                };
                let from = WireEnd { lane: Some(lane.id.get()), ..WireEnd::default() };
                if let Some(strip) = part.lane_strip(lane.id) {
                    return Some(ProjectWire { from, to: node_end(strip, None), kind, default: false, kept_in: Some(part.id()), store: false, convert: None });
                }
                let convert = match Project::lane_join(part, lane, &self.streams) {
                    Some(Join::Convert(converter)) => Some(converter.kind),
                    _ => None,
                };
                Some(ProjectWire { from, to: node_end(head.id, port), kind, default: true, kept_in: None, store: false, convert })
            })
            .collect()
    }

    /// The converter on the sound from the head `from` into the head
    /// `to`, when their types differ.
    fn converter(&self, from: NodeId, to: NodeId) -> Option<&'static str> {
        let (from, to) = (self.graph.part(owner_of(from))?, self.graph.part(owner_of(to))?);
        match from.channels().audio().join(&to.channels().audio()) {
            Join::Convert(converter) => Some(converter.kind),
            Join::Same | Join::Gap(_) => None,
        }
    }

    /// The kind of the wires of a lane: notes for a lane of MIDI, else
    /// sound.
    fn lane_kind(&self, part: &Part, lane: LaneId) -> WireKind {
        let kind = part.clip_lanes().find(|l| l.id == lane).map(|l| self.kinds.gives(&l.kind).unwrap_or(l.kind.as_str()));
        if kind == Some("midi") { WireKind::Notes } else { WireKind::Audio }
    }

    /// The wires of each producer of `part`: from each lane that it reads,
    /// and its store wire into the lane that keeps its result.
    fn producer_wires(&self, part: &Part) -> Vec<ProjectWire> {
        let mut out = Vec::new();
        for (id, producer) in part.graph.producers() {
            let node = |port: &Option<String>| node_end(id, port.as_deref());
            let kept_in = Some(part.id());
            for end in &producer.reads {
                let kind = self.lane_kind(part, end.lane);
                out.push(ProjectWire { from: WireEnd::lane(end.lane.get()), to: node(&end.port), kind, default: false, kept_in, store: false, convert: None });
            }
            if let Some(end) = &producer.store {
                let kind = self.lane_kind(part, end.lane);
                out.push(ProjectWire { from: node(&end.port), to: WireEnd::lane(end.lane.get()), kind, default: false, kept_in, store: true, convert: None });
            }
        }
        out
    }

    /// The control wires from each VCA of `part` to the gain of each member.
    fn vca_wires(&self, part: &Part) -> Vec<ProjectWire> {
        let vcas = part.graph.nodes.values().filter(|node| matches!(node.body, Body::Vca(_)));
        vcas.flat_map(|vca| {
            self.graph.members_of(vca.id).iter().map(move |member| ProjectWire {
                from: node_end(vca.id, None),
                to: WireEnd { param: Some("gain".into()), ..node_end(*member, None) },
                kind: WireKind::Control,
                default: false,
                kept_in: self.graph.part_of(*member),
                store: false,
                convert: None,
            })
        })
        .collect()
    }
}

/// The wire of each curve and state lane of `part`, kept in its file. An
/// end on a device names it as `{ device = id }`, as a key end does.
fn curve_wires(part: &Part) -> impl Iterator<Item = ProjectWire> + '_ {
    part.graph.lane_wires.iter().map(move |wire| {
        let mut to = WireEnd::of(&wire.to);
        if let Some(node) = to.node.filter(|node| !part.graph.nodes.contains_key(&NodeId::new(*node))) {
            to.node = None;
            to.device = Some(node);
        }
        ProjectWire { from: WireEnd::lane(wire.lane), to, kind: WireKind::Control, default: false, kept_in: Some(part.id()), store: false, convert: None }
    })
}

#[cfg(test)]
mod tests;
