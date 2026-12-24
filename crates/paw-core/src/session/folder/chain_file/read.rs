//! A `devices.chain` read back: the fields of the mix of the part, as the
//! part record of the project has them, and the paths to other parts that
//! [`settle`] turns into ids once each part of the project is read.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;

use anyhow::{Result, bail};
use chain_syntax::{
    Body, Branch as TextBranch, Content, Document, End as TextEnd, GraphNode, Item, Mods, Node as TextNode, Reference, Role, Value,
    Wire as TextWire,
};
use serde_json::{Map, Value as Json, json};

use super::write::{DEVICE_FIELDS, FILE_FIELD, NO_BRANCHES, OUT_FIELD, PARAM};
use super::{JSON, field_json};
use super::loops::{LeftOutLink, LinkKind, Loops, PartLink, PartLinks};
use super::outside::{OutsideLinks, SendWord, wire_out};
use super::super::kept::{FarPart, KeptEnds, KeptLaneWire, KeptSend};
use super::super::left_out::Since;
use crate::chain_text::lane_strips::LaneStrips;
use crate::chain_text::producers::Producers;
use crate::model::chain::{Branch, BuiltinSplit, Chain, Link, Macro, Modulator, Node as ChainNode, Split, Tap, Zone};
use crate::model::graph::{Local, Made, PartPaths, default_feed, local_word, made_of, made_word, owner_of};
use crate::model::ids::{DeviceId, NodeId, ParamKey};
use crate::model::serde_util::Factor;
use crate::model::Id;

/// What a `devices.chain` gives.
pub(crate) struct Read {
    /// The keys of the mix of the part record: `volume`, `pan`, `mute`,
    /// `solo`, `devices`, and the others that the head has.
    pub fields: Map<String, Json>,
    /// The meta key of the role of the head: `vca` or `group_head`, or
    /// `folder` for a text with no head.
    pub role: Option<&'static str>,
    pub links: Links,
    pub problems: Vec<String>,
}

/// The ends in other parts that a file names, by path.
#[derive(Debug, Default)]
pub(crate) struct Links {
    /// The send nodes of the part: the index of each, its level and `pre`.
    sends: Vec<(usize, f64, bool)>,
    /// The nodes that feed the head: heads of other parts and their sends,
    /// with the line of each wire.
    feeds: Vec<(String, String)>,
    /// The parts from outside that the head (`None`) or a send (its
    /// index) of this part feeds, with the line of each wire.
    outgoing: Vec<(Option<usize>, String, String)>,
    /// The VCAs that control the gain of the head, with the line of each
    /// wire.
    controls: Vec<(String, String)>,
    /// The part of the side-chain of a device, by the place of the device.
    keys: Vec<(usize, String)>,
    /// The part of a further output pair of a device: the place of the
    /// device, the pair and the path.
    outs: Vec<(usize, u32, String)>,
    /// What changed in the project since the file was written, for a part
    /// that was left out of the last save.
    pub(crate) since: Option<Since>,
    /// The entry of a part from outside, which gives the links in place of a
    /// file.
    outside: Option<OutsideLinks>,
}

impl From<OutsideLinks> for Links {
    fn from(links: OutsideLinks) -> Self {
        Self {
            sends: links.sends.iter().map(|(SendWord(index), send)| (*index, send.level, send.pre)).collect(),
            outside: Some(links),
            ..Self::default()
        }
    }
}

impl Links {
    /// Name the parts that the entry of the part `part` from outside gives by
    /// their ids, as the wires of a file do. A part that `paths` do not have
    /// is one that the user deleted.
    fn name_outgoing(&mut self, part: Id, paths: &PartPaths) {
        let Some(links) = &self.outside else { return };
        let output = links.output.map(|to| (None, to));
        let sends = links.sends.iter().filter_map(|(SendWord(index), send)| Some((Some(*index), send.to?)));
        let there = output.into_iter().chain(sends).filter(|(_, to)| paths.name(*to).is_some());
        self.outgoing = there
            .map(|(send, to)| {
                let path = paths.path(NodeId::new(to));
                (send, path.clone(), wire_line(&wire_out(part, send, path)))
            })
            .collect();
    }
}

/// Read the text of `file`.
///
/// # Errors
///
/// The first error of the text, with its line.
pub(crate) fn read(text: &str, file: &Path) -> Result<Read> {
    let parsed = chain_syntax::parse(text);
    if let Some(error) = parsed.diagnostics.iter().find(|d| d.is_error()) {
        bail!("{}:{}: {}", file.display(), error.span.line, error.message);
    }
    let document = parsed.document.to_version_2();
    let mut reader = Reader {
        file,
        head: None,
        role: None,
        gain: 0.0,
        pan: 0.0,
        mute: false,
        solo: false,
        extra: Map::new(),
        devices: Vec::new(),
        lane_wires: Vec::new(),
        links: Links::default(),
        producers: Producers::default(),
        strips: LaneStrips::default(),
        problems: Vec::new(),
    };
    reader.document(&document);
    let mut fields = Map::new();
    fields.insert("volume".into(), json!(reader.gain));
    fields.insert("pan".into(), json!(reader.pan));
    fields.insert("mute".into(), json!(reader.mute));
    fields.insert("solo".into(), json!(reader.solo));
    fields.insert("devices".into(), Json::Array(reader.devices));
    if !reader.lane_wires.is_empty() {
        fields.insert(LANE_WIRES.into(), Json::Array(reader.lane_wires));
    }
    fields.extend(reader.extra);
    let producers = reader.producers.finish();
    if !producers.is_empty() {
        fields.insert("producers".into(), serde_json::to_value(producers)?);
    }
    match reader.strips.finish() {
        Ok(strips) if strips.is_empty() => {}
        Ok(strips) => {
            fields.insert(LANE_STRIPS.into(), serde_json::to_value(strips)?);
        }
        Err((line, message)) => reader.problems.push(format!("{}:{line}: {message}: the lane strips are left out", file.display())),
    }
    let role = if reader.head.is_some() { reader.role } else { Some("folder") };
    Ok(Read { fields, role, links: reader.links, problems: reader.problems })
}

struct Reader<'a> {
    file: &'a Path,
    head: Option<String>,
    role: Option<&'static str>,
    gain: f64,
    pan: f64,
    mute: bool,
    solo: bool,
    extra: Map<String, Json>,
    devices: Vec<Json>,
    /// The wire of each curve and state lane: `{ "lane": name, "to": end }`,
    /// with the name of the lane, which the reader of the folder turns into
    /// its id.
    lane_wires: Vec<Json>,
    links: Links,
    producers: Producers,
    strips: LaneStrips,
    problems: Vec<String>,
}

/// The key of the part record that holds the wires of the lanes.
pub(crate) const LANE_WIRES: &str = "lane_wires";
/// The key of the part record that holds the lane strips.
pub(crate) const LANE_STRIPS: &str = "lane_strips";

impl Reader<'_> {
    fn problem(&mut self, line: u32, what: &str) {
        self.problems.push(format!("{}:{line}: {what}: it is left out", self.file.display()));
    }

    fn document(&mut self, document: &Document) {
        for node in document.graph_nodes() {
            match self.strips.node(node) {
                Ok(true) => continue,
                Ok(false) => {}
                Err((line, message)) => {
                    self.problem(line, &message);
                    continue;
                }
            }
            match node.role {
                Role::Strip | Role::Bus | Role::Master | Role::Vca if self.head.is_none() => self.head(node),
                Role::Send => self.send(node),
                Role::Io if node.kind.as_deref() == Some("midi-out") => self.midi_out(node),
                Role::Producer => {
                    if let Err((line, message)) = self.producers.node(node) {
                        self.problem(line, &message);
                    }
                }
                _ => self.problem(node.trivia.span.line, &format!("a second head or a node of the role `{}`", node.role.as_str())),
            }
        }
        for wire in document.wires() {
            self.wire(wire, wire.trivia.span.line);
        }
    }

    fn head(&mut self, node: &GraphNode) {
        self.head = Some(node.id.clone().unwrap_or_default());
        self.role = match node.role {
            Role::Vca => Some("vca"),
            Role::Bus => Some("group_head"),
            _ => None,
        };
        let line = node.trivia.span.line;
        let mut root = Root::default();
        for field in &node.fields {
            match (field.key.as_str(), &field.value, node.role) {
                ("gain", Value::Number(n), _) => self.gain = n.value,
                ("mute", Value::Text(on), _) => self.mute = is_on(on),
                ("solo", Value::Text(on), _) => self.solo = is_on(on),
                ("pan", Value::Number(n), role) if role != Role::Vca => self.pan = n.value,
                ("automation", Value::Text(mode), role) if role != Role::Vca => {
                    self.extra.insert("automation".into(), Json::String(mode.clone()));
                }
                ("channels", Value::Number(n), role) if role != Role::Vca && whole(n.value).is_some() => {
                    self.extra.insert("channels".into(), Json::from(whole(n.value)));
                }
                ("chain.root", Value::Number(n), _) if whole(n.value).is_some() => root.id = whole(n.value).map(NodeId::new),
                ("chain.branch", Value::Number(n), _) if whole(n.value).is_some() => root.branch = whole(n.value).map(NodeId::new),
                (key, _, role) if key.ends_with(JSON) && role != Role::Vca => match field_json(field) {
                    Some((key, json)) if key == "chain.root" => root.skeleton = serde_json::from_value(json).ok(),
                    Some((key, json)) if key == "chain" => {
                        self.extra.insert("graph".into(), json);
                    }
                    Some((key, json)) if key == "attr_map" => {
                        self.extra.insert("attr_map".into(), json);
                    }
                    _ => self.problem(line, &format!("the field `{}`", field.key)),
                },
                _ => self.problem(line, &format!("the field `{}` of a {}", field.key, node.role.as_str())),
            }
        }
        if node.role != Role::Vca {
            self.inserts(&node.inserts, root, line);
        } else if !node.inserts.is_empty() {
            self.problem(line, "a VCA has no devices, and the devices under it");
        }
    }

    fn send(&mut self, node: &GraphNode) {
        let line = node.trivia.span.line;
        let Some(Local::Made(Made::Send(index))) = node.id.as_deref().and_then(local_word) else {
            self.problem(line, "a send with an id other than `#s1`, `#s2` and so on");
            return;
        };
        let (mut level, mut pre) = (0.0, false);
        for field in &node.fields {
            match (field.key.as_str(), &field.value) {
                ("level", Value::Number(n)) => level = n.value,
                ("pre", Value::Text(on)) => pre = is_on(on),
                _ => self.problem(line, &format!("the field `{}` of a send", field.key)),
            }
        }
        self.links.sends.push((index, level, pre));
    }

    fn midi_out(&mut self, node: &GraphNode) {
        let mut out = Map::new();
        for field in &node.fields {
            match (field.key.as_str(), &field.value) {
                ("port" | "form", Value::Text(text)) => {
                    out.insert(field.key.clone(), Json::String(text.clone()));
                }
                ("channel" | "members", Value::Number(n)) if whole(n.value).is_some() => {
                    out.insert(field.key.clone(), json!(whole(n.value)));
                }
                _ => self.problem(node.trivia.span.line, &format!("the field `{}` of a MIDI output", field.key)),
            }
        }
        self.extra.insert("midi_output".into(), Json::Object(out));
    }

    fn wire(&mut self, wire: &TextWire, line: u32) {
        match self.producers.wire(wire).and_then(|done| if done { Ok(true) } else { self.strips.wire(wire, None) }) {
            Ok(true) => return,
            Ok(false) => {}
            Err((line, message)) => return self.problem(line, &message),
        }
        let head = self.head.clone().unwrap_or_default();
        let text = || wire_line(wire);
        match (&wire.from, &wire.to) {
            (TextEnd::Outside(path), TextEnd::Node { id, port: None }) if *id == head => self.links.feeds.push((path.clone(), text())),
            (TextEnd::Outside(path), TextEnd::Node { id, port: Some(port) }) if *id == head && port == "gain" => {
                self.links.controls.push((path.clone(), text()));
            }
            (TextEnd::Node { id, port: None }, TextEnd::Outside(path)) if *id == head => {
                self.links.outgoing.push((None, path.clone(), text()));
            }
            (TextEnd::Node { id, port: None }, TextEnd::Outside(path)) if send_index(id).is_some() => {
                self.links.outgoing.push((send_index(id), path.clone(), text()));
            }
            (TextEnd::Node { id, port: None }, TextEnd::Node { id: send, port: None })
                if *id == head && matches!(local_word(send), Some(Local::Made(Made::Send(_)))) => {}
            (TextEnd::Node { id, port: Some(port) }, TextEnd::Node { id: out, .. })
                if *id == head && port == "midi" && matches!(local_word(out), Some(Local::Made(Made::MidiOut))) => {}
            (TextEnd::Lane(name), TextEnd::Node { id, port: Some(key) }) if local_word(id).is_some() => {
                self.lane_wires.push(json!({ "lane": name, "to": format!("{id}.{key}") }));
            }
            (TextEnd::Outside(_), TextEnd::Node { .. }) if self.head.is_none() => self.problem(
                line,
                &format!("the wire {} goes into a folder, which takes no sound. Send the sound to a part in the folder or to a group", text()),
            ),
            _ => self.problem(line, &format!("the wire {} is not one that paw keeps. Delete the line, or route the parts in paw", text())),
        }
    }

    fn inserts(&mut self, body: &Body, root: Root, line: u32) {
        let mut chain = Chains { taps: Vec::new() };
        let Some(mut split) = root.split() else {
            let has_more = body.mods.is_some() || body.nodes().len() != self.flat_devices(body);
            if has_more {
                self.problem(line, "the splits and the modulators of a chain whose head has no `chain.root`");
            }
            for node in body.nodes().into_iter().filter(|n| n.body.is_empty()) {
                self.device(node, &mut chain);
            }
            if !chain.taps.is_empty() {
                self.problem(line, "the keys from a chain whose head has no `chain.root`");
            }
            return;
        };
        let nodes = match &body.content {
            Content::Nodes(nodes) => nodes.iter().filter_map(|n| self.node(n, &mut chain)).collect(),
            Content::Branches(_) => {
                self.problem(line, "branches at the top of the inserts");
                Vec::new()
            }
        };
        if let Some(branch) = split.branches.first_mut() {
            branch.nodes = nodes;
        }
        self.mods(&mut split, body.mods.as_ref());
        let chain = Chain { root: split, taps: chain.taps };
        match serde_json::to_value(&chain) {
            Ok(json) => {
                self.extra.insert("graph".into(), json);
            }
            Err(e) => self.problem(line, &format!("the chain ({e})")),
        }
    }

    fn flat_devices(&self, body: &Body) -> usize {
        body.nodes().iter().filter(|n| is_device(n)).count()
    }

    fn node(&mut self, node: &TextNode, chain: &mut Chains) -> Option<ChainNode> {
        if is_device(node) {
            return self.device(node, chain).map(ChainNode::Device);
        }
        self.split(node, chain).map(|split| ChainNode::Split(Box::new(split)))
    }

    fn device(&mut self, node: &TextNode, chain: &mut Chains) -> Option<DeviceId> {
        let line = node.trivia.span.line;
        let Some(id) = node.id.as_deref().and_then(|id| id.parse::<u64>().ok()) else {
            self.problem(line, &format!("the device `{}` with no number as its id", node.kind));
            return None;
        };
        let place = self.devices.len();
        let mut device = Map::new();
        device.insert("id".into(), json!(id));
        device.insert("kind".into(), Json::String(node.kind.clone()));
        device.insert("bypass".into(), Json::Bool(false));
        let mut params = BTreeMap::new();
        let mut file_names = Map::new();
        device.insert("meta".into(), json!({}));
        if let Some(name) = &node.name {
            device.insert("name".into(), Json::String(name.clone()));
        }
        for field in &node.fields {
            let key = field.key.as_str();
            match (key, &field.value) {
                ("bypass" | "offline" | "key_pre", Value::Text(on)) => {
                    let key = if key == "key_pre" { "sidechain_pre" } else { key };
                    device.insert(key.into(), Json::Bool(is_on(on)));
                }
                ("key", Value::Reference(Reference::Input)) => chain.taps.push(Tap { device: DeviceId::new(id), from: None }),
                ("key", Value::Reference(Reference::Node(from))) => match from.parse::<u64>() {
                    Ok(from) => chain.taps.push(Tap { device: DeviceId::new(id), from: Some(NodeId::new(from)) }),
                    Err(_) => self.problem(line, &format!("the key from `@{from}`, which is not a number")),
                },
                ("key", Value::Reference(Reference::Outside(path))) => self.links.keys.push((place, path.clone())),
                ("state", Value::Text(name)) => {
                    device.insert("state_file".into(), Json::String(name.clone()));
                }
                ("loaded", Value::Number(n)) if whole(n.value).is_some() => {
                    device.insert("loaded".into(), json!(whole(n.value)));
                }
                (_, Value::Text(name)) if key.starts_with(FILE_FIELD) => {
                    file_names.insert(key[FILE_FIELD.len()..].to_owned(), Json::String(name.clone()));
                }
                (_, Value::Reference(Reference::Outside(path))) if out_pair(key).is_some() => {
                    self.links.outs.push((place, out_pair(key).unwrap_or_default(), path.clone()));
                }
                ("meta.json" | "param_ids.json", _) => match field_json(field) {
                    Some((key, json)) => {
                        device.insert(key, json);
                    }
                    None => self.problem(line, &format!("the field `{key}`, which is not JSON")),
                },
                (_, Value::Number(n)) if key.starts_with(PARAM) || !is_device_field(key) => {
                    params.insert(key.strip_prefix(PARAM).unwrap_or(key).to_owned(), n.value);
                }
                _ => self.problem(line, &format!("the field `{key}` of the device #{id}")),
            }
        }
        device.insert("params".into(), json!(params));
        if !file_names.is_empty() {
            device.insert("file_names".into(), Json::Object(file_names));
        }
        self.devices.push(Json::Object(device));
        Some(DeviceId::new(id))
    }

    fn split(&mut self, node: &TextNode, chain: &mut Chains) -> Option<Split> {
        let line = node.trivia.span.line;
        let Some(id) = node.id.as_deref().and_then(|id| id.parse::<u64>().ok()) else {
            self.problem(line, &format!("the split `{}` with no number as its id", node.kind));
            return None;
        };
        let word = BuiltinSplit::word_of_text(&node.kind).unwrap_or(&node.kind);
        let Ok(kind) = word.parse() else {
            self.problem(line, &format!("the split of the kind `{}`", node.kind));
            return None;
        };
        let mut split = Split {
            id: NodeId::new(id),
            kind,
            values: Map::new(),
            name: node.name.clone().unwrap_or_default(),
            mix: Factor::default(),
            gain: 0.0,
            branches: Vec::new(),
            macros: Vec::new(),
            modulators: Vec::new(),
            links: Vec::new(),
            linked: None,
        };
        for field in &node.fields {
            match (field.key.as_str(), &field.value) {
                ("mix", Value::Number(n)) => split.mix = Factor(n.value),
                ("gain", Value::Number(n)) => split.gain = n.value,
                ("linked.json", _) => split.linked = field_json(field).and_then(|(_, json)| serde_json::from_value(json).ok()),
                (NO_BRANCHES, Value::Number(n)) if n.value == 0.0 => {}
                _ => match field_json(field) {
                    Some((key, json)) => {
                        split.values.insert(key, json);
                    }
                    None => self.problem(line, &format!("the field `{}` of the split #{id}", field.key)),
                },
            }
        }
        match &node.body.content {
            Content::Branches(branches) => {
                split.branches = branches.iter().filter_map(|b| self.branch(b, chain)).collect();
            }
            Content::Nodes(nodes) if nodes.is_empty() => {}
            Content::Nodes(_) => self.problem(line, &format!("the nodes of the split #{id} outside a `|` branch")),
        }
        self.mods(&mut split, node.body.mods.as_ref());
        Some(split)
    }

    fn branch(&mut self, branch: &TextBranch, chain: &mut Chains) -> Option<Branch> {
        let line = branch.trivia.span.line;
        let Some(id) = branch.id.as_deref().and_then(|id| id.parse::<u64>().ok()) else {
            self.problem(line, "a branch with no number as its id");
            return None;
        };
        let mut out = Branch::new(NodeId::new(id));
        out.name = branch.name.clone().unwrap_or_default();
        for field in &branch.fields {
            match (field.key.as_str(), &field.value) {
                ("gain", Value::Number(n)) => out.gain = n.value,
                ("pan", Value::Number(n)) => out.pan = n.value,
                ("mute", Value::Text(on)) => out.mute = is_on(on),
                ("solo", Value::Text(on)) => out.solo = is_on(on),
                ("zone", Value::Text(zone)) => out.zone = zone_of(zone),
                _ => self.problem(line, &format!("the field `{}` of a branch", field.key)),
            }
        }
        out.nodes = branch.nodes.iter().filter_map(|n| self.node(n, chain)).collect();
        Some(out)
    }

    fn mods(&mut self, split: &mut Split, mods: Option<&Mods>) {
        for modulator in mods.into_iter().flat_map(|m| &m.modulators) {
            let line = modulator.trivia.span.line;
            let Some(id) = modulator.id.as_deref().and_then(|id| id.parse::<u64>().ok()).map(NodeId::new) else {
                self.problem(line, &format!("the modulator `{}` with no number as its id", modulator.kind));
                continue;
            };
            for link in &modulator.links {
                let (Ok(device), Value::Number(depth)) = (link.target.parse::<u64>(), &link.depth) else {
                    self.problem(line, &format!("the link to `#{}.{}`", link.target, link.key));
                    continue;
                };
                split.links.push(Link { source: id, device: DeviceId::new(device), param: ParamKey::from(link.key.as_str()), depth: depth.value });
            }
            let name = modulator.name.clone().unwrap_or_default();
            if modulator.kind == "macro" {
                let value = modulator.fields.iter().find(|f| f.key == "value").and_then(|f| match &f.value {
                    Value::Number(n) => Some(n.value),
                    _ => None,
                });
                split.macros.push(Macro { id, name, value: value.unwrap_or(0.0) });
                continue;
            }
            let Ok(kind) = modulator.kind.parse() else {
                self.problem(line, &format!("the modulator of the kind `{}`", modulator.kind));
                continue;
            };
            let values = modulator.fields.iter().filter_map(field_json).collect();
            split.modulators.push(Modulator { id, kind, name, values });
        }
    }
}

/// The taps that the device lines of one chain give.
struct Chains {
    taps: Vec<Tap>,
}

/// The root of a chain, as the fields of the head give it.
#[derive(Default)]
struct Root {
    id: Option<NodeId>,
    branch: Option<NodeId>,
    skeleton: Option<Split>,
}

impl Root {
    fn split(self) -> Option<Split> {
        if let Some(split) = self.skeleton {
            return Some(split);
        }
        let (id, branch) = (self.id?, self.branch?);
        Some(Split {
            id,
            kind: BuiltinSplit::CHAIN.kind(),
            values: Map::new(),
            name: String::new(),
            mix: Factor::default(),
            gain: 0.0,
            branches: vec![Branch::new(branch)],
            macros: Vec::new(),
            modulators: Vec::new(),
            links: Vec::new(),
            linked: None,
        })
    }
}

/// The line of the text that gives `wire`.
pub(crate) fn wire_line(wire: &TextWire) -> String {
    let document = Document { graph: vec![Item::Wire(TextWire { trivia: Default::default(), ..wire.clone() })], ..Document::default() };
    chain_syntax::print(&document).lines().rfind(|line| !line.is_empty()).unwrap_or_default().to_owned()
}

/// The value of a field that holds an id or a count: `None` for a number
/// that is not a whole number from 0, which the reader leaves out.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a whole number from 0, under 2^53")]
fn whole(value: f64) -> Option<u64> {
    (value.fract() == 0.0 && (0.0..9e15).contains(&value)).then_some(value as u64)
}

/// A node with no body is a device, but a split with no branches and no
/// modulators, which has the field `branches=0`.
fn is_device(node: &TextNode) -> bool {
    node.body.is_empty() && !node.fields.iter().any(|f| f.key == NO_BRANCHES)
}

fn is_device_field(key: &str) -> bool {
    DEVICE_FIELDS.contains(&key) || key.ends_with(JSON) || key.starts_with(FILE_FIELD) || out_pair(key).is_some()
}

/// The index of the send that the local id `id` names.
pub(super) fn send_index(id: &str) -> Option<usize> {
    match local_word(id) {
        Some(Local::Made(Made::Send(index))) => Some(index),
        _ => None,
    }
}

fn out_pair(key: &str) -> Option<u32> {
    key.strip_prefix(OUT_FIELD).and_then(|pair| pair.parse().ok())
}

fn zone_of(text: &str) -> Option<Zone> {
    let (low, high) = text.split_once('-')?;
    Some(Zone { low: low.parse().ok()?, high: high.parse().ok()? })
}

/// Give the part records `records` the ids that the paths of their files
/// name: the outputs and sends of the parts that feed each head, the VCAs
/// of each head, and the side-chains and further outputs of the devices.
/// `links` gives the links of each record that was read from a
/// `devices.chain`, by the place of the record. A wire whose path names no
/// part gives a line in `problems`, plays nothing, and stays in the record
/// as the line of the file (`unresolved`). Another path that names no part
/// gives a line in `problems`, and its end is left out.
///
/// `missing` gives what the project does not have. When the read left out a
/// part, each end that the records cannot hold is in the result, and is not
/// a problem: a save writes it back. A link that makes a loop with the other
/// links is in the result too, and is a problem ([`Loops::open`]). A part
/// that was left out of the saves before has [`Links::since`], and an end of it in a part that the user
/// deleted since then goes without a problem, as does its group. So does its
/// send to such a part: the wire of the send went with the file of that part.
pub(crate) fn settle(records: &mut [&mut Json], mut links: Vec<(usize, Links)>, missing: Missing<'_>, problems: &mut Vec<String>) -> KeptEnds {
    let absent = missing.parts;
    let ids: Vec<Option<Id>> = records.iter().map(|r| r.get("id").and_then(Json::as_u64)).collect();
    let place: HashMap<Id, usize> = ids.iter().enumerate().filter_map(|(at, id)| Some(((*id)?, at))).collect();
    let mut ends = KeptEnds::default();
    forget_groups(records, &links, &place, absent);
    if absent.is_some() {
        keep_parents(records, &place, &mut ends);
    }
    let name_of = |at: usize, records: &[&mut Json]| records[at].get("name").and_then(Json::as_str).unwrap_or_default().to_owned();
    let paths = paths_as_saved(records, &ids, &mut links, absent.unwrap_or_default());
    let (mut routes, mut of_devices) = (PartLinks::new(), PartLinks::new());
    let mut route = |part: Id, link: LinkKind, to: Id| routes.insert(PartLink { part, link }, to);
    let mut controlled: Vec<(Id, Id)> = Vec::new();
    for (at, links) in &links {
        let Some(target) = ids[*at] else { continue };
        let name = name_of(*at, records);
        let renamed;
        let (paths, routed) = match &links.since {
            Some(since) => {
                renamed = paths.renamed(since.names.iter().filter_map(|(id, name)| Some((id.parse().ok()?, name.as_str()))));
                (&renamed, Some(&since.routed))
            }
            None => (&paths, None),
        };
        let far = FarEnds { paths, place: &place, absent: absent.unwrap_or_default(), since: links.since.as_ref() };
        let (mut unresolved, mut wires, mut outside_output) = (Vec::new(), Vec::new(), None);
        let mut kept = |path: &str, what: &str, line: &str| {
            if far.is_gone(path) {
                return;
            }
            if far.is_absent(path) {
                wires.push(line.to_owned());
                return;
            }
            problems.push(format!("{name}: {what} @\"{path}\" names no part of the project: it stays in the file and plays nothing"));
            unresolved.push(Json::String(line.to_owned()));
        };
        for (path, line) in &links.feeds {
            let Ok((node, None)) = paths.node(path) else {
                kept(path, "a wire from", line);
                continue;
            };
            let owner = owner_of(node);
            match made_of(node) {
                _ if !place.contains_key(&owner) => kept(path, "a wire from", line),
                Some(Made::Send(index)) => {
                    route(owner, LinkKind::Send(index), target);
                }
                None if node.get() == owner => {
                    if !routed.is_some_and(|routed| routed.contains(&owner)) {
                        route(owner, LinkKind::Output, target);
                    }
                }
                _ => kept(path, "a wire from", line),
            }
        }
        for (send, path, line) in &links.outgoing {
            match (paths.node(path), send) {
                (Ok((node, None)), Some(index)) if place.contains_key(&node.get()) => {
                    route(target, LinkKind::Send(*index), node.get());
                }
                (Ok((node, None)), None) if place.contains_key(&node.get()) => {
                    route(target, LinkKind::Output, node.get());
                }
                (Ok((node, Some(port))), None) if port == "gain" && place.contains_key(&node.get()) => {
                    controlled.push((node.get(), target));
                }
                (Ok((node, None)), None) if node.get() == owner_of(node) && far.is_absent(path) => outside_output = Some(line.clone()),
                _ => kept(path, "a wire to", line),
            }
        }
        let mut vcas = Vec::new();
        for (path, line) in &links.controls {
            match paths.node(path) {
                Ok((node, None)) if place.contains_key(&node.get()) => vcas.push(node.get()),
                _ => kept(path, "a VCA from", line),
            }
        }
        let outside_output = outside_output.or_else(|| absent.and_then(|_| take_output(&links.outgoing, &mut unresolved)));
        records[*at]["unresolved"] = Json::Array(unresolved);
        if !wires.is_empty() || outside_output.is_some() {
            let kept = ends.parts.entry(target).or_default();
            (kept.wires, kept.outside_output) = (wires, outside_output);
        }
        let device_links = far.device_links(&*records[*at], links, absent.is_some().then_some(&mut ends), problems);
        put_links(records[*at], &vcas, &device_links.0, &device_links.1);
        of_devices.extend(routes_of_devices(records[*at], target, device_links));
    }
    for (member, vca) in controlled {
        if let Some(at) = place.get(&member) {
            put_links(records[*at], &[vca], &[], &[]);
        }
    }
    routes.extend(of_devices);
    let mut routed = Routed { ids: &ids, place: &place, routes, loops: PartLinks::new(), keeps_all: absent.is_some() };
    routed.open_loops(records, &links, missing.loops, &mut ends, problems);
    put_routes(records, &links, &routed, &mut ends, problems);
    ends
}

/// The paths of the parts `records` and `absent`, by the names that the files
/// of the project have: the part of a folder outside can have another name
/// there than at the last save. The links of the entries of parts from outside
/// get their paths too ([`Links::name_outgoing`]).
fn paths_as_saved(records: &[&mut Json], ids: &[Option<Id>], links: &mut [(usize, Links)], absent: &[(Id, String)]) -> PartPaths {
    let there = records.iter().zip(ids).filter_map(|(r, id)| {
        Some(((*id)?, r.get("name")?.as_str()?.to_owned(), r.get("parent").and_then(Json::as_u64)))
    });
    let left_out = absent.iter().filter(|(id, _)| !ids.contains(&Some(*id))).map(|(id, name)| (*id, name.clone(), None));
    let paths = PartPaths::from_parts(there.chain(left_out));
    let renamed: Vec<(Id, &str)> = links
        .iter()
        .filter_map(|(at, links)| {
            let name = links.outside.as_ref()?.name.as_deref()?;
            (records[*at].get("name")?.as_str()? != name).then_some((ids[*at]?, name))
        })
        .collect();
    let paths = if renamed.is_empty() { paths } else { paths.renamed(renamed) };
    for (at, links) in links.iter_mut() {
        if let Some(part) = ids[*at] {
            links.name_outgoing(part, &paths);
        }
    }
    paths
}

/// What the project does not have, for [`settle`].
#[derive(Clone, Copy, Default)]
pub(crate) struct Missing<'a> {
    /// The parts that the read left out, when it left out one.
    pub parts: Option<&'a [(Id, String)]>,
    /// The links that the last save left out because of a loop.
    pub loops: &'a [PartLink],
}


/// The side-chains of the devices of a part, by the place of the device,
/// and their further outputs, with the pair.
type DeviceLinks = (Vec<(usize, Id)>, Vec<(usize, u32, Id)>);

/// The routes that the devices of the part `target` make, whose record is
/// `record`: a side-chain starts at the part that the device listens to.
fn routes_of_devices(record: &Json, target: Id, (keys, outs): DeviceLinks) -> PartLinks {
    let key = |(device, part)| Some((PartLink { part, link: LinkKind::Key(device_id(record, device)?) }, target));
    let pair = |(device, pair, part)| Some((PartLink { part: target, link: LinkKind::Pair(device_id(record, device)?, pair) }, part));
    keys.into_iter().filter_map(key).chain(outs.into_iter().filter_map(pair)).collect()
}

/// The output of a part among the lines `unresolved` of its file, taken out
/// of them. The part that it names can be one that was left out with no
/// known name: a new output of the user then replaces the line.
fn take_output(outgoing: &[(Option<usize>, String, String)], unresolved: &mut Vec<Json>) -> Option<String> {
    let has_port = |path: &str| path.rsplit_once('#').is_some_and(|(_, local)| local.contains('.'));
    let (.., line) = outgoing.iter().find(|(send, path, _)| send.is_none() && !has_port(path))?;
    let at = unresolved.iter().position(|left| left.as_str() == Some(line))?;
    unresolved.remove(at);
    Some(line.clone())
}

/// How the paths of one file name the parts, for the ends that the project
/// cannot hold.
struct FarEnds<'a> {
    paths: &'a PartPaths,
    /// The place of each part of the project among the records.
    place: &'a HashMap<Id, usize>,
    /// The parts that the read left out.
    absent: &'a [(Id, String)],
    since: Option<&'a Since>,
}

impl FarEnds<'_> {
    fn owner(&self, path: &str) -> Option<Id> {
        self.paths.node(path).ok().map(|(node, _)| owner_of(node))
    }

    /// Whether `path` names a part that the read left out.
    fn is_absent(&self, path: &str) -> bool {
        self.owner(path).is_some_and(|owner| self.absent.iter().any(|(id, _)| *id == owner))
    }

    /// Whether `path` names a part that the user deleted since the file was
    /// written.
    fn is_gone(&self, path: &str) -> bool {
        let owner = self.owner(path).filter(|id| !self.place.contains_key(id)).filter(|_| !self.is_absent(path));
        owner.zip(self.since).is_some_and(|(id, since)| since.has(id))
    }

    /// The side-chains and the further outputs of the devices of `record`.
    /// An end in no part of the project goes to `ends`, or without it gives
    /// a line in `problems`.
    fn device_links(&self, record: &Json, links: &Links, mut ends: Option<&mut KeptEnds>, problems: &mut Vec<String>) -> DeviceLinks {
        let part_of = |path: &str| self.owner(path).filter(|id| self.place.contains_key(id));
        let far = |path: &str| FarPart { id: self.owner(path), path: path.to_owned() };
        let mut lost = |path: &str, what: &str| {
            let name = record.get("name").and_then(Json::as_str).unwrap_or_default();
            problems.push(format!("{name}: {what} @\"{path}\" names no part of the project: it is left out"));
        };
        let (mut keys, mut outs) = (Vec::new(), Vec::new());
        for (device, path) in links.keys.iter().filter(|(_, path)| !self.is_gone(path)) {
            match (part_of(path), ends.as_deref_mut().zip(device_id(record, *device))) {
                (Some(part), _) => keys.push((*device, part)),
                (None, Some((ends, id))) => {
                    ends.keys.insert(id, far(path));
                }
                (None, None) => lost(path, "a key from"),
            }
        }
        for (device, pair, path) in links.outs.iter().filter(|(.., path)| !self.is_gone(path)) {
            match (part_of(path), ends.as_deref_mut().zip(device_id(record, *device))) {
                (Some(part), _) => outs.push((*device, *pair, part)),
                (None, Some((ends, id))) => {
                    ends.outs.insert((id, *pair), far(path));
                }
                (None, None) => lost(path, "an output pair to"),
            }
        }
        (keys, outs)
    }
}

/// Take the group out of each record whose group the user deleted since the
/// file of the part was written ([`Links::since`]). The group of a part from
/// outside can go while its folder is away: with no part in `absent`, a group
/// that is not there is deleted.
fn forget_groups(records: &mut [&mut Json], links: &[(usize, Links)], place: &HashMap<Id, usize>, absent: Option<&[(Id, String)]>) {
    let is_absent = |group: &Id| absent.unwrap_or_default().iter().any(|(id, _)| id == group);
    for (at, links) in links {
        let group = records[*at].get("parent").and_then(Json::as_u64).filter(|group| !place.contains_key(group) && !is_absent(group));
        let is_known_deleted = |group: Id| links.since.as_ref().is_some_and(|since| since.has(group));
        if group.is_some_and(|group| is_known_deleted(group) || (links.outside.is_some() && absent.is_none())) {
            records[*at]["parent"] = Json::Null;
        }
    }
}

/// Take the group out of each record whose group is not in `place`, and
/// keep it in `ends`: the part stands at the top until its group is back.
fn keep_parents(records: &mut [&mut Json], place: &HashMap<Id, usize>, ends: &mut KeptEnds) {
    for record in records {
        let parent = record.get("parent").and_then(Json::as_u64).filter(|parent| !place.contains_key(parent));
        if let (Some(id), Some(parent)) = (record.get("id").and_then(Json::as_u64), parent) {
            ends.parts.entry(id).or_default().parent = Some(parent);
            record["parent"] = Json::Null;
        }
    }
}

/// What [`settle`] found of the routes of the parts.
struct Routed<'a> {
    ids: &'a [Option<Id>],
    place: &'a HashMap<Id, usize>,
    routes: PartLinks,
    /// The routes that make a loop with `routes`.
    loops: PartLinks,
    /// Each send that goes to no part is kept: the read left out a part.
    keeps_all: bool,
}

impl Routed<'_> {
    /// Move the outputs and the sends that make loops from `routes` to
    /// `loops`, and take each other link that makes a loop out of its record:
    /// `ends` keeps the group of a part, which then stands at the top, and the
    /// side-chain or the output pair of a device. A send that its part does
    /// not have is no route.
    fn open_loops(&mut self, records: &mut [&mut Json], links: &[(usize, Links)], left_out: &[PartLink], ends: &mut KeptEnds, problems: &mut Vec<String>) {
        let sends: HashSet<PartLink> = links
            .iter()
            .filter_map(|(at, links)| Some((self.ids[*at]?, links)))
            .flat_map(|(part, links)| links.sends.iter().map(move |(index, ..)| PartLink { part, link: LinkKind::Send(*index) }))
            .collect();
        let back = links.iter().filter(|(_, links)| links.since.is_some()).filter_map(|(at, _)| self.ids[*at]).collect();
        let with_links: HashSet<Id> = links.iter().filter_map(|(at, _)| self.ids[*at]).collect();
        self.routes.retain(|link, _| match link.link {
            LinkKind::Output => with_links.contains(&link.part),
            LinkKind::Send(_) => sends.contains(link),
            LinkKind::Group | LinkKind::Key(_) | LinkKind::Pair(..) => true,
        });
        let takes_children = |part: Id| !is_marked(records, self.place, part, "vca") && !is_marked(records, self.place, part, "folder");
        let carries = |link: &PartLink, to: Id| link.part != to && !is_marked(records, self.place, link.part, "vca") && takes_children(to);
        let (mut carrying, silent): (PartLinks, PartLinks) = std::mem::take(&mut self.routes).into_iter().partition(|(link, to)| carries(link, *to));
        let group = |r: &&mut Json| Some((PartLink { part: r.get("id")?.as_u64()?, link: LinkKind::Group }, r.get("parent")?.as_u64()?));
        carrying.extend(records.iter().filter_map(group));
        let parts: Vec<Id> = self.ids.iter().flatten().copied().collect();
        let out = Loops { parts: &parts, takes_children, left_out, back: &back }.open(&mut carrying);
        carrying.retain(|link, _| link.link != LinkKind::Group);
        self.routes = carrying;
        self.routes.extend(silent);
        if out.is_empty() {
            return;
        }
        let name = |r: &&mut Json| Some((r.get("id")?.as_u64()?, r.get("name")?.as_str()?.to_owned()));
        let names: HashMap<Id, String> = records.iter().filter_map(name).collect();
        let name_of = |id: Id| names.get(&id).cloned().unwrap_or_default();
        let far = |id: Id| FarPart { id: Some(id), path: name_of(id) };
        for LeftOutLink { link, to, .. } in &out {
            match link.link {
                LinkKind::Send(_) | LinkKind::Output => {
                    self.loops.insert(*link, *to);
                }
                LinkKind::Group => {
                    ends.parts.entry(link.part).or_default().parent = Some(*to);
                    if let Some(at) = self.place.get(&link.part) {
                        records[*at]["parent"] = Json::Null;
                    }
                }
                LinkKind::Key(device) => {
                    ends.keys.insert(device, far(link.part));
                    self.take_of_device(records, *to, device, |record| record.remove("sidechain"));
                }
                LinkKind::Pair(device, pair) => {
                    ends.outs.insert((device, pair), far(*to));
                    self.take_of_device(records, link.part, device, |record| record.get_mut("outputs")?.as_object_mut()?.remove(&pair.to_string()));
                }
            }
        }
        problems.extend(out.iter().map(|out| out.problem(name_of)));
        ends.loops = out;
    }

    /// Take a field out of the record of the device `device` of `part`.
    fn take_of_device(&self, records: &mut [&mut Json], part: Id, device: Id, take: impl FnOnce(&mut serde_json::Map<String, Json>) -> Option<Json>) {
        let devices = self.place.get(&part).and_then(|at| records[*at].get_mut("devices")).and_then(Json::as_array_mut);
        let record = devices.into_iter().flatten().find(|record| record["id"] == json!(device));
        record.and_then(Json::as_object_mut).and_then(take);
    }
}

/// The id of the device at the place `device` of the part record `record`.
fn device_id(record: &Json, device: usize) -> Option<Id> {
    record.pointer(&format!("/devices/{device}/id")).and_then(Json::as_u64)
}

/// Give each record read from a `devices.chain` its sends and its output.
/// The sends of the record have no gaps, so the wire of a lane into a send
/// follows it to its place. A send that goes to no part goes to `ends`
/// with the wires of the lanes into it, or is left out with them.
fn put_routes(records: &mut [&mut Json], links: &[(usize, Links)], routed: &Routed<'_>, ends: &mut KeptEnds, problems: &mut Vec<String>) {
    let Routed { ids, place, routes, loops, keeps_all } = routed;
    for (at, links) in links {
        let Some(id) = ids[*at] else { continue };
        let name = records[*at].get("name").and_then(Json::as_str).unwrap_or_default().to_owned();
        let mut own = links.sends.clone();
        own.sort_by_key(|(index, ..)| *index);
        let mut list = Vec::new();
        let mut places = HashMap::new();
        let mut gone = Vec::new();
        for (index, level, pre) in own {
            let link = PartLink { part: id, link: LinkKind::Send(index) };
            match routes.get(&link) {
                Some(target) => {
                    let mut send = json!({ "target": target, "level": level });
                    if pre {
                        send["pre"] = json!(true);
                    }
                    places.insert(index, list.len());
                    list.push(send);
                }
                None if *keeps_all || loops.contains_key(&link) => gone.push(KeptSend { index, level, pre, to: loops.get(&link).copied() }),
                None if links.since.is_none() && links.outside.is_none() => problems.push(format!("{name}: the send #s{} goes to no part: it is left out", index + 1)),
                None => {}
            }
        }
        let lane_wires = move_lane_wires(records[*at], &places);
        let default = default_output(records, place, id);
        let link = PartLink { part: id, link: LinkKind::Output };
        let output = routes.get(&link).copied();
        let kept = ends.parts.entry(id).or_default();
        kept.lane_wires = lane_wires.into_iter().filter(|wire| gone.iter().any(|send| wire.is_into(send))).collect();
        kept.sends = gone;
        kept.output = output.filter(|to| kept.parent.is_some() && Some(*to) == default.or(root_id(records)));
        kept.loop_output = loops.get(&link).copied();
        let output = output.or(default);
        let record = &mut *records[*at];
        record["sends"] = Json::Array(list);
        record["output"] = output.map_or(Json::Null, |to| json!(to));
    }
    ends.parts.retain(|_, links| !links.is_empty());
}

/// The id of the root part of the song: the last record is its master.
fn root_id(records: &[&mut Json]) -> Option<Id> {
    records.last().and_then(|master| master.get("id")).and_then(Json::as_u64)
}

/// The index of the send and the parameter that `wire`, the wire of a lane
/// in a part record, goes to.
fn send_of_lane(wire: &Json) -> Option<(usize, &str)> {
    let (word, key) = wire.get("to")?.as_str()?.split_once('.')?;
    Some((send_index(word)?, key))
}

/// Whether `wire`, the wire of a lane in a part record, goes into a send.
pub(crate) fn is_into_send(wire: &Json) -> bool {
    send_of_lane(wire).is_some()
}

/// Give the wire of each lane of `record` into a send the place that the
/// send has in `places`, by its index in the file. Gives the wires into the
/// other sends, which are not in the record any more.
fn move_lane_wires(record: &mut Json, places: &HashMap<usize, usize>) -> Vec<KeptLaneWire> {
    let Some(Json::Array(wires)) = record.get_mut(LANE_WIRES) else { return Vec::new() };
    let mut gone = Vec::new();
    let mut place = 0;
    wires.retain_mut(|wire| {
        let at = place;
        place += 1;
        let Some((index, key)) = send_of_lane(wire) else { return true };
        match places.get(&index) {
            Some(now) => {
                wire["to"] = json!(format!("{}.{key}", made_word(Made::Send(*now))));
                true
            }
            None => {
                let to = format!("{}.{key}", made_word(Made::Send(index)));
                gone.extend(wire.get("lane").and_then(Json::as_u64).map(|lane| KeptLaneWire { place: at, lane, to }));
                false
            }
        }
    });
    gone
}

/// Give the part record `record` the VCAs `vcas` over its head, and its
/// devices the parts of their side-chains `keys` and of their further
/// output pairs `outs`, each by the place of the device.
fn put_links(record: &mut Json, vcas: &[Id], keys: &[(usize, Id)], outs: &[(usize, u32, Id)]) {
    if !vcas.is_empty() {
        let meta = record.as_object_mut().map(|r| r.entry("meta").or_insert_with(|| json!({})));
        if let Some(Json::Object(meta)) = meta
            && let Json::Array(list) = meta.entry("vcas").or_insert_with(|| json!([]))
        {
            for vca in vcas {
                if !list.contains(&json!(vca)) {
                    list.push(json!(vca));
                }
            }
        }
    }
    if let Some(Json::Array(devices)) = record.get_mut("devices") {
        for (device, part) in keys {
            if let Some(device) = devices.get_mut(*device) {
                device["sidechain"] = json!(part);
            }
        }
        for (device, pair, part) in outs {
            if let Some(device) = devices.get_mut(*device) {
                device["outputs"][pair.to_string()] = json!(part);
            }
        }
    }
}

/// The part that the head of part `id` feeds with no wire, as the records
/// give it ([`default_feed`]): a VCA and a folder take no child, so the
/// feed goes past them. `None` for the root part of its place.
fn default_output(records: &[&mut Json], place: &HashMap<Id, usize>, id: Id) -> Option<Id> {
    let record = |part: Id| place.get(&part).map(|at| &*records[*at]);
    let parent_of = |part: Id| record(part).and_then(|r| r.get("parent")).and_then(Json::as_u64);
    let root = Id::MAX;
    let takes_children = |part: Id| !is_marked(records, place, part, "vca") && !is_marked(records, place, part, "folder");
    Some(default_feed(id, records.len(), parent_of, takes_children, root)).filter(|to| *to != root)
}

/// Whether the record of the part `part` has the role `role`.
fn is_marked(records: &[&mut Json], place: &HashMap<Id, usize>, part: Id, role: &str) -> bool {
    place.get(&part).and_then(|at| records[*at].pointer(&format!("/meta/{role}"))).and_then(Json::as_bool) == Some(true)
}

/// Whether a switch of a chain file is on: the word `on`, as
/// `chain_text::values::switch` writes it.
fn is_on(word: &str) -> bool {
    word == "on"
}
