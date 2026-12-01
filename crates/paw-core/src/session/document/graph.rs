//! The part graph through `paw.api`: the view of the graph of a part, the
//! nodes, and the wires (ADR 0055).
//!
//! The heads of the parts are nodes with the roles of the mix. A script
//! changes three kinds of wire: the control wire from a VCA to the gain of
//! a head, the output of a head into another head, and the wire from a
//! send node into the head that it feeds. A send node comes with the
//! `sends` of `part_set`, and `node_set` changes its level and `pre`.

use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Document;
use super::values::finite;
use super::parts::PartChange;
use crate::model::graph::{Body, Channels, End, LaneWire, Port, PortRef, Role, Routes, Wire, gain_param, owner_of};
use crate::model::ids::NodeId;
use crate::model::{Id, Part, Project, Send};

/// The part graph of a part, as `paw.api.part_get(id).graph` gives it.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "PartGraph")]
pub(crate) struct GraphView {
    /// The node that the row of the part controls; nil for a folder.
    head: Option<Id>,
    nodes: Vec<NodeView>,
    /// Each wire that ends in the part, then the wire of each curve and
    /// state lane: `{ from = { lane = id }, to = { node = id, param = key } }`.
    wires: Vec<WireView>,
    /// The lines of wires of the file of the part that name no part of the
    /// project: they play nothing, and the file keeps them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    unresolved: Vec<String>,
}

impl GraphView {
    pub(crate) fn of(part: &Part) -> Self {
        Self {
            head: part.graph.head.map(NodeId::get),
            nodes: part.graph.nodes.keys().filter_map(|id| NodeView::of(part, *id)).collect(),
            wires: part
                .graph
                .wires
                .iter()
                .map(WireView::of)
                .chain(lane_strip_wires(part))
                .chain(producer_wires(part))
                .chain(part.graph.lane_wires.iter().map(WireView::of_lane))
                .collect(),
            unresolved: part.graph.unresolved.clone(),
        }
    }
}

/// A node of a part graph, as `paw.api.node_get(id)` gives it. `gain` is
/// in dB and `pan` from -1 to 1; a field that the role has not is nil.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "GraphNode")]
pub(crate) struct NodeView {
    id: Id,
    /// The part that owns the node.
    part: Id,
    /// The name of the node: the name of its part for the head, and the
    /// word of the text for a send node with no name (`s1`).
    name: String,
    /// `strip`, `bus`, `master` or `vca` for a head.
    role: Option<Role>,
    mute: bool,
    gain: Option<f64>,
    pan: Option<f64>,
    solo: Option<bool>,
    /// The channels of the sound of a strip, a bus or the master.
    channels: Option<u32>,
    /// The level of a send node in dB.
    level: Option<f64>,
    /// Whether a send node takes the sound before the fader.
    pre: Option<bool>,
    /// The kind of a producer node (`paw.producers.define`).
    #[serde(skip_serializing_if = "Option::is_none")]
    producer: Option<String>,
    /// The values that a producer node reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-teal" = "Meta"))]
    params: Option<serde_json::Map<String, serde_json::Value>>,
    /// The seed of a producer node.
    #[serde(skip_serializing_if = "Option::is_none")]
    seed: Option<u64>,
}

impl NodeView {
    pub(super) fn of(part: &Part, id: NodeId) -> Option<Self> {
        let node = part.graph.nodes.get(&id)?;
        let name = match (&node.body, crate::model::graph::made_of(id)) {
            _ if part.graph.head == Some(id) => part.name.clone(),
            (_, Some(crate::model::graph::Made::LaneStrip(_))) => part.lane_strip_name(id),
            (Body::Send(_), Some(made)) if node.name.is_empty() => crate::model::graph::made_word(made),
            _ => node.name.clone(),
        };
        let channels = node.body.strip().map(|s| s.channels.get());
        let (gain, pan, solo) = match &node.body {
            Body::Strip(s) | Body::Bus(s) | Body::Master(s) => (Some(s.gain_db), Some(s.pan), Some(s.solo)),
            Body::Vca(vca) => (Some(vca.gain_db), None, Some(vca.solo)),
            Body::Send(_) | Body::Io(_) | Body::Producer(_) => (None, None, None),
        };
        let (level, pre) = match &node.body {
            Body::Send(send) => (Some(send.level_db), Some(send.pre)),
            _ => (None, None),
        };
        let role = Role::of(&node.body);
        let (producer, params, seed) = match &node.body {
            Body::Producer(p) => (Some(p.kind.to_string()), Some(p.params.clone()), p.seed),
            _ => (None, None, None),
        };
        Some(Self { id: id.get(), part: part.id(), name, role, mute: node.mute, gain, pan, solo, channels, level, pre, producer, params, seed })
    }
}

/// A wire of a part graph: from one end to another.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "GraphWire")]
pub(crate) struct WireView {
    from: WireEnd,
    to: WireEnd,
    /// A store wire: the lane at its `to` end keeps the result of the
    /// producer at its `from` end, and is a derived lane.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    store: bool,
}

impl WireView {
    fn of(wire: &Wire) -> Self {
        Self { from: WireEnd::of(&wire.from), to: WireEnd::of(&wire.to), store: false }
    }

    fn of_lane(wire: &LaneWire) -> Self {
        Self { from: WireEnd::lane(wire.lane), to: WireEnd::of(&wire.to), store: false }
    }
}

/// The wire from each clip lane of `part` with a strip of its own into
/// that strip.
fn lane_strip_wires(part: &Part) -> impl Iterator<Item = WireView> + '_ {
    part.graph.lane_feeds.iter().map(|(lane, strip)| WireView {
        from: WireEnd::lane(lane.get()),
        to: WireEnd { node: Some(strip.get()), ..WireEnd::default() },
        store: false,
    })
}

/// The wires of the producers of `part`: from each lane that a producer
/// reads, and its store wire.
fn producer_wires(part: &Part) -> Vec<WireView> {
    let mut out = Vec::new();
    for (id, producer) in part.graph.producers() {
        let node = |port: &Option<String>| WireEnd { node: Some(id.get()), port: port.clone(), ..WireEnd::default() };
        let lane = |lane: crate::model::LaneId| WireEnd { lane: Some(lane.get()), ..WireEnd::default() };
        out.extend(producer.reads.iter().map(|end| WireView { from: lane(end.lane), to: node(&end.port), store: false }));
        out.extend(producer.store.iter().map(|end| WireView { from: node(&end.port), to: lane(end.lane), store: true }));
    }
    out
}

/// One end of a wire: `{ node = id }`, `{ node = id, port = "pre" }`,
/// `{ lane = id }`, `{ node = id, param = "gain" }` or `{ device = id,
/// port = "key" }`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "WireEnd")]
pub(crate) struct WireEnd {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) node: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) lane: Option<Id>,
    /// A device of the inserts of a strip: `{ device = id, port = "key" }`
    /// is its key input, and `{ device = id, port = "out2" }` its second
    /// output pair.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) device: Option<Id>,
    /// A parameter of the node: `gain`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) param: Option<String>,
    /// A port of the node or the device: `notes`, `pre`, `midi`, `key` or
    /// `out2`; nil for its main port.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) port: Option<String>,
}

impl WireEnd {
    /// An end that names lane `lane`.
    pub(crate) fn lane(lane: Id) -> Self {
        Self { lane: Some(lane), ..Self::default() }
    }

    /// The end of the wire of a curve or state lane: a parameter of a
    /// node, `{ node = id, param = key }`, or the state port of a device,
    /// `{ node = id, port = "state" }`.
    pub(crate) fn lane_end(&self) -> Result<PortRef> {
        match (self.node, self.lane, &self.param, self.port.as_deref()) {
            (Some(node), None, Some(param), None) => Ok(PortRef { end: End::Param(NodeId::new(node), param.as_str().into()), port: None }),
            (Some(node), None, None, Some("state")) => Ok(PortRef { end: End::Node(NodeId::new(node)), port: Some(Port::State) }),
            _ => bail!("a lane feeds a parameter of a node, {{ node = id, param = key }}, or the state of a device, {{ node = id, port = \"state\" }}"),
        }
    }

    /// The device and the number of the further output pair that the end
    /// names, as in `{ device = id, port = "out2" }`.
    pub(crate) fn pair(&self) -> Option<(Id, u32)> {
        let pair = self.port.as_deref()?.strip_prefix("out")?.parse().ok()?;
        Some((self.device?, pair))
    }

    pub(super) fn of(end: &PortRef) -> Self {
        let port = end.port.map(|port| match port {
            Port::Notes => "notes".to_owned(),
            Port::Pre => "pre".to_owned(),
            Port::Midi => "midi".to_owned(),
            Port::Key => "key".to_owned(),
            Port::Pair(n) => format!("out{n}"),
            Port::State => "state".to_owned(),
        });
        match &end.end {
            End::Node(node) => Self { node: Some(node.get()), port, ..Self::default() },
            End::Param(node, key) => Self { node: Some(node.get()), param: Some(key.to_string()), port, ..Self::default() },
        }
    }
}

/// What `paw.api.node_set` changes in a node: what is left out stays.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "NodeChanges")]
pub(crate) struct NodePatch {
    /// The role of a head: `strip`, `bus` or `vca`. A strip and a bus keep
    /// their devices; a part with devices does not become a VCA. `folder`
    /// takes the head away, and `strip` or `bus` on the id of a folder
    /// gives it a head again.
    role: Option<HeadRole>,
    mute: Option<bool>,
    solo: Option<bool>,
    /// The fader in dB, from -120 to 24.
    gain: Option<f64>,
    /// From -1 (left) to 1 (right).
    pan: Option<f64>,
    /// The level of a send node in dB, from -120 to 24.
    level: Option<f64>,
    /// Whether a send node takes the sound before the fader.
    pre: Option<bool>,
    /// The channels of the sound that a strip, a bus or the master takes
    /// and gives, from 1 to 64. paw puts a converter on each wire whose
    /// two ends differ, or refuses the change.
    channels: Option<u32>,
}

/// The role that `paw.api.node_set` gives a head, or `folder`, which
/// takes the head of its part away (ADR 0051).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum HeadRole {
    Strip,
    Bus,
    Vca,
    Master,
    Folder,
}

impl HeadRole {
    /// The role of the head: `None` for a folder, which has no head.
    fn role(self) -> Option<Role> {
        match self {
            Self::Strip => Some(Role::Strip),
            Self::Bus => Some(Role::Bus),
            Self::Vca => Some(Role::Vca),
            Self::Master => Some(Role::Master),
            Self::Folder => None,
        }
    }
}

impl NodePatch {
    /// The names of the fields of the patch that only a head takes.
    fn head_fields(&self) -> Vec<&'static str> {
        let fields = [
            ("role", self.role.is_some()),
            ("mute", self.mute.is_some()),
            ("solo", self.solo.is_some()),
            ("gain", self.gain.is_some()),
            ("pan", self.pan.is_some()),
            ("channels", self.channels.is_some()),
        ];
        fields.into_iter().filter(|(_, given)| *given).map(|(name, _)| name).collect()
    }
}

/// What the wire `from` -> `to` of a script is, when it is not a control
/// wire from a VCA.
enum Audio {
    /// The output of the head of part `from` into the head of part `to`.
    Output { from: Id, to: Id },
    /// The wire from the send node `node` of part `from` into the head of
    /// part `to`.
    Send { from: Id, node: NodeId, to: Id },
}

impl Audio {
    /// The wire between two nodes with no port and no parameter: from a head
    /// or a send node into a head.
    fn of(p: &Project, from: &WireEnd, to: &WireEnd) -> Result<Option<Self>> {
        let (Some(source), None, None, None) = (from.node, from.lane, &from.param, &from.port) else { return Ok(None) };
        let (Some(target), None, None, None) = (to.node, to.lane, &to.param, &to.port) else { return Ok(None) };
        let target_part = head_owner(p, target).with_context(|| format!("{}: no head {target}", audio_name(p, source, target)))?;
        if let Ok(part) = head_owner(p, source) {
            return Ok(Some(Self::Output { from: part, to: target_part }));
        }
        let node = NodeId::new(source);
        let owner = owner_of(node);
        match p.part(owner).and_then(|t| t.graph.nodes.get(&node)).map(|n| &n.body) {
            Some(Body::Send(_)) => Ok(Some(Self::Send { from: owner, node, to: target_part })),
            Some(_) => bail!("{}: a wire into a head comes from a head or a send node", audio_name(p, source, target)),
            None => bail!("{}: no node {source}", audio_name(p, source, target)),
        }
    }
}

/// A wire between two nodes, as a message names it.
fn audio_name(p: &Project, from: Id, to: Id) -> String {
    format!("{} -> {}", node_name(p, NodeId::new(from)), node_name(p, NodeId::new(to)))
}

/// A node as a message names it: the name of its part for a head, and
/// `Part.send 2` for a send node.
fn node_name(p: &Project, node: NodeId) -> String {
    let owner = owner_of(node);
    match p.part(owner) {
        Some(t) if t.graph.head == Some(node) => t.name.clone(),
        Some(t) if t.lane_strips().any(|strip| strip.id == node) => format!("{}/{}", t.name, t.lane_strip_name(node)),
        Some(t) => match t.send_nodes().position(|(id, _)| id == node) {
            Some(index) => format!("{}.send {}", t.name, index + 1),
            None => format!("#{}", node.get()),
        },
        None => format!("#{}", node.get()),
    }
}

/// The sends of part `part`, each with its send node.
fn sends_with_nodes(p: &Project, part: Id) -> Vec<(NodeId, Send)> {
    let routes = Routes::of(p);
    let Some(t) = p.part(part) else { return Vec::new() };
    t.send_nodes()
        .filter_map(|(node, send)| {
            Some((node, Send { target: routes.send_target(node)?, level: send.level_db, pre: send.pre }))
        })
        .collect()
}

/// The part whose head is `node`.
fn head_owner(p: &Project, node: Id) -> Result<Id> {
    p.all_parts().find(|t| t.graph.head == Some(NodeId::new(node))).map(|t| t.id()).with_context(|| format!("no node {node}"))
}

/// A head as a message names it: the name of its part.
fn head_name(p: &Project, node: NodeId) -> String {
    p.all_parts().find(|t| t.graph.head == Some(node)).map_or_else(|| format!("#{}", node.get()), |t| t.name.clone())
}

/// The wire from the VCA head `from` to the gain of the head `to`, as a
/// message names it.
fn wire_name(p: &Project, from: NodeId, to: NodeId) -> String {
    format!("{} -> {}.gain", head_name(p, from), head_name(p, to))
}

/// The ends of a side-chain: the part of the head `from`, the device whose
/// key input `to` is, and whether the device takes the sound of `from`
/// before its fader (`port = "pre"`). `None` when `to` is not a device.
fn key_wire_ends(p: &Project, from: &WireEnd, to: &WireEnd) -> Result<Option<(Id, Id, bool)>> {
    let Some(device) = to.device else { return Ok(None) };
    if to.port.as_deref() != Some("key") || to.node.is_some() || to.lane.is_some() || to.param.is_some() {
        bail!("a wire into a device ends at its key input: {{ device = id, port = \"key\" }}");
    }
    let (Some(node), None, None, None) = (from.node, from.lane, &from.param, from.device) else {
        bail!("a side-chain comes from the head of a part: {{ node = id }}");
    };
    let pre = match from.port.as_deref() {
        None => false,
        Some("pre") => true,
        Some(port) => bail!("a side-chain takes the sound after the fader or before it (`pre`), not `{port}`"),
    };
    let source = head_owner(p, node).with_context(|| format!("{} is not the head of a part: a device listens to a part", node_name(p, NodeId::new(node))))?;
    if p.device(device).is_none() {
        bail!("no device {device}");
    }
    Ok(Some((source, device, pre)))
}

/// The ends of a wire from a further output pair of a device: the device,
/// the pair and the part of the head that it plays into. `None` when `from`
/// is not a device.
fn pair_wire_ends(p: &Project, from: &WireEnd, to: &WireEnd) -> Result<Option<(Id, u32, Id)>> {
    let Some(device) = from.device else { return Ok(None) };
    let pair = from.port.as_deref().and_then(|port| port.strip_prefix("out")).and_then(|n| n.parse::<u32>().ok());
    let (Some(pair), None, None, None) = (pair, from.node, from.lane, &from.param) else {
        bail!("a wire from a device starts at one of its further output pairs: {{ device = id, port = \"out2\" }}");
    };
    let (Some(target), None, None, None) = (to.node, to.lane, &to.param, &to.port) else {
        bail!("an output pair plays into the head of a part: {{ node = id }}");
    };
    if p.device(device).is_none() {
        bail!("no device {device}");
    }
    let part = head_owner(p, target).with_context(|| format!("no head {target} for output pair {pair}"))?;
    Ok(Some((device, pair, part)))
}

/// The heads of a control wire from a VCA: `from` must be a node, and `to`
/// the gain of a node.
fn vca_wire_ends(from: &WireEnd, to: &WireEnd) -> Result<(NodeId, NodeId)> {
    let (Some(vca), None, None, None) = (from.node, from.lane, &from.param, &from.port) else {
        bail!("a wire to the gain of a head starts at a VCA: give its end as {{ node = id }}");
    };
    let (Some(member), None, Some(param), None) = (to.node, to.lane, &to.param, &to.port) else {
        bail!(
            "paw takes a wire into a head, {{ node = id }}, or from a VCA to the gain of a head, {{ node = id, param = \"gain\" }}"
        );
    };
    if *param != gain_param().to_string() {
        bail!("a VCA controls the gain of a head, not its {param}");
    }
    Ok((NodeId::new(vca), NodeId::new(member)))
}

impl Document {
    /// Node `id` as `paw.api.node_get` gives it.
    pub(crate) fn node_view(&self, id: Id) -> Result<NodeView> {
        self.project.all_parts().find_map(|t| NodeView::of(t, NodeId::new(id))).with_context(|| format!("no node {id}"))
    }

    /// Change the node `id` by `patch`, as one undo step: a head, or the
    /// level and `pre` of a send node. A patch that changes nothing makes no
    /// step.
    pub(crate) fn node_set(&mut self, id: Id, patch: NodePatch) -> Result<()> {
        let folder = self.project.part(id).is_some_and(|t| t.is_folder());
        let part = match head_owner(&self.project, id) {
            Ok(part) => part,
            Err(_) if folder => id,
            Err(_) => return self.other_node_set(id, &patch),
        };
        if patch.level.is_some() || patch.pre.is_some() {
            bail!("{} is a head: a head has no level or pre, a send node has", node_name(&self.project, NodeId::new(id)));
        }
        if patch.role == Some(HeadRole::Folder) {
            return self.make_folder(part, &patch);
        }
        let role = patch.role.and_then(HeadRole::role);
        let gain = patch.gain.map(|g| finite("gain", g).map(|g| g.clamp(-120.0, 24.0))).transpose()?;
        let pan = patch.pan.map(|p| finite("pan", p).map(|p| p.clamp(-1.0, 1.0))).transpose()?;
        let channels = patch.channels.map(Channels::new).transpose()?;
        let t = self.project.part(part).context("no part")?;
        if folder && role.is_none() {
            bail!("{} is a folder, and a folder has no head: give it one with `role = \"bus\"`", t.name);
        }
        if pan.is_some() && role.or(t.role()) == Some(Role::Vca) {
            bail!("{} is a VCA, and a VCA has no pan", t.name);
        }
        if channels.is_some() {
            t.strip_field("channels")?;
        }
        let same = role.is_none_or(|r| t.role() == Some(r))
            && patch.mute.is_none_or(|m| t.is_muted() == m)
            && patch.solo.is_none_or(|s| t.solo() == s)
            && gain.is_none_or(|g| t.volume().to_bits() == g.to_bits())
            && pan.is_none_or(|p| t.pan().to_bits() == p.to_bits())
            && channels.is_none_or(|c| t.channels() == c);
        if same {
            return Ok(());
        }
        if let Some(channels) = channels {
            self.project.check_types_after(part, &self.kinds.clip_streams(), |t| {
                t.set_channels(channels);
                Ok(())
            })?;
        }
        if let Some(role) = role.filter(|_| !folder) {
            self.project.check_role(part, role)?;
        }
        self.edit(|p| {
            let t = p.part_mut(part).context("no part")?;
            match role {
                Some(role) if folder => t.give_head(role)?,
                Some(role) => {
                    t.set_role(role)?;
                }
                None => {}
            }
            if let Some(mute) = patch.mute {
                t.set_mute(mute);
            }
            if let Some(solo) = patch.solo {
                t.set_solo(solo);
            }
            if let Some(gain) = gain {
                t.set_volume(gain);
            }
            if let Some(pan) = pan {
                t.set_pan(pan);
            }
            if let Some(channels) = channels {
                t.set_channels(channels);
            }
            if role.is_some() {
                p.tidy_outputs();
            }
            Ok(())
        })
    }

    /// Take the head of part `part` away, as one undo step: the part
    /// becomes a folder, and its child parts play where it would play.
    fn make_folder(&mut self, part: Id, patch: &NodePatch) -> Result<()> {
        let fields: Vec<&str> = patch.head_fields().into_iter().filter(|field| *field != "role").collect();
        if let Some(field) = fields.first() {
            bail!("a folder has no head, so `role = \"folder\"` takes no {field}");
        }
        self.project.check_folder(part)?;
        self.edit(|p| {
            p.part_mut(part).context("no part")?.drop_head();
            p.tidy_outputs();
            Ok(())
        })
    }

    /// Change the send node or the MIDI output node `id` by `patch`.
    fn other_node_set(&mut self, id: Id, patch: &NodePatch) -> Result<()> {
        let node = NodeId::new(id);
        let owner = owner_of(node);
        let body = self.project.part(owner).and_then(|t| t.graph.nodes.get(&node)).map(|n| &n.body);
        let name = node_name(&self.project, node);
        match body {
            Some(Body::Io(_)) => bail!("{name} is a MIDI output: its port and channel change with `midi_output` of part_set"),
            Some(Body::Send(_)) => {}
            Some(Body::Strip(_)) => return self.lane_strip_set(owner, node, patch),
            _ => bail!("no node {id}"),
        }
        if let Some(field) = patch.head_fields().first() {
            bail!("{name} is a send node: it takes level and pre, not {field}");
        }
        let level = patch.level.map(|l| finite("level", l).map(|l| l.clamp(-120.0, 24.0))).transpose()?;
        let sends: Vec<Send> = sends_with_nodes(&self.project, owner)
            .into_iter()
            .map(|(at, send)| {
                if at != node {
                    return send;
                }
                Send { level: level.unwrap_or(send.level), pre: patch.pre.unwrap_or(send.pre), ..send }
            })
            .collect();
        self.part_set(owner, PartChange::Sends(sends)).map(|_| ())
    }

    /// Change the lane strip `node` of part `owner` by `patch`: its mute,
    /// solo, gain and pan. A patch that changes nothing makes no step. A
    /// patch of the gain alone, or of the pan alone, is a move of a control:
    /// moves of one control close together are one undo step.
    fn lane_strip_set(&mut self, owner: Id, node: NodeId, patch: &NodePatch) -> Result<()> {
        let name = node_name(&self.project, node);
        if patch.role.is_some() || patch.level.is_some() || patch.pre.is_some() {
            bail!("{name} is a lane strip: it takes gain, pan, mute and solo");
        }
        let gain = patch.gain.map(|g| finite("gain", g).map(|g| g.clamp(-120.0, 24.0))).transpose()?;
        let pan = patch.pan.map(|p| finite("pan", p).map(|p| p.clamp(-1.0, 1.0))).transpose()?;
        let now = self.project.part(owner).and_then(|t| t.graph.nodes.get(&node)).context("no node")?;
        let strip = now.body.strip().context("no strip")?;
        let same = patch.mute.is_none_or(|m| now.mute == m)
            && patch.solo.is_none_or(|s| strip.solo == s)
            && gain.is_none_or(|g| strip.gain_db.to_bits() == g.to_bits())
            && pan.is_none_or(|p| strip.pan.to_bits() == p.to_bits());
        if same {
            return Ok(());
        }
        let control = match (gain, pan, patch.mute, patch.solo) {
            (Some(_), None, None, None) => Some("gain"),
            (None, Some(_), None, None) => Some("pan"),
            _ => None,
        };
        self.edit(|p| {
            let t = p.part_in(owner)?;
            let node = Arc::make_mut(&mut t.graph).nodes.get_mut(&node).context("the lane strip went")?;
            if let Some(mute) = patch.mute {
                node.mute = mute;
            }
            let strip = node.body.strip_mut().context("no strip")?;
            if let Some(solo) = patch.solo {
                strip.solo = solo;
            }
            if let Some(gain) = gain {
                strip.gain_db = gain;
            }
            if let Some(pan) = pan {
                strip.pan = pan;
            }
            Ok(())
        })?;
        if let Some(control) = control {
            self.swept(format!("node {} {control}", node.get()));
        }
        Ok(())
    }

    /// Add the wire from `from` to `to`, as one undo step, and give whether
    /// the wire is new:
    ///
    /// - the control wire from a VCA to the gain of a head, kept in the
    ///   part of the head;
    /// - the wire from a further output pair of a device, `{ device = id,
    ///   port = "out2" }`, into a head, in place of the part that the pair
    ///   played into;
    /// - the output of a head into another head, in place of the output
    ///   that it had;
    /// - the wire from a send node into a head, in place of the head that
    ///   the send fed.
    pub(crate) fn wire_add(&mut self, from: &WireEnd, to: &WireEnd) -> Result<bool> {
        if let Some((source, device, pre)) = key_wire_ends(&self.project, from, to)? {
            return self.device_key_set(device, Some((source, pre)));
        }
        if let Some((device, pair, part)) = pair_wire_ends(&self.project, from, to)? {
            return self.device_output_set(device, pair, Some(part));
        }
        match Audio::of(&self.project, from, to)? {
            Some(Audio::Output { from, to }) => {
                if self.project.output_or_root(from) == to {
                    return Ok(false);
                }
                self.part_set(from, PartChange::Output(Some(to)))?;
                Ok(true)
            }
            Some(Audio::Send { from, node, to }) => {
                let sends = sends_with_nodes(&self.project, from);
                if sends.iter().any(|(at, send)| *at == node && send.target == to) {
                    return Ok(false);
                }
                let sends = sends.into_iter().map(|(at, send)| if at == node { Send { target: to, ..send } } else { send }).collect();
                self.part_set(from, PartChange::Sends(sends))?;
                Ok(true)
            }
            None => self.vca_wire_add(from, to),
        }
    }

    fn vca_wire_add(&mut self, from: &WireEnd, to: &WireEnd) -> Result<bool> {
        let (vca, member) = vca_wire_ends(from, to)?;
        let p = &self.project;
        if let Some(folder) = p.part(member.get()).filter(|t| t.is_folder()) {
            bail!("{} -> {}.gain: {} is a folder, and a folder has no fader for a VCA", head_name(p, vca), folder.name, folder.name);
        }
        let name = wire_name(p, vca, member);
        let source = head_owner(p, vca.get()).with_context(|| format!("{name}: no node {}", vca.get()))?;
        let part = head_owner(p, member.get()).with_context(|| format!("{name}: no node {}", member.get()))?;
        if p.part(source).and_then(|t| t.role()) != Some(Role::Vca) {
            bail!("{name}: {} is not a VCA", head_name(p, vca));
        }
        if p.part(part).is_some_and(|t| t.vcas().any(|v| v == vca.get())) {
            return Ok(false);
        }
        self.edit(|p| {
            let t = p.part_mut(part).context("no part")?;
            t.add_vca(vca).map_err(|e| anyhow!("{name}: {e}"))
        })
    }

    /// Remove the wire from `from` to `to`, as one undo step. Gives
    /// whether there was such a wire. A head whose output wire goes plays
    /// into its default output again (its group, else the master), which
    /// is no wire. A send whose wire goes goes with its send node.
    pub(crate) fn wire_remove(&mut self, from: &WireEnd, to: &WireEnd) -> Result<bool> {
        if let Some((source, device, _)) = key_wire_ends(&self.project, from, to)? {
            if self.project.device(device).is_none_or(|d| d.sidechain != Some(source)) {
                return Ok(false);
            }
            return self.device_key_set(device, None);
        }
        if let Some((device, pair, part)) = pair_wire_ends(&self.project, from, to)? {
            if self.project.device(device).and_then(|d| d.outputs.get(&pair)) != Some(&part) {
                return Ok(false);
            }
            return self.device_output_set(device, pair, None);
        }
        match Audio::of(&self.project, from, to) {
            Ok(Some(Audio::Output { from, to })) => {
                let p = &self.project;
                let default = p.default_output(from);
                if p.output_or_root(from) != to || default == to {
                    return Ok(false);
                }
                let back = (!p.is_root(default)).then_some(default);
                self.part_set(from, PartChange::Output(back))?;
                Ok(true)
            }
            Ok(Some(Audio::Send { from, node, to })) => {
                let sends = sends_with_nodes(&self.project, from);
                if !sends.iter().any(|(at, send)| *at == node && send.target == to) {
                    return Ok(false);
                }
                let sends = sends.into_iter().filter(|(at, _)| *at != node).map(|(_, send)| send).collect();
                self.part_set(from, PartChange::Sends(sends))?;
                Ok(true)
            }
            Ok(None) => self.vca_wire_remove(from, to),
            Err(_) => Ok(false),
        }
    }

    fn vca_wire_remove(&mut self, from: &WireEnd, to: &WireEnd) -> Result<bool> {
        let (vca, member) = vca_wire_ends(from, to)?;
        let Ok(part) = head_owner(&self.project, member.get()) else { return Ok(false) };
        if !self.project.part(part).is_some_and(|t| t.vcas().any(|v| v == vca.get())) {
            return Ok(false);
        }
        self.edit(|p| Ok(p.part_mut(part).context("no part")?.remove_vca(vca)))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::clock::ScheduleTime;
    use super::super::parts::PartChange;

    fn doc_of(parts: &[(&str, Option<Role>)]) -> (Document, Vec<Id>) {
        let mut doc = Document::default();
        let ids: Vec<Id> = parts.iter().map(|_| doc.new_id()).collect();
        doc.edit(|p| {
            for ((name, role), id) in parts.iter().zip(&ids) {
                let mut t = Part::new(*id);
                t.name = (*name).to_owned();
                if let Some(role) = role {
                    t.set_role(*role)?;
                }
                p.parts.push(Arc::new(t));
            }
            Ok(())
        })
        .unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        (doc, ids)
    }

    fn end(node: Id, param: Option<&str>) -> WireEnd {
        WireEnd { node: Some(node), param: param.map(str::to_owned), ..WireEnd::default() }
    }

    #[test]
    fn a_wire_from_a_vca_to_the_gain_of_a_head_is_one_undo_step_and_is_added_once() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca)), ("Kick", None)]);
        let (vca, kick) = (ids[0], ids[1]);
        assert!(doc.wire_add(&end(vca, None), &end(kick, Some("gain"))).unwrap(), "the wire is new");
        assert!(doc.checkpoint(ScheduleTime::ZERO, 0.0), "the wire makes an undo step");
        assert!(!doc.wire_add(&end(vca, None), &end(kick, Some("gain"))).unwrap(), "a second add finds the wire");
        assert_eq!(doc.project.part(kick).unwrap().vcas().collect::<Vec<_>>(), [vca]);
        assert!(doc.undo(), "the step is undone");
        assert_eq!(doc.project.part(kick).unwrap().vcas().count(), 0, "the undo takes the wire away");
        assert!(doc.redo());
        assert!(doc.wire_remove(&end(vca, None), &end(kick, Some("gain"))).unwrap(), "there was a wire");
        assert!(!doc.wire_remove(&end(vca, None), &end(kick, Some("gain"))).unwrap(), "and now there is none");
    }

    #[test]
    fn a_wire_that_is_not_from_a_vca_to_a_gain_is_refused_with_its_name() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca)), ("Kick", None), ("Bass", None)]);
        let (vca, kick, bass) = (ids[0], ids[1], ids[2]);
        let error = |doc: &mut Document, from: WireEnd, to: WireEnd| doc.wire_add(&from, &to).unwrap_err().to_string();
        assert_eq!(error(&mut doc, end(bass, None), end(kick, Some("gain"))), "Bass -> Kick.gain: Bass is not a VCA");
        assert_eq!(error(&mut doc, end(kick, None), end(vca, Some("gain"))), "Kick -> Drums.gain: Kick is not a VCA");
        assert_eq!(error(&mut doc, end(vca, None), end(kick, Some("pan"))), "a VCA controls the gain of a head, not its pan");
        assert_eq!(error(&mut doc, end(vca, None), end(kick, None)), "Drums is a VCA, and a VCA plays no sound: it has no output");
        let lane = WireEnd { lane: Some(kick), ..WireEnd::default() };
        assert_eq!(
            error(&mut doc, end(vca, None), lane),
            "paw takes a wire into a head, { node = id }, or from a VCA to the gain of a head, { node = id, param = \"gain\" }"
        );
        assert_eq!(doc.project.part(kick).unwrap().vcas().count(), 0, "no wire is added");
    }

    #[test]
    fn a_node_takes_a_role_as_one_undo_step_and_a_vca_does_not_go_under_a_vca() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca)), ("Kick", None)]);
        let (vca, kick) = (ids[0], ids[1]);
        doc.wire_add(&end(vca, None), &end(kick, Some("gain"))).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let patch = |role| NodePatch { role: Some(role), ..NodePatch::default() };
        let error = doc.node_set(kick, patch(HeadRole::Vca)).unwrap_err().to_string();
        assert_eq!(error, "Kick is in a VCA, and a VCA cannot be put under a VCA");
        doc.node_set(kick, patch(HeadRole::Bus)).unwrap();
        assert!(doc.checkpoint(ScheduleTime::ZERO, 0.0), "the role makes an undo step");
        assert_eq!(doc.node_view(kick).unwrap().role, Some(Role::Bus));
        assert!(doc.undo());
        assert_eq!(doc.node_view(kick).unwrap().role, Some(Role::Strip), "the undo gives the strip back");
        doc.node_set(kick, patch(HeadRole::Strip)).unwrap();
        assert!(!doc.checkpoint(ScheduleTime::ZERO, 0.0), "a role it has makes no step");
    }

    #[test]
    fn no_part_plays_into_a_vca_and_the_message_names_the_wire() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca)), ("Kick", None), ("Room", None)]);
        let (vca, kick, room) = (ids[0], ids[1], ids[2]);
        let output = |doc: &mut Document, to| {
            doc.part_set(kick, PartChange::Output(Some(to))).map(|_| ()).unwrap_err().to_string()
        };
        assert_eq!(output(&mut doc, vca), "Kick -> Drums: Drums is a VCA, and a VCA takes no sound");
        assert_eq!(doc.project.output(kick), None, "the output stays");
        doc.part_set(kick, PartChange::Output(Some(room))).unwrap();
        let error = doc.node_set(room, NodePatch { role: Some(HeadRole::Vca), ..NodePatch::default() }).unwrap_err();
        assert_eq!(error.to_string(), "Kick -> Room: Room is a VCA, and a VCA takes no sound");
        assert_eq!(doc.node_view(room).unwrap().role, Some(Role::Strip), "the role stays");
    }

    #[test]
    fn a_vca_refuses_a_pan_an_automation_mode_and_an_attribute_map_by_name() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca))]);
        let vca = ids[0];
        let refused = |doc: &mut Document, change| doc.part_set(vca, change).map(|_| ()).unwrap_err().to_string();
        assert_eq!(refused(&mut doc, PartChange::Pan(0.5)), "Drums is a VCA, and a VCA has no pan");
        assert_eq!(
            refused(&mut doc, PartChange::Automation(crate::model::AutoMode::Touch)),
            "Drums is a VCA, and a VCA has no automation mode"
        );
        let pan = NodePatch { pan: Some(0.5), ..NodePatch::default() };
        assert_eq!(doc.node_set(vca, pan).unwrap_err().to_string(), "Drums is a VCA, and a VCA has no pan");
        assert!(!doc.checkpoint(ScheduleTime::ZERO, 0.0), "nothing changed");
    }

    #[test]
    fn an_output_wire_replaces_the_output_and_its_removal_gives_back_the_group() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Bus)), ("Kick", None), ("Room", None)]);
        let (drums, kick, room) = (ids[0], ids[1], ids[2]);
        doc.part_set(kick, PartChange::Parent(Some(drums))).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        assert_eq!(doc.project.output(kick), Some(drums), "a member plays into its group");
        assert!(doc.wire_add(&end(kick, None), &end(room, None)).unwrap(), "the wire is new");
        assert!(doc.checkpoint(ScheduleTime::ZERO, 0.0), "one undo step");
        assert_eq!(doc.project.output(kick), Some(room));
        assert!(!doc.wire_add(&end(kick, None), &end(room, None)).unwrap(), "a second add finds the wire");
        assert!(!doc.wire_remove(&end(kick, None), &end(drums, None)).unwrap(), "the group is no wire");
        assert!(doc.wire_remove(&end(kick, None), &end(room, None)).unwrap(), "there was a wire");
        assert!(doc.checkpoint(ScheduleTime::ZERO, 0.0), "one undo step");
        assert_eq!(doc.project.output(kick), Some(drums), "the member plays into its group again");
        assert!(doc.undo());
        assert_eq!(doc.project.output(kick), Some(room), "the undo gives the wire back");
    }

    #[test]
    fn a_send_node_takes_a_level_pre_and_a_new_head_and_goes_with_its_wire() {
        let (mut doc, ids) = doc_of(&[("Bass", None), ("Room", None), ("Hall", None)]);
        let (bass, room, hall) = (ids[0], ids[1], ids[2]);
        doc.part_set(bass, PartChange::Sends(vec![Send { target: room, level: -6.0, pre: false }])).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let send = doc.project.part(bass).unwrap().send_nodes().map(|(id, _)| id.get()).next().unwrap();
        let level = NodePatch { level: Some(-12.0), pre: Some(true), ..NodePatch::default() };
        doc.node_set(send, level).unwrap();
        assert!(doc.checkpoint(ScheduleTime::ZERO, 0.0), "one undo step");
        let view = doc.node_view(send).unwrap();
        assert_eq!((view.part, view.level, view.pre), (bass, Some(-12.0), Some(true)));
        assert!(doc.wire_add(&end(send, None), &end(hall, None)).unwrap(), "the send feeds Hall");
        assert_eq!(doc.project.sends(bass), [Send { target: hall, level: -12.0, pre: true }]);
        assert!(doc.wire_remove(&end(send, None), &end(hall, None)).unwrap(), "there was a wire");
        assert!(doc.project.sends(bass).is_empty(), "the send goes with its wire");
        assert!(doc.node_view(send).is_err(), "and so does its node");
    }

    #[test]
    fn a_part_takes_no_more_sends_than_the_places_under_its_lane_strips() {
        let (mut doc, ids) = doc_of(&[("Drums", None), ("Room", None)]);
        let (drums, room) = (ids[0], ids[1]);
        let send = Send { target: room, level: 0.0, pre: false };
        doc.part_set(drums, PartChange::Sends(vec![send.clone(); crate::model::graph::MAX_SENDS])).unwrap();
        let error = doc.part_set(drums, PartChange::Sends(vec![send; crate::model::graph::MAX_SENDS + 1])).unwrap_err();
        assert_eq!(error.to_string(), "Drums has 1023 sends, the most a part can have");
        assert_eq!(doc.project.sends(drums).len(), crate::model::graph::MAX_SENDS, "the sends stay");
    }

    #[test]
    fn a_send_node_refuses_the_fields_of_a_head_and_a_head_those_of_a_send_by_name() {
        let (mut doc, ids) = doc_of(&[("Bass", None), ("Room", None)]);
        let (bass, room) = (ids[0], ids[1]);
        doc.part_set(bass, PartChange::Sends(vec![Send { target: room, level: 0.0, pre: false }])).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let send = doc.project.part(bass).unwrap().send_nodes().map(|(id, _)| id.get()).next().unwrap();
        let gain = NodePatch { gain: Some(-3.0), ..NodePatch::default() };
        assert_eq!(doc.node_set(send, gain).unwrap_err().to_string(), "Bass.send 1 is a send node: it takes level and pre, not gain");
        let level = NodePatch { level: Some(-3.0), ..NodePatch::default() };
        assert_eq!(doc.node_set(bass, level).unwrap_err().to_string(), "Bass is a head: a head has no level or pre, a send node has");
        assert!(!doc.checkpoint(ScheduleTime::ZERO, 0.0), "nothing changed");
    }

    #[test]
    fn a_group_whose_member_plays_into_it_by_default_does_not_become_a_vca() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Bus)), ("Kick", None)]);
        let (drums, kick) = (ids[0], ids[1]);
        doc.part_set(kick, PartChange::Parent(Some(drums))).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let error = doc.node_set(drums, NodePatch { role: Some(HeadRole::Vca), ..NodePatch::default() }).unwrap_err();
        assert_eq!(error.to_string(), "Kick -> Drums: Drums is a VCA, and a VCA takes no sound");
        assert_eq!(doc.node_view(drums).unwrap().role, Some(Role::Bus), "the role stays");
        assert!(!doc.checkpoint(ScheduleTime::ZERO, 0.0), "nothing changed");
    }

    /// Kick in the group Drums of `doc`, with a wire into the root part
    /// `root` of its place, then without it.
    fn check_a_wire_into_the_root(doc: &mut Document, kick: Id, drums: Id, root: Id) {
        doc.part_set(kick, PartChange::Parent(Some(drums))).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        assert!(doc.wire_add(&end(kick, None), &end(root, None)).unwrap(), "the wire into the root is new");
        assert!(!doc.wire_add(&end(kick, None), &end(root, None)).unwrap(), "a second add finds it");
        assert_eq!(doc.project.output_or_root(kick), root);
        assert!(doc.wire_remove(&end(kick, None), &end(root, None)).unwrap(), "there was a wire");
        assert_eq!(doc.project.output(kick), Some(drums), "the member plays into its group again");
        assert!(!doc.wire_remove(&end(kick, None), &end(root, None)).unwrap(), "and now there is none");
    }

    #[test]
    fn a_wire_from_a_member_into_the_master_is_added_once_and_removed() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Bus)), ("Kick", None)]);
        let master = doc.project.master.id();
        check_a_wire_into_the_root(&mut doc, ids[1], ids[0], master);
    }

    #[test]
    fn a_wire_from_a_member_into_the_master_of_its_subproject_is_added_once_and_removed() {
        use crate::model::nest::tests::{add_nest, song};
        let mut project = song(10);
        add_nest(&mut project, 10, "Ballad", Vec::new());
        let mut drums = Part::new(20).with_role(Role::Bus);
        drums.name = "Drums".into();
        drums.nest = Some(crate::model::NestId(10));
        project.parts.push(Arc::new(drums));
        let mut doc = Document::default();
        doc.edit(|p| {
            *p = project;
            Ok(())
        })
        .unwrap();
        doc.next_id = 100;
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        check_a_wire_into_the_root(&mut doc, 12, 20, 11);
    }

    #[test]
    fn a_wire_into_the_master_that_a_removed_group_makes_the_default_goes_with_the_group() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Bus)), ("Kick", None)]);
        let (drums, kick) = (ids[0], ids[1]);
        doc.part_set(kick, PartChange::Parent(Some(drums))).unwrap();
        let master = doc.project.master.id();
        doc.wire_add(&end(kick, None), &end(master, None)).unwrap();
        doc.part_remove(drums).unwrap();
        assert_eq!(doc.project.output(kick), None, "Kick plays into the master");
        assert!(doc.project.master.graph.wires.is_empty(), "as the default, with no wire, as a reload has it");
    }

    fn role(role: HeadRole) -> NodePatch {
        NodePatch { role: Some(role), ..NodePatch::default() }
    }

    #[test]
    fn a_group_becomes_a_folder_in_one_undo_step_and_its_members_play_where_it_played() {
        let (mut doc, ids) = doc_of(&[("Strings", Some(Role::Bus)), ("Drums", Some(Role::Bus)), ("Kick", None)]);
        let (strings, drums, kick) = (ids[0], ids[1], ids[2]);
        doc.part_set(drums, PartChange::Parent(Some(strings))).unwrap();
        doc.part_set(kick, PartChange::Parent(Some(drums))).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        doc.node_set(drums, role(HeadRole::Folder)).unwrap();
        assert!(doc.checkpoint(ScheduleTime::ZERO, 0.0), "one undo step");
        let folder = doc.project.part(drums).unwrap();
        assert!(folder.is_folder() && folder.graph.nodes.is_empty(), "the head goes");
        assert_eq!(doc.project.output(kick), Some(strings), "the member plays into the group around the folder");
        assert!(doc.node_view(drums).is_err(), "a folder has no node");
        assert!(doc.undo());
        assert_eq!(doc.node_view(drums).unwrap().role, Some(Role::Bus), "the undo gives the bus back");
        assert_eq!(doc.project.output(kick), Some(drums));
    }

    #[test]
    fn a_folder_gets_a_bus_with_the_id_of_its_part_in_one_undo_step() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Bus)), ("Kick", None)]);
        let (drums, kick) = (ids[0], ids[1]);
        doc.part_set(kick, PartChange::Parent(Some(drums))).unwrap();
        doc.node_set(drums, role(HeadRole::Folder)).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        assert_eq!(doc.project.output(kick), None, "the member of a folder at the top plays into the master");
        let error = doc.node_set(drums, NodePatch { gain: Some(-3.0), ..NodePatch::default() }).unwrap_err();
        assert_eq!(error.to_string(), "Drums is a folder, and a folder has no head: give it one with `role = \"bus\"`");
        doc.node_set(drums, NodePatch { role: Some(HeadRole::Bus), gain: Some(-3.0), ..NodePatch::default() }).unwrap();
        assert!(doc.checkpoint(ScheduleTime::ZERO, 0.0), "one undo step");
        let bus = doc.node_view(drums).unwrap();
        assert_eq!((bus.id, bus.role, bus.gain), (drums, Some(Role::Bus), Some(-3.0)), "a bus at the fader asked for");
        assert_eq!(doc.project.output(kick), Some(drums), "the member plays through the bus");
        assert!(doc.undo());
        assert!(doc.project.part(drums).unwrap().is_folder(), "the undo makes it a folder again");
    }

    #[test]
    fn a_head_that_holds_what_a_folder_cannot_keep_stays_and_the_message_lists_it() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Bus)), ("Hall", None), ("Rhythm", Some(Role::Vca)), ("Kick", None)]);
        let (drums, hall, vca, kick) = (ids[0], ids[1], ids[2], ids[3]);
        doc.part_set(drums, PartChange::Volume(-3.0)).unwrap();
        doc.part_set(drums, PartChange::Sends(vec![Send { target: hall, level: 0.0, pre: false }])).unwrap();
        doc.wire_add(&end(vca, None), &end(drums, Some("gain"))).unwrap();
        doc.part_set(kick, PartChange::Output(Some(drums))).unwrap();
        doc.part_set(drums, PartChange::Automation(crate::model::AutoMode::Touch)).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let refused = |doc: &mut Document, id: Id| doc.node_set(id, role(HeadRole::Folder)).unwrap_err().to_string();
        assert_eq!(
            refused(&mut doc, drums),
            "Drums has sends, a VCA over it, parts that play into it, a fader that is not at 0 dB, an automation mode that is not read, and a folder has no strip to keep them"
        );
        assert_eq!(refused(&mut doc, vca), "Rhythm is a VCA, and a VCA does not become a folder");
        let master = doc.project.master.id();
        assert_eq!(refused(&mut doc, master), "Master is the master, and the master keeps its strip");
        assert!(!doc.checkpoint(ScheduleTime::ZERO, 0.0), "nothing changed");
    }

    #[test]
    fn a_part_with_lane_strips_does_not_become_a_folder() {
        let (mut doc, ids) = doc_of(&[("Drums", None)]);
        let drums = ids[0];
        doc.edit(|p| {
            p.part_in(drums)?.give_lane_strip(crate::model::LaneId::new(9)).context("a place")?;
            Ok(())
        })
        .unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let error = doc.node_set(drums, role(HeadRole::Folder)).unwrap_err().to_string();
        assert_eq!(error, "Drums has lane strips, and a folder has no strip to keep them");
        assert!(!doc.checkpoint(ScheduleTime::ZERO, 0.0), "nothing changed");
    }

    #[test]
    fn a_folder_refuses_each_field_of_a_head_and_each_route_into_it_by_name() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Bus)), ("Kick", None), ("Rhythm", Some(Role::Vca))]);
        let (drums, kick, vca) = (ids[0], ids[1], ids[2]);
        doc.node_set(drums, role(HeadRole::Folder)).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let refused = |doc: &mut Document, id: Id, change| doc.part_set(id, change).map(|_| ()).unwrap_err().to_string();
        let cases = [
            (drums, PartChange::Volume(-3.0), "Drums is a folder, and a folder has no fader"),
            (drums, PartChange::Pan(0.5), "Drums is a folder, and a folder has no pan"),
            (drums, PartChange::Mute(true), "Drums is a folder, and a folder has no mute"),
            (drums, PartChange::Solo(true), "Drums is a folder, and a folder has no solo"),
            (drums, PartChange::Sends(vec![Send { target: kick, level: 0.0, pre: false }]), "Drums is a folder, and a folder has no strip to send from"),
            (drums, PartChange::Output(Some(kick)), "Drums is a folder, and a folder has no strip: its parts play where it would play"),
            (kick, PartChange::Output(Some(drums)), "Kick -> Drums: Drums is a folder, and a folder has no strip to take sound"),
            (kick, PartChange::Sends(vec![Send { target: drums, level: 0.0, pre: false }]), "Kick -> Drums: Drums is a folder, and a folder has no strip to take sound"),
        ];
        for (id, change, message) in cases {
            assert_eq!(refused(&mut doc, id, change), message);
        }
        for off in [PartChange::Mute(false), PartChange::Solo(false), PartChange::Armed(false), PartChange::Monitor(false)] {
            doc.part_set(drums, off).unwrap();
        }
        assert_eq!(
            doc.wire_add(&end(vca, None), &end(drums, Some("gain"))).unwrap_err().to_string(),
            "Rhythm -> Drums.gain: Drums is a folder, and a folder has no fader for a VCA"
        );
        assert!(!doc.checkpoint(ScheduleTime::ZERO, 0.0), "nothing changed");
    }
}
