//! The part graph of a part as a text of the chain language, version 2:
//! the file of the part (its head with the inserts, its sends, its MIDI
//! output and the wires that end in it), then the wires that leave it and
//! its default output. paw keeps each wire in the part of its `to` end, so
//! an apply of the text can change the routes of other parts.
//!
//! The inserts are in the units of paw's schema, as the text of a chain
//! (version 1) gives them. The text leaves out what only the file keeps:
//! the state of each device and its files.

use anyhow::{Context as _, Result};
use chain_syntax::{
    Arrow, Body, Content, Context, Dimension, Document, End, Field, GraphNode, Header, Item, Lane, Node as TextNode, Number, Outside,
    OutsideEnd, Reference, Role as TextRole, Schema, Severity, Value, VERSION, VERSION_1, Wire as TextWire,
};
use serde::Serialize;

use super::print::{self, field};
use super::values::switch;
use super::producers::{self as producer_text, Producers};
use super::lane_strips::{self as strip_text, LaneStrips};
use super::lane_wires::{self, Asked as LaneAsked};
use super::racks;
use super::{ChainDiagnostic, ChainSeverity, apply, diagnostics};
use crate::model::chain::SplitKinds;
use crate::model::chain::edit::KeyFrom;
use crate::model::graph::{
    Channels, End as ModelEnd, LaneStripRecord, Made, Node, PartPaths, Port, PortRef, ProducerRecord, Role, SendNode, Wire, made_of,
    made_word, owner_of,
};
use crate::model::ids::{DeviceId, NodeId, PartId};
use crate::model::owner::OwnerRef;
use crate::model::{AutoMode, Id, MidiOutput, OutForm, Part, Project, Send};
use crate::session::{DeviceFields, HeadFields, LineError, Lined, Routing, Session};

/// The `rev` of a part graph: the first digits of the hash of its text
/// with no `rev`. The text holds what a user can edit: the file of the
/// part, its wires, its default output and the lines that name no part.
/// It holds no meter, no view and no state of a device, so only an edit
/// of the part graph changes it, and it is the same after a reopen.
fn graph_rev(document: &Document, unresolved: &str) -> String {
    let hash = blake3::hash((chain_syntax::print(document) + unresolved).as_bytes()).to_hex();
    hash[..8].to_owned()
}

/// What `paw.api.part_graph_apply` did.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct GraphApplied {
    /// True when the project changed.
    pub applied: bool,
    /// True when the text names a `rev` that is not the part graph now:
    /// someone changed the part after the text was printed. Nothing
    /// changed. `force` applies it anyway.
    pub stale: bool,
    /// True when paw refused the text: it has an error, or a route that
    /// paw cannot make. Nothing changed.
    pub refused: bool,
    /// Each change, in words: `send To Reverb -9 dB to -6 dB`.
    pub changes: Vec<String>,
    /// The diagnostics of the text, with the errors of its routes. An
    /// error stops the apply.
    pub diagnostics: Vec<ChainDiagnostic>,
    /// What the apply did, or why it changed nothing, in one line:
    /// `Bass: output Master to Drums`, `Bass: no change`.
    pub message: String,
}

/// How `paw.api.part_graph_apply` applies a text.
#[derive(Clone, Copy, Debug, Default, serde::Deserialize, schemars::JsonSchema)]
pub(crate) struct GraphApplyOptions {
    /// Say what would change, and change nothing.
    #[serde(default)]
    pub dry_run: bool,
    /// Apply even when the `rev` of the text is not the part graph now.
    #[serde(default)]
    pub force: bool,
}

/// The local id of node `id` in the text of its part: `s1`, `midi`, or
/// its number.
fn local(id: NodeId) -> String {
    made_of(id).map_or_else(|| id.get().to_string(), made_word)
}

fn port_word(port: Port) -> String {
    match port {
        Port::Notes => "notes".into(),
        Port::Pre => "pre".into(),
        Port::Midi => "midi".into(),
        Port::Key => "key".into(),
        Port::Pair(pair) => format!("out{pair}"),
        Port::State => "state".into(),
    }
}

fn decibels(value: f64) -> Value {
    Value::Number(Number::with(value, Dimension::Gain))
}

fn text_role(role: Role) -> TextRole {
    match role {
        Role::Strip => TextRole::Strip,
        Role::Bus => TextRole::Bus,
        Role::Master => TextRole::Master,
        Role::Vca => TextRole::Vca,
    }
}

fn mode_word(mode: AutoMode) -> String {
    serde_json::to_value(mode).ok().and_then(|json| json.as_str().map(str::to_owned)).unwrap_or_default()
}

/// The stream that each clip lane of `part` keeps: the name of the lane
/// and its stream. A lane whose kind gives no stream is left out.
fn lane_streams(session: &Session, part: &Part) -> Vec<(String, String)> {
    part.clip_lanes()
        .filter_map(|lane| {
            let stream = session.doc.kinds.gives(&lane.kind).map(str::to_owned).or_else(|| {
                let kind = lane.kind.as_str();
                matches!(kind, "midi" | "audio").then(|| kind.to_owned())
            })?;
            Some((lane.name.clone(), stream))
        })
        .collect()
}

/// The text of the part graph of one part.
struct Printer<'a> {
    project: &'a Project,
    part: &'a Part,
    paths: PartPaths,
    schema: &'a Schema,
    kinds: &'a SplitKinds,
    lanes: Vec<(String, String)>,
}

impl Printer<'_> {
    fn document(&self) -> Document {
        let mut graph = Vec::new();
        if let Some(head) = self.part.head() {
            graph.push(Item::Node(self.head(head)));
        }
        graph.extend(self.part.lane_strips().filter_map(strip_text::node_line).map(Item::Node));
        graph.extend(self.part.send_nodes().map(|(id, send)| Item::Node(send_node(id, send))));
        graph.extend(self.part.midi_output().map(|out| Item::Node(midi_node(out))));
        let producers: Vec<_> = self.part.graph.producers().collect();
        graph.extend(producers.iter().filter_map(|(id, producer)| producer_text::node_line(*id, producer)).map(Item::Node));
        if let Some(head) = self.part.graph.head {
            graph.extend(self.lane_wires(head));
            graph.extend(strip_text::wire_lines(self.part).into_iter().map(Item::Wire));
            graph.extend(strip_text::output_lines(self.part, &local(head)).into_iter().map(Item::Wire));
        }
        graph.extend(lane_wires::lines(self.part).into_iter().map(Item::Wire));
        for (id, producer) in &producers {
            graph.extend(producer_text::wire_lines(self.part, *id, producer).into_iter().map(Item::Wire));
        }
        let own = self.part.graph.wires.iter().filter(|wire| self.knows(wire));
        let mut own: Vec<&Wire> = own.collect();
        own.sort_by_key(|wire| (!self.is_own(wire.from.end.node()), owner_of(wire.from.end.node())));
        graph.extend(own.into_iter().map(|wire| Item::Wire(self.wire(wire))));
        let leaving = self.leaving();
        let has_output = leaving.iter().any(|wire| Some(wire.from.end.node()) == self.part.graph.head && wire.from.port.is_none() && matches!(wire.to, PortRef { end: ModelEnd::Node(_), port: None }));
        graph.extend(leaving.iter().map(|wire| Item::Wire(self.wire(wire))));
        if !has_output && let Some(default) = self.default_output() {
            graph.push(Item::Wire(default));
        }
        let header = Header { version: VERSION, name: Some(self.part.name.clone()), ..Header::default() };
        Document { header, graph, ..Document::default() }
    }

    /// The text of the part graph with its `rev` in the header.
    fn text(&self) -> String {
        let mut document = self.document();
        let unresolved = self.unresolved_text();
        let rev = graph_rev(&document, &unresolved);
        document.header.fields.push(field("rev", Value::Text(rev)));
        chain_syntax::print(&document) + &unresolved
    }

    fn rev(&self) -> String {
        graph_rev(&self.document(), &self.unresolved_text())
    }

    fn unresolved_text(&self) -> String {
        self.part.graph.unresolved.iter().map(|line| format!("{line}\n")).collect()
    }

    fn head(&self, node: &Node) -> GraphNode {
        let part = self.part;
        let role = Role::of(&node.body).unwrap_or(Role::Strip);
        let mut fields = Vec::new();
        if part.volume() != 0.0 {
            fields.push(field("gain", decibels(part.volume())));
        }
        if role != Role::Vca && part.pan() != 0.0 {
            fields.push(field("pan", Value::Number(Number::plain(part.pan()))));
        }
        fields.extend(part.is_muted().then(|| field("mute", switch(true))));
        fields.extend(part.solo().then(|| field("solo", switch(true))));
        if role != Role::Vca && part.automation() != AutoMode::default() {
            fields.push(field("automation", Value::Text(mode_word(part.automation()))));
        }
        if !part.channels().is_stereo() {
            fields.push(field("channels", Value::Number(Number::plain(f64::from(part.channels().get())))));
        }
        let mut inserts = match role {
            Role::Vca => Body::default(),
            _ => print::document(&part.name, part.chain().map(|chain| &chain.root), part.devices(), self.schema, self.kinds).root,
        };
        each_node(&mut inserts, &mut |node| self.device_fields(node));
        if let Some(chain) = part.chain() {
            racks::print(&mut inserts, chain, &self.project.racks, self.schema, self.kinds);
        }
        GraphNode { role: text_role(role), kind: None, id: Some(local(node.id)), name: None, fields, inserts, trivia: Default::default() }
    }

    /// Add to the line of a device the fields that the file of the part
    /// keeps besides its parameters: `bypass`, `offline`, `key` and
    /// `key_pre`.
    fn device_fields(&self, node: &mut TextNode) {
        let id = node.id.as_deref().and_then(|id| id.parse::<u64>().ok());
        let Some(device) = id.and_then(|id| self.part.devices().iter().find(|device| device.id == id)) else { return };
        node.fields.extend(device.bypass.then(|| field("bypass", switch(true))));
        node.fields.extend(device.offline.then(|| field("offline", switch(true))));
        if let Some(source) = device.sidechain {
            node.fields.push(field("key", Value::Reference(Reference::Outside(self.paths.path(NodeId::new(source))))));
        }
        let tap = self.part.chain().and_then(|chain| chain.tap_of(DeviceId::new(device.id)));
        if let Some(tap) = tap {
            let reference = tap.from.map_or(Reference::Input, |from| Reference::Node(from.get().to_string()));
            node.fields.push(field("key", Value::Reference(reference)));
        }
        node.fields.extend(device.sidechain_pre.then(|| field("key_pre", switch(true))));
        for (pair, part) in &device.outputs {
            node.fields.push(field(&format!("out{pair}"), Value::Reference(Reference::Outside(self.paths.path(NodeId::new(*part))))));
        }
    }

    /// The lanes that play into the head: each lane whose stream the head
    /// takes, and that has no strip of its own.
    fn wired_lanes(&self) -> Vec<String> {
        let role = self.part.role().map(text_role);
        let kind = role.and_then(|role| self.schema.graph_kind(role, None));
        let takes = |stream: &str| kind.is_some_and(|kind| self.schema.ports(kind).iter().any(|port| !port.out && port.main && port.stream == stream));
        let own_strip = |name: &str| self.part.clip_lanes().any(|lane| lane.name == name && self.part.lane_strip(lane.id).is_some());
        self.lanes.iter().filter(|(name, stream)| takes(stream) && !own_strip(name)).map(|(name, _)| name.clone()).collect()
    }

    /// A wire from each lane into the head, when the head takes the stream
    /// of the lane: each lane plays into the head.
    fn lane_wires(&self, head: NodeId) -> Vec<Item> {
        self.wired_lanes()
            .into_iter()
            .map(|name| {
                Item::Wire(TextWire {
                    from: End::Lane(name),
                    arrow: Arrow::Live,
                    to: End::Node { id: local(head), port: None },
                    trivia: Default::default(),
                })
            })
            .collect()
    }

    /// The wires that leave the part, which the parts of their `to` ends
    /// keep.
    fn leaving(&self) -> Vec<&Wire> {
        let id = self.part.id();
        self.project
            .all_parts()
            .filter(|other| other.id() != id)
            .flat_map(|other| other.graph.wires.iter())
            .filter(|wire| self.is_own(wire.from.end.node()) && self.knows(wire))
            .collect()
    }

    /// The wire of the default output, which no part keeps: none for the
    /// root part of a place and for a VCA.
    fn default_output(&self) -> Option<TextWire> {
        let id = self.part.id();
        let head = self.part.graph.head?;
        if self.project.is_root(id) || self.part.role() == Some(Role::Vca) {
            return None;
        }
        let to = self.project.default_output(id);
        Some(TextWire {
            from: End::Node { id: local(head), port: None },
            arrow: Arrow::Live,
            to: End::Outside(self.paths.path(NodeId::new(to))),
            trivia: Default::default(),
        })
    }

    fn is_own(&self, node: NodeId) -> bool {
        self.part.graph.nodes.contains_key(&node)
    }

    /// Each end of `wire` is a node of this part or of a part of the
    /// place.
    fn knows(&self, wire: &Wire) -> bool {
        [wire.from.end.node(), wire.to.end.node()].into_iter().all(|node| self.is_own(node) || self.paths.knows(node))
    }

    fn wire(&self, wire: &Wire) -> TextWire {
        TextWire { from: self.end(&wire.from), arrow: Arrow::Live, to: self.end(&wire.to), trivia: Default::default() }
    }

    fn end(&self, end: &PortRef) -> End {
        let (node, port) = match &end.end {
            ModelEnd::Node(id) => (*id, end.port.map(port_word)),
            ModelEnd::Param(id, key) => (*id, Some(key.to_string())),
        };
        if self.is_own(node) {
            return End::Node { id: local(node), port };
        }
        End::Outside(match port {
            Some(port) => format!("{}.{port}", self.paths.path_with_id(node)),
            None => self.paths.path(node),
        })
    }

    /// What the text can name outside the part: the head and the sends of
    /// each other part of the place, and for a VCA the gain of each head.
    fn context(&self) -> Context {
        let mut context = Context::new();
        let curves = self.part.curve_lanes().map(|lane| (lane.name.clone(), lane.base.word().to_owned()));
        context.lanes = self
            .lanes
            .iter()
            .cloned()
            .chain(curves)
            .map(|(name, stream)| Lane { name, stream, props: Default::default() })
            .collect();
        let vca = self.part.role() == Some(Role::Vca);
        for other in self.project.all_parts().filter(|other| other.id() != self.part.id() && self.paths.name(other.id()).is_some()) {
            let silent = other.is_muted();
            let node = |path: String, role: &str| Outside { path, end: OutsideEnd::Node { node: role.into(), kind: None }, silent };
            if let Some(head) = other.graph.head
                && let Some(role) = other.role()
            {
                context.outside.push(node(self.paths.path(head), text_role(role).as_str()));
                if vca && role != Role::Vca {
                    let end = OutsideEnd::Lane { stream: "curve".into(), props: Default::default() };
                    context.outside.push(Outside { path: format!("{}.gain", self.paths.path_with_id(head)), end, silent });
                }
            }
            for (send, _) in other.send_nodes() {
                context.outside.push(node(self.paths.path_with_id(send), "send"));
            }
        }
        context
    }
}

fn send_node(id: NodeId, send: &SendNode) -> GraphNode {
    let mut fields = Vec::new();
    if send.level_db != 0.0 {
        fields.push(field("level", decibels(send.level_db)));
    }
    fields.extend(send.pre.then(|| field("pre", switch(true))));
    GraphNode { role: TextRole::Send, kind: None, id: Some(local(id)), name: None, fields, inserts: Body::default(), trivia: Default::default() }
}

fn midi_node(out: &MidiOutput) -> GraphNode {
    let mut fields = vec![field("port", Value::Text(out.port.clone()))];
    fields.extend(out.channel.map(|channel| field("channel", Value::Number(Number::plain(f64::from(channel))))));
    if out.form != OutForm::default()
        && let Ok(serde_json::Value::String(form)) = serde_json::to_value(out.form)
    {
        fields.push(field("form", Value::Text(form)));
    }
    fields.extend(out.members.map(|members| field("members", Value::Number(Number::plain(f64::from(members))))));
    GraphNode {
        role: TextRole::Io,
        kind: Some("midi-out".into()),
        id: Some(made_word(Made::MidiOut)),
        name: None,
        fields,
        inserts: Body::default(),
        trivia: Default::default(),
    }
}

/// The routes and the inserts that a text gives, or the errors of its
/// lines.
struct Reader<'a> {
    project: &'a Project,
    part: &'a Part,
    paths: &'a PartPaths,
    errors: Vec<LineError>,
    /// The lanes that play into the head, and whether the text has the
    /// wire of each.
    lanes: Vec<(String, bool)>,
    /// The sends whose wire from the head the text has.
    fed: Vec<usize>,
    /// Whether the text has the wire from the head into the MIDI output.
    midi_fed: bool,
    producers: Producers,
    strips: LaneStrips,
}

/// What a text gives: the routes of the part, the inserts of its head and
/// its producers.
struct Asked {
    routing: Routing,
    inserts: Option<Body>,
    producers: Vec<ProducerRecord>,
    strips: Vec<LaneStripRecord>,
}

impl Reader<'_> {
    fn error(&mut self, line: u32, message: impl Into<String>) {
        self.errors.push(LineError { line, message: message.into() });
    }

    fn read(&mut self, document: &Document) -> Asked {
        let part = self.part;
        let head_id = part.graph.head.map(local).unwrap_or_default();
        let fields = HeadFields {
            gain: part.volume(),
            pan: part.pan(),
            mute: part.is_muted(),
            solo: part.solo(),
            automation: part.automation(),
            channels: part.channels(),
        };
        let mut routing = Routing {
            head: Lined { value: fields, line: 0 },
            sends: Vec::new(),
            midi_output: Lined { value: None, line: 0 },
            output: Lined { value: None, line: 0 },
            feeds: Vec::new(),
            send_feeds: Vec::new(),
            vcas: Vec::new(),
            members: Vec::new(),
        };
        let mut inserts = None;
        let mut sends: Vec<(usize, Send, u32)> = Vec::new();
        let mut head_seen = false;
        for node in document.graph_nodes() {
            let line = node.trivia.span.line;
            let id = node.id.as_deref().unwrap_or_default();
            match self.strips.node(node) {
                Ok(true) => continue,
                Ok(false) => {}
                Err((line, message)) => {
                    self.error(line, message);
                    continue;
                }
            }
            match node.role {
                TextRole::Strip | TextRole::Bus | TextRole::Master | TextRole::Vca if id == head_id && !head_seen => {
                    head_seen = true;
                    let role = part.role().map(text_role);
                    if role != Some(node.role) {
                        let now = role.map_or("no head", TextRole::as_str);
                        self.error(line, format!("the head of {} is a {now}: its text does not change its role", part.name));
                    }
                    routing.head = Lined { value: self.head_fields(node), line };
                    if node.role != TextRole::Vca {
                        inserts = Some(node.inserts.clone());
                    }
                }
                TextRole::Send => match crate::model::graph::local_word(id) {
                    Some(crate::model::graph::Local::Made(Made::Send(index))) => {
                        let (level, pre) = send_fields(&node.fields);
                        sends.push((index, Send { target: 0, level, pre }, line));
                    }
                    _ => self.error(line, format!("a send of a part graph is `#s1`, `#s2`, ..., not `#{id}`")),
                },
                TextRole::Io if node.kind.as_deref() == Some("midi-out") && id == "midi" => {
                    routing.midi_output = Lined { value: Some(midi_fields(&node.fields)), line };
                }
                TextRole::Producer => {
                    if let Err((line, message)) = self.producers.node(node) {
                        self.error(line, message);
                    }
                }
                _ => self.error(
                    line,
                    format!("a part graph holds the head `#{head_id}`, its sends `#s1`..., its MIDI output `#midi`, its producers `#p1`... and its lane strips `#l1`..., not `#{id}`"),
                ),
            }
        }
        if !head_seen {
            self.error(1, format!("the text has no line for the head `#{head_id}` of {}", part.name));
        }
        sends.sort_by_key(|(index, ..)| *index);
        let strips = self.read_wires(document, &head_id, &mut routing, &mut sends);
        for (index, _, line) in &sends {
            if !self.fed.contains(index) {
                let (n, line) = (index + 1, *line);
                self.error(line, format!("the send `#s{n}` takes the sound of the head: keep the wire `#{head_id} -> #s{n}`, or delete the line of the send to remove it"));
            }
        }
        if routing.midi_output.value.is_some() && !self.midi_fed {
            let line = routing.midi_output.line;
            self.error(line, format!("the MIDI output takes the notes of the head: keep the wire `#{head_id}.midi -> #midi`, or delete the line `io midi-out #midi`"));
        }
        for (index, send, line) in sends {
            if send.target == 0 {
                self.error(line, format!("the send `#s{}` plays into no part: add a wire `#s{} -> @\"Part\"`", index + 1, index + 1));
            }
            routing.sends.push(Lined { value: send, line });
        }
        Asked { routing, inserts, producers: std::mem::take(&mut self.producers).finish(), strips }
    }

    /// Read the wires of `document`, and give the lane strips that the
    /// text asks for. A lane that plays into the head and has no wire in
    /// the text is an error.
    fn read_wires(&mut self, document: &Document, head_id: &str, routing: &mut Routing, sends: &mut [(usize, Send, u32)]) -> Vec<LaneStripRecord> {
        for wire in document.wires() {
            let read = self.producers.wire(wire).and_then(|done| if done { Ok(true) } else { self.strips.wire(wire, Some(head_id)) });
            match read {
                Ok(true) => {
                    if let End::Lane(name) = &wire.from {
                        for (lane, seen) in &mut self.lanes {
                            *seen |= lane == name;
                        }
                    }
                }
                Ok(false) => self.wire(wire, head_id, routing, sends),
                Err((line, message)) => self.error(line, message),
            }
        }
        let strips = match std::mem::take(&mut self.strips).finish() {
            Ok(strips) => strips,
            Err((line, message)) => {
                self.error(line, message);
                Vec::new()
            }
        };
        let head_line = routing.head.line.max(1);
        let silent: Vec<String> = self.lanes.iter().filter(|(_, seen)| !seen).map(|(lane, _)| lane.clone()).collect();
        for lane in silent {
            self.error(
                head_line,
                format!(
                    "the lane \"{lane}\" plays into the head, and its text cannot make it silent yet: keep the wire `\"{lane}\" -> #{head_id}`, and mute the lane or move its clips to another part in the arrange view"
                ),
            );
        }
        strips
    }

    fn head_fields(&mut self, node: &GraphNode) -> HeadFields {
        let mut fields =
            HeadFields { gain: 0.0, pan: 0.0, mute: false, solo: false, automation: AutoMode::default(), channels: Channels::default() };
        for field in &node.fields {
            match (field.key.as_str(), &field.value) {
                ("gain", Value::Number(number)) => fields.gain = number.value,
                ("pan", Value::Number(number)) => fields.pan = number.value,
                ("mute", Value::Text(word)) => fields.mute = word == "on",
                ("solo", Value::Text(word)) => fields.solo = word == "on",
                ("automation", Value::Text(word)) => match serde_json::from_value(serde_json::Value::String(word.clone())) {
                    Ok(mode) => fields.automation = mode,
                    Err(_) => self.error(field.span.0.line, format!("no automation mode `{word}`")),
                },
                ("channels", Value::Number(number)) => match Channels::of_number(number.value) {
                    Ok(channels) => fields.channels = channels,
                    Err(error) => self.error(field.span.0.line, error.to_string()),
                },
                _ => {}
            }
        }
        fields
    }

    /// The node of the part at the path `path`.
    fn outside(&mut self, path: &str, line: u32) -> Option<(NodeId, Option<String>)> {
        match self.paths.node(path) {
            Ok(found) => Some(found),
            Err(error) => {
                self.error(line, error.to_string());
                None
            }
        }
    }

    /// The part whose head node `node` is, if it is a head.
    fn head_of(&self, node: NodeId) -> Option<Id> {
        let owner = owner_of(node);
        (node.get() == owner && self.project.part(owner).is_some_and(|t| t.graph.head == Some(node))).then_some(owner)
    }

    fn wire(&mut self, wire: &TextWire, head: &str, routing: &mut Routing, sends: &mut [(usize, Send, u32)]) {
        let line = wire.trivia.span.line;
        let is_head = |id: &str| id == head;
        let send_at = |id: &str| match crate::model::graph::local_word(id) {
            Some(crate::model::graph::Local::Made(Made::Send(index))) => Some(index),
            _ => None,
        };
        match lane_wires::asked(self.part, wire) {
            LaneAsked::NotALane => {}
            LaneAsked::Kept => return,
            LaneAsked::Moved(kept) => {
                return self.error(line, format!("the text cannot move the wire of a lane yet: keep the line `{kept}`, or delete the line to keep the wire as it is"));
            }
        }
        match (&wire.from, &wire.to) {
            (End::Lane(name), End::Node { id, .. }) if is_head(id) => {
                for (lane, seen) in &mut self.lanes {
                    *seen |= lane == name;
                }
            }
            (End::Node { id, port: None }, End::Node { id: to, port: None }) if is_head(id) && send_at(to).is_some() => {
                self.fed.extend(send_at(to));
            }
            (End::Node { id, port: Some(port) }, End::Node { id: to, port: _ }) if is_head(id) && port == "midi" && to == "midi" => {
                self.midi_fed = true;
            }
            (End::Node { id, port: None }, End::Outside(path)) if send_at(id).is_some() => {
                let Some((node, None)) = self.outside(path, line) else { return };
                let Some(target) = self.head_of(node) else {
                    return self.error(line, format!("@\"{path}\" is not the head of a part: a send plays into a head"));
                };
                let index = send_at(id).unwrap_or_default();
                match sends.iter_mut().find(|(at, ..)| *at == index) {
                    Some((_, send, _)) if send.target == 0 => send.target = target,
                    Some(_) => self.error(line, format!("the send `#{id}` plays into one part: it has a wire already")),
                    None => self.error(line, format!("no node line has the id `#{id}`")),
                }
            }
            (End::Node { id, port: None }, End::Outside(path)) if is_head(id) => {
                let Some((node, port)) = self.outside(path, line) else { return };
                let Some(target) = self.head_of(node) else {
                    return self.error(line, format!("@\"{path}\" is not the head of a part"));
                };
                match port.as_deref() {
                    None if routing.output.line != 0 => {
                        let first = routing.output.line;
                        self.error(line, format!("the head plays into one part: line {first} gives its output"));
                    }
                    None => routing.output = Lined { value: Some(target), line },
                    Some("gain") => routing.members.push(Lined { value: target, line }),
                    Some(port) => self.error(line, format!("a wire from the head into `{port}` of another part is not kept yet")),
                }
            }
            (End::Outside(path), End::Node { id, port }) if is_head(id) => {
                let Some((node, None)) = self.outside(path, line) else {
                    return self.error(line, format!("a wire from @\"{path}\" into the head is not kept yet"));
                };
                match (port.as_deref(), made_of(node), self.head_of(node)) {
                    (None, Some(Made::Send(index)), _) => routing.send_feeds.push(Lined { value: (owner_of(node), index), line }),
                    (None, None, Some(from)) => routing.feeds.push(Lined { value: from, line }),
                    (Some("gain"), None, Some(vca)) => routing.vcas.push(Lined { value: vca, line }),
                    _ => self.error(line, format!("a wire from @\"{path}\" into the head is not kept yet")),
                }
            }
            _ => self.error(line, "paw keeps no such wire in a part graph yet"),
        }
    }
}

/// Call `f` on each node of `body`, and on the nodes inside each split.
fn each_node(body: &mut Body, f: &mut dyn FnMut(&mut TextNode)) {
    let nodes: Vec<&mut TextNode> = match &mut body.content {
        Content::Nodes(nodes) => nodes.iter_mut().collect(),
        Content::Branches(branches) => branches.iter_mut().flat_map(|branch| branch.nodes.iter_mut()).collect(),
    };
    for node in nodes {
        f(node);
        each_node(&mut node.body, f);
    }
}

/// The fields of the devices of a part graph that are not parameters, as
/// `DEVICE_FIELDS` names them.
const DEVICE_FIELDS: [&str; 4] = ["bypass", "offline", "key", "key_pre"];

/// The number of a further output pair that the field `key` names, as in
/// `out2`.
fn pair_of(key: &str) -> Option<u32> {
    key.strip_prefix("out").and_then(|n| n.parse().ok()).filter(|pair| *pair >= 2)
}

/// Take the fields of `DEVICE_FIELDS` out of each device line of
/// `inserts`, and give them with the device and the line.
fn take_device_fields(inserts: &mut Body, paths: &PartPaths, project: &Project) -> (Vec<DeviceFields>, Vec<LineError>) {
    let (mut asked, mut errors) = (Vec::new(), Vec::new());
    each_node(inserts, &mut |node| {
        let line = node.trivia.span.line;
        let (taken, kept): (Vec<Field>, Vec<Field>) = std::mem::take(&mut node.fields).into_iter().partition(|field| DEVICE_FIELDS.contains(&field.key.as_str()) || pair_of(&field.key).is_some());
        node.fields = kept;
        let Some(device) = node.id.as_deref().and_then(|id| id.parse::<u64>().ok()) else {
            if let Some(field) = taken.first() {
                errors.push(LineError { line, message: format!("a new device takes `{}` after it is added: give it the field when it has its id", field.key) });
            }
            return;
        };
        if project.device(device).is_none() {
            return;
        }
        let mut fields = DeviceFields { device, line, bypass: false, offline: false, key: None, tap: None, key_pre: false, outputs: Default::default() };
        for field in taken {
            let on = matches!(&field.value, Value::Text(word) if word == "on");
            match (field.key.as_str(), &field.value) {
                ("bypass", _) => fields.bypass = on,
                ("offline", _) => fields.offline = on,
                ("key_pre", _) => fields.key_pre = on,
                ("key", _) if fields.key.is_some() || fields.tap.is_some() => {
                    errors.push(LineError { line, message: "a device listens to one key: give `key` once".into() });
                }
                ("key", Value::Reference(Reference::Input)) => fields.tap = Some(KeyFrom::Input),
                ("key", Value::Reference(Reference::Node(from))) => match from.parse::<u64>() {
                    Ok(from) => fields.tap = Some(KeyFrom::Node(NodeId::new(from))),
                    Err(_) => errors.push(LineError { line, message: format!("`@{from}` is not a node of the chain") }),
                },
                ("key", Value::Reference(Reference::Outside(path))) => match paths.node(path) {
                    Ok((node, None)) if project.part(node.get()).is_some_and(|t| t.graph.head == Some(node)) => fields.key = Some(node.get()),
                    Ok(_) => errors.push(LineError { line, message: format!("@\"{path}\" is not the head of a part: a device listens to a part") }),
                    Err(error) => errors.push(LineError { line, message: error.to_string() }),
                },
                (key, Value::Reference(Reference::Outside(path))) if pair_of(key).is_some() => match paths.node(path) {
                    Ok((node, None)) if project.part(node.get()).is_some_and(|t| t.graph.head == Some(node)) => {
                        fields.outputs.extend(pair_of(key).map(|pair| (pair, node.get())));
                    }
                    Ok(_) => errors.push(LineError { line, message: format!("@\"{path}\" is not the head of a part: a pair plays into a part") }),
                    Err(error) => errors.push(LineError { line, message: error.to_string() }),
                },
                _ => errors.push(LineError { line, message: "the text of a part graph keeps a key from a part, as `key=@\"Kick\"`, or from the chain, as `key=@in` or `key=@3`, and a further output pair, as `out2=@\"Kick\"`".into() }),
            }
        }
        asked.push(fields);
    });
    (asked, errors)
}

/// The switches of a device that the text of a part graph gives besides
/// its parameters, and that a fresh apply keeps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct DeviceSwitches {
    bypass: bool,
    offline: bool,
}

/// The inserts of the head of the part graph `document` as a text of
/// version 1, for a fresh apply to another part, and the switches of each
/// device in the order of the text. The fields of `DEVICE_FIELDS` and the
/// further output pairs (`out2`) leave the lines: a key or a route to
/// another part is not kept. A text with no strip,
/// bus or master gives no inserts.
pub(crate) fn head_inserts(document: &Document, schema: &Schema) -> (Document, Vec<DeviceSwitches>) {
    let head = document.graph_nodes().find(|node| matches!(node.role, TextRole::Strip | TextRole::Bus | TextRole::Master));
    let mut root = head.map(|node| node.inserts.clone()).unwrap_or_default();
    let mut switches = Vec::new();
    each_node(&mut root, &mut |node| {
        let (taken, kept): (Vec<Field>, Vec<Field>) =
            std::mem::take(&mut node.fields).into_iter().partition(|field| DEVICE_FIELDS.contains(&field.key.as_str()) || pair_of(&field.key).is_some());
        node.fields = kept;
        if schema.split(&node.kind).is_none() {
            let on = |key: &str| taken.iter().any(|field| field.key == key && matches!(&field.value, Value::Text(word) if word == "on"));
            switches.push(DeviceSwitches { bypass: on("bypass"), offline: on("offline") });
        }
    });
    let header = Header { version: VERSION_1, name: document.header.name.clone(), ..Header::default() };
    (Document { header, root, checks: document.checks.clone(), ..Document::default() }, switches)
}

/// Give each device of `added` the switches of its line, in the order of
/// the text: a fresh apply adds each device of the text in that order.
pub(crate) fn switch_added(added: &mut [crate::model::DeviceInst], switches: &[DeviceSwitches]) {
    for (device, switch) in added.iter_mut().zip(switches) {
        device.bypass = switch.bypass;
        device.offline = switch.offline;
    }
}

fn send_fields(fields: &[Field]) -> (f64, bool) {
    let mut out = (0.0, false);
    for field in fields {
        match (field.key.as_str(), &field.value) {
            ("level", Value::Number(number)) => out.0 = number.value,
            ("pre", Value::Text(word)) => out.1 = word == "on",
            _ => {}
        }
    }
    out
}

#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the schema keeps the channel and the members from 1 to 16")]
fn midi_fields(fields: &[Field]) -> MidiOutput {
    let mut out = MidiOutput { port: String::new(), channel: None, form: OutForm::default(), members: None };
    for field in fields {
        match (field.key.as_str(), &field.value) {
            ("port", Value::Text(port)) => out.port.clone_from(port),
            ("channel", Value::Number(number)) => out.channel = Some(number.value as u8),
            ("members", Value::Number(number)) => out.members = Some(number.value as u8),
            ("form", Value::Text(form)) => out.form = serde_json::from_value(serde_json::Value::String(form.clone())).unwrap_or_default(),
            _ => {}
        }
    }
    out
}

/// Say in the message of `report` that nothing changed, and why: its first
/// error.
fn refuse(report: &mut GraphApplied) {
    let first = report.diagnostics.iter().find(|d| d.severity == ChainSeverity::Error);
    report.message = first.map_or_else(|| "nothing changed".into(), |d| format!("line {}: {}; nothing changed", d.line, d.message));
}

/// `report`, refused by `error`.
fn refused_by(mut report: GraphApplied, error: LineError) -> GraphApplied {
    report.refused = true;
    report.diagnostics.push(line_diagnostic(error.line, error.message));
    refuse(&mut report);
    report
}

/// A diagnostic of paw for an error at `line`.
fn line_diagnostic(line: u32, message: String) -> ChainDiagnostic {
    ChainDiagnostic {
        line,
        column: 1,
        end_line: line,
        end_column: 1,
        code: chain_syntax::Code::Reference.as_str().to_owned(),
        severity: ChainSeverity::Error,
        message,
        fix: None,
    }
}

impl Session {
    fn graph_printer<'a>(&'a self, id: Id, schema: &'a Schema) -> Result<Printer<'a>> {
        let project = &self.doc.project;
        let part = project.part(id).with_context(|| format!("no part {id}"))?;
        Ok(Printer { project, part, paths: PartPaths::of_place(project, id), schema, kinds: self.doc.split_kinds(), lanes: lane_streams(self, part) })
    }

    /// The part graph of part `id` as a text of the chain language,
    /// version 2: see [`graph`](self).
    pub(crate) fn part_graph_text(&self, id: Id) -> Result<String> {
        let schema = self.chain_schema();
        let printer = self.graph_printer(id, &schema)?;
        Ok(printer.text())
    }

    /// What the text of the part graph of part `id` can name outside the
    /// part, as a context of the chain language.
    pub(crate) fn part_graph_context(&self, id: Id) -> Result<Context> {
        let schema = self.chain_schema();
        Ok(self.graph_printer(id, &schema)?.context())
    }

    /// Add to `changes` what an apply of `records` changes in the producers
    /// of part `id`, or to `errors` why paw refuses them. True when they
    /// change.
    /// Add the words of `plan` to `changes`, or its error to `errors`:
    /// true when the plan changes something.
    fn take_plan(plan: Result<Vec<String>>, changes: &mut Vec<String>, errors: &mut Vec<LineError>) -> bool {
        match plan {
            Ok(more) => {
                let change = !more.is_empty();
                changes.extend(more);
                change
            }
            Err(error) => {
                errors.push(LineError { line: 1, message: format!("{error:#}") });
                false
            }
        }
    }

    /// The lines whose device is asked for a further output pair that it
    /// does not have.
    fn pair_errors(&self, asked: &[DeviceFields]) -> Vec<LineError> {
        asked
            .iter()
            .filter_map(|fields| {
                let error = self.check_pairs(fields.device, fields.outputs.keys().copied()).err()?;
                Some(LineError { line: fields.line, message: format!("{error:#}") })
            })
            .collect()
    }

    /// What the text of the part graph of part `id` asks for, the device
    /// fields that it gives, and the errors of reading it.
    fn read_text(&self, id: Id, schema: &Schema, document: &Document) -> Result<(Asked, Vec<DeviceFields>, Vec<LineError>)> {
        let project = &self.doc.project;
        let part = project.part(id).with_context(|| format!("no part {id}"))?;
        let paths = PartPaths::of_place(project, id);
        let lanes = self.graph_printer(id, schema)?.wired_lanes().into_iter().map(|lane| (lane, false)).collect();
        let mut reader =
            Reader { project, part, paths: &paths, errors: Vec::new(), lanes, fed: Vec::new(), midi_fed: false, producers: Producers::default(), strips: LaneStrips::default() };
        let mut asked = reader.read(document);
        let mut errors = reader.errors;
        let (device_fields, field_errors) = match asked.inserts.as_mut() {
            Some(root) => take_device_fields(root, &paths, project),
            None => (Vec::new(), Vec::new()),
        };
        errors.extend(field_errors);
        Ok((asked, device_fields, errors))
    }

    /// Whether `document` names a `rev` that is not the rev of the part
    /// graph of part `id` now. A text with no `rev` is never stale.
    fn stale_text(&self, id: Id, schema: &Schema, document: &Document) -> Result<bool> {
        let Some(rev) = super::rev_of(document) else { return Ok(false) };
        Ok(rev != self.graph_printer(id, schema)?.rev())
    }

    /// Apply `text` to the part graph of part `id` as one undo step: see
    /// [`GraphApplied`]. With `dry_run`, say what would change and change
    /// nothing.
    pub(crate) fn part_graph_apply(&mut self, id: Id, text: &str, options: GraphApplyOptions) -> Result<GraphApplied> {
        let dry_run = options.dry_run;
        let schema = self.chain_schema();
        let (context, name) = {
            let printer = self.graph_printer(id, &schema)?;
            (printer.context(), printer.part.name.clone())
        };
        let parsed = chain_syntax::lint_text(text, &crate::chain_schema::with_device_fields(schema.clone()), Some(&context));
        let mut report =
            GraphApplied { applied: false, stale: false, refused: true, changes: Vec::new(), diagnostics: diagnostics(text, &parsed.diagnostics), message: String::new() };
        if !options.force && self.stale_text(id, &schema, &parsed.document)? {
            report.stale = true;
            report.message = format!("{name} changed since this text was printed: print it again, or apply with force; nothing changed");
            return Ok(report);
        }
        if parsed.diagnostics.iter().any(|d| d.severity() == Severity::Error) {
            refuse(&mut report);
            return Ok(report);
        }
        let (asked, device_fields, mut errors) = self.read_text(id, &schema, &parsed.document)?;
        let part = self.doc.project.part(id).with_context(|| format!("no part {id}"))?;
        errors.extend(self.pair_errors(&device_fields));
        let owner = OwnerRef::Part(PartId::new(id));
        let inserts = asked.inserts.map(|root| Document {
            header: Header { version: VERSION_1, name: Some(name.clone()), ..Header::default() },
            root,
            ..Document::default()
        });
        let (devices, racks) = (part.devices().to_vec(), self.doc.project.racks.clone());
        let kinds = self.doc.split_kinds().clone();
        let registry = &self.host.registry;
        let plugin_name = |kind: &str| {
            registry.get(kind).map(|factory| factory.info()).filter(|info| info.format != paw_engine::DeviceFormat::Builtin).map(|info| info.name.clone())
        };
        let make = |now: &crate::model::chain::Chain, new_id: &mut dyn FnMut() -> NodeId| {
            let document = inserts.as_ref().context("no inserts")?;
            let inputs = apply::Inputs { now, devices: &devices, schema: &schema, kinds: &kinds, plugin_name: &plugin_name, fresh: false, racks: Some(&racks) };
            apply::plan(document, &inputs, new_id)
        };
        let mut changes = Vec::new();
        if errors.is_empty() && inserts.is_some() {
            match self.doc.chain_plan(owner, &make) {
                Ok(plan) => changes.extend(plan.changes),
                Err(error) => errors.push(LineError { line: asked.routing.head.line, message: format!("{error:#}") }),
            }
        }
        let inserts_change = !changes.is_empty();
        if errors.is_empty() {
            match self.doc.device_fields_plan(id, &device_fields) {
                Ok(words) => changes.extend(words),
                Err(error) => errors.push(error),
            }
        }
        if errors.is_empty() {
            match self.doc.routing_plan(id, &asked.routing) {
                Ok(routes) => changes.extend(routes),
                Err(error) => errors.push(error),
            }
        }
        let producers_change = errors.is_empty() && Self::take_plan(self.doc.producers_plan(id, &asked.producers), &mut changes, &mut errors);
        let strips_change = errors.is_empty() && Self::take_plan(self.doc.lane_strips_plan(id, &asked.strips), &mut changes, &mut errors);
        if !errors.is_empty() {
            report.diagnostics.extend(errors.into_iter().map(|error| line_diagnostic(error.line, error.message)));
            report.diagnostics.sort_by_key(|d| (d.line, d.column));
            refuse(&mut report);
            return Ok(report);
        }
        report.refused = false;
        if changes.is_empty() {
            report.message = format!("{name}: no change");
            return Ok(report);
        }
        report.changes.clone_from(&changes);
        if dry_run {
            report.message = format!("{name}: would change {}", changes.join("; "));
            return Ok(report);
        }
        let before = self.doc.project.clone();
        if let Err(error) = self.doc.routing_apply(id, &asked.routing) {
            return Ok(refused_by(report, error));
        }
        let head_line = asked.routing.head.line;
        let at_head = |error: anyhow::Error| LineError { line: head_line, message: format!("{error:#}") };
        let mut failed = inserts_change.then(|| self.doc.chain_apply_plan(owner, &make).err().map(at_head)).flatten();
        failed = failed.or_else(|| self.doc.device_fields_apply(id, &device_fields).err());
        if failed.is_none() && producers_change {
            failed = self.doc.producers_apply(id, asked.producers).err().map(at_head);
        }
        if failed.is_none() && strips_change {
            failed = self.doc.lane_strips_apply(id, asked.strips).err().map(at_head);
        }
        if let Some(error) = failed {
            self.doc.edit(|p| {
                *p = before;
                Ok(())
            })?;
            return Ok(refused_by(report, error));
        }
        report.applied = true;
        report.message = format!("{name}: {}", changes.join("; "));
        Ok(report)
    }
}

#[cfg(test)]
mod tests;
