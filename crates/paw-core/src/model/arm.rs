//! The arm, the monitor and the input of a clip lane whose kind records
//! (ADR 0052): audio lanes take audio input channels, MIDI lanes a MIDI
//! input. The part keeps them in its lanes, and gives the fields of the
//! part of before (`armed`, `input`, `monitor`, `midi_input`) as views of
//! its lanes that record.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::kinds::{ClipFamily, KindId};
use super::{ClipLane, InputChannels, MidiInput, Part, TakeId};
use super::{Id, LaneId};
use crate::model::serde_util::is_default;

/// How a lane records: whether it is armed, whether its input is heard
/// when it is not armed, and its input.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "LaneArm")]
pub(crate) struct Arm {
    /// The lane records when the song records, and its input is heard.
    #[serde(default, skip_serializing_if = "is_default")]
    pub armed: bool,
    /// The input is heard also when the lane is not armed.
    #[serde(default, skip_serializing_if = "is_default")]
    pub monitor: bool,
    /// The input of the lane: audio channels for an audio lane (`"1"`,
    /// `"1/2"`), or a MIDI port and channel for a MIDI lane. With none, an
    /// audio lane hears nothing and a MIDI lane hears every port and channel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<serde_json::Value>", extend("x-teal" = "string | MidiInput"))]
    pub input: Option<LaneInput>,
}

impl Arm {
    /// Whether the arm is as a new lane has it: not armed, not heard, no
    /// input.
    pub(crate) fn is_rest(&self) -> bool {
        *self == Self::default()
    }

    /// Whether the input of the lane is heard.
    pub(crate) fn heard(&self) -> bool {
        self.armed || self.monitor
    }
}

/// The input of a lane that records.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum LaneInput {
    /// Audio channels, as `"1"` or `"1/2"`.
    Audio(InputChannels),
    /// A MIDI port and channel.
    Midi(MidiInput),
}

/// The kinds of lane that record, and so have an arm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Records {
    Audio,
    Midi,
}

impl Records {
    /// The kind of recording of a lane of clip kind `kind`, or `None` for
    /// a kind that does not record.
    pub(crate) fn of(kind: &KindId<ClipFamily>) -> Option<Self> {
        match kind.as_str() {
            "audio" => Some(Self::Audio),
            "midi" => Some(Self::Midi),
            _ => None,
        }
    }

    /// The clip kind of a lane that records this way.
    pub(crate) fn kind(self) -> KindId<ClipFamily> {
        let name = match self {
            Self::Audio => "audio",
            Self::Midi => "midi",
        };
        name.parse().expect("audio and midi are names of clip kinds")
    }
}

impl ClipLane {
    /// How the lane records, or `None` when its kind does not record.
    pub(crate) fn records(&self) -> Option<Records> {
        Records::of(&self.kind)
    }

    /// The audio channels of an audio lane.
    pub(crate) fn audio_input(&self) -> Option<InputChannels> {
        match self.arm.input {
            Some(LaneInput::Audio(channels)) => Some(channels),
            _ => None,
        }
    }

    /// The MIDI input of a MIDI lane; `None` for every port and channel.
    pub(crate) fn midi_input(&self) -> Option<&MidiInput> {
        match &self.arm.input {
            Some(LaneInput::Midi(midi)) => Some(midi),
            _ => None,
        }
    }

    /// The name of the lane for a message: `Part/Lane`.
    pub(crate) fn label(&self, part: &Part) -> String {
        format!("{}/{}", part.name, self.name)
    }

    /// Refuse an arm that the lane cannot have: an arm of a kind that does
    /// not record, or an input of the other kind.
    pub(crate) fn check_arm(&self, arm: &Arm) -> anyhow::Result<()> {
        let Some(records) = self.records() else {
            if arm.is_rest() {
                return Ok(());
            }
            anyhow::bail!("lane {} holds {} clips, which do not record", self.name, self.kind.as_str());
        };
        match (records, &arm.input) {
            (_, None) | (Records::Audio, Some(LaneInput::Audio(_))) | (Records::Midi, Some(LaneInput::Midi(_))) => Ok(()),
            (Records::Audio, Some(LaneInput::Midi(_))) => {
                anyhow::bail!("lane {} records audio: give it channels such as \"1\" or \"1/2\"", self.name)
            }
            (Records::Midi, Some(LaneInput::Audio(_))) => {
                anyhow::bail!("lane {} records MIDI: give it a port and a channel", self.name)
            }
        }
    }
}

impl super::Project {
    /// Put at rest each arm that its lane cannot have
    /// ([`ClipLane::check_arm`]), and each arm of the master, which records
    /// nothing. Gives a sentence for each, for the problems of a load.
    pub(crate) fn rest_bad_arms(&mut self) -> Vec<String> {
        let master = self.master.id;
        let mut problems = Vec::new();
        for part in self.parts.iter_mut().chain(std::iter::once(&mut self.master)) {
            let on_master = part.id == master;
            let why = |lane: &ClipLane| {
                if lane.arm.is_rest() {
                    None
                } else if on_master {
                    Some("the master part records nothing".to_string())
                } else {
                    lane.check_arm(&lane.arm).err().map(|e| format!("{e:#}"))
                }
            };
            if part.clip_lanes().all(|l| why(l).is_none()) {
                continue;
            }
            let part = Arc::make_mut(part);
            let name = part.name.clone();
            for lane in part.clip_lanes_mut() {
                if let Some(why) = why(lane) {
                    problems.push(format!("{name}/{}: {why}: its arm is left out", lane.name));
                    Arc::make_mut(lane).arm = Arm::default();
                }
            }
        }
        problems
    }
}

impl Part {
    /// The lanes of the part that record, in order.
    pub(crate) fn recording_lanes(&self) -> impl Iterator<Item = &ClipLane> + '_ {
        self.clip_lanes().map(|l| &**l).filter(|l| l.records().is_some())
    }

    /// The first lane that records `records`.
    fn first_lane(&self, records: Records) -> Option<&ClipLane> {
        self.recording_lanes().find(|l| l.records() == Some(records))
    }

    /// Whether a lane of the part is armed.
    pub(crate) fn armed(&self) -> bool {
        self.recording_lanes().any(|l| l.arm.armed)
    }

    /// Whether a lane of the part hears its input when it is not armed.
    pub(crate) fn monitor(&self) -> bool {
        self.recording_lanes().any(|l| l.arm.monitor)
    }

    /// The audio input of the part: that of its first audio lane.
    pub(crate) fn input(&self) -> Option<InputChannels> {
        self.first_lane(Records::Audio).and_then(ClipLane::audio_input)
    }

    /// The MIDI input of the part: that of its first MIDI lane.
    pub(crate) fn midi_input(&self) -> Option<&MidiInput> {
        self.first_lane(Records::Midi).and_then(ClipLane::midi_input)
    }

    /// The audio lane whose input the head strip of the part hears: the
    /// first one with an input that is armed or monitored, else the first
    /// one with an input. A strip hears one audio lane (ADR 0081), and a
    /// lane with a strip of its own feeds that strip, not the head.
    pub(crate) fn heard_audio_lane(&self) -> Option<&ClipLane> {
        let with_input = || {
            self.recording_lanes().filter(|l| {
                l.records() == Some(Records::Audio) && l.audio_input().is_some() && self.lane_strip(l.id).is_none()
            })
        };
        with_input().find(|l| l.arm.heard()).or_else(|| with_input().next())
    }

    /// The channels and the arm of [`heard_audio_lane`](Self::heard_audio_lane).
    pub(crate) fn heard_audio(&self) -> Option<(InputChannels, &Arm)> {
        self.heard_audio_lane().and_then(|l| l.audio_input().map(|i| (i, &l.arm)))
    }

    /// The armed MIDI lanes of the part that record nothing: each one but
    /// [`heard_midi`](Self::heard_midi), because a strip plays one MIDI
    /// lane (ADR 0081).
    pub(crate) fn silent_midi_lanes(&self) -> impl Iterator<Item = &ClipLane> + '_ {
        let heard = self.heard_midi().map(|l| l.id);
        self.recording_lanes()
            .filter(move |l| l.records() == Some(Records::Midi) && l.arm.armed && Some(l.id) != heard)
    }

    /// The MIDI lane whose input the strip of the part plays: the first
    /// armed one, else the first monitored one, else the first one.
    pub(crate) fn heard_midi(&self) -> Option<&ClipLane> {
        let midi = || self.recording_lanes().filter(|l| l.records() == Some(Records::Midi));
        midi().find(|l| l.arm.armed).or_else(|| midi().find(|l| l.arm.monitor)).or_else(|| midi().next())
    }

    /// The lane of the part that a change of an input of `records` goes
    /// to: its first lane of that kind, made when there is none. New ids
    /// come from `next_id`. Gives the lane and whether it is new.
    pub(crate) fn lane_for(&mut self, records: Records, next_id: &mut impl FnMut() -> Id) -> (&mut ClipLane, bool) {
        let made = self.first_lane(records).is_none();
        if made {
            let lane = ClipLane::new(LaneId::new(next_id()), TakeId::new(next_id()), records.kind());
            self.add_clip_lane(lane);
        }
        let kind = records.kind();
        let lane = self.clip_lanes_mut().find(|l| l.kind == kind).expect("the lane is there or was made");
        (Arc::make_mut(lane), made)
    }

    /// Give the part the audio input `input` on its first audio lane, made
    /// when there is none. A new audio lane takes the arm and the monitor
    /// of the part, and each MIDI lane with no input that holds no clip
    /// gives them up: an armed part with an input records audio.
    pub(crate) fn set_audio_input(&mut self, input: Option<InputChannels>, next_id: &mut impl FnMut() -> Id) {
        if input.is_none() && self.input().is_none() {
            return;
        }
        let (armed, monitor) = (self.armed(), self.monitor());
        let used = self.used_takes();
        let (lane, made) = self.lane_for(Records::Audio, next_id);
        lane.arm.input = input.map(LaneInput::Audio);
        if !made {
            return;
        }
        lane.arm.armed = armed;
        lane.arm.monitor = monitor;
        let midi = Records::Midi.kind();
        for lane in self.clip_lanes_mut() {
            let unused = lane.takes.iter().all(|take| !used.contains(&take.id));
            if lane.kind == midi && lane.arm.input.is_none() && unused {
                let lane = Arc::make_mut(lane);
                lane.arm.armed = false;
                lane.arm.monitor = false;
            }
        }
    }

    /// Arm or disarm each lane of the part that records. A part with no
    /// such lane that is armed gets a MIDI lane, which it arms: a part has
    /// no audio input before it has an audio lane. Gives the name of the
    /// new lane.
    pub(crate) fn arm_all(&mut self, on: bool, next_id: &mut impl FnMut() -> Id) -> Option<String> {
        self.set_each(on, next_id, |arm, on| arm.armed = on)
    }

    /// Hear the input of each lane of the part that records, or stop, as
    /// [`arm_all`](Self::arm_all) arms them.
    pub(crate) fn monitor_all(&mut self, on: bool, next_id: &mut impl FnMut() -> Id) -> Option<String> {
        self.set_each(on, next_id, |arm, on| arm.monitor = on)
    }

    /// Put the arm of each lane of the part at rest: not armed, not
    /// heard, and with no input when `inputs` is true.
    pub(crate) fn rest_arms(&mut self, inputs: bool) {
        for lane in self.clip_lanes_mut() {
            let input = if inputs { None } else { lane.arm.input.clone() };
            let arm = Arm { input, ..Arm::default() };
            if arm != lane.arm {
                Arc::make_mut(lane).arm = arm;
            }
        }
    }

    fn set_each(&mut self, on: bool, next_id: &mut impl FnMut() -> Id, set: impl Fn(&mut Arm, bool)) -> Option<String> {
        let made = if on && self.recording_lanes().next().is_none() {
            let (lane, _) = self.lane_for(Records::Midi, next_id);
            Some(lane.name.clone())
        } else {
            None
        };
        for lane in self.clip_lanes_mut() {
            if lane.records().is_some() {
                let mut arm = lane.arm.clone();
                set(&mut arm, on);
                if arm != lane.arm {
                    Arc::make_mut(lane).arm = arm;
                }
            }
        }
        made
    }
}

/// The arm of a part of an old file, as its fields gave it, for the
/// converter of old projects: the part gets it on the lane that the old
/// recorder wrote into.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct OldArm {
    pub armed: bool,
    pub monitor: bool,
    pub input: Option<InputChannels>,
    pub midi_input: Option<MidiInput>,
}

impl OldArm {
    /// Put the arm on the lane that the old recorder wrote into: the
    /// first audio lane when the part has an audio input, else the first
    /// MIDI lane. A part with no such lane gets one, with the id `id`
    /// (the id of the part) for its lane and its take: the fit of the
    /// lanes, which runs on each project that is read, gives it new ids,
    /// because they meet the id of the part. A MIDI input goes on the
    /// first MIDI lane too.
    pub(crate) fn put(self, part: &mut Part, id: Id) {
        if self == Self::default() {
            return;
        }
        let mut same = || id;
        let records = if self.input.is_some() { Records::Audio } else { Records::Midi };
        if self.armed || self.monitor || self.input.is_some() {
            let (lane, _) = part.lane_for(records, &mut same);
            lane.arm.armed = self.armed;
            lane.arm.monitor = self.monitor;
            if let Some(input) = self.input {
                lane.arm.input = Some(LaneInput::Audio(input));
            }
        }
        if let Some(midi) = self.midi_input {
            let (lane, _) = part.lane_for(Records::Midi, &mut same);
            lane.arm.input = Some(LaneInput::Midi(midi));
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::model::Project;

    /// A project of one part of an old file with the fields `old` and the
    /// clips `clips`, read and fitted as a project that comes in.
    fn read(old: Value, clips: Value) -> Project {
        let mut part = json!({ "id": 1, "name": "Vocal", "volume": 0.0, "pan": 0.0, "mute": false,
            "solo": false, "output": null, "sends": [], "color": null, "devices": [], "clips": clips });
        part.as_object_mut().unwrap().extend(old.as_object().unwrap().clone());
        let master = json!({ "id": 0, "name": "Master", "volume": 0.0, "pan": 0.0, "mute": false,
            "solo": false, "output": null, "sends": [], "color": null, "devices": [], "clips": [] });
        let mut project: Project = serde_json::from_value(json!({
            "name": "t", "tempo": 120.0, "sig_num": 4, "sig_den": 4, "master": master, "parts": [part],
        }))
        .unwrap();
        let mut next_id = project.max_id() + 1;
        project.fit_lanes(None, &mut next_id);
        project
    }

    /// Each lane of part 1 as `name kind arm`, with the input as JSON.
    fn lanes(project: &Project) -> Vec<String> {
        let part = project.part(1).unwrap();
        part.clip_lanes()
            .map(|l| format!("{} {} {}", l.name, l.kind.as_str(), serde_json::to_string(&l.arm).unwrap()))
            .collect()
    }

    #[test]
    fn an_old_armed_part_with_an_input_arms_a_new_audio_lane_with_that_input() {
        let project = read(json!({ "armed": true, "input": "1/2", "monitor": true }), json!([]));
        assert_eq!(lanes(&project), [r#"Audio audio {"armed":true,"monitor":true,"input":"1/2"}"#]);
        let lane = project.part(1).unwrap().clip_lanes().next().expect("a lane");
        assert_ne!(lane.id.get(), 1, "the new lane has an id of its own");
    }

    #[test]
    fn an_old_armed_part_without_an_input_arms_its_midi_lane() {
        let clip = json!([{ "id": 5, "name": "c", "start": 0.0, "length": 4.0, "muted": false,
            "content": { "kind": "midi", "notes": [] } }]);
        let project = read(json!({ "armed": true, "midi_input": { "port": "Keys", "channel": 2 } }), clip);
        assert_eq!(lanes(&project), [r#"Notes midi {"armed":true,"input":{"port":"Keys","channel":2}}"#]);
    }

    #[test]
    fn an_old_part_that_is_not_armed_gets_no_lane() {
        assert_eq!(lanes(&read(json!({ "armed": false, "monitor": false }), json!([]))), Vec::<String>::new());
    }

    #[test]
    fn arming_a_part_with_no_lane_that_records_adds_a_midi_lane_and_a_disarm_keeps_the_others() {
        let mut part = Part::new(1);
        let mut ids = 10..;
        let made = part.arm_all(true, &mut || ids.next().unwrap());
        assert_eq!(made.as_deref(), Some("Notes"), "the new lane");
        assert!(part.armed());
        assert_eq!(part.arm_all(true, &mut || unreachable!("no second lane")), None);
        part.arm_all(false, &mut || unreachable!("a disarm adds no lane"));
        assert!(!part.armed());
    }

    #[test]
    fn an_input_given_to_an_armed_part_moves_its_arm_from_the_empty_midi_lane_to_a_new_audio_lane() {
        let mut part = Part::new(1);
        let mut ids = 10..;
        part.arm_all(true, &mut || ids.next().unwrap());
        part.set_audio_input(Some("2".parse().unwrap()), &mut || ids.next().unwrap());
        let arms: Vec<String> = part
            .clip_lanes()
            .map(|l| format!("{} {}", l.name, serde_json::to_string(&l.arm).unwrap()))
            .collect();
        assert_eq!(arms, ["Notes {}", r#"Audio {"armed":true,"input":"2"}"#]);
    }

    #[test]
    fn a_project_put_in_place_rests_the_arms_that_its_lanes_cannot_have_and_says_so() {
        let clip = json!([{ "id": 5, "name": "c", "start": 0.0, "length": 4.0, "muted": false,
            "content": { "kind": "midi", "notes": [] } }]);
        let mut project = read(json!({}), clip);
        let part = Arc::make_mut(&mut project.parts[0]);
        Arc::make_mut(part.clip_lanes_mut().next().expect("a lane")).arm =
            Arm { armed: true, input: Some(LaneInput::Audio("1".parse().unwrap())), ..Arm::default() };
        let mut nest = ClipLane::new(LaneId::new(20), TakeId::new(21), "nest".parse().unwrap());
        nest.arm.armed = true;
        part.lanes.push(nest.into());
        let mut again: Project = serde_json::from_value(serde_json::to_value(&project).unwrap()).unwrap();
        let arms: Vec<bool> = again.part(1).unwrap().clip_lanes().map(|l| l.arm.is_rest()).collect();
        assert_eq!(arms, [true, true], "both arms at rest");
        assert_eq!(again.take_route_problems(), [
            "Vocal/Notes: lane Notes records MIDI: give it a port and a channel: its arm is left out",
            "Vocal/Subprojects: lane Subprojects holds nest clips, which do not record: its arm is left out",
        ]);
    }

    #[test]
    fn the_strip_hears_no_audio_from_a_midi_lane_with_channels() {
        let mut part = Part::new(1);
        let mut ids = 10..;
        let (midi, _) = part.lane_for(Records::Midi, &mut || ids.next().unwrap());
        midi.arm = Arm { armed: true, input: Some(LaneInput::Audio("1".parse().unwrap())), ..Arm::default() };
        assert_eq!(part.heard_audio(), None);
    }

    #[test]
    fn a_part_plays_its_first_armed_midi_lane_and_the_other_armed_midi_lanes_are_silent() {
        let mut part = Part::new(1);
        let mut ids = 10..;
        part.lane_for(Records::Midi, &mut || ids.next().unwrap());
        let mut second = ClipLane::new(LaneId::new(30), TakeId::new(31), Records::Midi.kind());
        second.name = "Keys 2".into();
        part.lanes.push(second.into());
        part.arm_all(true, &mut || unreachable!("both lanes are there"));
        assert_eq!(part.heard_midi().map(|l| l.name.as_str()), Some("Notes"));
        let silent: Vec<&str> = part.silent_midi_lanes().map(|l| l.name.as_str()).collect();
        assert_eq!(silent, ["Keys 2"]);
    }

    #[test]
    fn a_lane_refuses_an_input_of_the_other_kind_and_an_arm_of_a_kind_that_does_not_record() {
        let mut part = Part::new(1);
        let mut ids = 10..;
        let (audio, _) = part.lane_for(Records::Audio, &mut || ids.next().unwrap());
        let midi = Arm { input: Some(LaneInput::Midi(MidiInput::default())), ..Arm::default() };
        let Err(error) = audio.check_arm(&midi) else { panic!("a MIDI input on an audio lane") };
        assert_eq!(error.to_string(), "lane Audio records audio: give it channels such as \"1\" or \"1/2\"");
        let nest = ClipLane::new(LaneId::new(20), TakeId::new(21), "nest".parse().unwrap());
        let Err(error) = nest.check_arm(&Arm { armed: true, ..Arm::default() }) else { panic!("an armed nest lane") };
        assert_eq!(error.to_string(), "lane Subprojects holds nest clips, which do not record");
    }
}
