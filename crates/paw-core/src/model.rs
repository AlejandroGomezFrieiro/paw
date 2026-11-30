//! The project: plain data, cheap to clone.
//!
//! Parts, devices and clips sit behind `Arc`, and edits go through
//! `Arc::make_mut`. A clone of a [`Project`] therefore shares everything that
//! did not change, which is what makes snapshot undo and pointer-comparing
//! diffs cheap.

#![expect(clippy::redundant_clone, reason = "debt: pay down")]
#![expect(clippy::struct_excessive_bools, reason = "debt: pay down")]
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
#![expect(clippy::float_cmp, reason = "debt: pay down")]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use paw_types::kinds::{KindId, PartFamily};
use paw_types::{Ctl, EventKind, NoteCtl, SigPoint, TempoMap, TempoPoint};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

pub(crate) mod arm;
mod clips;
pub(crate) mod comps;
pub mod chain;
mod custom;
pub(crate) mod graph;
pub mod ids;
pub(crate) use ids::{LaneId, TakeId};
mod lanes;
pub(crate) mod walk;
/// The kinds core lives in `paw-types`, so that the model and other
/// crates that build for wasm32 share it.
pub use paw_types::kinds;
pub mod linked;
mod links;
pub(crate) mod marks;
pub mod modifiers;
pub(crate) mod nest;
mod notes;
mod record;
pub(crate) mod provenance;
pub(crate) mod takes;
pub(crate) use record::lost_at_load;
pub mod owner;
pub mod racks;
pub mod sections;
pub mod serde_util;

#[cfg(test)]
mod props;
pub(crate) use clips::Clips;
pub(crate) use serde_util::is_default;
pub use serde_util::{Factor, Velocity};
pub(crate) use custom::{
    CustomContent, KindData, MediaRef, Signal, Sound, Timeline,
};
pub(crate) use nest::{MAX_DEPTH, Nest, NestId, NestMeter, NestPlay, NestTempo, Route, Standalone, check_nest};
pub(crate) use chain::Chain;
pub(crate) use lanes::ClipLane;
pub(crate) use walk::{IdField, IdKind};
pub(crate) use links::{Links, NotesDef};
pub(crate) use marks::{KeyChange, Mark, Markings, Region};
pub(crate) use notes::{Notes, owners};
pub(crate) use modifiers::{Modifier, Stack};
pub(crate) use racks::RackDef;

pub(crate) type Id = u64;


/// A project as JSON keeps each part with its output and sends, as the
/// files of today do ([`Project::with_routes_held`]).
impl Serialize for Project {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Project::serialize(&self.with_routes_held(), serializer)
    }
}

/// A project read from JSON moves the outputs and the sends of each part
/// into the graphs of their targets ([`Project::settle_routes`]), drops the
/// wires that break the rules of the mix ([`Project::keep_the_mix_rules`]),
/// puts at rest the arms that their lanes cannot have
/// ([`Project::rest_bad_arms`]), and keeps what it left out for
/// [`Project::take_route_problems`].
impl<'de> Deserialize<'de> for Project {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut project = Project::deserialize(deserializer)?;
        project.route_problems = project.settle_routes();
        let broken = project.keep_the_mix_rules();
        project.route_problems.extend(broken);
        let arms = project.rest_bad_arms();
        project.route_problems.extend(arms);
        Ok(project)
    }
}

impl Project {
    /// What the read of the project left out of the outputs and the sends of
    /// its parts, each as a sentence.
    pub(crate) fn take_route_problems(&mut self) -> Vec<String> {
        std::mem::take(&mut self.route_problems)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub struct Project {
    pub name: String,
    /// Beats (quarter notes) per minute at the start of the song.
    pub tempo: f64,
    /// The time signature at the start of the song.
    pub sig_num: u32,
    pub sig_den: u32,
    /// The tempo ramps from the start to the first of `tempo_changes`.
    #[serde(default, skip_serializing_if = "is_default")]
    pub tempo_ramp: bool,
    /// Where the tempo changes after the start, in order. A song with one
    /// tempo and one signature has none of these, and its file is what it
    /// was before there were tempo maps.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) tempo_changes: Vec<TempoChange>,
    /// Where the time signature changes after the start, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) sig_changes: Vec<SigChange>,
    /// The song's key as `paw.harmony` names it (`"D minor"`), when one is
    /// set. The core keeps the text; `paw.harmony.parse_key` reads it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// The song's marks, regions and key changes (`model/marks.rs`).
    #[serde(flatten)]
    pub(crate) markings: Markings,
    /// The fields above as a map to convert with, rebuilt by
    /// [`refresh_tempo`](Project::refresh_tempo) and
    /// [`set_tempo_map`](Project::set_tempo_map) whenever they change.
    #[serde(skip)]
    map: Arc<TempoMap>,
    pub master: Arc<Part>,
    /// The song's parts and the parts of every nest (`Part::nest`), in
    /// order.
    pub parts: Vec<Arc<Part>>,
    /// The nests (subprojects), by id: see `model/nest.rs`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty", with = "nest::as_list")]
    pub(crate) nests: BTreeMap<NestId, Arc<Nest>>,
    /// Free-form data for extensions, saved with the project.
    #[serde(default)]
    pub meta: Map<String, Value>,
    /// The files that paw keeps as bytes: those of extensions in `ext/`,
    /// and the project's templates in `templates/` (`model/sections.rs`).
    #[serde(default, skip_serializing_if = "sections::Sections::is_empty")]
    pub sections: sections::Sections,
    /// The definitions of the linked racks: see `model/racks.rs`.
    #[serde(default, skip_serializing_if = "linked::Defs::is_empty")]
    pub racks: linked::Defs<RackDef>,
    /// The definitions of the linked clips: see `model/links.rs`.
    #[serde(default, skip_serializing_if = "linked::Defs::is_empty")]
    pub linked_notes: linked::Defs<NotesDef>,
    /// Where clips were last found: see [`Project::find_clip`].
    #[serde(skip)]
    places: Places,
    /// What [`Project::settle_routes`] left out when the project was read.
    #[serde(skip)]
    route_problems: Vec<String>,
}

/// Where each clip was last seen, by id: its part and its place there.
/// Only a hint, checked before it is used, and shared by every copy of a
/// project (which mostly keep their clips where they were), so that finding
/// a clip does not cost a look through every clip of the project.
#[derive(Clone, Default)]
struct Places(Arc<std::sync::Mutex<std::collections::HashMap<Id, (Id, usize)>>>);

impl std::fmt::Debug for Places {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Places")
    }
}

impl Default for Project {
    fn default() -> Self {
        Self {
            name: "untitled".into(),
            tempo: 120.0,
            sig_num: 4,
            sig_den: 4,
            tempo_ramp: false,
            tempo_changes: Vec::new(),
            sig_changes: Vec::new(),
            key: None,
            markings: Markings::default(),
            map: Arc::new(TempoMap::default()),
            master: Arc::new(Part::root_master()),
            parts: Vec::new(),
            nests: BTreeMap::new(),
            meta: Map::new(),
            sections: sections::Sections::default(),
            racks: linked::Defs::default(),
            linked_notes: linked::Defs::default(),
            places: Places::default(),
            route_problems: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(from = "record::PartRecord", into = "record::PartRecord")]
pub struct Part {
    id: Id,
    pub name: String,
    /// The nodes of the mix that the part owns and the wires that end in
    /// it: its head with the fader, pan, mute, solo, devices, chain,
    /// automation mode and attribute map, its sends, its MIDI output, and
    /// the outputs and sends of other parts into it (`model/graph.rs`).
    pub(crate) graph: Arc<graph::PartGraph>,
    /// The clips of every take of every lane in `clip_lanes`; each names
    /// its take (`Clip::take`).
    pub clips: Clips,
    /// The rows of the part that hold its clips, one clip kind each, in
    /// order (`model/lanes.rs`).
    pub(crate) clip_lanes: Vec<Arc<ClipLane>>,
    /// The automation lanes: at most one lane per target.
    pub(crate) lanes: Vec<Arc<Lane>>,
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) enum Quantize {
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
    pub(crate) fn engine(self) -> paw_types::Quantize {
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
pub(crate) enum AutoMode {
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
    pub(crate) fn writes(self) -> bool {
        matches!(self, AutoMode::Touch | AutoMode::Latch | AutoMode::Write)
    }
}

/// MIDI from one port, by its name, and optionally one channel of it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub(crate) struct MidiInput {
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
pub(crate) struct MidiOutput {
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
pub(crate) enum OutForm {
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
    pub(crate) fn engine_form(&self) -> paw_types::midi_form::Form {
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
    pub(crate) fn new(id: Id) -> Self {
        Self {
            id,
            name: String::new(),
            graph: Arc::new(graph::PartGraph::strip_head(ids::NodeId::new(id))),
            clips: Clips::new(),
            clip_lanes: Vec::new(),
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
    pub(crate) fn changed_fields(&self, before: &Part) -> Vec<&'static str> {
        fn same_arcs<T>(a: &[Arc<T>], b: &[Arc<T>]) -> bool {
            a.len() == b.len() && a.iter().zip(b).all(|(x, y)| Arc::ptr_eq(x, y))
        }
        let sends = |t: &Part| t.send_nodes().map(|(id, send)| (id, *send)).collect::<Vec<_>>();
        let checks: [(&'static str, bool); 29] = [
            ("name", self.name == before.name),
            ("volume", self.volume() == before.volume()),
            ("pan", self.pan() == before.pan()),
            ("mute", self.is_muted() == before.is_muted()),
            ("solo", self.solo() == before.solo()),
            ("armed", self.armed() == before.armed()),
            ("sends", sends(self) == sends(before)),
            ("devices", same_arcs(self.devices(), before.devices())),
            ("graph", self.chain() == before.chain() && self.role() == before.role() && self.graph.wires == before.graph.wires),
            ("clips", self.clips.same(&before.clips)),
            ("clip_lanes", same_arcs(&self.clip_lanes, &before.clip_lanes)),
            ("lanes", same_arcs(&self.lanes, &before.lanes)),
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
    pub(crate) fn changed_nodes(&self, before: &Part) -> Vec<Id> {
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
pub(crate) struct Send {
    pub target: Id,
    /// Send level in dB.
    pub level: f64,
    /// Taken after the part's devices but before its fader, pan and mute,
    /// so that the send does not follow the fader.
    #[serde(default, skip_serializing_if = "is_default")]
    pub pre: bool,
}

/// A tempo change along the song.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub(crate) struct TempoChange {
    pub beat: f64,
    pub bpm: f64,
    /// Ramp to the next change's tempo instead of holding this one.
    #[serde(default, skip_serializing_if = "is_default")]
    pub ramp: bool,
}

/// A time signature starting a bar at a beat.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub(crate) struct SigChange {
    pub beat: f64,
    pub num: u32,
    pub den: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct DeviceInst {
    pub id: Id,
    /// Which device this is, as registered in the device registry.
    pub kind: String,
    pub bypass: bool,
    pub params: BTreeMap<String, f64>,
    /// A plugin's saved state, base64 encoded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    #[serde(default)]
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

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Clip {
    pub id: Id,
    pub name: String,
    /// Position and length on the timeline, in beats.
    pub start: f64,
    pub length: f64,
    pub muted: bool,
    pub content: ClipContent,
    /// Beats over which an audio clip fades in from its start and out to its
    /// end. Two clips fade across each other where one's fade out overlaps
    /// the other's fade in.
    #[serde(default, skip_serializing_if = "is_default")]
    pub fade_in: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub fade_out: f64,
    /// For an audio clip, what it keeps when the tempo before it changes;
    /// `None` is [`Timebase::Time`]. MIDI clips follow beats.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timebase: Option<Timebase>,
    /// How many times as long as its file an audio clip plays it, at the
    /// file's pitch: 2 is half speed. 1 plays the file as it is.
    #[serde(default, skip_serializing_if = "is_default")]
    pub stretch: Factor,
    /// Semitones an audio clip plays higher than its file (lower below
    /// 0), at the same length.
    #[serde(default, skip_serializing_if = "is_default")]
    pub pitch: f64,
    /// How an audio clip is stretched or shifted (see `stretch.rs`).
    #[serde(default, skip_serializing_if = "is_default")]
    pub stretch_mode: StretchMode,
    /// The tempo an audio clip's sound is at as it is stretched now, which
    /// a clip in [`Timebase::Stretch`] follows: at this tempo it plays at
    /// `stretch`. Recordings know theirs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_tempo: Option<f64>,
    /// Warp markers of an audio clip, in the order of their moments of the
    /// file: each part of the file between two is stretched on its own
    /// (see `warp.rs`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warp: Vec<WarpMarker>,
    /// An audio clip shifted in pitch keeps its formants (the shape of its
    /// spectrum, which says what vowel is sung), so that a voice does not
    /// sound smaller or larger.
    #[serde(default, skip_serializing_if = "is_default")]
    pub formants: bool,
    /// The clip repeats what it plays from `loop_start` for `loop_length`
    /// beats, over its whole length.
    #[serde(default, rename = "loop", skip_serializing_if = "is_default")]
    pub looped: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loop_length: Option<f64>,
    /// Beats from the clip's start to where the repeated stretch begins: 0,
    /// or less once the start has been trimmed (more than a repeat back is
    /// a repeat less back).
    #[serde(default, skip_serializing_if = "is_default")]
    pub loop_start: f64,
    /// The comp that a MIDI clip is a piece of: the id of the clip that the
    /// comp cut. It says only which comp the piece belongs to. How far a
    /// note plays comes from the pieces as they are now ([`comps::reach`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comp: Option<Id>,
    #[serde(default)]
    pub meta: Map<String, Value>,
    /// The MIDI clip file outside the project's folder that the notes are
    /// read from: the project refers to it and keeps no copy. The first
    /// edit of the notes makes them the project's own (`origin`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PathBuf>,
    /// The file outside the project that the notes were copied from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<PathBuf>,
    /// The definition that a linked MIDI clip is an instance of: the clip
    /// holds the notes and controller moves of the definition, and an edit
    /// of them changes each instance (`model/links.rs`).
    #[serde(default, skip_serializing_if = "Option::is_none", with = "links::link_id")]
    pub link: Option<linked::Linked<NotesDef>>,
    /// The modifiers of a MIDI clip (`model/modifiers.rs`): what it
    /// changes in its notes as it plays them (a transpose, a velocity
    /// change), without a change of the notes. The stack is on the clip,
    /// not on the notes, so each clip of a link can play the shared notes
    /// in its own way. A file of before stacks has `overrides`, which reads
    /// as two entries.
    #[serde(default, rename = "modifiers", alias = "overrides", skip_serializing_if = "Stack::is_empty")]
    pub stack: Stack,
    /// The take of the part's lane that the clip is on (`model/lanes.rs`).
    /// `None` in a clip of an old undo file or project file, and in a new
    /// clip until the edit that made it ends: the fit then puts it on a
    /// lane. A cue keeps the take of the clip that it was.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub take: Option<TakeId>,
    /// The other versions of what the clip plays, and which of them plays
    /// (`model/takes.rs`). `None` for a clip with one take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub takes: Option<Arc<takes::ClipTakes>>,
}

/// What an audio clip keeps when the tempo changes. Either way it keeps its
/// length in seconds, so that a recording plays every sample at the time
/// it was recorded at: its end beat follows from the tempo map.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Timebase {
    /// Its start stays at the same time in seconds (REAPER's default for
    /// audio items), moving in beats when the tempo before it changes.
    #[default]
    Time,
    /// Its start stays on its beat.
    Beats,
    /// Its start and its length stay on their beats: the sound is
    /// stretched to fit, from the tempo it is at (`source_tempo`).
    Stretch,
}

pub(crate) use crate::stretch::Mode as StretchMode;

/// A warp marker: the moment `source` of a clip's file plays where its
/// moment `target` would without the markers, both in seconds of the file,
/// the clip's stretch then applied to both.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct WarpMarker {
    pub source: f64,
    pub target: f64,
}

impl Clip {
    /// A clip with the id `id` and the content `content`, at beat 0, of no
    /// length, on no take yet. Other fields take their defaults: a caller
    /// sets them with `Clip { start, length, ..Clip::new(id, content) }`.
    pub fn new(id: Id, content: ClipContent) -> Self {
        Self {
            id,
            name: String::new(),
            start: 0.0,
            length: 0.0,
            muted: false,
            content,
            fade_in: 0.0,
            fade_out: 0.0,
            timebase: None,
            stretch: Factor::default(),
            pitch: 0.0,
            stretch_mode: StretchMode::default(),
            source_tempo: None,
            warp: Vec::new(),
            formants: false,
            looped: false,
            loop_length: None,
            loop_start: 0.0,
            comp: None,
            meta: Map::new(),
            source: None,
            origin: None,
            link: None,
            stack: Stack::default(),
            take: None,
            takes: None,
        }
    }

    /// The stamp of a MIDI clip's notes ([`Notes::stamp`]); `None` for audio.
    pub fn stamp(&self) -> Option<u64> {
        match &self.content {
            ClipContent::Midi { notes, .. } => Some(notes.stamp()),
            ClipContent::Audio { .. } | ClipContent::Custom(_) | ClipContent::Nest { .. } => None,
        }
    }

    /// The beats a looped clip repeats, if it loops.
    pub fn repeat(&self) -> Option<(f64, f64)> {
        let length = self.loop_length.filter(|l| *l > 0.0)?;
        self.looped.then_some((self.loop_start, length))
    }

    /// What the clip plays: its own MIDI or audio, or a custom clip's
    /// sound.
    pub fn playable(&self) -> Option<&ClipContent> {
        match &self.content {
            ClipContent::Custom(custom) => custom.sound.as_ref().map(Sound::content),
            built_in => Some(built_in),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum ClipContent {
    Midi {
        notes: Notes,
        /// Controller, pitch wheel and pressure moves, in the order they happen.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        controls: Vec<Control>,
    },
    Audio {
        file: PathBuf,
        /// Seconds into the file where the clip starts playing.
        offset: f64,
        /// Clip gain in dB.
        gain: f64,
        /// Changes to the sound that its file keeps out of, made in order
        /// (`edits.rs`).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        edits: Vec<crate::edits::AudioEdit>,
    },
    /// A clip of a kind that an extension defines. Boxed: the enum stays
    /// as small as it was, and MIDI clips, most clips, pay nothing.
    Custom(Box<CustomContent>),
    /// A nest (subproject) placed here: see `model/nest.rs`.
    Nest {
        nest: NestId,
        /// Beats into the nest where the clip starts (trim and slip change
        /// it).
        #[serde(default, skip_serializing_if = "is_default")]
        offset: f64,
        play: NestPlay,
    },
}

impl ClipContent {
    /// The kind of the clip, as a lane names the kind of its clips.
    pub fn kind_id(&self) -> KindId<kinds::ClipFamily> {
        static BUILT_IN: std::sync::LazyLock<[KindId<kinds::ClipFamily>; 3]> = std::sync::LazyLock::new(|| {
            ["midi", "audio", "nest"].map(|k| k.parse().expect("a built-in clip kind is a word"))
        });
        match self {
            ClipContent::Midi { .. } => BUILT_IN[0].clone(),
            ClipContent::Audio { .. } => BUILT_IN[1].clone(),
            ClipContent::Custom(custom) => custom.kind.clone(),
            ClipContent::Nest { .. } => BUILT_IN[2].clone(),
        }
    }

    /// `midi`, `audio`, or the name of a custom clip's kind.
    pub fn kind(&self) -> &str {
        match self {
            ClipContent::Midi { .. } => "midi",
            ClipContent::Audio { .. } => "audio",
            ClipContent::Custom(custom) => custom.kind.as_str(),
            ClipContent::Nest { .. } => "nest",
        }
    }
}

/// A controller moving to a value at a point in a MIDI clip: a control
/// change, the pitch wheel, pressure, a registered or assignable controller,
/// or a program change. With `key` it belongs to the note on that key
/// alone, as MIDI 2.0 has it: that note's own pitch bend, pressure or
/// controller.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Control {
    /// Beats from the start of the clip; below 0 it is hidden before the
    /// clip's start and not played.
    #[serde(default)]
    pub start: f64,
    #[serde(flatten)]
    pub what: ControlKind,
    /// 0 to 1, or -1 to 1 for pitch bend. Kept as a fraction, so nothing of
    /// a 32-bit value is lost.
    #[serde(default)]
    pub value: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum ControlKind {
    /// A control change by number: 1 is the modulation wheel, 64 the
    /// sustain pedal. With a key, the registered per-note controller of
    /// that number.
    Cc {
        number: u8,
    },
    Bend,
    Pressure,
    /// A registered controller (RPN) by bank and index; per note, by index.
    Registered {
        #[serde(default)]
        bank: u8,
        index: u8,
    },
    /// An assignable controller (NRPN) by bank and index; per note, by index.
    Assignable {
        #[serde(default)]
        bank: u8,
        index: u8,
    },
    /// Choose a sound, with its bank (fourteen bits) if that is given.
    Program {
        program: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bank: Option<u16>,
    },
}

impl Control {
    /// Why this cannot be played, if it cannot.
    pub fn problem(&self) -> Option<&'static str> {
        let range = match self.what {
            ControlKind::Bend => -1.0..=1.0,
            _ => 0.0..=1.0,
        };
        let seven = |n: u8| n < 128;
        // A move before 0 lies before the clip's start, hidden there by a
        // trim of the clip's start, and is not played.
        if !self.start.is_finite() {
            return Some("it needs a start that is a finite number");
        }
        if !in_clip_range(self.start) {
            return Some("a clip holds times up to a million beats from its start");
        }
        if !range.contains(&self.value) {
            return Some("its value is out of range: 0 to 1, or -1 to 1 for pitch bend");
        }
        if self.key.is_some_and(|key| !seven(key)) {
            return Some("keys go up to 127");
        }
        match self.what {
            ControlKind::Cc { number } if !seven(number) => Some("controller numbers go up to 127"),
            ControlKind::Registered { bank, index } | ControlKind::Assignable { bank, index }
                if self.key.is_none() && !(seven(bank) && seven(index)) =>
            {
                Some("a controller's bank and index go up to 127")
            }
            ControlKind::Program { program, bank }
                if !seven(program) || bank.is_some_and(|b| b > 0x3fff) =>
            {
                Some("programs go up to 127 and banks to 16383")
            }
            ControlKind::Program { .. } if self.key.is_some() => {
                Some("a program change belongs to a channel, not to a note")
            }
            _ => None,
        }
    }

    /// The engine's event for this, on a channel.
    pub fn event(&self, ch: u8) -> EventKind {
        let value = self.value;
        if let Some(key) = self.key {
            let ctl = match self.what {
                ControlKind::Bend => NoteCtl::Bend,
                ControlKind::Pressure => NoteCtl::Pressure,
                ControlKind::Cc { number } => NoteCtl::Registered(number),
                ControlKind::Registered { index, .. } => NoteCtl::Registered(index),
                ControlKind::Assignable { index, .. } => NoteCtl::Assignable(index),
                ControlKind::Program { program, bank } => {
                    return EventKind::Program { program, bank, ch };
                }
            };
            return EventKind::NoteControl {
                key,
                ctl,
                value,
                ch,
            };
        }
        let ctl = match self.what {
            ControlKind::Cc { number } => Ctl::Cc(number),
            ControlKind::Bend => Ctl::Bend,
            ControlKind::Pressure => Ctl::Pressure,
            ControlKind::Registered { bank, index } => Ctl::Registered(bank, index),
            ControlKind::Assignable { bank, index } => Ctl::Assignable(bank, index),
            ControlKind::Program { program, bank } => {
                return EventKind::Program { program, bank, ch };
            }
        };
        EventKind::Control { ctl, value, ch }
    }

    /// What an engine event is as a controller move at `start`: nothing for notes.
    pub fn from_event(start: f64, kind: EventKind) -> Option<Self> {
        let (what, value, key) = match kind {
            EventKind::Control { ctl, value, .. } => (
                match ctl {
                    Ctl::Cc(number) => ControlKind::Cc { number },
                    Ctl::Bend => ControlKind::Bend,
                    Ctl::Pressure => ControlKind::Pressure,
                    Ctl::Registered(bank, index) => ControlKind::Registered { bank, index },
                    Ctl::Assignable(bank, index) => ControlKind::Assignable { bank, index },
                },
                value,
                None,
            ),
            EventKind::NoteControl {
                key, ctl, value, ..
            } => (
                match ctl {
                    NoteCtl::Bend => ControlKind::Bend,
                    NoteCtl::Pressure => ControlKind::Pressure,
                    NoteCtl::Registered(index) => ControlKind::Registered { bank: 0, index },
                    NoteCtl::Assignable(index) => ControlKind::Assignable { bank: 0, index },
                },
                value,
                Some(key),
            ),
            EventKind::Program { program, bank, .. } => {
                (ControlKind::Program { program, bank }, 0.0, None)
            }
            EventKind::NoteOn { .. } | EventKind::NoteOff { .. } | EventKind::AllNotesOff => {
                return None;
            }
        };
        Some(Self {
            start,
            what,
            value,
            key,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Note {
    /// Beats from the start of the clip. A note before 0 (or from the clip's
    /// length on) is hidden by a trim of the clip's edge: kept, but not
    /// played until the edge is dragged out over it again.
    pub start: f64,
    pub length: f64,
    /// MIDI note number, 60 is middle C.
    pub pitch: u8,
    /// 1 to 127.
    #[serde(default)]
    pub velocity: Velocity,
    /// Free-form data for extensions, such as the phonemes of a voice. It
    /// travels with the note through edits, unlike data kept beside the
    /// clip's note list.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
    /// The words sung on the note, as plain text: a syllable, a word, or a
    /// phrase. A MIDI file keeps it as a lyric event at the note's start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub lyric: Option<String>,
    /// What names the note within its clip for as long as it lives, however
    /// it is moved or changed (`paw://clip/7/note/41`). 0 until the session
    /// gives it one, which it does to every note that has none, or shares
    /// one with a note before it, before the edit is played or kept.
    #[serde(default, skip_serializing_if = "is_default")]
    pub id: u64,
    /// The MIDI 2.0 attribute its note-on carries, such as an articulation
    /// of the orchestral articulation profile (M2-123); `None` for none.
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "de_attr"
    )]
    pub attr: Option<NoteAttr>,
}

/// A note's MIDI 2.0 attribute: `{ "type": 17, "data": 40960 }`. Type 0
/// means none, and a note never keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoteAttr {
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(default)]
    pub data: u16,
}

impl From<NoteAttr> for paw_types::Attr {
    fn from(a: NoteAttr) -> Self {
        paw_types::Attr {
            kind: a.kind,
            data: a.data,
        }
    }
}

impl NoteAttr {
    /// The attribute of an engine event's note-on, `None` for none.
    pub fn of(attr: paw_types::Attr) -> Option<Self> {
        (!attr.is_none()).then_some(NoteAttr {
            kind: attr.kind,
            data: attr.data,
        })
    }
}

/// An attribute as given: a table of `type` and `data`, or nothing (`false`,
/// `null`, an empty table, or type 0).
pub(crate) fn de_attr<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<NoteAttr>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Given {
        Attr(NoteAttr),
        Flag(bool),
        Empty(Vec<Value>),
        Unit(()),
    }
    match Given::deserialize(d) {
        Ok(Given::Attr(a)) => Ok((a.kind != 0).then_some(a)),
        Ok(Given::Flag(false)) | Ok(Given::Unit(())) => Ok(None),
        Ok(Given::Empty(list)) if list.is_empty() => Ok(None),
        _ => Err(serde::de::Error::custom(
            "a note's attribute is `{ type = 0 to 255, data = 0 to 65535 }`, or false for none",
        )),
    }
}

/// Where each repeat of a looped clip begins and ends, from the clip's
/// start, for a repeated stretch beginning at `from` and `period` long, in
/// a clip `length` long: the first begins at or before 0, the last ends
/// at `length` or later. In beats for MIDI, in seconds for sound.
pub(crate) fn repeats(from: f64, period: f64, length: f64) -> impl Iterator<Item = (f64, f64)> {
    // The repeat the clip's start falls in.
    let first = from - period * (from / period).ceil();
    let count = if period > 0.0 {
        ((length - first) / period).ceil().max(0.0) as usize
    } else {
        0
    };
    (0..count).map(move |k| {
        let a = first + k as f64 * period;
        (a, first + (k + 1) as f64 * period)
    })
}

/// The furthest from a clip's start, either way, that its notes and
/// controller moves go, and the longest a clip is, in beats: about 139 hours
/// at 120 BPM. A clip file writes a gap as one 4-byte Delta Clockstamp for
/// each 17 beats, so in this range the file of a clip holds at most about
/// 120 000 clockstamps, and its ticks are far from an overflow.
pub(crate) const MAX_BEATS: f64 = 1e6;

/// Whether `beat` is a time that a clip holds: a number within
/// [`MAX_BEATS`] of the clip's start, either way. NaN is in no range.
fn in_clip_range(beat: f64) -> bool {
    (-MAX_BEATS..=MAX_BEATS).contains(&beat)
}

/// An error unless `beat` is a time that a clip holds (see
/// [`MAX_BEATS`]). `what` names the time in the message.
pub(crate) fn check_clip_beat(what: &str, beat: f64) -> anyhow::Result<()> {
    if !in_clip_range(beat) {
        anyhow::bail!(
            "{what} is at beat {beat}, too far for a clip: a clip holds times up to a million beats from its start"
        );
    }
    Ok(())
}

/// Notes that the engine plays and a clip file holds: a finite start, a
/// length above 0, a start and an end within [`MAX_BEATS`] of the clip's
/// start, and a pitch and a velocity of at most 127.
pub(crate) fn check_notes<'a>(notes: impl IntoIterator<Item = &'a Note>) -> anyhow::Result<()> {
    for n in notes {
        if !n.start.is_finite() || !n.length.is_finite() || n.length <= 0.0 {
            anyhow::bail!(
                "a note needs a finite start and a length above 0, not start {} length {}",
                n.start,
                n.length
            );
        }
        check_clip_beat("a note", n.start)?;
        check_clip_beat("the end of a note", n.start + n.length)?;
        if n.pitch > 127 || n.velocity.0 > 127 {
            anyhow::bail!(
                "a note's pitch and velocity go up to 127, not pitch {} velocity {}",
                n.pitch,
                n.velocity.0
            );
        }
    }
    Ok(())
}

impl Clip {
    /// About how many bytes the clip holds that `before` (the same clip in
    /// an earlier state) does not share with it: of its notes, the runs it
    /// does not share (see [`Notes`]).
    fn weight_over(&self, before: Option<&Clip>) -> usize {
        use std::mem::size_of;
        size_of::<Clip>()
            + match &self.content {
                ClipContent::Midi { notes, controls } => {
                    let was = match before.map(|c| &c.content) {
                        Some(ClipContent::Midi { notes, .. }) => Some(notes),
                        _ => None,
                    };
                    notes.weight_over(was) + controls.capacity() * size_of::<Control>()
                }
                // Its data, media and signals are shared behind `Arc`s.
                ClipContent::Audio { .. } | ClipContent::Custom(_) | ClipContent::Nest { .. } => 0,
            }
    }
}

/// Finds the items of an earlier list by a key (an id), for a later list
/// walked in order. An edit changes a few places, so the two lists mostly
/// line up: it looks at the places after the last one found first, then
/// through the whole list, and makes a map only when many are not where
/// they were. Every edit compares states (for the undo history, the engine
/// and the change events), so this stays quick for a part of thousands of
/// clips.
pub(crate) struct ByKey<'a, T, K, F = fn(&T) -> K> {
    old: &'a [T],
    key: F,
    at: usize,
    misses: usize,
    map: Option<std::collections::HashMap<K, usize>>,
}

impl<'a, T, K: Eq + std::hash::Hash + Copy, F: Fn(&T) -> K> ByKey<'a, T, K, F> {
    pub(crate) fn new(old: &'a [T], key: F) -> Self {
        Self { old, key, at: 0, misses: 0, map: None }
    }

    /// Where the item with this key is in the earlier list.
    pub(crate) fn position(&mut self, key: K) -> Option<usize> {
        let of = &self.key;
        let near = self.at..(self.at + 4).min(self.old.len());
        let found = match near.clone().find(|&k| of(&self.old[k]) == key) {
            Some(k) => Some(k),
            None if self.map.is_none() && self.misses < 8 => {
                self.misses += 1;
                self.old.iter().position(|x| of(x) == key)
            }
            None => {
                let old = self.old;
                let map = self
                    .map
                    .get_or_insert_with(|| old.iter().enumerate().map(|(i, x)| (of(x), i)).collect());
                map.get(&key).copied()
            }
        };
        let k = found?;
        self.at = k + 1;
        Some(k)
    }

    /// The item with this key in the earlier list.
    pub(crate) fn find(&mut self, key: K) -> Option<&'a T> {
        let old = self.old;
        self.position(key).map(|k| &old[k])
    }
}

/// [`ByKey`] for lists of items with ids.
pub(crate) type ById<'a, T> = ByKey<'a, Arc<T>, Id>;

/// Where a part's clips may differ from `before` (the same part in another
/// state, or `None` for a new part): `before`'s clips in that stretch, and
/// the places of `clips` in it. Every clip outside it is the very same in
/// both, found by the runs they share (see [`Clips::changed`]).
pub(crate) fn changed_clips<'a>(
    before: Option<&'a Clips>,
    clips: &Clips,
) -> (Vec<&'a Arc<Clip>>, std::ops::Range<usize>) {
    match before {
        Some(before) => {
            let (old, new) = clips.changed(before);
            (before.range(old).collect(), new)
        }
        None => (Vec::new(), 0..clips.len()),
    }
}

/// Give every note of a list that has no id, or the id of a note before it,
/// the next free one. Returns whether any changed. The same notes are always
/// given the same ids, so a state written without them (an older file, a
/// step of the undo history) comes back with the ids it had.
pub(crate) fn name_notes(notes: &mut Notes) -> bool {
    let unnamed = notes.unnamed();
    if unnamed.is_empty() {
        return false;
    }
    // Past every id there is, so no id given clashes with one further on.
    let next = notes.iter().map(|n| n.id).max().unwrap_or(0) + 1;
    for (i, id) in unnamed.into_iter().zip(next..) {
        notes[i].id = id;
    }
    true
}

/// Automation of one of a part's settings, or of a parameter of one of its devices.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Lane {
    pub id: Id,
    pub target: Target,
    /// A lane that is off keeps its points but does not move its target.
    pub enabled: bool,
    /// `(beat, value)` in the target's own units, sorted by beat. Values are
    /// joined by straight lines; before the first point and after the last
    /// the nearest value holds.
    pub points: Vec<(f64, f64)>,
    /// How the curve goes from a point to the next where it does not go in
    /// a straight line, by the beat of the point it leaves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shapes: Vec<Segment>,
    /// For a state lane: the states its device takes. The value of a
    /// point is the index of one of them, and it holds up to the next
    /// point (see [`Target::State`]).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<Arc<LaneState>>,
}

/// One of the states a state lane gives its device: a whole saved state,
/// a request that changes it (an LV2 property set to a file), parameter
/// values, a program change, or some of these together. A state the device
/// takes on its audio thread (parameters, a program, a request its
/// controller can prepare) lands on the point's frame; a whole saved state
/// is loaded on the main thread. See the explanation of state lanes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct LaneState {
    /// The name the lane shows for it.
    pub name: String,
    /// The plugin's whole saved state, base64 encoded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// Parameter values by key.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub params: BTreeMap<String, f64>,
    /// A request to the device, as `paw.api.device_call` makes it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub call: Option<StateCall>,
    /// A program change, 0 to 127, with its bank when one is given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub program: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bank: Option<u16>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct StateCall {
    pub method: String,
    pub data: String,
}

/// The shape of the stretch of a lane from one point to the next.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Segment {
    /// The beat of the point the stretch leaves from.
    pub beat: f64,
    pub shape: Shape,
    /// For a smooth stretch, -1 to 1: above 0 it moves early and settles,
    /// below 0 it waits and then moves.
    #[serde(default)]
    pub tension: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Shape {
    Linear,
    /// The value holds and jumps at the next point.
    Hold,
    /// An S curve, bent by the tension.
    Smooth,
}

/// How many straight pieces a smooth stretch is played as.
const SMOOTH_PIECES: usize = 32;

/// Where a smooth stretch is `t` of the way along, 0 to 1.
pub(crate) fn smooth(t: f64, tension: f64) -> f64 {
    let t = t.clamp(0.0, 1.0);
    let t = t.powf(4f64.powf(-tension.clamp(-1.0, 1.0)));
    t * t * (3.0 - 2.0 * t)
}

impl Lane {
    /// The points as they are played: joined by straight lines, a held
    /// stretch as a jump at the next point and a smooth one as many short
    /// lines. The points themselves when every stretch is straight.
    pub(crate) fn played(&self) -> std::borrow::Cow<'_, [(f64, f64)]> {
        // A state lane has no curve: each state holds to the next point.
        let states = matches!(self.target, Target::State { .. });
        if self.shapes.is_empty() && !states {
            return std::borrow::Cow::Borrowed(&self.points);
        }
        let hold = Segment {
            beat: 0.0,
            shape: Shape::Hold,
            tension: 0.0,
        };
        let mut out = Vec::with_capacity(self.points.len() * 2);
        for (i, &(beat, value)) in self.points.iter().enumerate() {
            out.push((beat, value));
            let Some(&(next, to)) = self.points.get(i + 1) else { break };
            let seg = if states {
                &hold
            } else {
                let Some(seg) = self.shapes.iter().find(|s| s.beat == beat) else { continue };
                seg
            };
            match seg.shape {
                Shape::Linear => {}
                Shape::Hold => out.push((next, value)),
                Shape::Smooth => {
                    for k in 1..SMOOTH_PIECES {
                        let t = k as f64 / SMOOTH_PIECES as f64;
                        out.push((beat + (next - beat) * t, value + (to - value) * smooth(t, seg.tension)));
                    }
                }
            }
        }
        std::borrow::Cow::Owned(out)
    }

    /// The value the lane plays at a beat: on the curve between two
    /// points, the nearest point's value before the first and after the
    /// last. 0 for a lane with no points.
    pub(crate) fn value_at(&self, beat: f64) -> f64 {
        let played = self.played();
        let Some(&(first_beat, first)) = played.first() else {
            return 0.0;
        };
        if beat <= first_beat {
            return first;
        }
        for pair in played.windows(2) {
            let ((b0, v0), (b1, v1)) = (pair[0], pair[1]);
            if beat <= b1 {
                return if b1 > b0 { v0 + (v1 - v0) * (beat - b0) / (b1 - b0) } else { v1 };
            }
        }
        played.last().map_or(0.0, |p| p.1)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Target {
    /// The part's fader, in dB.
    Volume,
    /// The part's pan, -1 to 1.
    Pan,
    /// A parameter, by key, of a device on the same part.
    Param { device: Id, param: String },
    /// The state of a device on the same part: a lane of states, whose
    /// points each name one of the lane's [`Lane::states`] and hold it up
    /// to the next point, with no curve between.
    State { device: Id },
    /// A macro of the part's chain, by its node id: 0 to 1.
    Macro { node: Id },
}

impl Target {
    pub(crate) fn device(&self) -> Option<Id> {
        match self {
            Target::Param { device, .. } | Target::State { device } => Some(*device),
            _ => None,
        }
    }
}

impl Project {
    /// Give the notes that have none an id (see `Note::id`), looking only at
    /// the clips that are not the very same as in `before` (the state the
    /// last naming saw), and touching only those that need it.
    pub(crate) fn name_notes(&mut self, before: &Project) -> bool {
        self.name_notes_since(&before.parts, &before.master)
    }

    /// [`name_notes`](Self::name_notes), with only the parts of `before`.
    pub(crate) fn name_notes_since(&mut self, before: &[Arc<Part>], master: &Arc<Part>) -> bool {
        let mut named = false;
        let mut old_parts = ById::new(before, |t: &Arc<Part>| t.id);
        let parts = self.parts.iter_mut().chain(std::iter::once(&mut self.master));
        for part in parts {
            let old = if part.id == master.id {
                Some(master)
            } else {
                old_parts.find(part.id)
            };
            if old.is_some_and(|o| Arc::ptr_eq(o, part)) {
                continue;
            }
            let (old_clips, places) = changed_clips(old.map(|o| &o.clips), &part.clips);
            let mut old_clips = ByKey::new(&old_clips[..], |c: &&Arc<Clip>| c.id);
            // The places of the clips that this state changed and that have
            // notes to name.
            let needs: Vec<usize> = part
                .clips
                .range(places.clone())
                .zip(places)
                .map(|(c, i)| (i, c))
                .filter(|(_, c)| match &c.content {
                    _ if old_clips.find(c.id).is_some_and(|o| Arc::ptr_eq(o, *c)) => false,
                    ClipContent::Midi { notes, .. } => !notes.unnamed().is_empty(),
                    _ => false,
                })
                .map(|(i, _)| i)
                .collect();
            if needs.is_empty() {
                continue;
            }
            let clips = &mut Arc::make_mut(part).clips;
            for i in needs {
                if let ClipContent::Midi { notes, .. } = &mut Arc::make_mut(&mut clips[i]).content {
                    named |= name_notes(notes);
                }
            }
        }
        named
    }

    /// About how many bytes this project holds that `before` does not
    /// share with it: what keeping it as a step of the undo history costs.
    pub(crate) fn weight_over(before: &Project, project: &Project) -> usize {
        use std::mem::size_of;
        let mut old = ById::new(&before.parts, |t: &Arc<Part>| t.id);
        let mut bytes = 0;
        for part in project.all_parts() {
            let was = if part.id == before.master.id {
                Some(&before.master)
            } else {
                old.find(part.id)
            };
            if was.is_some_and(|w| Arc::ptr_eq(w, part)) {
                continue;
            }
            bytes += size_of::<Part>();
            bytes += part.clips.weight_over(was.map(|w| &w.clips));
            let (old_clips, places) = changed_clips(was.map(|w| &w.clips), &part.clips);
            let mut clips = ByKey::new(&old_clips[..], |c: &&Arc<Clip>| c.id);
            for clip in part.clips.range(places) {
                let was = clips.find(clip.id);
                if !was.is_some_and(|c| Arc::ptr_eq(c, clip)) {
                    bytes += clip.weight_over(was.map(|c| &***c));
                }
            }
            let mut devices = ById::new(was.map_or(&[][..], |w| w.devices()), |d: &Arc<DeviceInst>| d.id);
            for device in part.devices() {
                if !devices.find(device.id).is_some_and(|d| Arc::ptr_eq(d, device)) {
                    bytes += size_of::<DeviceInst>()
                        + device.state.as_ref().map_or(0, String::len)
                        + device.params.len() * 48;
                }
            }
            bytes += part.lanes.iter().map(|l| l.points.len() * 16).sum::<usize>();
        }
        bytes
    }

    /// Every part including the master part, which comes last.
    pub(crate) fn all_parts(&self) -> impl Iterator<Item = &Arc<Part>> {
        self.parts.iter().chain(std::iter::once(&self.master))
    }

    pub(crate) fn part(&self, id: Id) -> Option<&Arc<Part>> {
        self.all_parts().find(|t| t.id == id)
    }

    pub(crate) fn part_mut(&mut self, id: Id) -> Option<&mut Part> {
        let part = if id == self.master.id {
            &mut self.master
        } else {
            self.parts.iter_mut().find(|t| t.id == id)?
        };
        Some(Arc::make_mut(part))
    }

    /// The part that holds a device, and the device's position in its chain.
    pub(crate) fn find_device(&self, id: Id) -> Option<(Id, usize)> {
        self.all_parts()
            .find_map(|t| t.devices().iter().position(|d| d.id == id).map(|i| (t.id, i)))
    }

    /// The part that holds an automation lane, and the lane's index on it.
    pub(crate) fn find_lane(&self, id: Id) -> Option<(Id, usize)> {
        self.all_parts()
            .find_map(|t| t.lanes.iter().position(|l| l.id == id).map(|i| (t.id, i)))
    }

    pub(crate) fn lane(&self, id: Id) -> Option<&Arc<Lane>> {
        let (part, index) = self.find_lane(id)?;
        Some(&self.part(part)?.lanes[index])
    }

    pub(crate) fn lane_mut(&mut self, id: Id) -> Option<&mut Lane> {
        let (part, index) = self.find_lane(id)?;
        Some(Arc::make_mut(&mut self.part_mut(part)?.lanes[index]))
    }

    /// The part that holds a clip, and the clip's index on it.
    ///
    /// Where the clip was last found is looked at first, and the places
    /// beside it (a clip taken out or put in before it moves it by one).
    /// Only when it is not there are all the clips looked through, and the
    /// place of each is remembered.
    pub(crate) fn find_clip(&self, id: Id) -> Option<(Id, usize)> {
        let mut places = self.places.0.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&(part, index)) = places.get(&id)
            && let Some(t) = self.part(part)
        {
            let near = [index, index.wrapping_sub(1), index + 1];
            if let Some(&at) = near.iter().find(|&&i| t.clips.get(i).is_some_and(|c| c.id == id)) {
                places.insert(id, (part, at));
                return Some((part, at));
            }
        }
        places.clear();
        let mut found = None;
        for t in self.all_parts() {
            for (i, c) in t.clips.iter().enumerate() {
                places.insert(c.id, (t.id, i));
                if c.id == id && found.is_none() {
                    found = Some((t.id, i));
                }
            }
        }
        found
    }

    /// Remember where a clip is, having just put it there.
    pub(crate) fn found_clip(&self, id: Id, part: Id, index: usize) {
        let mut places = self.places.0.lock().unwrap_or_else(|e| e.into_inner());
        places.insert(id, (part, index));
    }

    pub(crate) fn device(&self, id: Id) -> Option<&Arc<DeviceInst>> {
        let (part, index) = self.find_device(id)?;
        Some(&self.part(part)?.devices()[index])
    }

    /// A clip on the timeline or off it, for cues.
    pub(crate) fn clip(&self, id: Id) -> Option<&Arc<Clip>> {
        if let Some((part, index)) = self.find_clip(id) {
            return Some(&self.part(part)?.clips[index]);
        }
        let (part, index) = self.find_cue_clip(id)?;
        Some(&self.part(part)?.cues[index])
    }

    /// The part that holds a clip off the timeline, and the clip's index
    /// among its cue clips.
    pub(crate) fn find_cue_clip(&self, id: Id) -> Option<(Id, usize)> {
        self.all_parts()
            .find_map(|t| t.cues.iter().position(|c| c.id == id).map(|i| (t.id, i)))
    }


    pub(crate) fn device_mut(&mut self, id: Id) -> Option<&mut DeviceInst> {
        let (part, index) = self.find_device(id)?;
        Some(Arc::make_mut(self.part_mut(part)?.devices_in_place_mut().get_mut(index)?))
    }

    /// A clip on the timeline or off it, to change.
    pub(crate) fn clip_mut(&mut self, id: Id) -> Option<&mut Clip> {
        if let Some((part, index)) = self.find_clip(id) {
            return Some(Arc::make_mut(&mut self.part_mut(part)?.clips[index]));
        }
        let (part, index) = self.find_cue_clip(id)?;
        Some(Arc::make_mut(&mut self.part_mut(part)?.cues[index]))
    }

    // The lookups of an edit: each gives an error with the text that Lua
    // sees when the thing is not there.

    /// Part `id`, to change, or the error "no part `id`".
    pub(crate) fn part_in(&mut self, id: Id) -> anyhow::Result<&mut Part> {
        self.part_mut(id).ok_or_else(|| anyhow::anyhow!("no part {id}"))
    }

    /// Clip `id`, to change, or the error "no clip `id`".
    pub(crate) fn clip_in(&mut self, id: Id) -> anyhow::Result<&mut Clip> {
        self.clip_mut(id).ok_or_else(|| anyhow::anyhow!("no clip {id}"))
    }

    /// Device `id`, to change, or the error "no device `id`".
    pub(crate) fn device_in(&mut self, id: Id) -> anyhow::Result<&mut DeviceInst> {
        self.device_mut(id).ok_or_else(|| anyhow::anyhow!("no device {id}"))
    }

    /// The parts of the circle of sound that routing `from` into `to` would
    /// make: `to`, each part that it feeds on the way, and `from`. `None` when
    /// the route makes no circle. A part feeds its output, its sends, the
    /// targets of its devices' output pairs and each part with a device
    /// that listens to it.
    pub(crate) fn loop_path(&self, from: Id, to: Id) -> Option<Vec<Id>> {
        let parts: std::collections::HashMap<Id, &Part> = self.parts.iter().map(|t| (t.id, &**t)).collect();
        let feeds = self.feeds();
        let mut before: std::collections::HashMap<Id, Id> = std::collections::HashMap::new();
        let mut seen = std::collections::HashSet::from([to]);
        let mut queue = std::collections::VecDeque::from([to]);
        while let Some(id) = queue.pop_front() {
            if id == from {
                let mut path = vec![from];
                let mut at = from;
                while let Some(&previous) = before.get(&at) {
                    path.push(previous);
                    at = previous;
                }
                path.reverse();
                return Some(path);
            }
            if id == self.master.id {
                continue;
            }
            let mut next: Vec<Id> = Vec::new();
            if let Some(t) = parts.get(&id) {
                next.extend(feeds.get(&id).into_iter().flatten());
                next.extend(t.devices().iter().flat_map(|d| d.outputs.values()));
            }
            next.extend(self.all_parts().filter(|t| t.devices().iter().any(|d| d.sidechain == Some(id))).map(|t| t.id));
            for part in next {
                if seen.insert(part) {
                    before.insert(part, id);
                    queue.push_back(part);
                }
            }
        }
        None
    }

    /// Why paw refuses to route `from` into `to`, by the names of the
    /// parts: `Reverb into Bass makes a loop: Bass, Reverb, Bass`. `None`
    /// when the route makes no loop.
    pub(crate) fn loop_refusal(&self, from: Id, to: Id) -> Option<String> {
        let path = self.loop_path(from, to)?;
        let name = |id: Id| self.part(id).map_or_else(|| format!("part {id}"), |t| t.name.clone());
        let mut names: Vec<String> = path.iter().map(|id| name(*id)).collect();
        names.push(name(to));
        Some(format!("{} into {} makes a loop: {}", name(from), name(to), names.join(", ")))
    }

    /// The largest id in use.
    pub(crate) fn max_id(&self) -> Id {
        let mut max = 0;
        self.ids(&mut |_, id| max = max.max(id));
        max
    }

    /// The tempo map, for converting between beats, seconds and bars.
    pub(crate) fn tempo_map(&self) -> &Arc<TempoMap> {
        &self.map
    }

    /// A hash of the tempo and signature points: the same points give the
    /// same stamp, so an undo gives the old stamp back. 53 bits, so that
    /// Lua holds it exactly.
    pub(crate) fn tempo_stamp(&self) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hash = std::collections::hash_map::DefaultHasher::new();
        (self.tempo.to_bits(), self.tempo_ramp, self.sig_num, self.sig_den).hash(&mut hash);
        for c in &self.tempo_changes {
            (c.beat.to_bits(), c.bpm.to_bits(), c.ramp).hash(&mut hash);
        }
        // Between the two lists, so that a tempo point never reads as a signature.
        u8::MAX.hash(&mut hash);
        for c in &self.sig_changes {
            (c.beat.to_bits(), c.num, c.den).hash(&mut hash);
        }
        hash.finish() >> 11
    }

    /// Every tempo point, the start's first.
    pub(crate) fn tempo_points(&self) -> Vec<TempoPoint> {
        let first = TempoPoint {
            beat: 0.0,
            bpm: self.tempo,
            ramp: self.tempo_ramp,
        };
        std::iter::once(first)
            .chain(self.tempo_changes.iter().map(|c| TempoPoint {
                beat: c.beat,
                bpm: c.bpm,
                ramp: c.ramp,
            }))
            .collect()
    }

    /// Every signature point, the start's first.
    pub(crate) fn sig_points(&self) -> Vec<SigPoint> {
        let first = SigPoint {
            beat: 0.0,
            num: self.sig_num,
            den: self.sig_den,
        };
        std::iter::once(first)
            .chain(self.sig_changes.iter().map(|c| SigPoint {
                beat: c.beat,
                num: c.num,
                den: c.den,
            }))
            .collect()
    }

    /// Build the map again from the tempo and signature fields, after they
    /// were set or read from a file, and tidy the fields as the map has them.
    pub(crate) fn refresh_tempo(&mut self) {
        let map = TempoMap::new(&self.tempo_points(), &self.sig_points());
        self.set_tempo_map(map);
    }

    /// Take the tempo and signature points of `map`.
    pub(crate) fn set_tempo_map(&mut self, map: TempoMap) {
        let mut tempos = map.tempos();
        let first = tempos.next().expect("a map has a first tempo");
        self.tempo = first.bpm;
        self.tempo_ramp = first.ramp;
        self.tempo_changes = tempos
            .map(|p| TempoChange {
                beat: p.beat,
                bpm: p.bpm,
                ramp: p.ramp,
            })
            .collect();
        let mut sigs = map.signatures();
        let first = sigs.next().expect("a map has a first signature");
        (self.sig_num, self.sig_den) = (first.num, first.den);
        self.sig_changes = sigs
            .map(|p| SigChange {
                beat: p.beat,
                num: p.num,
                den: p.den,
            })
            .collect();
        self.map = Arc::new(map);
    }

    /// Change to a new tempo map, moving audio clips as their timebase
    /// says: each keeps its length (and fades) in seconds, and its start in
    /// seconds or in beats. MIDI clips and automation stay on their beats.
    /// A block of a subproject with a tempo of its own keeps its start on
    /// its beat and its length in seconds. A song mark that holds a time
    /// gets its beat in the new map.
    pub(crate) fn retime(&mut self, map: TempoMap) {
        let old = self.map.clone();
        self.fit_own_tempo_blocks(&old, &map);
        let parts = std::iter::once(&mut self.master).chain(self.parts.iter_mut());
        for part in parts {
            let audio = |c: &Arc<Clip>| matches!(c.content, ClipContent::Audio { .. });
            if !part.clips.iter().any(audio) {
                continue;
            }
            for clip in Arc::make_mut(part).clips.iter_mut().filter(|c| audio(c)) {
                let s0 = old.seconds(clip.start);
                let s1 = old.seconds(clip.start + clip.length);
                if clip.timebase == Some(Timebase::Stretch) {
                    // Everything stays on its beats; the sound is stretched
                    // as much more as the clip now lasts longer.
                    let now = map.seconds_between(clip.start, clip.start + clip.length);
                    let (lo, hi) = crate::stretch::RATIO_RANGE;
                    let stretch = (clip.stretch.0 * now / (s1 - s0)).clamp(lo, hi);
                    if (stretch - clip.stretch.0).abs() > 1e-12 {
                        Arc::make_mut(clip).stretch = Factor(stretch);
                    }
                    continue;
                }
                let fade_in = old.seconds(clip.start + clip.fade_in) - s0;
                let fade_out = s1 - old.seconds(clip.start + clip.length - clip.fade_out);
                let start = match clip.timebase.unwrap_or_default() {
                    Timebase::Time => map.beat(s0).max(0.0),
                    Timebase::Beats | Timebase::Stretch => clip.start,
                };
                let n0 = map.seconds(start);
                let end = map.beat(n0 + (s1 - s0));
                let moved = (
                    start,
                    end - start,
                    if clip.fade_in > 0.0 {
                        map.beat(n0 + fade_in) - start
                    } else {
                        0.0
                    },
                    if clip.fade_out > 0.0 {
                        end - map.beat(n0 + (s1 - s0) - fade_out)
                    } else {
                        0.0
                    },
                );
                let same = |a: f64, b: f64| (a - b).abs() < 1e-12;
                if !(same(moved.0, clip.start)
                    && same(moved.1, clip.length)
                    && same(moved.2, clip.fade_in)
                    && same(moved.3, clip.fade_out))
                {
                    // What repeats keeps its length in seconds as the sound does.
                    let repeat = clip.loop_length.map(|beats| {
                        let seconds = old.seconds_between(clip.start, clip.start + beats);
                        (map.beat(n0 + seconds) - start, beats)
                    });
                    let c = Arc::make_mut(clip);
                    (c.start, c.length, c.fade_in, c.fade_out) = moved;
                    if let Some((length, beats)) = repeat {
                        c.loop_start *= length / beats;
                        c.loop_length = Some(length);
                    }
                }
            }
        }
        self.markings.hold(&map);
        self.set_tempo_map(map);
    }

    /// Whether the map was built from the fields as they are now.
    pub(crate) fn tempo_is_current(&self) -> bool {
        let m = &self.map;
        m.tempos().eq(self.tempo_points()) && m.signatures().eq(self.sig_points())
    }

    /// Where the song's last clip ends, in beats.
    pub(crate) fn end(&self) -> f64 {
        self.all_parts()
            .filter(|t| t.nest.is_none())
            .flat_map(|t| t.clips.iter().map(|c| c.start + c.length))
            .fold(0.0, f64::max)
    }

    /// Check what a project file holds against what the editing calls allow,
    /// so that a damaged or hand-made file cannot load into a state the rest
    /// of the program does not expect: a tempo of 0 (renders that never
    /// end), two things with one id, routing loops, numbers out of range.
    pub(crate) fn validate(&self) -> anyhow::Result<()> {
        self.check_tempo_and_signature()?;
        self.check_master_and_ids()?;
        let parts: std::collections::HashMap<Id, &Part> =
            self.all_parts().map(|t| (t.id, &**t)).collect();
        let routes = graph::Routes::of(self);
        for t in self.all_parts() {
            check_part(t, &parts, &routes, self.master.id)?;
            t.check_lanes()?;
            for clip in t.clips.iter().chain(&t.cues) {
                if let Some(takes) = &clip.takes {
                    anyhow::Context::with_context(takes.check(clip.content.kind()), || format!("the takes of clip {}", clip.name))?;
                }
            }
        }
        self.check_routing_loops(&parts)?;
        self.check_links()?;
        self.check_linked_racks()?;
        self.check_markings()?;
        nest::check(self)
    }

    /// Each linked rack in a chain names a definition of the project.
    fn check_linked_racks(&self) -> anyhow::Result<()> {
        for (owner, chain) in self.chains() {
            for (split, of) in chain.root.linked().into_iter().map(|(split, link)| (split, link.of)) {
                if self.rack(of).is_none() {
                    let name = self.owner(owner).map_or("?", |t| t.name.as_str());
                    anyhow::bail!(
                        "the part {name} links the rack {of} in its split {split}, which the project does not have: look in the racks.json of the song folder that the part came from"
                    );
                }
            }
        }
        Ok(())
    }

    /// The tempo, the tempo changes and the time signatures are in range.
    fn check_tempo_and_signature(&self) -> anyhow::Result<()> {
        check_range("the tempo", self.tempo, 1.0, 999.0)?;
        for c in &self.tempo_changes {
            check_range("a tempo change's tempo", c.bpm, 1.0, 999.0)?;
            check_range("a tempo change's beat", c.beat, 0.0, 1e9)?;
        }
        for c in &self.sig_changes {
            check_range("a signature change's beat", c.beat, 0.0, 1e9)?;
            check_range("a signature's numerator", c.num as f64, 1.0, 64.0)?;
            check_range("a signature's denominator", c.den as f64, 1.0, 64.0)?;
        }
        check_range(
            "the time signature's numerator",
            self.sig_num as f64,
            1.0,
            64.0,
        )?;
        check_range(
            "the time signature's denominator",
            self.sig_den as f64,
            1.0,
            64.0,
        )?;
        Ok(())
    }

    /// The master has no output and no sends, and no two things have one id.
    fn check_master_and_ids(&self) -> anyhow::Result<()> {
        use anyhow::bail;
        if graph::Routes::of(self).output_wire(self.master.id).is_some() || self.master.send_nodes().next().is_some() {
            bail!("the master part must have no output or sends");
        }
        let mut ids = std::collections::HashSet::new();
        let mut twice = None;
        for t in self.all_parts() {
            t.ids(&mut |field, id| {
                if !field.own {
                    return;
                }
                let lane_on_nest = matches!(field.kind, IdKind::ClipLane | IdKind::Take) && self.nests.contains_key(&NestId(id));
                if !ids.insert(id) || lane_on_nest {
                    twice.get_or_insert(id);
                }
            });
        }
        if let Some(id) = twice {
            bail!("id {id} is used twice");
        }
        Ok(())
    }

    /// Routing must not go round in a circle: a depth-first walk along
    /// outputs and sends that never comes back to a part on its own path.
    fn check_routing_loops(
        &self,
        parts: &std::collections::HashMap<Id, &Part>,
    ) -> anyhow::Result<()> {
        use anyhow::bail;
        let feeds = self.feeds();
        let mut state: std::collections::HashMap<Id, u8> = std::collections::HashMap::new();
        for start in &self.parts {
            if state.contains_key(&start.id) {
                continue;
            }
            let mut stack: Vec<(Id, usize)> = vec![(start.id, 0)];
            state.insert(start.id, 1);
            while let Some(&mut (id, ref mut next)) = stack.last_mut() {
                let t = parts[&id];
                let targets = feeds.get(&id).map_or(&[][..], Vec::as_slice);
                match targets.get(*next) {
                    Some(&to) => {
                        *next += 1;
                        match state.get(&to) {
                            Some(1) => bail!("part {} ({}) is routed in a loop", t.id, t.name),
                            Some(_) => {}
                            None => {
                                state.insert(to, 1);
                                stack.push((to, 0));
                            }
                        }
                    }
                    None => {
                        state.insert(id, 2);
                        stack.pop();
                    }
                }
            }
        }
        Ok(())
    }
}

fn check_range(what: &str, v: f64, lo: f64, hi: f64) -> anyhow::Result<()> {
    if !(lo..=hi).contains(&v) {
        anyhow::bail!("{what} is {v}, which is outside {lo} to {hi}");
    }
    Ok(())
}

/// One part: its levels, routing, devices, clips and lanes.
fn check_part(t: &Part, parts: &std::collections::HashMap<Id, &Part>, routes: &graph::Routes, master: Id) -> anyhow::Result<()> {
    use anyhow::bail;
    let name = format!("part {} ({})", t.id, t.name);
    check_range(&format!("the volume of {name}"), t.volume(), -120.0, 24.0)?;
    check_range(&format!("the pan of {name}"), t.pan(), -1.0, 1.0)?;
    let sends = routes.sends(t);
    let output = routes.output_wire(t.id).filter(|o| *o == t.id || !parts.contains_key(o));
    if let Some(target) = output.iter().chain(sends.iter().map(|s| &s.target).filter(|s| **s == master || **s == t.id)).next() {
        bail!("{name} is routed to part {target}, which it cannot be");
    }
    if let Some(wire) = t.graph.wires.iter().find(|w| !t.graph.owns(&w.to)) {
        bail!("{name} keeps a wire that ends in another part: {wire:?}");
    }
    if let Some(group) = t.parent.filter(|g| !parts.contains_key(g)) {
        bail!("{name} is in the group {group}, which the project does not have");
    }
    for d in t.devices() {
        let mut heard = d.sidechain.iter().chain(d.outputs.values());
        if let Some(other) = heard.find(|p| !parts.contains_key(p)) {
            bail!("device {} of {name} is routed to part {other}, which the project does not have", d.id);
        }
    }
    for s in &sends {
        check_range(&format!("a send level of {name}"), s.level, -120.0, 24.0)?;
    }
    for d in t.devices() {
        if let Some((key, v)) = d.params.iter().find(|(_, v)| !v.is_finite()) {
            bail!("parameter {key} of device {} is {v}", d.id);
        }
    }
    if t.cues.iter().any(|c| c.start != 0.0) {
        bail!("{name} has a clip off the timeline that does not start at 0");
    }
    for c in t.clips.iter().chain(&t.cues) {
        check_clip(c)?;
    }
    for l in &t.lanes {
        check_lane(t, l)?;
    }
    Ok(())
}

/// One clip: its place, its content and its loop.
fn check_clip(c: &Clip) -> anyhow::Result<()> {
    use anyhow::{Context, bail};
    if !c.start.is_finite() || c.start < 0.0 || !c.length.is_finite() || c.length <= 0.0 {
        bail!(
            "clip {} starts at {} and is {} long: it needs a start of at least 0 and a length above 0",
            c.id,
            c.start,
            c.length
        );
    }
    check_clip_beat(&format!("the end of clip {}", c.id), c.length)?;
    match &c.content {
        ClipContent::Midi { notes, controls } => {
            if let Some((control, problem)) = controls
                .iter()
                .find_map(|c| c.problem().map(|problem| (c, problem)))
            {
                bail!(
                    "clip {} holds a controller move {control:?}: {problem}",
                    c.id
                );
            }
            check_notes(notes.iter()).with_context(|| format!("clip {}", c.id))?;
        }
        ClipContent::Audio { offset, gain, .. } => {
            if !offset.is_finite() || *offset < 0.0 {
                bail!("audio clip {} has offset {offset}", c.id);
            }
            check_range(&format!("the gain of clip {}", c.id), *gain, -120.0, 24.0)?;
            let (lo, hi) = crate::stretch::RATIO_RANGE;
            check_range(&format!("the stretch of clip {}", c.id), c.stretch.0, lo, hi)?;
            let most = crate::stretch::PITCH_RANGE;
            check_range(&format!("the pitch of clip {}", c.id), c.pitch, -most, most)?;
            if let Some(bpm) = c.source_tempo {
                check_range(&format!("the tempo of clip {}", c.id), bpm, 1.0, 999.0)?;
            }
            let finite = c
                .warp
                .iter()
                .all(|m| m.source.is_finite() && m.target.is_finite());
            let ordered = c
                .warp
                .windows(2)
                .all(|w| w[1].source > w[0].source && w[1].target > w[0].target);
            if !finite || !ordered {
                bail!("the warp markers of clip {} are out of order", c.id);
            }
        }
        ClipContent::Custom(custom) => {
            if !custom.offset.is_finite() {
                bail!("{} clip {} has offset {}", custom.kind, c.id, custom.offset);
            }
        }
        ClipContent::Nest { offset, .. } => {
            if !offset.is_finite() || *offset < 0.0 {
                bail!("subproject clip {} has offset {offset}", c.id);
            }
        }
    }
    if let Some(length) = c.loop_length {
        let what = format!("the loop length of clip {}", c.id);
        check_range(&what, length, 1e-6, 1e9)?;
    }
    let what = format!("the loop start of clip {}", c.id);
    check_range(&what, c.loop_start, -1e9, 1e9)
}

/// One automation lane of part `t`: its points, shapes and target.
fn check_lane(t: &Part, l: &Lane) -> anyhow::Result<()> {
    use anyhow::bail;
    if l.points
        .iter()
        .any(|(b, v)| !b.is_finite() || !v.is_finite() || *b < 0.0)
    {
        bail!(
            "automation lane {} has a point that is not a finite beat and value",
            l.id
        );
    }
    if l.shapes.iter().any(|s| !s.beat.is_finite() || !s.tension.is_finite()) {
        bail!("automation lane {} has a shape that is not at a finite beat", l.id);
    }
    let limits = match &l.target {
        Target::Volume => Some((-120.0, 24.0)),
        Target::Pan => Some((-1.0, 1.0)),
        Target::Param { .. } => None,
        Target::State { .. } => Some((0.0, l.states.len().saturating_sub(1) as f64)),
        Target::Macro { node } => {
            if !t.chain().map(|c| &**c).is_some_and(|c| c.is_macro((*node).into())) {
                bail!("automation lane {} is for macro {node}, which is not in the chain of its part", l.id);
            }
            Some((0.0, 1.0))
        }
    };
    if let Some((lo, hi)) = limits {
        for (_, v) in &l.points {
            check_range(&format!("a point of automation lane {}", l.id), *v, lo, hi)?;
        }
    }
    if matches!(l.target, Target::State { .. }) && !l.points.is_empty() && l.states.is_empty() {
        bail!("state lane {} has points but no states", l.id);
    }
    if let Some(device) = l.target.device()
        && !t.devices().iter().any(|d| d.id == device)
    {
        bail!(
            "automation lane {} is for device {device}, which is not on its part",
            l.id
        );
    }
    Ok(())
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

    /// A project as files were written before parts had a height of their
    /// own and before anything could lie hidden before a clip's start.
    const OLD: &str = r#"{
        "name": "old", "tempo": 120.0, "sig_num": 4, "sig_den": 4,
        "master": { "id": 0, "name": "Master", "volume": 0.0, "pan": 0.0, "mute": false,
            "solo": false, "armed": false, "output": null, "sends": [], "devices": [],
            "clips": [], "color": null },
        "parts": [{ "id": 1, "name": "Keys", "volume": -3.0, "pan": 0.0, "mute": false,
            "solo": false, "armed": false, "output": null, "sends": [], "devices": [],
            "color": null,
            "clips": [{ "id": 2, "name": "riff", "start": 4.0, "length": 4.0, "muted": false,
                "content": { "kind": "midi",
                    "notes": [{ "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 90 }],
                    "controls": [{ "start": 0.5, "type": "cc", "number": 1, "value": 0.5 }] } }] }]
    }"#;

    #[test]
    fn an_old_project_loads_unchanged() {
        let project: Project = serde_json::from_str(OLD).expect("an old project loads");
        project.validate().expect("and is valid");
        let part = &project.parts[0];
        assert_eq!(
            part.height, None,
            "a part is as tall as the zoom makes it"
        );
        let ClipContent::Midi { notes, controls } = &part.clips[0].content else {
            panic!("a MIDI clip");
        };
        assert_eq!((notes.len(), controls.len()), (1, 1));
        let saved = serde_json::to_string(&project).unwrap();
        assert!(!saved.contains("height"), "and is saved as it was: {saved}");
    }

    fn gain(id: Id) -> DeviceInst {
        serde_json::from_value(serde_json::json!({ "id": id, "kind": "gain", "bypass": false, "params": {} })).unwrap()
    }

    #[test]
    fn a_route_group_or_side_chain_to_a_part_the_project_does_not_have_is_refused() {
        type BreakIt = fn(&mut Part);
        type BreakProject = fn(&mut Project);
        let mut project: Project = serde_json::from_str(OLD).unwrap();
        let send_to_itself: BreakProject = |p| p.set_sends(1, &[Send { target: 1, level: 0.0, pre: false }]);
        send_to_itself(&mut project);
        let error = project.validate().expect_err("a send to itself");
        assert_eq!(error.to_string(), "part 1 (Keys) is routed to part 1, which it cannot be");
        let cases: [(&str, BreakIt); 3] = [
            ("part 1 (Keys) is in the group 9, which the project does not have", |t| t.parent = Some(9)),
            ("device 5 of part 1 (Keys) is routed to part 9, which the project does not have", |t| {
                let mut device = gain(5);
                device.sidechain = Some(9);
                t.devices_mut().unwrap().push(Arc::new(device));
            }),
            ("device 5 of part 1 (Keys) is routed to part 9, which the project does not have", |t| {
                let mut device = gain(5);
                device.outputs.insert(2, 9);
                t.devices_mut().unwrap().push(Arc::new(device));
            }),
        ];
        for (want, break_it) in cases {
            let mut project: Project = serde_json::from_str(OLD).unwrap();
            break_it(Arc::make_mut(&mut project.parts[0]));
            let error = project.validate().expect_err(want);
            assert_eq!(error.to_string(), want);
        }
    }

    #[test]
    fn a_height_and_hidden_moves_are_kept() {
        let mut project: Project = serde_json::from_str(OLD).unwrap();
        let part = Arc::make_mut(&mut project.parts[0]);
        part.height = Some(2.5);
        let clip = Arc::make_mut(&mut part.clips[0]);
        if let ClipContent::Midi { notes, controls } = &mut clip.content {
            notes[0].start = -1.0;
            controls[0].start = -0.5;
        }
        project
            .validate()
            .expect("notes and moves before the start are allowed");
        let again: Project =
            serde_json::from_str(&serde_json::to_string(&project).unwrap()).unwrap();
        assert_eq!(again.parts[0].height, Some(2.5));
    }
}

#[cfg(test)]
mod tempo_tests {
    use super::*;

    #[test]
    fn one_tempo_saves_as_before() {
        let p = Project::default();
        let text = serde_json::to_value(&p).unwrap();
        let o = text.as_object().unwrap();
        assert!(!o.contains_key("tempo_changes") && !o.contains_key("sig_changes"));
        assert!(!o.contains_key("tempo_ramp") && !o.contains_key("map"));
        assert_eq!(o["tempo"], 120.0);
    }

    #[test]
    fn changes_load_into_the_map() {
        let mut v = serde_json::to_value(Project::default()).unwrap();
        v["tempo"] = 100.0.into();
        v["tempo_ramp"] = true.into();
        v["tempo_changes"] = serde_json::json!([{"beat": 8, "bpm": 50}, {"beat": 4, "bpm": 200}]);
        v["sig_changes"] = serde_json::json!([{"beat": 16, "num": 6, "den": 8}]);
        let mut p: Project = serde_json::from_value(v).unwrap();
        p.validate().unwrap();
        p.refresh_tempo();
        assert!(p.tempo_is_current());
        assert_eq!(p.tempo_changes[0].beat, 4.0, "kept in order");
        let m = p.tempo_map();
        // 100 to 200 over four beats, linear in time: 4 * 60 / 150 s.
        assert!((m.seconds(4.0) - 1.6).abs() < 1e-12);
        assert_eq!(m.signature(17.0), (6, 8));
        let back = serde_json::to_value(&p).unwrap();
        assert_eq!(back["tempo_changes"].as_array().unwrap().len(), 2);
    }
}

#[cfg(test)]
mod note_ids {
    use super::*;

    fn note(pitch: u8, id: u64) -> Note {
        Note { start: 0.0, length: 1.0, pitch, velocity: Velocity(100), meta: Map::new(), lyric: None, id, attr: None }
    }

    #[test]
    fn notes_without_an_id_get_the_next_free_ones_and_the_same_ones_again() {
        let mut notes = Notes::from(vec![note(60, 0), note(62, 0), note(64, 0)]);
        assert!(name_notes(&mut notes));
        assert_eq!(notes.iter().map(|n| n.id).collect::<Vec<_>>(), [1, 2, 3]);
        assert!(!name_notes(&mut notes), "named notes are left alone");
        let mut again = Notes::from(vec![note(60, 0), note(62, 0), note(64, 0)]);
        name_notes(&mut again);
        assert_eq!(again, notes, "the same notes, the same ids");
    }

    #[test]
    fn a_copy_next_to_its_original_gets_an_id_of_its_own() {
        let mut notes = Notes::from(vec![note(60, 7), note(60, 7), note(62, 3), note(65, 0)]);
        assert!(name_notes(&mut notes));
        assert_eq!(notes.iter().map(|n| n.id).collect::<Vec<_>>(), [7, 8, 3, 9]);
    }

    #[test]
    fn a_note_without_an_id_is_written_without_one() {
        let text = serde_json::to_string(&note(60, 0)).unwrap();
        assert!(!text.contains("\"id\""), "{text}");
        let back: Note = serde_json::from_str(&serde_json::to_string(&note(60, 4)).unwrap()).unwrap();
        assert_eq!(back.id, 4);
    }
}

#[cfg(test)]
mod by_key {
    use super::*;

    #[test]
    fn items_are_found_in_place_moved_added_and_removed() {
        let old: Vec<u64> = (1..=100).collect();
        // One removed (10), one added (500), one moved to the end (20).
        let mut new: Vec<u64> = old.iter().copied().filter(|&x| x != 10 && x != 20).collect();
        new.insert(50, 500);
        new.push(20);
        let mut by = ByKey::new(&old[..], |x: &u64| *x);
        let found: Vec<Option<usize>> = new.iter().map(|&x| by.position(x)).collect();
        for (x, at) in new.iter().zip(&found) {
            assert_eq!(*at, old.iter().position(|o| o == x), "{x}");
        }
        // Many out of place: a map is made, and still every one is found.
        let reversed: Vec<u64> = old.iter().rev().copied().collect();
        let mut by = ByKey::new(&old[..], |x: &u64| *x);
        assert!(reversed.iter().all(|&x| by.position(x) == Some(x as usize - 1)));
        assert!(by.map.is_some());
        assert_eq!(by.position(1000), None);
    }
}

#[cfg(test)]
mod lane_shapes {
    use paw_types::automation::value_at;

    use super::*;

    fn lane(shapes: Vec<Segment>) -> Lane {
        Lane { id: 1, target: Target::Volume, enabled: true, points: vec![(0.0, -12.0), (4.0, 0.0), (8.0, -6.0)], shapes, states: Vec::new() }
    }

    #[test]
    fn a_state_lane_holds_each_state_to_the_next_point() {
        let mut states = lane(Vec::new());
        states.target = Target::State { device: 7 };
        states.points = vec![(0.0, 0.0), (4.0, 1.0), (8.0, 0.0)];
        assert_eq!(value_at(&states.played(), 3.99), Some(0.0));
        assert_eq!(value_at(&states.played(), 4.0), Some(1.0));
        assert_eq!(value_at(&states.played(), 7.0), Some(1.0), "no curve between");
        assert_eq!(value_at(&states.played(), 9.0), Some(0.0));
    }

    #[test]
    fn a_held_stretch_jumps_at_the_next_point_and_a_smooth_one_eases() {
        let straight = lane(Vec::new());
        assert_eq!(value_at(&straight.played(), 2.0), Some(-6.0));
        let held = lane(vec![Segment { beat: 0.0, shape: Shape::Hold, tension: 0.0 }]);
        assert_eq!(value_at(&held.played(), 3.99), Some(-12.0));
        assert_eq!(value_at(&held.played(), 4.0), Some(0.0));
        assert_eq!(value_at(&held.played(), 6.0), Some(-3.0), "the next stretch is straight");
        let eased = lane(vec![Segment { beat: 0.0, shape: Shape::Smooth, tension: 0.0 }]);
        assert!((value_at(&eased.played(), 2.0).unwrap() + 6.0).abs() < 1e-9, "half way at the middle");
        assert!(value_at(&eased.played(), 0.5).unwrap() < -11.0, "slow to leave");
        let early = lane(vec![Segment { beat: 0.0, shape: Shape::Smooth, tension: 1.0 }]);
        assert!(value_at(&early.played(), 1.0).unwrap() > value_at(&eased.played(), 1.0).unwrap());
        let text = serde_json::to_string(&straight).unwrap();
        assert!(!text.contains("shapes"), "{text}");
        let back: Lane = serde_json::from_str(&serde_json::to_string(&held).unwrap()).unwrap();
        assert_eq!(back.shapes, held.shapes);
    }
}
