//! The lane strips of a part graph: a strip that clip lanes of the part
//! feed in place of the head (ADR 0051, `:lane.strip`).
//!
//! A lane strip has a fader, a pan, a mute and a solo, and no inserts. Its
//! id is a made id of its part ([`lane_strip_id`]), so a copy of the part
//! gives the same ids. With no wire from it, it feeds the head of its part.
//! Only an audio lane takes a strip of its own: a strip of notes needs an
//! instrument, and a lane strip has no inserts.
//!
//! A file names the lanes of a lane strip by name, and the model by id: a
//! [`LaneStripRecord`] is the form of a file.

use std::collections::BTreeMap;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

use super::{Body, MAX_LANE_STRIPS, Made, Node, Strip, lane_strip_id, made_of};
use crate::model::arm::{Arm, Records};
use crate::model::freeze::{self, Replaces};
use crate::model::ids::NodeId;
use crate::model::serde_util::is_default;
use crate::model::{Clip, ClipLane, InputChannels, LaneId, Part};

/// A lane strip as a file keeps it: its place among the lane strips of the
/// part, the names of the lanes that feed it, and its fader.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaneStripRecord {
    /// The place of the node, from 0: the node `#l1` is at place 0.
    pub place: usize,
    pub lanes: Vec<String>,
    /// The fader, in dB.
    #[serde(default, skip_serializing_if = "is_default")]
    pub gain: f64,
    /// -1 (left) to 1 (right).
    #[serde(default, skip_serializing_if = "is_default")]
    pub pan: f64,
    #[serde(default, skip_serializing_if = "is_default")]
    pub mute: bool,
    #[serde(default, skip_serializing_if = "is_default")]
    pub solo: bool,
}

/// The place of the lane strip `id` among the lane strips of its part.
pub fn lane_strip_place(id: NodeId) -> Option<usize> {
    match made_of(id)? {
        Made::LaneStrip(place) => Some(place),
        _ => None,
    }
}

impl Part {
    /// The lane strip that clip lane `lane` feeds, when it has one.
    pub fn lane_strip(&self, lane: LaneId) -> Option<NodeId> {
        self.graph.lane_feeds.get(&lane).copied()
    }

    /// The lane strips of the part, in the order of their places.
    pub fn lane_strips(&self) -> impl Iterator<Item = &Node> + '_ {
        self.graph.nodes.values().filter(|node| lane_strip_place(node.id).is_some())
    }

    /// The clip lanes that feed the lane strip `strip`, in the order of the
    /// lanes.
    pub(crate) fn lanes_of_strip(&self, strip: NodeId) -> impl Iterator<Item = &ClipLane> + '_ {
        self.clip_lanes().map(|lane| &**lane).filter(move |lane| self.lane_strip(lane.id) == Some(strip))
    }

    /// The name of the lane strip `strip`: the names of the lanes that feed
    /// it.
    pub(crate) fn lane_strip_name(&self, strip: NodeId) -> String {
        self.lanes_of_strip(strip).map(|lane| lane.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    /// The lane strip that `clip` plays in, when its lane has one.
    fn strip_of_clip(&self, clip: &Clip) -> Option<NodeId> {
        if self.graph.lane_feeds.is_empty() {
            return None;
        }
        let lane = self.lane_of_take(clip.take?)?;
        self.lane_strip(lane.id)
    }

    /// Whether `clip` plays in the strip `strip`: in the head (`None`) or
    /// in a lane strip. A clip that does not play ([`Part::plays`]) plays
    /// in no strip. The clip of the freeze of the part does not either: its
    /// file plays in place of the whole part, or not at all.
    pub fn plays_in(&self, clip: &Clip, strip: Option<NodeId>) -> bool {
        self.plays(clip) && self.strip_of_clip(clip) == strip && (freeze::replaces(clip) != Some(Replaces::Part) || true)
    }

    /// Give clip lane `lane` a strip of its own, at the first free place:
    /// a strip at 0 dB, centered. The lane strip that the lane has stays.
    /// `None` when the part has [`MAX_LANE_STRIPS`] lane strips.
    pub(crate) fn give_lane_strip(&mut self, lane: LaneId) -> Option<NodeId> {
        if let Some(strip) = self.lane_strip(lane) {
            return Some(strip);
        }
        let taken: Vec<usize> = self.lane_strips().filter_map(|node| lane_strip_place(node.id)).collect();
        let place = (0..MAX_LANE_STRIPS).find(|place| !taken.contains(place))?;
        let id = lane_strip_id(self.id(), place);
        let graph = Arc::make_mut(&mut self.graph);
        graph.nodes.insert(id, Node { id, name: String::new(), mute: false, body: Body::Strip(Strip::default()) });
        graph.lane_feeds.insert(lane, id);
        Some(id)
    }

    /// Take the strip of its own from clip lane `lane`: the lane feeds the
    /// head again. A lane strip that no lane feeds goes, with the wires of
    /// the part that name it. Gives the lane strip that the lane fed.
    pub(crate) fn take_lane_strip(&mut self, lane: LaneId) -> Option<NodeId> {
        let strip = self.lane_strip(lane)?;
        Arc::make_mut(&mut self.graph).lane_feeds.remove(&lane);
        self.drop_lost_lane_strips();
        Some(strip)
    }

    /// Drop each feed of a lane that the part does not have, and each lane
    /// strip that no lane feeds, with the wires of the part that name it.
    /// True when something went.
    pub(crate) fn drop_lost_lane_strips(&mut self) -> bool {
        let lost_feed = |part: &Part, lane: &LaneId| part.clip_lane(*lane).is_none();
        let fed = |part: &Part, node: &Node| part.graph.lane_feeds.values().any(|strip| *strip == node.id);
        let any_lost = self.graph.lane_feeds.keys().any(|lane| lost_feed(self, lane))
            || self.lane_strips().any(|node| !fed(self, node));
        if !any_lost {
            return false;
        }
        let lanes: Vec<LaneId> = self.graph.lane_feeds.keys().copied().filter(|lane| lost_feed(self, lane)).collect();
        let graph = Arc::make_mut(&mut self.graph);
        for lane in lanes {
            graph.lane_feeds.remove(&lane);
        }
        let gone: Vec<NodeId> = graph
            .nodes
            .keys()
            .copied()
            .filter(|id| lane_strip_place(*id).is_some() && !graph.lane_feeds.values().any(|strip| strip == id))
            .collect();
        graph.nodes.retain(|id, _| !gone.contains(id));
        graph.wires.retain(|wire| !gone.contains(&wire.from.end.node()) && !gone.contains(&wire.to.end.node()));
        true
    }

    /// The lane strips of the part as a file keeps them.
    pub(crate) fn lane_strip_records(&self) -> Vec<LaneStripRecord> {
        self.lane_strips()
            .filter_map(|node| {
                let strip = node.body.strip()?;
                Some(LaneStripRecord {
                    place: lane_strip_place(node.id)?,
                    lanes: self.lanes_of_strip(node.id).map(|lane| lane.name.clone()).collect(),
                    gain: strip.gain_db,
                    pan: strip.pan,
                    mute: node.mute,
                    solo: strip.solo,
                })
            })
            .collect()
    }

    /// Put `records` in place of the lane strips of the part. A lane is
    /// found by its name among the audio lanes of the part: each name that
    /// no audio lane has is in the list that this gives back, and a strip
    /// that no lane feeds is left out.
    pub fn set_lane_strips(&mut self, records: Vec<LaneStripRecord>) -> Vec<String> {
        let audio: BTreeMap<String, LaneId> = self
            .clip_lanes()
            .filter(|lane| lane.records() == Some(Records::Audio))
            .rev()
            .map(|lane| (lane.name.clone(), lane.id))
            .collect();
        let part = self.id();
        let mut missing = Vec::new();
        let graph = Arc::make_mut(&mut self.graph);
        graph.nodes.retain(|id, _| lane_strip_place(*id).is_none());
        graph.lane_feeds.clear();
        for record in records {
            if record.place >= MAX_LANE_STRIPS {
                missing.extend(record.lanes);
                continue;
            }
            let id = lane_strip_id(part, record.place);
            for name in record.lanes {
                match audio.get(&name) {
                    Some(lane) => {
                        graph.lane_feeds.insert(*lane, id);
                    }
                    None => missing.push(name),
                }
            }
            if graph.lane_feeds.values().any(|strip| *strip == id) {
                let strip = Strip { gain_db: record.gain, pan: record.pan, solo: record.solo, ..Strip::default() };
                graph.nodes.insert(id, Node { id, name: String::new(), mute: record.mute, body: Body::Strip(strip) });
            }
        }
        missing
    }

    /// The audio input that the lane strip `strip` hears, with its arm: of
    /// the first lane that feeds it with an input that is armed or
    /// monitored, else of the first one with an input.
    pub fn lane_strip_input(&self, strip: NodeId) -> Option<(InputChannels, &Arm)> {
        let with_input = || self.lanes_of_strip(strip).filter_map(|lane| lane.audio_input().map(|input| (input, &lane.arm)));
        with_input().find(|(_, arm)| arm.heard()).or_else(|| with_input().next())
    }
}

impl crate::model::Project {
    /// Take from each part the names of the lanes that its file gave a
    /// lane strip and that it does not have: a sentence for each, for the
    /// problems of a load.
    pub(crate) fn take_lost_lane_strips(&mut self) -> Vec<String> {
        let mut problems = Vec::new();
        for part in self.parts.iter_mut().chain(std::iter::once(&mut self.master)) {
            if part.graph.lost_lanes.is_empty() {
                continue;
            }
            let part = Arc::make_mut(part);
            let lost = std::mem::take(&mut Arc::make_mut(&mut part.graph).lost_lanes);
            problems.extend(lost.into_iter().map(|lane| format!("{} has no audio lane \"{lane}\" to feed a lane strip: the name is left out", part.name)));
        }
        problems
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::{Project, TakeId};

    /// A part 4 with two audio lanes, Audio (lane 10, take 11) and Room
    /// (lane 20, take 21), and one clip on each: 5 on Audio, 6 on Room.
    fn duo() -> Part {
        let mut part = Part::new(4);
        let mut ids = 10..;
        part.lane_for(Records::Audio, &mut || ids.next().unwrap());
        let mut room = ClipLane::new(LaneId::new(20), TakeId::new(21), Records::Audio.kind());
        room.name = "Room".into();
        part.lanes.push(room.into());
        for (id, take) in [(5, 11), (6, 21)] {
            let clip: Clip = serde_json::from_value(json!({ "id": id, "name": "c", "start": 0.0, "length": 4.0, "muted": false,
                "content": { "kind": "midi", "notes": [] }, "take": take }))
            .unwrap();
            part.clips.push(Arc::new(clip));
        }
        part
    }

    /// The ids of the clips of `part` that play in `strip`.
    fn playing(part: &Part, strip: Option<NodeId>) -> Vec<u64> {
        part.clips.iter().filter(|clip| part.plays_in(clip, strip)).map(|clip| clip.id).collect()
    }

    #[test]
    fn a_lane_with_a_strip_of_its_own_plays_there_and_back_in_the_head_when_it_gives_it_up() {
        let mut part = duo();
        let strip = part.give_lane_strip(LaneId::new(20)).unwrap();
        assert_eq!(made_of(strip), Some(Made::LaneStrip(0)), "the first lane strip is at place 0");
        assert_eq!(part.give_lane_strip(LaneId::new(20)), Some(strip), "a lane keeps the strip that it has");
        assert_eq!((playing(&part, None), playing(&part, Some(strip))), (vec![5], vec![6]), "Room plays in its strip");
        assert_eq!(part.lane_strip_name(strip), "Room");
        assert_eq!(part.take_lane_strip(LaneId::new(20)), Some(strip));
        assert_eq!((playing(&part, None), part.lane_strips().count()), (vec![5, 6], 0), "both play in the head, and the strip is gone");
    }

    #[test]
    fn a_new_lane_strip_takes_the_first_free_place() {
        let mut part = duo();
        let first = part.give_lane_strip(LaneId::new(10)).unwrap();
        let second = part.give_lane_strip(LaneId::new(20)).unwrap();
        part.take_lane_strip(LaneId::new(10));
        assert_eq!(part.give_lane_strip(LaneId::new(10)), Some(first), "place 0 is free again");
        assert_eq!(made_of(second), Some(Made::LaneStrip(1)), "the other strip keeps its place");
    }

    #[test]
    fn the_strip_of_a_lane_hears_the_input_of_the_lane_and_the_head_hears_the_other_lane() {
        use crate::model::arm::LaneInput;
        let mut part = duo();
        for (lane, input) in part.clip_lanes_mut().zip(["1", "2"]) {
            let lane = Arc::make_mut(lane);
            lane.arm.input = Some(LaneInput::Audio(input.parse().unwrap()));
            lane.arm.armed = true;
        }
        assert_eq!(part.heard_audio().map(|(input, _)| input.to_string()), Some("1".into()), "the head hears Audio");
        let strip = part.give_lane_strip(LaneId::new(10)).unwrap();
        assert_eq!(part.heard_audio().map(|(input, _)| input.to_string()), Some("2".into()), "the head hears Room");
        assert_eq!(part.lane_strip_input(strip).map(|(input, _)| input.to_string()), Some("1".into()), "the strip hears Audio");
    }

    #[test]
    fn a_part_record_keeps_its_lane_strips_by_the_names_of_their_lanes() {
        let mut part = duo();
        let strip = part.give_lane_strip(LaneId::new(20)).unwrap();
        let node = Arc::make_mut(&mut part.graph).nodes.get_mut(&strip).unwrap();
        node.mute = true;
        node.body.strip_mut().unwrap().gain_db = -3.0;
        let record = serde_json::to_value(crate::model::record::PartRecord::from(part.clone())).unwrap();
        assert_eq!(record["lane_strips"], json!([{ "place": 0, "lanes": ["Room"], "gain": -3.0, "mute": true }]));
        let again = Part::from(serde_json::from_value::<crate::model::record::PartRecord>(record).unwrap());
        assert_eq!((again.graph.lane_feeds.clone(), again.graph.nodes.get(&strip)), (part.graph.lane_feeds.clone(), part.graph.nodes.get(&strip)));
    }

    #[test]
    fn a_file_that_gives_a_gone_lane_a_strip_opens_with_a_problem_that_names_the_lane() {
        let mut part = duo();
        part.name = "Drums".into();
        part.give_lane_strip(LaneId::new(20)).unwrap();
        let mut project = Project::default();
        project.parts.push(Arc::new(part));
        let mut json = serde_json::to_value(&project).unwrap();
        let drums = json["parts"].as_array_mut().unwrap().iter_mut().find(|t| t["id"] == 4).unwrap();
        drums["lane_strips"][0]["lanes"] = json!(["Gone"]);
        let mut again: Project = serde_json::from_value(json).unwrap();
        assert_eq!(again.take_route_problems(), ["Drums has no audio lane \"Gone\" to feed a lane strip: the name is left out"]);
        assert_eq!(again.part(4).map(|t| t.lane_strips().count()), Some(0), "the strip that no lane feeds is left out");
    }

    #[test]
    fn a_part_takes_no_more_lane_strips_than_its_places() {
        let mut part = duo();
        for place in 0..MAX_LANE_STRIPS {
            let id = lane_strip_id(4, place);
            let graph = Arc::make_mut(&mut part.graph);
            graph.nodes.insert(id, Node { id, name: String::new(), mute: false, body: Body::Strip(Strip::default()) });
            graph.lane_feeds.insert(LaneId::new(1000 + place as u64), id);
        }
        assert_eq!(part.give_lane_strip(LaneId::new(20)), None, "no place is free, and no producer id is taken");
    }

    #[test]
    fn a_lane_that_goes_takes_its_strip_and_the_wires_that_leave_it() {
        let mut project = Project::default();
        let mut part = duo();
        let strip = part.give_lane_strip(LaneId::new(20)).unwrap();
        project.parts.push(Arc::new(part));
        let part = project.part_mut(4).unwrap();
        part.lanes.retain(|lane| lane.id() != 20);
        part.clips.retain(|clip| clip.id != 6);
        let mut next = 100;
        project.fit_lanes(None, &mut next);
        let part = project.part(4).unwrap();
        assert_eq!((part.graph.lane_feeds.len(), part.graph.nodes.contains_key(&strip)), (0, false));
    }
}
