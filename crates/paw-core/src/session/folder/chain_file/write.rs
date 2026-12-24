//! The text of the part graph of a part.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use chain_syntax::{
    Body, Branch as TextBranch, Content, Document, End as TextEnd, Field, GraphNode, Header, Item, Link as TextLink, Mods,
    Modulator as TextModulator, Node as TextNode, Number, Reference, Role as TextRole, Value, VERSION, Wire as TextWire,
};
use serde_json::Value as Json;

use super::super::kept::{KeptSend, node_in_text, place_of_send};
use super::{Paths, field, json_field, json_text, switch};
use crate::chain_text::words::{self, decibels, local, midi_out_fields};
use crate::chain_text::{lane_strips, lane_wires, producers};
use crate::model::chain::{Branch, BuiltinSplit, Chain, Link, Node as ChainNode, Split};
use crate::model::graph::{
    Arrow, Body as NodeBody, End, Io, IoKind, Local, Made, Node, PortRef, Strip, Wire, local_word, made_word, owner_of, send_id,
};
use crate::model::ids::NodeId;
use crate::model::{AutoMode, DeviceInst, Part};

/// The fields of a device line that are not parameters. A parameter with
/// one of these keys, or a key that starts with `param.`, is written as
/// `param.<key>`.
pub(super) const DEVICE_FIELDS: [&str; 6] = ["bypass", "offline", "key", "key_pre", "state", "loaded"];
/// The field of a split with no branches and no modulators, which tells it
/// from a device.
pub(super) const NO_BRANCHES: &str = "branches";
pub(super) const PARAM: &str = "param.";
pub(super) const FILE_FIELD: &str = "file.";
pub(super) const OUT_FIELD: &str = words::OUT_PORT;

/// The files beside the text that a device keeps: the name of its
/// `.state` file and of each further file, by the key of the file.
#[derive(Clone, Debug, Default)]
pub(crate) struct DeviceFiles {
    pub state: Option<String>,
    pub files: BTreeMap<String, String>,
}

/// The text of the part graph of `part`, then the lines of its wires that
/// name no node of the project, as the file gave them. `files` gives the files of each
/// device, in the order of the devices. With `inserts` false, the devices
/// are in a file outside the folder: the head keeps the chain as JSON and
/// the text has no device lines.
pub(crate) fn write(part: &Part, paths: &Paths, files: &[DeviceFiles], inserts: bool) -> String {
    let writer = Writer { part, paths, files, inserts };
    let mut nodes: Vec<(NodeId, GraphNode)> =
        part.graph.nodes.values().filter_map(|node| Some((node_in_text(node.id, &paths.kept.parts), writer.node(node)?))).collect();
    nodes.extend(paths.sends(part.id()).iter().map(|send| writer.kept_send(send)));
    nodes.sort_by_key(|(id, _)| *id);
    let mut graph: Vec<Item> = nodes.into_iter().map(|(_, node)| Item::Node(node)).collect();
    let project_wires: Vec<Wire> = part
        .graph
        .wires
        .iter()
        .chain(paths.outgoing(part.id()))
        .filter(|wire| writer.ends_in_the_project(wire))
        .map(|wire| Wire { from: paths.in_text(&wire.from), to: paths.in_text(&wire.to), arrow: wire.arrow })
        .chain(writer.kept_wires())
        .collect();
    let mut wires: Vec<((u8, u64), TextWire)> =
        project_wires.iter().enumerate().map(|(at, wire)| (writer.order(at, wire), writer.wire(wire))).collect();
    wires.extend(paths.wires(part.id()).filter_map(|line| writer.absent_wire(line)));
    wires.sort_by_key(|(order, _)| *order);
    graph.extend(wires.into_iter().map(|(_, wire)| Item::Wire(wire)));
    for (id, producer) in part.graph.producers() {
        graph.extend(producers::wire_lines(part, id, producer).into_iter().map(Item::Wire));
    }
    graph.extend(writer.lane_wires().into_iter().map(Item::Wire));
    graph.extend(lane_strips::wire_lines(part).into_iter().map(Item::Wire));
    let name = (!part.name.is_empty()).then(|| part.name.clone());
    let document = Document { header: Header { version: VERSION, name, ..Header::default() }, graph, ..Document::default() };
    let mut text = chain_syntax::print(&document);
    for line in &part.graph.unresolved {
        text.push_str(line);
        text.push('\n');
    }
    text
}

struct Writer<'a> {
    part: &'a Part,
    paths: &'a Paths,
    files: &'a [DeviceFiles],
    inserts: bool,
}

impl Writer<'_> {
    fn node(&self, node: &Node) -> Option<GraphNode> {
        let (role, kind, fields, inserts) = match &node.body {
            NodeBody::Producer(producer) => return producers::node_line(node.id, producer),
            NodeBody::Strip(strip) => (TextRole::Strip, None, self.strip_fields(strip, node.mute), self.inserts(strip)),
            NodeBody::Bus(strip) => (TextRole::Bus, None, self.strip_fields(strip, node.mute), self.inserts(strip)),
            NodeBody::Master(strip) => (TextRole::Master, None, self.strip_fields(strip, node.mute), self.inserts(strip)),
            NodeBody::Vca(vca) => {
                let mut fields = gain_fields(vca.gain_db, node.mute);
                fields.extend(vca.solo.then(|| field("solo", switch(true))));
                (TextRole::Vca, None, fields, Body::default())
            }
            NodeBody::Send(send) => {
                let mut fields = send_fields(send.level_db, send.pre);
                fields.extend(node.mute.then(|| field("mute", switch(true))));
                (TextRole::Send, None, fields, Body::default())
            }
            NodeBody::Io(Io { kind: IoKind::MidiOut(out) }) => (TextRole::Io, Some("midi-out".to_owned()), midi_out_fields(out), Body::default()),
        };
        Some(GraphNode { role, kind, id: Some(local(node_in_text(node.id, &self.paths.kept.parts))), name: None, fields, inserts, trivia: Default::default() })
    }

    /// The node of a send of the file that the project does not have, with
    /// its id.
    fn kept_send(&self, send: &KeptSend) -> (NodeId, GraphNode) {
        let id = send_id(self.part.id(), send.index);
        let fields = send_fields(send.level, send.pre);
        (id, GraphNode { role: TextRole::Send, kind: None, id: Some(local(id)), name: None, fields, inserts: Body::default(), trivia: Default::default() })
    }

    /// The wires of the file that the project does not have: from the head
    /// into the sends that it does not have, from the heads and the sends
    /// that feed the head in the files only, and into parts from outside.
    fn kept_wires(&self) -> Vec<Wire> {
        let Some(head) = self.part.graph.head else { return Vec::new() };
        let to_sends = self.paths.sends(self.part.id()).iter().map(|send| head_wire(head, send_id(self.part.id(), send.index)));
        let feeds = self.paths.feeds.get(&self.part.id()).into_iter().flatten().map(|from| head_wire(*from, head));
        let outgoing = self.paths.kept_outgoing.get(&self.part.id()).into_iter().flatten().cloned();
        to_sends.chain(feeds).chain(outgoing).collect()
    }

    /// The wire of `line`, whose other end is a node of a part that an open
    /// left out, with its place among the wires ([`Writer::order`]). An
    /// output into a part with no known name stays as it is.
    fn absent_wire(&self, line: &str) -> Option<((u8, u64), TextWire)> {
        let mut document = chain_syntax::parse(&format!("chain {VERSION}\n{line}\n")).document;
        let Some(Item::Wire(mut wire)) = document.graph.pop() else { return None };
        let (order, path) = match (&mut wire.from, &mut wire.to) {
            (TextEnd::Outside(path), TextEnd::Node { port: None, .. }) => (1, path),
            (TextEnd::Outside(path), TextEnd::Node { .. }) => (2, path),
            (TextEnd::Node { .. }, TextEnd::Outside(path)) => (3, path),
            _ => return None,
        };
        let Some(node) = self.paths.absent_node(path) else {
            return (order == 3).then_some(((order, u64::MAX), wire));
        };
        *path = self.paths.parts.path(node);
        let place = if order == 2 { u64::MAX } else { node.get() };
        Some(((order, place), wire))
    }

    /// The wires of the curve and state lanes, those into the sends of
    /// [`Writer::kept_send`] at their places.
    fn lane_wires(&self) -> Vec<TextWire> {
        let mut wires = lane_wires::lines(self.part);
        for wire in &mut wires {
            if let TextEnd::Node { id, .. } = &mut wire.to
                && let Some(Local::Made(Made::Send(index))) = local_word(id)
            {
                *id = made_word(Made::Send(place_of_send(index, self.paths.sends(self.part.id()))));
            }
        }
        for kept in self.paths.lane_wires(self.part.id()) {
            let Some(lane) = self.part.curve_lane(kept.lane) else { continue };
            let Some((id, key)) = kept.to.split_once('.') else { continue };
            let to = TextEnd::Node { id: id.to_owned(), port: Some(key.to_owned()) };
            let wire = TextWire { from: TextEnd::Lane(lane.name.clone()), arrow: chain_syntax::Arrow::Live, to, trivia: Default::default() };
            wires.insert(kept.place.min(wires.len()), wire);
        }
        wires
    }

    fn strip_fields(&self, strip: &Strip, mute: bool) -> Vec<Field> {
        let mut fields = gain_fields(strip.gain_db, mute);
        if strip.pan != 0.0 {
            fields.push(field("pan", Value::Number(Number::plain(strip.pan))));
        }
        fields.extend(strip.solo.then(|| field("solo", switch(true))));
        if strip.automation != AutoMode::default()
            && let Ok(Json::String(mode)) = serde_json::to_value(strip.automation)
        {
            fields.push(field("automation", Value::Text(mode)));
        }
        if !strip.channels.is_stereo() {
            fields.push(field("channels", Value::Number(Number::plain(f64::from(strip.channels.get())))));
        }
        if let Some(map) = &strip.attr_map
            && let Ok(json) = serde_json::to_value(map)
        {
            fields.push(json_text("attr_map", &json));
        }
        match &strip.inserts.chain {
            Some(chain) if !self.inserts => {
                if let Ok(json) = serde_json::to_value(&**chain) {
                    fields.push(json_text("chain", &json));
                }
            }
            Some(chain) => fields.extend(root_fields(&chain.root)),
            None => {}
        }
        fields
    }

    fn inserts(&self, strip: &Strip) -> Body {
        if !self.inserts {
            return Body::default();
        }
        let devices = Devices::of(&strip.inserts.devices, strip.inserts.chain.as_deref(), self);
        match &strip.inserts.chain {
            Some(chain) => Body {
                content: Content::Nodes(chain.root.branches.iter().flat_map(|b| &b.nodes).filter_map(|n| devices.node(n)).collect()),
                mods: mods(&chain.root),
            },
            None => Body { content: Content::Nodes(strip.inserts.devices.iter().map(|d| devices.device(d)).collect()), mods: None },
        }
    }

    /// Each end of `wire` is a node of this part or of a part of the
    /// project: a wire from a part that is gone is not written.
    fn ends_in_the_project(&self, wire: &Wire) -> bool {
        [wire.from.end.node(), wire.to.end.node()].into_iter().all(|node| self.is_own(node) || self.paths.parts.knows(node))
    }

    fn is_own(&self, id: NodeId) -> bool {
        owner_of(id) == self.part.id() || self.part.devices().iter().any(|d| d.id == id.get())
    }

    /// The place of the wire at `at` in the text: the wires inside the
    /// part by the node they feed, then the wires from other nodes into
    /// the head by the node they come from, then the other wires as the
    /// part keeps them, then the wires into parts from outside by the
    /// node they go to. The order of the first two does not change what
    /// the part plays, so a part read back writes the same text.
    fn order(&self, at: usize, wire: &Wire) -> (u8, u64) {
        let (from, to) = (wire.from.end.node(), wire.to.end.node());
        match (self.is_own(from), &wire.to) {
            (true, _) if self.is_own(to) => (0, to.get()),
            (true, _) => (3, to.get()),
            (false, PortRef { end: End::Node(_), port: None }) => (1, from.get()),
            _ => (2, at as u64),
        }
    }

    fn wire(&self, wire: &Wire) -> TextWire {
        TextWire { from: self.end(&wire.from), arrow: chain_syntax::Arrow::Live, to: self.end(&wire.to), trivia: Default::default() }
    }

    fn end(&self, end: &PortRef) -> TextEnd {
        words::text_end(end, |node| self.is_own(node), &self.paths.parts)
    }
}

/// The wire from the head `from` into `to`, a head or a send node.
pub(super) fn head_wire(from: NodeId, to: NodeId) -> Wire {
    let node = |id| PortRef { end: End::Node(id), port: None };
    Wire { from: node(from), to: node(to), arrow: Arrow::Live }
}

fn send_fields(level_db: f64, pre: bool) -> Vec<Field> {
    let mut fields = Vec::new();
    if level_db != 0.0 {
        fields.push(field("level", decibels(level_db)));
    }
    fields.extend(pre.then(|| field("pre", switch(true))));
    fields
}

fn gain_fields(gain_db: f64, mute: bool) -> Vec<Field> {
    let mut fields = Vec::new();
    if gain_db != 0.0 {
        fields.push(field("gain", decibels(gain_db)));
    }
    fields.extend(mute.then(|| field("mute", switch(true))));
    fields
}

/// The fields of the head that keep the root of the chain: its id and the
/// id of its branch, or the root as JSON when it has more of its own.
fn root_fields(root: &Split) -> Vec<Field> {
    let branch = root.branches.first();
    let plain = root.name.is_empty()
        && root.mix == crate::model::serde_util::Factor::default()
        && root.gain == 0.0
        && root.values.is_empty()
        && root.linked.is_none()
        && root.branches.len() == 1
        && branch.is_some_and(plain_branch);
    match branch {
        Some(branch) if plain => vec![
            field("chain.root", Value::Number(Number::plain(id_number(root.id)))),
            field("chain.branch", Value::Number(Number::plain(id_number(branch.id)))),
        ],
        _ => {
            let skeleton = Split {
                branches: root.branches.iter().map(|b| Branch { nodes: Vec::new(), ..b.clone() }).collect(),
                macros: Vec::new(),
                modulators: Vec::new(),
                links: Vec::new(),
                ..root.clone()
            };
            serde_json::to_value(&skeleton).map(|json| vec![json_text("chain.root", &json)]).unwrap_or_default()
        }
    }
}

fn plain_branch(branch: &Branch) -> bool {
    branch.name.is_empty() && branch.gain == 0.0 && branch.pan == 0.0 && !branch.mute && !branch.solo && branch.zone.is_none()
}

#[expect(clippy::cast_precision_loss, reason = "an id is under 2^53, which a Lua number keeps")]
fn id_number(id: NodeId) -> f64 {
    id.get() as f64
}

/// The device lines of the inserts of one strip.
struct Devices<'a> {
    devices: &'a [Arc<DeviceInst>],
    files: HashMap<u64, &'a DeviceFiles>,
    taps: HashMap<u64, Option<NodeId>>,
    paths: &'a Paths,
}

impl<'a> Devices<'a> {
    fn of(devices: &'a [Arc<DeviceInst>], chain: Option<&Chain>, writer: &Writer<'a>) -> Self {
        let files = devices.iter().zip(writer.files).map(|(d, f)| (d.id, f)).collect();
        let taps = chain.map(|c| c.taps.iter().map(|t| (t.device.get(), t.from)).collect()).unwrap_or_default();
        Self { devices, files, taps, paths: writer.paths }
    }

    fn node(&self, node: &ChainNode) -> Option<TextNode> {
        match node {
            ChainNode::Device(id) => self.devices.iter().find(|d| d.id == id.get()).map(|d| self.device(d)),
            ChainNode::Split(split) => Some(self.split(split)),
        }
    }

    fn device(&self, device: &DeviceInst) -> TextNode {
        let mut fields: Vec<Field> = device.params.iter().map(|(key, value)| field(&param_key(key), Value::Number(Number::plain(*value)))).collect();
        fields.extend(device.bypass.then(|| field("bypass", switch(true))));
        fields.extend(device.offline.then(|| field("offline", switch(true))));
        if let Some(from) = self.taps.get(&device.id) {
            let reference = from.map_or(Reference::Input, |from| Reference::Node(from.get().to_string()));
            fields.push(field("key", Value::Reference(reference)));
        }
        let key = match device.sidechain {
            Some(part) => Some(self.paths.parts.path(NodeId::new(part))),
            None if self.taps.contains_key(&device.id) => None,
            None => self.paths.key(device.id),
        };
        fields.extend(key.map(|path| field("key", Value::Reference(Reference::Outside(path)))));
        fields.extend(device.sidechain_pre.then(|| field("key_pre", switch(true))));
        let mut outs: BTreeMap<u32, String> = self.paths.outs(device.id).collect();
        outs.extend(device.outputs.iter().map(|(pair, part)| (*pair, self.paths.parts.path(NodeId::new(*part)))));
        for (pair, path) in outs {
            fields.push(field(&format!("{OUT_FIELD}{pair}"), Value::Reference(Reference::Outside(path))));
        }
        if let Some(files) = self.files.get(&device.id) {
            fields.extend(files.state.as_ref().map(|name| field("state", Value::Text(name.clone()))));
            for (key, name) in &files.files {
                fields.push(field(&format!("{FILE_FIELD}{key}"), Value::Text(name.clone())));
            }
        }
        if device.loaded != 0 {
            fields.push(field("loaded", Value::Number(Number::plain(f64::from(device.loaded)))));
        }
        if !device.meta.is_empty() {
            fields.push(json_text("meta", &Json::Object(device.meta.clone())));
        }
        if !device.param_ids.is_empty()
            && let Ok(json) = serde_json::to_value(&device.param_ids)
        {
            fields.push(json_text("param_ids", &json));
        }
        TextNode {
            kind: device.kind.clone(),
            id: Some(device.id.to_string()),
            name: device.name.clone(),
            link: None,
            fields,
            keeps: None,
            body: Body::default(),
            trivia: Default::default(),
        }
    }

    fn split(&self, split: &Split) -> TextNode {
        let mut fields = Vec::new();
        if split.mix != crate::model::serde_util::Factor::default() {
            fields.push(field("mix", Value::Number(Number::plain(split.mix.0))));
        }
        if split.gain != 0.0 {
            fields.push(field("gain", decibels(split.gain)));
        }
        fields.extend(split.values.iter().map(|(key, value)| {
            if key == NO_BRANCHES { json_text(key, value) } else { json_field(key, value) }
        }));
        let body = Body { content: Content::Branches(split.branches.iter().map(|b| self.branch(b)).collect()), mods: mods(split) };
        if body.is_empty() {
            fields.push(field(NO_BRANCHES, Value::Number(Number::plain(0.0))));
        }
        if let Some(linked) = &split.linked
            && let Ok(json) = serde_json::to_value(linked)
        {
            fields.push(json_text("linked", &json));
        }
        let word = BuiltinSplit::text_of(&split.kind);
        TextNode {
            kind: word.to_owned(),
            id: Some(split.id.to_string()),
            name: (!split.name.is_empty()).then(|| split.name.clone()),
            link: None,
            fields,
            keeps: None,
            body,
            trivia: Default::default(),
        }
    }

    fn branch(&self, branch: &Branch) -> TextBranch {
        let mut fields = Vec::new();
        if branch.gain != 0.0 {
            fields.push(field("gain", decibels(branch.gain)));
        }
        if branch.pan != 0.0 {
            fields.push(field("pan", Value::Number(Number::plain(branch.pan))));
        }
        fields.extend(branch.mute.then(|| field("mute", switch(true))));
        fields.extend(branch.solo.then(|| field("solo", switch(true))));
        if let Some(zone) = branch.zone {
            fields.push(field("zone", Value::Text(format!("{}-{}", zone.low, zone.high))));
        }
        TextBranch {
            name: (!branch.name.is_empty()).then(|| branch.name.clone()),
            id: Some(branch.id.to_string()),
            fields,
            keeps: None,
            nodes: branch.nodes.iter().filter_map(|n| self.node(n)).collect(),
            trivia: Default::default(),
        }
    }
}

/// The key of parameter `key` on a device line.
fn param_key(key: &str) -> String {
    let taken = DEVICE_FIELDS.contains(&key)
        || key == NO_BRANCHES
        || key.starts_with(PARAM)
        || key.starts_with(FILE_FIELD)
        || key.ends_with(super::JSON)
        || key.strip_prefix(OUT_FIELD).is_some_and(|pair| pair.parse::<u32>().is_ok());
    if taken { format!("{PARAM}{key}") } else { key.to_owned() }
}

fn mods(split: &Split) -> Option<Mods> {
    let links = |source: NodeId| -> Vec<TextLink> { split.links.iter().filter(|l| l.source == source).map(link).collect() };
    let macros = split.macros.iter().map(|m| TextModulator {
        kind: "macro".into(),
        id: Some(m.id.to_string()),
        name: (!m.name.is_empty()).then(|| m.name.clone()),
        fields: if m.value == 0.0 { Vec::new() } else { vec![field("value", Value::Number(Number::plain(m.value)))] },
        keeps: None,
        links: links(m.id),
        trivia: Default::default(),
    });
    let modulators = split.modulators.iter().map(|m| TextModulator {
        kind: m.kind.as_str().to_owned(),
        id: Some(m.id.to_string()),
        name: (!m.name.is_empty()).then(|| m.name.clone()),
        fields: m.values.iter().map(|(key, value)| json_field(key, value)).collect(),
        keeps: None,
        links: links(m.id),
        trivia: Default::default(),
    });
    let modulators: Vec<TextModulator> = macros.chain(modulators).collect();
    (!modulators.is_empty()).then(|| Mods { modulators, trivia: Default::default() })
}

fn link(link: &Link) -> TextLink {
    TextLink {
        target: link.device.to_string(),
        key: link.param.to_string(),
        depth: Value::Number(Number::plain(link.depth)),
        span: Default::default(),
    }
}
