//! The edits of the mute, the arm and the properties of a clip lane
//! (`model/arm.rs`, ADR 0028), through `paw.api.lane_set`. Each is one
//! edit.

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use paw_types::stream::Props;
use serde::Deserialize;

use super::Document;
use super::values::{Given, patch};
use crate::model::arm::{Arm, LaneInput, Records};
use crate::model::graph::{LaneStripRecord, MAX_LANE_STRIPS, Role};
use crate::model::ids::NodeId;
use crate::model::{ClipLane, Id, LaneId, MidiInput, Part, Project, Stack};

/// What `arm` of `paw.api.lane_set` changes: each field that is given.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "LaneArmChanges")]
pub(crate) struct ArmPatch {
    /// The lane records when the song records.
    armed: Option<bool>,
    /// The input is heard also when the lane is not armed.
    monitor: Option<bool>,
    /// For an audio lane, channels such as "1" or "1/2", or "none". For a
    /// MIDI lane, a port's name, a table of `port` and `channel`, or "all".
    #[schemars(with = "Option<serde_json::Value>", extend("x-teal" = "string | integer | MidiInput"))]
    input: Option<Given<MidiInput>>,
}

patch! {
    /// What `paw.api.lane_set` changes in a clip lane.
    #[schemars(rename = "ClipLaneChanges")]
    pub(crate) struct ClipLanePatch => ClipLaneChange, "clip lanes have no settable field" {
        /// A muted lane plays nothing.
        "mute" mute: bool => Mute value,
        /// How the lane records: the fields that are given change.
        "arm" arm: ArmPatch => Arm value,
        /// The lane plays into a strip of its own, not into the strip of
        /// its part. Only an audio lane takes one.
        "strip" strip: bool => Strip value,
        /// The properties of the stream of the lane, such as `channels`
        /// of audio or `lyrics` of MIDI. They replace the properties that
        /// the lane had; an empty table gives the defaults of the stream.
        #[schemars(with = "std::collections::BTreeMap<String, serde_json::Value>", extend("x-teal" = "StreamProps"))]
        "props" props: Props => Props value,
        /// The modifiers of the lane: they run after the stack of each
        /// clip of the lane. Only a MIDI lane takes them.
        "modifiers" modifiers: Stack => Modifiers default,
    }
}

impl ArmPatch {
    /// The arm of `lane` with this patch on it.
    fn applied(self, lane: &ClipLane) -> Result<Arm> {
        let mut arm = lane.arm.clone();
        if let Some(on) = self.armed {
            arm.armed = on;
        }
        if let Some(on) = self.monitor {
            arm.monitor = on;
        }
        if let Some(given) = self.input {
            arm.input = input_of(lane, given)?;
        }
        lane.check_arm(&arm)?;
        Ok(arm)
    }
}

/// The input that a script gives for `lane`, by the kind of the lane.
fn input_of(lane: &ClipLane, given: Given<MidiInput>) -> Result<Option<LaneInput>> {
    let clear = |word: &str| word.is_empty() || word == "none" || word == "all";
    let records = lane.records().with_context(|| format!("lane {} does not record: it has no input", lane.name))?;
    Ok(match (records, given) {
        (_, Given::Empty | Given::Flag(false)) => None,
        (_, Given::Word(word)) if clear(&word) => None,
        (Records::Audio, Given::Word(word)) => Some(LaneInput::Audio(word.parse().map_err(|e: String| anyhow::anyhow!(e))?)),
        (Records::Audio, Given::Number(n)) => Some(LaneInput::Audio(n.to_string().parse().map_err(|e: String| anyhow::anyhow!(e))?)),
        (Records::Midi, Given::Word(port)) => Some(LaneInput::Midi(MidiInput { port: Some(port), channel: None })),
        (Records::Midi, Given::Table(midi)) => {
            if midi.channel.is_some_and(|ch| !(1..=16).contains(&ch)) {
                bail!("a MIDI channel is from 1 to 16");
            }
            Some(LaneInput::Midi(midi))
        }
        (Records::Audio, _) => bail!("lane {} records audio: give it channels such as \"1\" or \"1/2\"", lane.name),
        (Records::Midi, _) => bail!("lane {} records MIDI: give it a port's name, or a table of `port` and `channel`", lane.name),
    })
}

impl Project {
    /// The part that holds clip lane `id`, and the lane.
    pub(crate) fn find_clip_lane(&self, id: LaneId) -> Option<(Id, &ClipLane)> {
        self.all_parts().find_map(|part| part.clip_lane(id).map(|lane| (part.id(), lane)))
    }

    /// Refuse a strip of its own for `lane` of part `part`: only an audio
    /// lane of a part whose head is a strip or a bus takes one, and the
    /// master takes none.
    pub(crate) fn check_lane_strip(&self, part: Id, lane: &ClipLane) -> Result<()> {
        let t = self.part(part).with_context(|| format!("no part {part}"))?;
        let label = lane.label(t);
        if part == self.master.id() || self.is_root(part) {
            bail!("{label} is a lane of a master: a master plays its lanes itself");
        }
        if lane.records() != Some(Records::Audio) {
            bail!("{label} holds {} clips: only an audio lane takes a strip of its own, which has no instrument", lane.kind.as_str());
        }
        if !matches!(t.role(), Some(Role::Strip | Role::Bus)) {
            let role = t.head().map_or("folder", |node| node.body.role());
            bail!("{label} is a lane of a {role}: a lane strip plays into a strip or a bus");
        }
        if t.lane_strips().count() >= MAX_LANE_STRIPS {
            bail!("{} has {MAX_LANE_STRIPS} lane strips, the most a part can have", t.name);
        }
        Ok(())
    }

    /// Remove each wire of the project that leaves node `node`: a node
    /// that went.
    pub(crate) fn drop_wires_from(&mut self, node: NodeId) {
        for part in self.parts.iter_mut().chain(std::iter::once(&mut self.master)) {
            if part.graph.wires.iter().any(|wire| wire.from.end.node() == node) {
                Arc::make_mut(&mut Arc::make_mut(part).graph).wires.retain(|wire| wire.from.end.node() != node);
            }
        }
    }
}

impl Document {
    /// Whether `id` is a clip lane of the project.
    pub(crate) fn is_clip_lane(&self, id: Id) -> bool {
        self.project.find_clip_lane(LaneId::new(id)).is_some()
    }

    /// Change the mute and the arm of clip lane `id`, as one edit. The
    /// master part records nothing. A change that changes nothing makes
    /// no edit, and a change that fails changes nothing.
    pub(crate) fn clip_lane_set(&mut self, id: Id, patch: ClipLanePatch) -> Result<()> {
        let lane_id = LaneId::new(id);
        let (part, lane) = self.project.find_clip_lane(lane_id).with_context(|| format!("no lane {id}"))?;
        let mut new = lane.clone();
        let mut strip = None;
        for change in patch.changes()? {
            match change {
                ClipLaneChange::Mute(on) => new.mute = on,
                ClipLaneChange::Arm(arm) => new.arm = arm.applied(&new)?,
                ClipLaneChange::Strip(on) => strip = Some(on),
                ClipLaneChange::Props(props) => new.props = props,
                ClipLaneChange::Modifiers(stack) => {
                    if !stack.is_empty() && new.kind.as_str() != "midi" {
                        bail!("only a MIDI lane has modifiers: the lane \"{}\" holds {} clips", new.name, new.kind);
                    }
                    new.stack = self.check_stack(stack)?;
                }
            }
        }
        if new.props != lane.props {
            let streams = self.kinds.clip_streams();
            let ty = streams.lane_type(&new).with_context(|| format!("the lane \"{}\" has no stream", new.name))?;
            self.kinds.check_stream(&ty)?;
            self.project.check_types_after(part, &streams, |t| put_lane(t, &new))?;
        }
        if new.arm.heard() && part == self.project.master.id() {
            bail!("the master part records nothing: arm a part");
        }
        let has_strip = self.project.part(part).and_then(|t| t.lane_strip(lane_id)).is_some();
        let strip = strip.filter(|on| *on != has_strip);
        if strip == Some(true) {
            self.project.check_lane_strip(part, lane)?;
        }
        if new == *lane && strip.is_none() {
            return Ok(());
        }
        self.edit(|p| {
            let t = p.part_in(part)?;
            put_lane(t, &new)?;
            match strip {
                Some(true) => {
                    t.give_lane_strip(lane_id).context("no free place for a lane strip")?;
                }
                Some(false) => {
                    if let Some(gone) = t.take_lane_strip(lane_id) {
                        p.drop_wires_from(gone);
                    }
                }
                None => {}
            }
            Ok(())
        })
    }
}

impl Document {
    /// What an apply of `records`, the lane strips that a text gives, would
    /// change in part `id`, in words: empty when nothing changes.
    ///
    /// # Errors
    ///
    /// A record that names a lane that the part does not have, or a lane
    /// that takes no strip of its own ([`Project::check_lane_strip`]).
    pub(crate) fn lane_strips_plan(&self, id: Id, records: &[LaneStripRecord]) -> Result<Vec<String>> {
        let part = self.project.part(id).with_context(|| format!("no part {id}"))?;
        for name in records.iter().flat_map(|record| &record.lanes) {
            let lane = part.clip_lanes().find(|lane| &lane.name == name).with_context(|| format!("{} has no lane \"{name}\"", part.name))?;
            self.project.check_lane_strip(id, lane)?;
        }
        let now = part.lane_strip_records();
        let mut words = Vec::new();
        let lanes_of = |list: &[LaneStripRecord]| list.iter().flat_map(|record| record.lanes.clone()).collect::<Vec<_>>();
        let (before, after) = (lanes_of(&now), lanes_of(records));
        words.extend(after.iter().filter(|lane| !before.contains(lane)).map(|lane| format!("{lane}: a strip of its own")));
        words.extend(before.iter().filter(|lane| !after.contains(lane)).map(|lane| format!("{lane}: into the head")));
        for record in records {
            let Some(was) = now.iter().find(|was| was.place == record.place) else { continue };
            let name = record.lanes.join(", ");
            if was.gain.to_bits() != record.gain.to_bits() {
                words.push(format!("{name} strip: gain {} dB to {} dB", was.gain, record.gain));
            }
            if was.pan.to_bits() != record.pan.to_bits() {
                words.push(format!("{name} strip: pan {} to {}", was.pan, record.pan));
            }
            if was.mute != record.mute {
                words.push(format!("{name} strip: {}", if record.mute { "muted" } else { "unmuted" }));
            }
            if was.solo != record.solo {
                words.push(format!("{name} strip: {}", if record.solo { "soloed" } else { "unsoloed" }));
            }
        }
        Ok(words)
    }

    /// Put `records` in place of the lane strips of part `id`, as one edit:
    /// see [`Document::lane_strips_plan`]. A lane strip that goes takes
    /// with it each wire that leaves it.
    pub(crate) fn lane_strips_apply(&mut self, id: Id, records: Vec<LaneStripRecord>) -> Result<()> {
        self.edit(|p| {
            let t = p.part_in(id)?;
            let before: Vec<NodeId> = t.lane_strips().map(|node| node.id).collect();
            t.set_lane_strips(records);
            let gone: Vec<NodeId> = before.into_iter().filter(|node| !t.graph.nodes.contains_key(node)).collect();
            for node in gone {
                p.drop_wires_from(node);
            }
            Ok(())
        })
    }
}

/// Put `lane` in the place of the clip lane of `part` with its id.
fn put_lane(part: &mut Part, lane: &ClipLane) -> Result<()> {
    let slot = part.clip_lanes_mut().find(|l| l.id == lane.id).context("the lane went")?;
    *slot = Arc::new(lane.clone());
    Ok(())
}
