//! Parts: their fields, order, routing, sends and folders.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Map, Value};

use super::Document;
use super::graph::GraphView;
use super::values::{Given, Lazy, NoTable, finite, patch};
use crate::view;
use crate::attr_map::{Plan, SentNote};
use paw_types::played::MidiEv;
use crate::model::AttrMap;
use crate::model::arm::{Arm, LaneInput, Records};
use crate::model::graph::Routes;
use crate::model::kinds::{KindId, PartFamily};
use crate::model::{
    AutoMode, ClipLane, Clips, DeviceInst, Id, InputChannels, LaneId, MidiInput, MidiOutput, NestId, OutForm, Part,
    PartLane, Project, Send, SendParam, Target,
};

/// What `paw.api.part_add` takes for a new part.
#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "PartOptions")]
pub struct PartOpts {
    pub name: Option<String>,
    /// Position among the parts of its place (the song, or its
    /// subproject), counting from 1. Appended when absent.
    pub index: Option<usize>,
    pub volume: Option<f64>,
    pub pan: Option<f64>,
    pub output: Option<Id>,
    pub color: Option<String>,
    /// The nest (subproject) the part is made in; the song when absent.
    pub nest: Option<NestId>,
}

/// What `paw.api.part_list` takes: the parts of the song when empty.
#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "PartListOptions")]
pub struct PartListOpts {
    /// The parts of this subproject, without its master.
    pub nest: Option<NestId>,
    /// Every part: the song's and those of each subproject.
    pub all: bool,
}

/// The value of a switch in a lane: 1 for on, 0 for off.
fn switch_value(on: bool) -> f64 {
    f64::from(u8::from(on))
}

/// The move of the level of one send of `part`, when its sends go to
/// `new` by that alone: no send comes or goes, and no other field of a
/// send changes.
fn moved_send(project: &Project, part: &Part, new: &[Send]) -> Option<ControlMove> {
    let routes = Routes::of(project);
    let old = routes.sends(part);
    if old.len() != new.len() {
        return None;
    }
    let nodes = part.send_nodes().map(|(node, _)| node).filter(|node| routes.send_target(*node).is_some());
    let mut moved = old.iter().zip(new).zip(nodes).filter(|((was, now), _)| was != now);
    let ((was, now), node) = moved.next()?;
    let level_only = was.target == now.target && was.pre == now.pre;
    (level_only && moved.next().is_none())
        .then_some(ControlMove { target: Target::Send { node, param: SendParam::Level }, before: was.level, to: now.level })
}

/// A fader, pan knob, send level or mute that [`Document::part_set`]
/// moved: where it was and where it went.
#[derive(Clone, Debug, PartialEq)]
pub struct ControlMove {
    pub target: Target,
    pub before: f64,
    pub to: f64,
}

view! {
    /// `paw.api.part_get(id)`. `volume` in dB, `pan` -1 to 1, `output` the
    /// part it feeds (nil for the master), `index` from 1 among all parts.
    /// `devices` and `clips` are ids.
    #[schemars(rename = "Part")]
    pub struct PartView<'a> {
        id: Id,
        name: &'a str,
        volume: f64,
        pan: f64,
        mute: bool,
        solo: bool,
        armed: bool,
        output: Lazy<(&'a Project, Id), Option<Id>>,
        sends: Lazy<(&'a Project, Id), Vec<Send>>,
        devices: DeviceIds<'a>,
        clips: ClipIds<'a>,
        /// The lanes of the part, of every kind, in order: each clip lane
        /// with its takes, and each curve and state lane without its points.
        lanes: LaneEntries<'a>,
        color: Option<&'a str>,
        #[schemars(extend("x-teal" = "Meta"))]
        meta: &'a Map<String, Value>,
        index: Lazy<(&'a Project, Id), Option<usize>>,
        master: bool,
        #[schemars(with = "Option<String>")]
        input: Option<InputChannels>,
        monitor: bool,
        midi_input: Option<&'a MidiInput>,
        /// The clip lanes whose inputs the strip of the part plays: one
        /// audio lane and one MIDI lane at most.
        heard: HeardLanes,
        /// Each clip lane with a strip of its own (`:lane.strip`), and the
        /// id of the node of that strip, in the order of the lanes.
        lane_strips: Vec<LaneStripView>,
        midi_output: Option<&'a MidiOutput>,
        height: Option<f64>,
        automation: AutoMode,
        #[schemars(with = "Option<Value>", extend("x-teal" = "AttrMap"))]
        attr_map: Option<&'a AttrMap>,
        /// The nodes of the mix that the part owns, and the wires that end
        /// in it.
        graph: Lazy<&'a Part, GraphView>,
        /// The parts that devices on this one listen to as side-chains.
        listens: Lazy<&'a Part, BTreeSet<Id>>,
        /// The parts that further output pairs of its devices play into.
        pairs_into: Lazy<&'a Part, BTreeSet<Id>>,
        /// A part read from a part folder outside the project's folder.
        source: Option<&'a Path>,
        /// The part folder outside the project that the part was copied from.
        origin: Option<&'a Path>,
        /// A chain read from a chain file outside the project's folder.
        chain_source: Option<&'a Path>,
        /// The chain file outside the project that the chain was copied from.
        chain_origin: Option<&'a Path>,
        /// The subproject that the part belongs to; nil for the song's.
        nest: Option<NestId>,
        /// The kind of the part (`paw.kinds.define("part", ...)`); nil for
        /// an ordinary part.
        #[schemars(with = "Option<String>")]
        kind: Option<&'a KindId<PartFamily>>,
        /// The group that the part is in; nil at the top level.
        parent: Option<Id>,
    }
}

/// The clip lanes whose inputs the strip of a part plays.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct HeardLanes {
    /// The audio lane whose input the strip hears.
    audio: Option<LaneId>,
    /// The MIDI lane whose input the strip plays and records.
    midi: Option<LaneId>,
}

/// A clip lane with a strip of its own, and the node of the strip.
#[derive(serde::Serialize, schemars::JsonSchema)]
struct LaneStripView {
    lane: LaneId,
    strip: Id,
}

impl LaneStripView {
    fn of(part: &Part) -> Vec<Self> {
        part.clip_lanes().filter_map(|lane| Some(Self { lane: lane.id, strip: part.lane_strip(lane.id)?.get() })).collect()
    }
}

/// The lanes of a part as `part_get` gives them, written with no copy.
struct LaneEntries<'a>(&'a [PartLane]);

impl serde::Serialize for LaneEntries<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().map(LaneEntry::of))
    }
}

impl schemars::JsonSchema for LaneEntries<'_> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "LaneEntries".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        Vec::<LaneEntry<'_>>::json_schema(generator)
    }
}

/// One lane of a part as `part_get` gives it: a clip lane whole, or a
/// curve or state lane without its points, which `paw.api.lane_get` and
/// `paw.api.lane_points` give.
#[derive(serde::Serialize)]
#[serde(untagged)]
enum LaneEntry<'a> {
    Clips(&'a ClipLane),
    Curve { id: Id, name: &'a str, kind: &'static str, enabled: bool },
}

impl<'a> LaneEntry<'a> {
    fn of(lane: &'a PartLane) -> Self {
        match lane {
            PartLane::Clips(lane) => Self::Clips(lane),
            PartLane::Curve(lane) => Self::Curve { id: lane.id, name: &lane.name, kind: lane.base.word(), enabled: lane.enabled },
        }
    }
}

/// The schema of a lane of `part_get` is the schema of a clip lane with
/// `enabled` added and no field required, so that one Teal record,
/// `PartLane`, holds both kinds. It keeps the definition `ClipLane` too:
/// the record of the clip lanes that `paw.lanes.clip_lanes` gives.
impl schemars::JsonSchema for LaneEntry<'_> {
    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PartLane".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        generator.subschema_for::<ClipLane>();
        let mut schema = ClipLane::json_schema(generator);
        schema.insert(
            "description".into(),
            "A lane of a part as `paw.api.part_get` gives it: a clip lane with its takes (it has `takes`), or a curve or\nstate lane without its points (it has `enabled`), which `paw.api.lane_get` gives whole.".into(),
        );
        schema.remove("required");
        if let Some(Value::Object(properties)) = schema.get_mut("properties") {
            properties.insert(
                "kind".into(),
                serde_json::json!({
                    "type": "string",
                    "x-teal": "string",
                    "description": "`curve` or `state` for a lane that moves a value, else the clip kind of a clip lane:\n`midi`, `audio`, `nest`, or a kind that an extension defines.",
                }),
            );
            properties.insert(
                "enabled".into(),
                serde_json::json!({
                    "type": "boolean",
                    "description": "A curve or state lane that is off keeps its points but does not move its target.",
                }),
            );
        }
        schema
    }
}

/// The ids of a part's devices, written as a list with no copy.
struct DeviceIds<'a>(&'a [Arc<DeviceInst>]);

impl serde::Serialize for DeviceIds<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().map(|d| d.id))
    }
}

impl schemars::JsonSchema for DeviceIds<'_> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "DeviceIds".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        Vec::<Id>::json_schema(generator)
    }
}

/// The ids of a part's clips, written as a list with no copy: the view of
/// one field does not go through every clip.
struct ClipIds<'a>(&'a Clips);

impl serde::Serialize for ClipIds<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        serializer.collect_seq(self.0.iter().map(|c| c.id))
    }
}

impl schemars::JsonSchema for ClipIds<'_> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "ClipIds".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        Vec::<Id>::json_schema(generator)
    }
}

impl<'a> PartView<'a> {
    /// The view of part `t` of project `p`.
    fn of(p: &'a Project, t: &'a Part) -> Self {
        Self {
            id: t.id(),
            name: &t.name,
            volume: t.volume(),
            pan: t.pan(),
            mute: t.is_muted(),
            solo: t.solo(),
            armed: t.armed(),
            output: Lazy::new((p, t.id()), |(p, id)| p.output(*id)),
            sends: Lazy::new((p, t.id()), |(p, id)| p.sends(*id)),
            devices: DeviceIds(t.devices()),
            clips: ClipIds(&t.clips),
            lanes: LaneEntries(&t.lanes),
            color: t.color.as_deref(),
            meta: &t.meta,
            index: Lazy::new((p, t.id()), |(p, id)| p.parts.iter().position(|x| x.id() == *id).map(|i| i + 1)),
            master: t.id() == p.master.id(),
            input: t.input(),
            monitor: t.monitor(),
            midi_input: t.midi_input(),
            heard: HeardLanes { audio: t.heard_audio_lane().map(|l| l.id), midi: t.heard_midi().map(|l| l.id) },
            lane_strips: LaneStripView::of(t),
            midi_output: t.midi_output(),
            height: t.height,
            automation: t.automation(),
            attr_map: t.attr_map(),
            graph: Lazy::new(t, |t| GraphView::of(t)),
            listens: Lazy::new(t, |t| t.devices().iter().filter_map(|d| d.sidechain).collect()),
            pairs_into: Lazy::new(t, |t| t.devices().iter().flat_map(|d| d.outputs.values().copied()).collect()),
            source: t.source.as_deref(),
            origin: t.origin.as_deref(),
            chain_source: t.chain_source.as_deref(),
            chain_origin: t.chain_origin.as_deref(),
            nest: t.nest,
            kind: t.kind.as_ref(),
            parent: t.parent,
        }
    }
}

impl Document {
    /// Part `id` as `paw.api.part_get` gives it.
    pub fn part_view(&self, id: Id) -> Result<PartView<'_>> {
        let t = self.project.part(id).with_context(|| format!("no part {id}"))?;
        Ok(PartView::of(&self.project, t))
    }

    pub fn part_add(&mut self, opts: PartOpts) -> Result<Id> {
        let volume = finite("volume", opts.volume.unwrap_or(0.0))?.clamp(-120.0, 24.0);
        let pan = finite("pan", opts.pan.unwrap_or(0.0))?.clamp(-1.0, 1.0);
        let id = self.new_id();
        self.edit(|p| {
            if let Some(nest) = opts.nest
                && p.nest(nest).is_none()
            {
                bail!("no subproject {nest} to add a part to");
            }
            if let Some(output) = opts.output.filter(|o| *o != p.master.id()) {
                let Some(to) = p.part(output) else {
                    bail!("no part {output} to output to");
                };
                if to.nest != opts.nest {
                    bail!("part {output} ({}) is not in the same subproject: the parts of a subproject route only to each other", to.name);
                }
            }
            let mut part = Part::new(id);
            part.nest = opts.nest;
            // Numbered among the parts of the song, or of its nest.
            let masters: BTreeSet<Id> = p.nests.values().map(|n| n.master).collect();
            let count = p
                .parts
                .iter()
                .filter(|t| t.nest == opts.nest && !masters.contains(&t.id()))
                .count();
            part.name = opts.name.unwrap_or_else(|| format!("Part {}", count + 1));
            part.set_volume(volume);
            part.set_pan(pan);
            part.color = opts.color;
            let index = opts.index.map_or(usize::MAX, |i| i.saturating_sub(1));
            let at = p.place_position(opts.nest, index);
            p.parts.insert(at, Arc::new(part));
            if let Some(output) = opts.output.filter(|o| *o != p.master.id()) {
                p.set_output(id, Some(output));
            }
            p.take_channels_of_output(id);
            p.check_feed(id, p.output_or_root(id))?;
            Ok(id)
        })
    }

    pub fn part_remove(&mut self, id: Id) -> Result<()> {
        self.edit(|p| {
            if id == p.master.id() {
                bail!("the master part cannot be removed");
            }
            if let Some(nest) = p.nests.values().find(|n| n.master == id) {
                bail!("part {id} is the master of the subproject {}: it cannot be removed", nest.name);
            }
            let index = p
                .parts
                .iter()
                .position(|t| t.id() == id)
                .with_context(|| format!("no part {id}"))?;
            p.parts.remove(index);
            // Anything that was routed into the removed part plays into its
            // default output, the sends into it go, and the members of a
            // removed group stand at the top level.
            p.forget_wires_of(id);
            for part in &mut p.parts {
                if part.parent == Some(id) {
                    Arc::make_mut(part).parent = None;
                }
            }
            p.tidy_outputs();
            // Devices that listened to it listen to their own input again,
            // and output pairs that played into it are no longer heard.
            let routed = |d: &DeviceInst| {
                d.sidechain == Some(id) || d.outputs.values().any(|to| *to == id)
            };
            for part in std::iter::once(&mut p.master).chain(&mut p.parts) {
                if part.devices().iter().any(|d| routed(d)) {
                    for device in Arc::make_mut(part).devices_in_place_mut() {
                        if routed(device) {
                            let device = Arc::make_mut(device);
                            if device.sidechain == Some(id) {
                                device.sidechain = None;
                                device.sidechain_pre = false;
                            }
                            device.outputs.retain(|_, to| *to != id);
                        }
                    }
                }
            }
            Ok(())
        })
    }

    /// The ids of the parts of the song, of one subproject (`nest`), or
    /// of both (`all`), in their order.
    pub fn part_ids(&self, opts: &PartListOpts) -> Vec<Id> {
        if opts.all {
            return self.project.parts.iter().map(|t| t.id()).collect();
        }
        self.project.place_parts(opts.nest).map(|t| t.id()).collect()
    }

    /// Move a part to `index` (from 0) among the parts of its place: the
    /// song, or its subproject.
    pub fn part_move(&mut self, id: Id, index: usize) -> Result<()> {
        self.edit(|p| {
            let from = p
                .parts
                .iter()
                .position(|t| t.id() == id)
                .with_context(|| format!("no part {id}"))?;
            let part = p.parts.remove(from);
            let at = p.place_position(part.nest, index);
            p.parts.insert(at, part);
            Ok(())
        })
    }

    /// Make one change of part `id`. A value that the part already holds is
    /// no change. Gives the fader or pan knob that the edit moved, for the
    /// session to write as automation while the song plays.
    pub fn part_set(&mut self, id: Id, change: PartChange) -> Result<Option<ControlMove>> {
        let part = self.project.part(id).with_context(|| format!("no part {id}"))?;
        if change.holds(&self.project, part) {
            return Ok(None);
        }
        let control = match &change {
            PartChange::Volume(to) => Some(ControlMove { target: Target::Volume, before: part.volume(), to: *to }),
            PartChange::Pan(to) => Some(ControlMove { target: Target::Pan, before: part.pan(), to: *to }),
            PartChange::Mute(on) => Some(ControlMove { target: Target::Mute, before: switch_value(part.is_muted()), to: switch_value(*on) }),
            PartChange::Sends(sends) => moved_send(&self.project, part, sends),
            _ => None,
        };
        let key = control.as_ref().filter(|c| !c.target.is_switch()).map(|_| super::values::Change::key(&change));
        let reserved = if change.may_add_lane() { [self.new_id(), self.new_id()] } else { [0, 0] };
        let mut ids = reserved.into_iter();
        self.edit(|p| change.set(p, id, &mut || ids.next().expect("a new lane takes two ids")))?;
        if let Some(key) = key {
            self.swept(format!("part {id} {key}"));
        } else if control.is_some() {
            self.switched();
        }
        Ok(control)
    }

    /// Make every part read from a folder outside the project, and every
    /// chain read from a file outside it, the project's own (`:collect`):
    /// the next save writes them into its folder. Returns how many parts
    /// and how many chains. Run before `clip_collect`, which then takes
    /// such a part's clips.
    pub fn part_collect(&mut self) -> (usize, usize) {
        let (parts, chains) = self.project.collect_parts();
        if parts + chains > 0 {
            self.undo.touched = true;
            self.dirty = true;
        }
        (parts, chains)
    }

    /// The milliseconds a note with `attr` is moved by the part's attribute map.
    pub fn attr_delay(&self, part: Id, attr: paw_types::Attr) -> Result<f64> {
        let part = self
            .project
            .part(part)
            .with_context(|| format!("no part {part}"))?;
        Ok(match &part.attr_map() {
            Some(map) => Plan::try_from(*map)?.delay_of(attr),
            None => 0.0,
        })
    }

    /// What the instrument of `part` gets from `notes` and the moves of
    /// controllers `controls`, in beats of the song, through the attribute
    /// map of the part ([`crate::attr_map::sent`]): the notes as they are,
    /// and no events, when the part has no map.
    pub fn attr_sent(&self, part: Id, notes: &[SentNote], controls: &[MidiEv]) -> Result<(Vec<SentNote>, Vec<MidiEv>)> {
        let found = self
            .project
            .part(part)
            .with_context(|| format!("no part {part}"))?;
        Ok(match &found.attr_map() {
            Some(map) => crate::attr_map::sent(notes, controls, &Plan::try_from(*map)?, self.project.tempo_map()),
            None => (notes.to_vec(), Vec::new()),
        })
    }
}

patch! {
    /// What `paw.api.part_set` changes in a part: each field as `part_get`
    /// gives it, and what is left out stays. Nil clears a field that can be
    /// empty (`part_set(id, "output", nil)`), and is refused for the others.
    #[schemars(rename = "PartChanges")]
    pub struct PartPatch => PartChange, "parts have no settable field" {
        /// The part records when the song records.
        "armed" armed: bool => Armed value,
        /// How the MIDI 2.0 attributes of its notes reach an instrument that
        /// does not take them. Nil, false or an empty table for none.
        #[schemars(with = "Option<Value>", extend("x-teal" = "AttrMap"))]
        "attr_map" attr_map: Given<AttrMap> => AttrMap clear,
        /// What a move of a control does to the part's automation while the
        /// song plays.
        "automation" automation: AutoMode => Automation value,
        "color" color: String => Color clear,
        /// A share of the height of every part, from a quarter to eight
        /// times; nil or 1 for that height.
        "height" height: f64 => Height clear,
        /// An audio input: a channel such as "1", a pair such as "1/2", or
        /// nil or "none" for none.
        #[schemars(with = "Option<String>", extend("x-teal" = "string | integer"))]
        "input" input: Given<NoTable> => Input clear,
        /// The kind of the part: the name of a part kind, or nil for an
        /// ordinary part. A kind that no extension defines is kept.
        #[schemars(with = "Option<String>")]
        "kind" kind: KindId<PartFamily> => Kind clear,
        #[schemars(extend("x-teal" = "Meta"))]
        "meta" meta: Map<String, Value> => Meta default,
        /// The MIDI the part plays when armed: a port's name, a table of
        /// `port` and `channel`, or nil or "all" for every port.
        #[schemars(with = "Option<MidiInput>", extend("x-teal" = "string | MidiInput"))]
        "midi_input" midi_input: Given<MidiInput> => MidiInput clear,
        /// Where the part sends MIDI: a port's name, a table of `port`,
        /// `channel`, `form` and `members`, or nil or "none" for none.
        #[schemars(with = "Option<MidiOutput>", extend("x-teal" = "string | MidiOutput"))]
        "midi_output" midi_output: Given<MidiOutputGiven> => MidiOutput clear,
        /// Hear the input even when the part is not armed.
        "monitor" monitor: bool => Monitor value,
        "mute" mute: bool => Mute value,
        "name" name: String => Name value,
        /// The part it feeds; nil for the master.
        "output" output: Id => Output clear,
        /// From -1 (left) to 1 (right).
        "pan" pan: f64 => Pan value,
        /// The group that the part is in, or nil for the top level. A group
        /// cannot be put inside itself.
        "parent" parent: Id => Parent clear,
        /// Its sends, each with a `level` in dB.
        "sends" sends: Vec<Send> => Sends value,
        "solo" solo: bool => Solo value,
        /// The fader in dB, from -120 to 24.
        "volume" volume: f64 => Volume value,
    }
}

/// A MIDI output as a script gives it in a table: the port can be left
/// out of an empty table only.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MidiOutputGiven {
    #[serde(default)]
    port: String,
    #[serde(default)]
    channel: Option<u8>,
    #[serde(default)]
    form: OutForm,
    #[serde(default)]
    members: Option<u8>,
}

impl PartChange {
    /// Part `t` already holds what the change gives: setting it would
    /// change nothing, and makes no undo step. A value that does not read
    /// is never held: setting it gives its error.
    #[expect(clippy::float_cmp, reason = "an unchanged value makes no undo step")]
    fn holds(&self, p: &Project, t: &Part) -> bool {
        match self {
            Self::Armed(on) => all_lanes(t, *on, |arm| arm.armed),
            Self::Automation(mode) => t.automation() == *mode,
            Self::Color(color) => t.color == *color,
            Self::Height(height) => t.height == *height,
            Self::Kind(kind) => t.kind == *kind,
            Self::Parent(parent) => t.parent == *parent,
            Self::Meta(meta) => t.meta == *meta,
            Self::Monitor(on) => all_lanes(t, *on, |arm| arm.monitor),
            Self::Mute(on) => t.is_muted() == *on,
            Self::Name(name) => t.name == *name,
            Self::Output(output) => p.output(t.id()) == output.filter(|o| *o != p.master.id()),
            Self::Pan(pan) => t.pan() == *pan,
            Self::Sends(sends) => p.sends(t.id()) == *sends,
            Self::Solo(on) => t.solo() == *on,
            Self::Volume(volume) => t.volume() == *volume,
            Self::Input(given) => input_of(given.clone()).is_ok_and(|input| t.input() == input),
            Self::MidiInput(given) => midi_input_of(given.clone()).is_ok_and(|midi| t.midi_input() == midi.as_ref()),
            Self::MidiOutput(given) => midi_output_of(given.clone()).is_ok_and(|midi| t.midi_output() == midi.as_ref()),
            Self::AttrMap(given) => attr_map_of(given.clone()).is_ok_and(|map| t.attr_map() == map.as_ref()),
        }
    }

    /// Whether the change can add a lane to the part: a change of its
    /// arm, monitor or inputs, which go to its lanes that record.
    fn may_add_lane(&self) -> bool {
        matches!(self, Self::Armed(_) | Self::Monitor(_) | Self::Input(_) | Self::MidiInput(_))
    }

    /// Make the change to part `id`, which is in `p`. Routing looks at
    /// the other parts before it changes this one. A new lane takes its
    /// ids from `ids`.
    fn set(self, p: &mut Project, id: Id, ids: &mut impl FnMut() -> Id) -> Result<()> {
        match self {
            Self::Output(output) => {
                let output = checked_output(p, id, output)?;
                p.set_output(id, output);
            }
            Self::Sends(sends) => {
                let sends = checked_sends(p, id, sends)?;
                p.set_sends(id, &sends);
            }
            Self::Parent(parent) => {
                let parent = checked_parent(p, id, parent)?;
                p.part_in(id)?.parent = parent;
                p.tidy_output(id);
            }
            own => own.apply(p, id, ids)?,
        }
        Ok(())
    }

    /// Make a change that adds no lane to part `id`: a change of the
    /// routing or of the fader.
    pub(super) fn set_routed(self, p: &mut Project, id: Id) -> Result<()> {
        anyhow::ensure!(!self.may_add_lane(), "a change of the arm or the inputs is not a change of the routing");
        self.set(p, id, &mut || unreachable!("a change of the routing adds no lane"))
    }

    /// Make the change to part `id`, a change of the part alone.
    fn apply(self, p: &mut Project, id: Id, ids: &mut impl FnMut() -> Id) -> Result<()> {
        let master = id == p.master.id();
        let t = p.part_in(id)?;
        match self {
            Self::Output(_) | Self::Sends(_) | Self::Parent(_) => unreachable!("`set` makes the changes of the routing"),
            Self::Name(name) => t.name = name,
            Self::Volume(volume) => {
                t.head_field("fader")?;
                t.set_volume(finite("volume", volume)?.clamp(-120.0, 24.0));
            }
            Self::Pan(pan) => {
                t.strip_field("pan")?;
                t.set_pan(finite("pan", pan)?.clamp(-1.0, 1.0));
            }
            Self::Mute(on) => {
                if on {
                    t.head_field("mute")?;
                }
                t.set_mute(on);
            }
            Self::Solo(on) => {
                if on {
                    t.head_field("solo")?;
                }
                t.set_solo(on);
            }
            Self::Armed(on) => {
                if on {
                    t.head_field("strip to record into")?;
                }
                t.arm_all(check_records(master, on)?, ids);
            }
            Self::Monitor(on) => {
                if on {
                    t.head_field("strip to hear an input")?;
                }
                t.monitor_all(check_records(master, on)?, ids);
            }
            Self::Color(color) => t.color = color,
            Self::Meta(meta) => t.meta = meta,
            Self::Kind(kind) => t.kind = kind,
            Self::Automation(mode) => {
                t.strip_field("automation mode")?;
                t.set_automation(mode);
            }
            // A share of the zoom's height, a quarter to eight times; 1 or
            // nothing is that height.
            Self::Height(height) => {
                t.height = height
                    .filter(|h| h.is_finite() && (h - 1.0).abs() > 1e-9)
                    .map(|h| h.clamp(0.25, 8.0));
            }
            Self::Input(given) => {
                t.set_audio_input(check_input(master, input_of(given)?)?, ids);
            }
            Self::MidiInput(given) => {
                let midi = check_input(master, midi_input_of(given)?)?;
                if midi.is_some() || t.midi_input().is_some() {
                    let (lane, _) = t.lane_for(Records::Midi, ids);
                    lane.arm.input = midi.map(LaneInput::Midi);
                }
            }
            Self::MidiOutput(given) => {
                t.head_field("MIDI output")?;
                t.set_midi_output(midi_output_of(given)?);
            }
            Self::AttrMap(given) => {
                t.strip_field("attribute map")?;
                t.set_attr_map(attr_map_of(given)?);
            }
        }
        Ok(())
    }
}

/// Whether each lane of `t` that records has `field` at `on`: a part
/// with no such lane has none armed or heard.
fn all_lanes(t: &Part, on: bool, field: impl Fn(&Arm) -> bool) -> bool {
    let mut lanes = t.recording_lanes().peekable();
    if on && lanes.peek().is_none() {
        return false;
    }
    lanes.all(|lane| field(&lane.arm) == on)
}

/// `on` for a switch of recording (`armed`, `monitor`) of a part, the
/// master part when `master`: the master part records nothing.
fn check_records(master: bool, on: bool) -> Result<bool> {
    if on && master {
        bail!("the master part records nothing: arm a part");
    }
    Ok(on)
}

/// An input for a part, the master part when `master`: the master part
/// has none.
fn check_input<T>(master: bool, input: Option<T>) -> Result<Option<T>> {
    if master {
        bail!("the master part has no input");
    }
    Ok(input)
}


/// Where part `id` may output to: `None` is the master.
fn checked_output(p: &Project, id: Id, output: Option<Id>) -> Result<Option<Id>> {
    let output = output.filter(|o| *o != p.master.id());
    if id == p.master.id() {
        bail!("the master part has no output");
    }
    let part = p.part(id).with_context(|| format!("no part {id}"))?;
    let target = output.unwrap_or_else(|| p.root_of(id));
    if part.role() == Some(crate::model::graph::Role::Vca) && target != p.default_output(id) {
        bail!("{} is a VCA, and a VCA plays no sound: it has no output", part.name);
    }
    if part.is_folder() && target != p.default_output(id) {
        bail!("{} is a folder, and a folder has no strip: its parts play where it would play", part.name);
    }
    p.check_feed(id, output.unwrap_or_else(|| p.default_output(id)))?;
    if let Some(to) = output {
        if p.part(to).is_none() {
            bail!("no part {to} to output to");
        }
        if let Some(refusal) = p.loop_refusal(id, to) {
            bail!("{refusal}");
        }
        p.check_route(id, to, crate::model::Route::Output)?;
    }
    Ok(output)
}

/// The group that part `id` may go into: a part of its place that is not
/// the part itself nor a part inside it. Groups nest to any depth.
fn checked_parent(p: &Project, id: Id, parent: Option<Id>) -> Result<Option<Id>> {
    let Some(group) = parent else { return Ok(None) };
    if p.is_root(id) || p.is_root(group) {
        bail!("the master part is in no group and holds none");
    }
    let part = p.part(id).with_context(|| format!("no part {id}"))?;
    let holder = p.part(group).with_context(|| format!("no part {group} to put part {id} in"))?;
    if holder.nest != part.nest {
        bail!("part {group} is in another subproject than part {id}");
    }
    // Walk up from the new group: meeting the part itself means the part
    // would hold its own group. The walk stops at a cycle that a file
    // brought in, so it ends on any project.
    let mut seen = BTreeSet::new();
    let mut at = Some(group);
    while let Some(now) = at {
        if now == id {
            bail!("`{}` cannot go into `{}`: it holds that group", part.name, holder.name);
        }
        if !seen.insert(now) {
            break;
        }
        at = p.part(now).and_then(|t| t.parent);
    }
    Ok(Some(group))
}

/// The sends that part `id` may have, their levels clamped.
fn checked_sends(p: &Project, id: Id, mut sends: Vec<Send>) -> Result<Vec<Send>> {
    for send in &mut sends {
        send.level = send.level.clamp(-120.0, 24.0);
    }
    if sends.len() > crate::model::graph::MAX_SENDS {
        let name = p.part(id).map_or_else(|| format!("part {id}"), |t| t.name.clone());
        bail!("{name} has {} sends, the most a part can have", crate::model::graph::MAX_SENDS);
    }
    if !sends.is_empty() && p.part(id).and_then(|t| t.role()) == Some(crate::model::graph::Role::Vca) {
        bail!("part {id} is a VCA, and a VCA plays no sound: it has no sends");
    }
    if let Some(folder) = p.part(id).filter(|t| !sends.is_empty() && t.is_folder()) {
        bail!("{} is a folder, and a folder has no strip to send from", folder.name);
    }
    for send in &sends {
        if id == p.master.id() || p.part(send.target).is_none() {
            bail!("cannot send from part {id} to part {}", send.target);
        }
        p.check_feed(id, send.target)?;
        if let Some(refusal) = p.loop_refusal(id, send.target) {
            bail!("a send from {refusal}");
        }
        p.check_route(id, send.target, crate::model::Route::Send)?;
    }
    Ok(sends)
}

/// An audio input as a script gives it: a channel like "1" or 1, a pair
/// like "1/2", or none.
fn input_of(given: Option<Given<NoTable>>) -> Result<Option<InputChannels>> {
    let spec = match given {
        None | Some(Given::Empty) => return Ok(None),
        Some(Given::Number(n)) => n.to_string(),
        Some(Given::Word(word)) if word.is_empty() || word == "none" => return Ok(None),
        Some(Given::Word(word)) => word,
        Some(Given::Flag(_)) => bail!("an input is a channel like \"1\" or a pair like \"1/2\""),
        Some(Given::Table(never)) => match never {},
    };
    spec.parse().map(Some).map_err(|e: String| anyhow::anyhow!(e))
}

/// A MIDI input as a script gives it: a port's name, a `{port, channel}`
/// table, or all.
fn midi_input_of(given: Option<Given<MidiInput>>) -> Result<Option<MidiInput>> {
    Ok(match given {
        None | Some(Given::Empty) => None,
        Some(Given::Word(word)) if word == "all" || word.is_empty() => None,
        Some(Given::Word(port)) => Some(MidiInput { port: Some(port), channel: None }),
        Some(Given::Number(_) | Given::Flag(_)) => bail!("a MIDI input is a port's name or a table of `port` and `channel`"),
        Some(Given::Table(mut midi)) => {
            if midi.channel.is_some_and(|ch| !(1..=16).contains(&ch)) {
                bail!("a MIDI channel is from 1 to 16");
            }
            if midi.port.as_deref().is_some_and(|p| p.is_empty() || p == "all") {
                midi.port = None;
            }
            (midi != MidiInput::default()).then_some(midi)
        }
    })
}

/// A part's MIDI output as a script gives it: a port's name, a table
/// `{ port, channel, form, members }`, or nil (or "none") for none.
fn midi_output_of(given: Option<Given<MidiOutputGiven>>) -> Result<Option<MidiOutput>> {
    let out = match given {
        None | Some(Given::Empty) => return Ok(None),
        Some(Given::Word(word)) if word.is_empty() || word == "none" => return Ok(None),
        Some(Given::Word(port)) => MidiOutput { port, channel: None, form: OutForm::default(), members: None },
        Some(Given::Number(_) | Given::Flag(_)) => bail!("a MIDI output is a port's name or a table of `port` and `channel`"),
        Some(Given::Table(table)) => MidiOutput {
            port: table.port,
            channel: table.channel,
            form: table.form,
            members: table.members,
        },
    };
    if out.port.is_empty() {
        bail!("a MIDI output needs a port: one of paw.midi.outputs()");
    }
    if out.channel.is_some_and(|ch| !(1..=16).contains(&ch)) {
        bail!("a MIDI channel is from 1 to 16");
    }
    if out.members.is_some_and(|n| !(1..=15).contains(&n)) {
        bail!("an MPE zone has 1 to 15 member channels");
    }
    Ok(Some(out))
}

/// A part's attribute map as a script gives it: a table, or nil, false or
/// an empty table for none.
fn attr_map_of(given: Option<Given<AttrMap>>) -> Result<Option<AttrMap>> {
    match given {
        None | Some(Given::Empty | Given::Flag(false)) => Ok(None),
        Some(Given::Table(map)) => {
            Plan::try_from(&map)?;
            Ok(Some(map))
        }
        Some(Given::Word(_) | Given::Number(_) | Given::Flag(true)) => bail!("an attr_map is a table"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A document with one part, at volume 0 dB.
    fn one_part() -> (Document, Id) {
        let mut doc = Document::default();
        let id = doc.part_add(PartOpts::default()).unwrap();
        (doc, id)
    }

    #[test]
    fn a_set_gives_the_fader_or_pan_knob_it_moved() {
        let cases = [
            (PartChange::Volume(-6.0), Some(ControlMove { target: Target::Volume, before: 0.0, to: -6.0 })),
            (PartChange::Pan(0.5), Some(ControlMove { target: Target::Pan, before: 0.0, to: 0.5 })),
            (PartChange::Volume(0.0), None),
            (PartChange::Name("Bass".into()), None),
        ];
        for (change, want) in cases {
            let (mut doc, id) = one_part();
            let moved = doc.part_set(id, change.clone()).unwrap();
            assert_eq!(moved, want, "{change:?}");
        }
    }

    #[test]
    fn groups_nest_three_deep_and_a_move_that_makes_a_cycle_is_refused() {
        let mut doc = Document::default();
        let mut add = |name: &str| doc.part_add(PartOpts { name: Some(name.into()), ..PartOpts::default() }).unwrap();
        let (strings, violins, firsts, desk) = (add("Strings"), add("Violins"), add("Firsts"), add("Desk 1"));
        for (part, group) in [(violins, strings), (firsts, violins), (desk, firsts)] {
            doc.part_set(part, PartChange::Parent(Some(group))).expect("a group in a group");
        }
        assert_eq!(doc.project.part(desk).unwrap().parent, Some(firsts));
        let steps = doc.undo.history.state_count();
        let wrong = doc.part_set(strings, PartChange::Parent(Some(desk))).unwrap_err();
        assert_eq!(wrong.to_string(), "`Strings` cannot go into `Desk 1`: it holds that group");
        assert!(doc.part_set(strings, PartChange::Parent(Some(strings))).is_err(), "not into itself");
        let mut project = doc.project.clone();
        crate::model::nest::fixtures::add_nest(&mut project, 100, "Verse", Vec::new());
        doc.replace(project).unwrap();
        for (part, group) in [(101, 102), (102, 101)] {
            let wrong = doc.part_set(part, PartChange::Parent(Some(group))).unwrap_err();
            assert_eq!(wrong.to_string(), "the master part is in no group and holds none", "the master of a subproject");
        }
        assert_eq!(doc.undo.history.state_count(), steps, "a refused move makes no undo step");
        doc.part_remove(firsts).unwrap();
        assert_eq!(doc.project.part(desk).unwrap().parent, None, "the members of a removed group stand at the top");
    }

    #[test]
    fn a_part_keeps_its_kind_and_its_kind_clears() {
        let (mut doc, id) = one_part();
        let kind: KindId<PartFamily> = "vocal".parse().unwrap();
        doc.part_set(id, PartChange::Kind(Some(kind.clone()))).unwrap();
        assert_eq!(doc.project.part(id).unwrap().kind, Some(kind));
        doc.part_set(id, PartChange::Kind(None)).unwrap();
        assert_eq!(doc.project.part(id).unwrap().kind, None);
    }
}
