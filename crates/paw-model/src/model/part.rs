//! A part and what it owns that is not a clip: its routing to the mix,
//! MIDI input and output, audio input and devices.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use paw_types::kinds::{KindId, PartFamily};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Clips, Id, NestId, PartLane, graph, ids, is_default, record};

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(from = "record::PartRecord", into = "record::PartRecord")]
pub struct Part {
    pub(super) id: Id,
    pub name: String,
    /// The nodes of the mix that the part owns and the wires that end in
    /// it: its head with the fader, pan, mute, solo, devices, chain,
    /// automation mode and attribute map, its sends, its MIDI output, and
    /// the outputs and sends of other parts into it (`model/graph.rs`).
    pub graph: Arc<graph::PartGraph>,
    /// The clips of every take of every clip lane in `lanes`; each names
    /// its take (`Clip::take`).
    pub clips: Clips,
    /// The lanes of the part, of every kind, in order: the clip lanes,
    /// one clip kind each (`model/lanes.rs`), and the curve and state
    /// lanes, at most one for each target, whose wires the part graph
    /// keeps (`model/curves.rs`).
    pub lanes: Vec<PartLane>,
    pub color: Option<String>,
    pub meta: Map<String, Value>,
    /// How tall the part is drawn, as a share of the height all parts
    /// have at the frontend's zoom; `None` for that height.
    pub height: Option<f64>,
    /// Clips kept off the timeline, which play only when cued (see
    /// `session/cues.rs`). Each starts at 0 and repeats every `length`
    /// beats while it plays.
    pub cues: Clips,
    /// The part folder outside the project's folder that the part is
    /// read from: the project refers to it and keeps no copy. The first
    /// edit of the part makes it the project's own (`origin`).
    pub source: Option<PathBuf>,
    /// The part folder outside the project that the part was copied from.
    pub origin: Option<PathBuf>,
    /// The chain file (a `devices.json`) outside the project's folder that
    /// the devices are read from, kept as `source` is for the part.
    pub chain_source: Option<PathBuf>,
    /// The chain file outside the project that the devices were copied from.
    pub chain_origin: Option<PathBuf>,
    /// The nest (subproject) the part belongs to; `None` for the song's.
    pub nest: Option<NestId>,
    /// What the part is for: a kind of the part family, which an extension
    /// defines (`paw.kinds.define("part", ...)`). `None` for an ordinary
    /// part. A part keeps a kind that no loaded extension defines.
    pub kind: Option<KindId<PartFamily>>,
    /// The group that the part is in: a part that holds it in the tree and
    /// that it plays into unless it was sent elsewhere. `None` at the top
    /// level. The groups of the tree never make a cycle
    /// (`Project::check_parent`).
    pub parent: Option<Id>,
}

/// The boundaries a cue waits for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
pub enum Quantize {
    #[serde(rename = "off")]
    Off,
    #[serde(rename = "1/16")]
    Sixteenth,
    #[serde(rename = "1/8")]
    Eighth,
    #[serde(rename = "1/4")]
    Quarter,
    /// The signature's beat: an eighth in 6/8.
    #[serde(rename = "beat")]
    Beat,
    #[default]
    #[serde(rename = "bar")]
    Bar,
    #[serde(rename = "2bars")]
    TwoBars,
    #[serde(rename = "4bars")]
    FourBars,
}

impl Quantize {
    pub fn engine(self) -> paw_types::Quantize {
        use paw_types::Quantize as Q;
        match self {
            Quantize::Off => Q::Off,
            Quantize::Sixteenth => Q::Grid(0.25),
            Quantize::Eighth => Q::Grid(0.5),
            Quantize::Quarter => Q::Grid(1.0),
            Quantize::Beat => Q::Beat,
            Quantize::Bar => Q::Bars(1),
            Quantize::TwoBars => Q::Bars(2),
            Quantize::FourBars => Q::Bars(4),
        }
    }
}

/// How a part treats its automation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum AutoMode {
    /// The lanes play; moving a control writes nothing.
    #[default]
    Read,
    /// A control writes while it is held or being moved, and the lane
    /// takes over again when it is let go.
    Touch,
    /// A control writes from when it is first moved until the song stops.
    Latch,
    /// Everything the part's lanes move is written over from where the
    /// song starts playing until it stops, moved or not.
    Write,
    /// The lanes are kept but do not play.
    Off,
}

impl AutoMode {

    /// Moving a control in this mode writes into its lane.
    pub fn writes(self) -> bool {
        matches!(self, AutoMode::Touch | AutoMode::Latch | AutoMode::Write)
    }
}

/// MIDI from one port, by its name, and optionally one channel of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct MidiInput {
    /// The port's name as the system gives it (`paw.midi.inputs()`), or
    /// `None` for every port.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
    /// From 1 to 16, or `None` for every channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<u8>,
}

/// MIDI to one output port, by its name, on a channel or on each
/// message's own, in a form for ports that take no MIDI 2.0.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct MidiOutput {
    /// The port's name as `paw.midi.outputs()` gives it.
    pub port: String,
    /// From 1 to 16, or `None` for the channel each message has.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel: Option<u8>,
    #[serde(default, skip_serializing_if = "is_default")]
    pub form: OutForm,
    /// The member channels of an MPE zone, 1 to 15; `None` for 15.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub members: Option<u8>,
}

/// What a MIDI output sends where the port takes no MIDI 2.0 (see
/// `paw_types::midi_form`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "MidiOutForm")]
#[serde(rename_all = "lowercase")]
pub enum OutForm {
    /// MIDI 2.0 where the port takes it, else plain MIDI 1.0.
    #[default]
    Auto,
    /// MIDI 1.0 as each message has it.
    Plain,
    /// MIDI Polyphonic Expression: a channel to each note.
    Mpe,
    /// Control changes 0 to 31 in fourteen bits.
    Cc14,
}

impl MidiOutput {
    /// The form as the engine takes it.
    pub fn engine_form(&self) -> paw_types::midi_form::Form {
        use paw_types::midi_form::Form;
        match self.form {
            OutForm::Auto => Form::Auto,
            OutForm::Plain => Form::Plain,
            OutForm::Cc14 => Form::Cc14,
            OutForm::Mpe => Form::Mpe(self.members.unwrap_or(15)),
        }
    }
}

impl Part {
    pub fn new(id: Id) -> Self {
        Self {
            id,
            name: String::new(),
            graph: Arc::new(graph::PartGraph::strip_head(ids::NodeId::new(id))),
            clips: Clips::new(),
            lanes: Vec::new(),
            color: None,
            meta: Map::new(),
            height: None,
            cues: Clips::new(),
            source: None,
            origin: None,
            chain_source: None,
            chain_origin: None,
            nest: None,
            kind: None,
            parent: None,
        }
    }

    /// The names of the fields (as `part_get` names them) that differ from
    /// `before`, the same part in an earlier state. The lists of devices,
    /// clips, cues and lanes compare by identity, as the sync does.
    ///
    /// This is the one list of the changes of a part: the events of the
    /// sync and the lines of the undo history read it. `graph` names a
    /// change of the chain, the role and the channels of the head, the
    /// VCAs over the part, the wires into the part, the wires that name no
    /// node, and the nodes other than the head, its sends and its ports. A test of the fixture of each saved field
    /// (`model/record/full.rs`) fails when a saved field is not here.
    #[expect(clippy::float_cmp, reason = "a value that did not change makes no undo step")]
    pub fn changed_fields(&self, before: &Part) -> Vec<&'static str> {
        fn same_arcs<T>(a: &[Arc<T>], b: &[Arc<T>]) -> bool {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| Arc::ptr_eq(x, y))
        }
        let sends = |t: &Part| t.send_nodes().map(|(id, send)| (id, *send)).collect::<Vec<_>>();
        fn inner_nodes(t: &Part) -> impl Iterator<Item = &graph::Node> {
            let head = t.graph.head;
            t.graph.nodes.values().filter(move |n| Some(n.id) != head && !matches!(n.body, graph::Body::Send(_) | graph::Body::Io(_)))
        }
        let same_graph = self.chain() == before.chain()
            && self.role() == before.role()
            && self.graph.wires == before.graph.wires
            && self.graph.unresolved == before.graph.unresolved
            && self.channels() == before.channels()
            && self.vcas().eq(before.vcas())
            && inner_nodes(self).eq(inner_nodes(before));
        let checks: [(&'static str, bool); 28] = [
            ("name", self.name == before.name),
            ("volume", self.volume() == before.volume()),
            ("pan", self.pan() == before.pan()),
            ("mute", self.is_muted() == before.is_muted()),
            ("solo", self.solo() == before.solo()),
            ("armed", self.armed() == before.armed()),
            ("sends", sends(self) == sends(before)),
            ("devices", same_arcs(self.devices(), before.devices())),
            ("graph", same_graph),
            ("clips", self.clips.same(&before.clips)),
            (
                "lanes",
                self.same_lanes(before) && self.graph.lane_wires == before.graph.lane_wires && self.graph.lane_feeds == before.graph.lane_feeds,
            ),
            ("color", self.color == before.color),
            ("meta", self.meta == before.meta),
            ("input", self.input() == before.input()),
            ("monitor", self.monitor() == before.monitor()),
            ("midi_input", self.midi_input() == before.midi_input()),
            ("midi_output", self.midi_output() == before.midi_output()),
            ("height", self.height == before.height),
            ("automation", self.automation() == before.automation()),
            ("cues", self.cues.same(&before.cues)),
            ("attr_map", self.attr_map() == before.attr_map()),
            ("source", self.source == before.source),
            ("origin", self.origin == before.origin),
            ("chain_source", self.chain_source == before.chain_source),
            ("chain_origin", self.chain_origin == before.chain_origin),
            ("nest", self.nest == before.nest),
            ("kind", self.kind == before.kind),
            ("parent", self.parent == before.parent),
        ];
        checks.into_iter().filter(|(_, same)| !same).map(|(name, _)| name).collect()
    }

    /// The ids of the nodes of the part graph that differ from `before`,
    /// the same part in an earlier state: changed, added or removed.
    pub fn changed_nodes(&self, before: &Part) -> Vec<Id> {
        let (now, was) = (&self.graph.nodes, &before.graph.nodes);
        let changed = now.iter().filter(|(id, node)| was.get(id) != Some(node)).map(|(id, _)| id.get());
        changed.chain(was.keys().filter(|id| !now.contains_key(id)).map(|id| id.get())).collect()
    }
}

/// An audio input: one channel (`"3"`) or a stereo pair (`"3/4"`), counting
/// from 1 in text. A project stores these plain forms.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct InputChannels {
    /// The first channel, counting from 0.
    pub first: u8,
    /// How many channels: 1 or 2.
    pub count: u8,
}

impl std::str::FromStr for InputChannels {
    type Err = String;

    fn from_str(spec: &str) -> Result<Self, String> {
        let bad = || format!("bad input `{spec}`: give a channel like \"1\" or a pair like \"1/2\"");
        let number = |p: &str| p.trim().parse::<u8>().ok().filter(|n| (1..255).contains(n));
        let mut parts = spec.trim().split('/');
        let first = parts.next().and_then(number).ok_or_else(bad)?;
        match (parts.next(), parts.next()) {
            (None, _) => Ok(Self { first: first - 1, count: 1 }),
            (Some(second), None) if number(second) == Some(first + 1) => {
                Ok(Self { first: first - 1, count: 2 })
            }
            _ => Err(bad()),
        }
    }
}

impl std::fmt::Display for InputChannels {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let first = u16::from(self.first) + 1;
        if self.count == 1 { write!(f, "{first}") } else { write!(f, "{first}/{}", first + 1) }
    }
}

impl TryFrom<String> for InputChannels {
    type Error = String;

    fn try_from(spec: String) -> Result<Self, String> {
        spec.parse()
    }
}

impl From<InputChannels> for String {
    fn from(input: InputChannels) -> String {
        input.to_string()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Send {
    pub target: Id,
    /// Send level in dB.
    pub level: f64,
    /// Taken after the part's devices but before its fader, pan and mute,
    /// so that the send does not follow the fader.
    #[serde(default, skip_serializing_if = "is_default")]
    pub pre: bool,
}

/// A device as a project file holds it.
#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "DeviceData")]
pub struct DeviceInst {
    pub id: Id,
    /// Which device this is, as registered in the device registry.
    pub kind: String,
    pub bypass: bool,
    pub params: BTreeMap<String, f64>,
    /// A plugin's saved state, base64 encoded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default)]
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
    /// Counts the presets loaded into the device. When it differs between
    /// two versions of the project (a preset was loaded, or that was
    /// undone), `state` is loaded into the running plugin.
    #[serde(default, skip_serializing_if = "is_default")]
    pub loaded: u32,
    /// A plugin's name, kept so that it can be named where it is not
    /// installed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Not made at all: no process, no sound, passed over; its state and
    /// parameters are kept as they are.
    #[serde(default, skip_serializing_if = "is_default")]
    pub offline: bool,
    /// The part whose sound the device listens to as its side-chain, such
    /// as a kick that a compressor on a bass ducks under.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sidechain: Option<Id>,
    /// The side-chain is taken after that part's devices but before its
    /// fader, pan and mute, rather than after them.
    #[serde(default, skip_serializing_if = "is_default")]
    pub sidechain_pre: bool,
    /// Where the device's further output pairs play, by pair number (2 for
    /// its second) and part. Pairs not named here are not heard.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub outputs: BTreeMap<u32, Id>,
    /// The device's own id (`ParamInfo::id`) of each parameter key that the
    /// project uses, where the two differ: a new version of a plugin that
    /// puts its parameters in another order or names them otherwise still
    /// gets its values and lanes. Written when the project is saved.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub param_ids: BTreeMap<String, String>,
    /// Files the device keeps beside its state, by name, base64 encoded:
    /// what an attachment of a plugin keeps (an ARA archive). A project
    /// folder holds each as `<n>-<kind>.<name>` next to the `.state`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub files: BTreeMap<String, String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_channels_round_trip_as_plain_strings() {
        for (text, first, count) in [("1", 0, 1), ("3", 2, 1), ("1/2", 0, 2), (" 3 / 4 ", 2, 2)] {
            let input: InputChannels = text.parse().unwrap();
            assert_eq!(input, InputChannels { first, count }, "{text}");
            let plain = input.to_string();
            assert_eq!(serde_json::to_string(&input).unwrap(), format!("\"{plain}\""));
            assert_eq!(serde_json::from_str::<InputChannels>(&format!("\"{plain}\"")).unwrap(), input);
        }
        for bad in ["", "0", "x", "1/3", "2/1", "1/2/3", "300"] {
            assert!(bad.parse::<InputChannels>().unwrap_err().contains("bad input"), "{bad}");
        }
    }
}
