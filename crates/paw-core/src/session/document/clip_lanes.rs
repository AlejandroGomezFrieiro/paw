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
use crate::model::{ClipLane, Id, LaneId, MidiInput, Project};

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
        /// The properties of the stream of the lane, such as `channels`
        /// of audio or `lyrics` of MIDI. They replace the properties that
        /// the lane had; an empty table gives the defaults of the stream.
        #[schemars(with = "std::collections::BTreeMap<String, serde_json::Value>", extend("x-teal" = "StreamProps"))]
        "props" props: Props => Props value,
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
        for change in patch.changes()? {
            match change {
                ClipLaneChange::Mute(on) => new.mute = on,
                ClipLaneChange::Arm(arm) => new.arm = arm.applied(&new)?,
                ClipLaneChange::Props(props) => new.props = props,
            }
        }
        if new.props != lane.props {
            let streams = self.kinds.clip_streams();
            let ty = streams.lane_type(&new).with_context(|| format!("the lane \"{}\" has no stream", new.name))?;
            self.kinds.check_stream(&ty)?;
            let mut after = self.project.clone();
            let slot = after.part_in(part)?.clip_lanes_mut().find(|l| l.id == lane_id).context("the lane went")?;
            *slot = Arc::new(new.clone());
            after.check_types_of(part, &streams)?;
        }
        if new.arm.heard() && part == self.project.master.id() {
            bail!("the master part records nothing: arm a part");
        }
        if new == *lane {
            return Ok(());
        }
        self.edit(|p| {
            let t = p.part_in(part)?;
            let slot = t.clip_lanes_mut().find(|l| l.id == lane_id).context("the lane went")?;
            *slot = Arc::new(new);
            Ok(())
        })
    }
}
