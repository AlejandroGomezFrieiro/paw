//! A part as the files keep it today: the fields of the mix are fields of
//! the part. [`Part`] keeps them in its part graph, and converts from and
//! to this record when serde reads or writes it.
//!
//! The output and the sends of a part are wires in the part graphs of
//! their targets. A part read from its record holds them in its own part
//! graph until `Project::settle_routes` moves them, and a part writes to
//! its record the ones that it holds: the writers of a project make each
//! part hold its own first (`Part::hold_routes`).

use std::path::PathBuf;
use std::sync::Arc;

use paw_types::kinds::{KindId, PartFamily};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::arm::OldArm;
use super::curves::{end_of_text, end_text};
use super::graph::{Body, Channels, Inserts, LaneStripRecord, LaneWire, Node, PartGraph, ProducerRecord, Strip, Vca, vca_wire};
use super::ids::NodeId;
use serde::de::IgnoredAny;

use super::{AutoMode, Chain, Clips, DeviceInst, Id, InputChannels, MidiInput, MidiOutput, NestId, Part, PartLane, Send, is_default};

/// A part as `part.json` and the project as JSON keep it: the fields of
/// the mix are fields of the part.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct PartRecord {
    pub(crate) id: Id,
    pub(crate) name: String,
    /// Fader level in dB.
    pub(crate) volume: f64,
    /// -1 (left) to 1 (right).
    pub(crate) pan: f64,
    pub(crate) mute: bool,
    pub(crate) solo: bool,
    /// Read from old files only: the arm of the part moves to a lane
    /// ([`OldArm`]).
    #[serde(default, skip_serializing)]
    pub(crate) armed: bool,
    /// The part this one feeds, or `None` for the master part.
    pub(crate) output: Option<Id>,
    pub(crate) sends: Vec<Send>,
    /// Every device of the part. With no chain, the devices play in
    /// series in this order. With one, this is the chain's signal order.
    pub(crate) devices: Vec<Arc<DeviceInst>>,
    /// The chain of the part's devices: splits and branches that name the
    /// devices by id (`model/chain.rs`). `None` plays the devices in
    /// series. Its key in `part.json` stays `graph` until the strips of
    /// the mix hold it.
    #[serde(rename = "graph", default, skip_serializing_if = "Option::is_none")]
    pub(crate) chain: Option<Arc<Chain>>,
    /// The clips of every take of every clip lane in `lanes`; each names
    /// its take (`Clip::take`).
    pub(crate) clips: Clips,
    /// The lanes of every kind, in order (`Part::lanes`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lanes: Vec<PartLane>,
    /// Read only, to refuse it: the list of clip lanes of an older paw,
    /// which kept them apart from `lanes`.
    #[serde(default, rename = "clip_lanes", skip_serializing)]
    pub(crate) old_clip_lanes: Option<IgnoredAny>,
    /// The wire of each curve or state lane: the lane, and the end as the
    /// text of the part writes it (`28.gain`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lane_wires: Vec<LaneWireRecord>,
    pub(crate) color: Option<String>,
    #[serde(default)]
    pub(crate) meta: Map<String, Value>,
    /// The lines of wires of the file of the part that name no node of the
    /// project, as the file gives them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) unresolved: Vec<String>,
    /// The producer nodes of the part graph, with their lanes by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) producers: Vec<ProducerRecord>,
    /// The lane strips of the part graph, with their lanes by name.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) lane_strips: Vec<LaneStripRecord>,
    /// Read from old files only, as `armed` is.
    #[serde(default, skip_serializing)]
    pub(crate) input: Option<InputChannels>,
    /// Read from old files only, as `armed` is.
    #[serde(default, skip_serializing)]
    pub(crate) monitor: bool,
    /// Read from old files only, as `armed` is.
    #[serde(default, skip_serializing)]
    pub(crate) midi_input: Option<MidiInput>,
    /// The MIDI output port the part sends what it plays to (its clips'
    /// notes and controllers, and MIDI input passing through), and on which
    /// channel; `None` for none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) midi_output: Option<MidiOutput>,
    /// How tall the part is drawn, as a share of the height all parts
    /// have at the frontend's zoom; `None` for that height.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) height: Option<f64>,
    /// What moving a fader, the pan or a parameter of the part does to
    /// its automation while the song plays, and whether its lanes play.
    #[serde(default, skip_serializing_if = "is_default")]
    pub(crate) automation: AutoMode,
    /// The channels of the sound that the head takes and gives.
    #[serde(default, skip_serializing_if = "Channels::is_stereo")]
    pub(crate) channels: Channels,
    /// Clips kept off the timeline, which play only when cued (see
    /// `session/cues.rs`). Each starts at 0 and repeats every `length`
    /// beats while it plays.
    #[serde(default, skip_serializing_if = "Clips::is_empty")]
    pub(crate) cues: Clips,
    /// How its notes' MIDI 2.0 attributes reach an instrument that does
    /// not take them: see `attr_map.rs`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) attr_map: Option<crate::attr_map::AttrMap>,
    /// The part folder outside the project's folder that the part is
    /// read from: the project refers to it and keeps no copy. The first
    /// edit of the part makes it the project's own (`origin`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) source: Option<PathBuf>,
    /// The part folder outside the project that the part was copied from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) origin: Option<PathBuf>,
    /// The chain file (a `devices.json`) outside the project's folder that
    /// the devices are read from, kept as `source` is for the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chain_source: Option<PathBuf>,
    /// The chain file outside the project that the devices were copied from.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) chain_origin: Option<PathBuf>,
    /// The nest (subproject) the part belongs to; `None` for the song's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) nest: Option<NestId>,
    /// What the part is for: a kind of the part family, which an extension
    /// defines (`paw.kinds.define("part", ...)`). `None` for an ordinary
    /// part. A part keeps a kind that no loaded extension defines.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) kind: Option<KindId<PartFamily>>,
    /// The group that the part is in: a part that holds it in the tree and
    /// that it plays into unless it was sent elsewhere. `None` at the top
    /// level. The groups of the tree never make a cycle
    /// (`Project::check_parent`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) parent: Option<Id>,
}

/// The wire of a lane in a part record.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct LaneWireRecord {
    pub(crate) lane: Id,
    pub(crate) to: String,
}

impl TryFrom<PartRecord> for Part {
    type Error = String;

    fn try_from(record: PartRecord) -> Result<Self, String> {
        if record.old_clip_lanes.is_some() {
            return Err(format!(
                "part {} ({}) has `clip_lanes`, the list of lanes of an older paw, which this paw does not read: it reads one list, `lanes`",
                record.id, record.name
            ));
        }
        let PartRecord {
            id,
            name,
            volume,
            pan,
            mute,
            solo,
            armed,
            output,
            sends,
            devices,
            chain,
            clips,
            lanes,
            old_clip_lanes: _,
            lane_wires,
            color,
            meta,
            unresolved,
            producers,
            lane_strips,
            input,
            monitor,
            midi_input,
            midi_output,
            height,
            automation,
            channels,
            cues,
            attr_map,
            source,
            origin,
            chain_source,
            chain_origin,
            nest,
            kind,
            parent,
        } = record;
        let mut meta = meta;
        let marks = Marks::take(&mut meta);
        let parent = parent.or_else(|| meta.get("group").and_then(serde_json::Value::as_u64));
        if meta.get("group").is_some_and(serde_json::Value::is_u64) {
            meta.remove("group");
        }
        let strip = Strip { gain_db: volume, pan, solo, inserts: Inserts { devices, chain }, attr_map, automation, channels };
        let body = match marks.role {
            MarkedRole::Vca => Some(Body::Vca(Vca { gain_db: volume, solo })),
            MarkedRole::Bus => Some(Body::Bus(strip)),
            MarkedRole::Strip => Some(Body::Strip(strip)),
            MarkedRole::Folder => None,
        };
        let head = NodeId::new(id);
        let mut graph = match body {
            Some(body) => PartGraph::with_head(Node { id: head, name: String::new(), mute, body }),
            None => PartGraph::default(),
        };
        if graph.head.is_some() {
            graph.wires = marks.vcas.into_iter().map(|vca| vca_wire(NodeId::new(vca), head)).collect();
            graph.lane_wires = lane_wires
                .into_iter()
                .filter_map(|wire| {
                    let base = lanes.iter().filter_map(PartLane::as_curve).find(|lane| lane.id == wire.lane)?.base;
                    Some(LaneWire { lane: wire.lane, to: end_of_text(id, base, &wire.to)? })
                })
                .collect();
        }
        graph.unresolved = unresolved;
        let mut part = Part {
            id,
            name,
            graph: Arc::new(graph),
            clips,
            lanes,
            color,
            meta,
            height,
            cues,
            source,
            origin,
            chain_source,
            chain_origin,
            nest,
            kind,
            parent,
        };
        part.hold_routes(output, &sends);
        part.set_midi_output(midi_output);
        part.set_producers(producers);
        let lost = part.set_lane_strips(lane_strips);
        Arc::make_mut(&mut part.graph).lost_lanes = lost;
        OldArm { armed, monitor, input, midi_input }.put(&mut part, id);
        Ok(part)
    }
}

impl From<Part> for PartRecord {
    fn from(part: Part) -> Self {
        let (volume, pan, mute, solo) = (part.volume(), part.pan(), part.is_muted(), part.solo());
        let (automation, attr_map, channels) = (part.automation(), part.attr_map().cloned(), part.channels());
        let Inserts { devices, chain } = part.inserts().cloned().unwrap_or_default();
        let marks = Marks::of(&part);
        let midi_output = part.midi_output().cloned();
        let (output, sends) = part.held_routes();
        let unresolved = part.graph.unresolved.clone();
        let producers = part.producer_records();
        let lane_strips = part.lane_strip_records();
        let lane_wires = part.graph.lane_wires.iter().map(|w| LaneWireRecord { lane: w.lane, to: end_text(&w.to) }).collect();
        let Part {
            id,
            name,
            graph: _,
            mut meta,
            clips,
            lanes,
            color,
            height,
            cues,
            source,
            origin,
            chain_source,
            chain_origin,
            nest,
            kind,
            parent,
        } = part;
        marks.put(&mut meta);
        PartRecord {
            id,
            name,
            volume,
            pan,
            mute,
            solo,
            armed: false,
            output,
            sends,
            devices,
            chain,
            clips,
            lanes,
            old_clip_lanes: None,
            lane_wires,
            color,
            meta,
            unresolved,
            producers,
            lane_strips,
            input: None,
            monitor: false,
            midi_input: None,
            midi_output,
            height,
            automation,
            channels,
            cues,
            attr_map,
            source,
            origin,
            chain_source,
            chain_origin,
            nest,
            kind,
            parent,
        }
    }
}

/// The role of a head as the files of today mark it in the meta of the
/// part.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MarkedRole {
    Strip,
    Bus,
    Vca,
    Folder,
}

/// The keys of the meta of today that hold the part graph: `vca` marks a
/// VCA head, `group_head` a bus head, `folder` a part with no head, and
/// `vcas` lists the VCAs whose control wires go to the gain of the head.
struct Marks {
    role: MarkedRole,
    vcas: Vec<Id>,
}

impl Marks {
    const VCA: &'static str = "vca";
    const BUS: &'static str = "group_head";
    const VCAS: &'static str = "vcas";
    const FOLDER: &'static str = "folder";

    /// Take the keys out of `meta`: the part graph holds them.
    fn take(meta: &mut Map<String, Value>) -> Self {
        let flag = |value: Option<Value>| value.as_ref().and_then(Value::as_bool) == Some(true);
        let (vca, bus, folder) = (flag(meta.remove(Self::VCA)), flag(meta.remove(Self::BUS)), flag(meta.remove(Self::FOLDER)));
        let vcas = meta.remove(Self::VCAS).and_then(|v| v.as_array().map(|l| l.iter().filter_map(Value::as_u64).collect()));
        let role = if folder {
            MarkedRole::Folder
        } else if vca {
            MarkedRole::Vca
        } else if bus {
            MarkedRole::Bus
        } else {
            MarkedRole::Strip
        };
        Self { role, vcas: vcas.unwrap_or_default() }
    }

    /// The keys of the part graph of `part`.
    fn of(part: &Part) -> Self {
        let role = match part.head().map(|node| &node.body) {
            None => MarkedRole::Folder,
            Some(Body::Vca(_)) => MarkedRole::Vca,
            Some(Body::Bus(_)) => MarkedRole::Bus,
            Some(_) => MarkedRole::Strip,
        };
        Self { role, vcas: part.vcas().collect() }
    }

    /// Write the keys into `meta`, in place of the keys that it has.
    fn put(self, meta: &mut Map<String, Value>) {
        for key in [Self::VCA, Self::BUS, Self::VCAS, Self::FOLDER] {
            meta.remove(key);
        }
        match self.role {
            MarkedRole::Vca => {
                meta.insert(Self::VCA.into(), Value::Bool(true));
            }
            MarkedRole::Bus => {
                meta.insert(Self::BUS.into(), Value::Bool(true));
            }
            MarkedRole::Folder => {
                meta.insert(Self::FOLDER.into(), Value::Bool(true));
            }
            MarkedRole::Strip => {}
        }
        if !self.vcas.is_empty() {
            meta.insert(Self::VCAS.into(), self.vcas.into());
        }
    }
}

/// What part `part` of a project file, as JSON, loses when paw reads it,
/// as a line of the problems of the reading: the fields of a strip that a
/// VCA has not, and the fields of a head and the routes that a folder has
/// not. `None` for a part that loses nothing.
pub(crate) fn lost_at_load(part: &Value) -> Option<String> {
    let marked = |key: &str| part.pointer(&format!("/meta/{key}")).and_then(Value::as_bool) == Some(true);
    let present = |key: &str| part.get(key).is_some_and(|v| !v.is_null());
    let number = |key: &str| part.get(key).and_then(Value::as_f64).is_some_and(|n| n != 0.0);
    let switch = |key: &str| part.get(key).and_then(Value::as_bool) == Some(true);
    let listed = |value: Option<&Value>| value.and_then(Value::as_array).is_some_and(|list| !list.is_empty());
    let strip_fields = [
        ("pan", number("pan")),
        ("devices", listed(part.get("devices"))),
        ("chain", present("graph")),
        ("automation mode", part.get("automation").and_then(Value::as_str).is_some_and(|m| m != "read")),
        ("attribute map", present("attr_map")),
    ];
    let (role, lost): (&str, Vec<(&str, bool)>) = if marked(Marks::FOLDER) {
        let head_fields = [
            ("fader", number("volume")),
            ("mute", switch("mute")),
            ("solo", switch("solo")),
            ("output", present("output")),
            ("sends", listed(part.get("sends"))),
            ("MIDI output", present("midi_output")),
            ("VCA", listed(part.pointer("/meta/vcas"))),
            ("lane wires", listed(part.get("lane_wires"))),
            ("channels", part.get("channels").and_then(Value::as_u64).is_some_and(|c| c != 2)),
        ];
        ("folder", strip_fields.into_iter().chain(head_fields).collect())
    } else if marked(Marks::VCA) {
        ("VCA", strip_fields.into_iter().collect())
    } else {
        return None;
    };
    let lost: Vec<&str> = lost.into_iter().filter_map(|(name, lost)| lost.then_some(name)).collect();
    if lost.is_empty() {
        return None;
    }
    let name = part.get("name").and_then(Value::as_str).unwrap_or("a part");
    Some(format!("{name} is a {role}, and a {role} has no {}: they are left out", lost.join(", ")))
}
