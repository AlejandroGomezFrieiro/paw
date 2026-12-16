//! Curve and state lanes: the lanes that move a value of the mix.
//!
//! A lane of base kind `curve` holds points, and a lane of base kind
//! `state` holds states and points that each name one of them. The lane
//! keeps no target. Its part keeps a live wire from the lane to a
//! parameter of a node of the part, or to the state port of a device
//! ([`LaneWire`]). [`Target`] is what the end of such a wire is, for the
//! code that plays and writes automation. The volume and the pan are the
//! gain and the pan of the head node of the part, whose id is the id of
//! the part.

use std::collections::BTreeMap;
use std::sync::Arc;

use paw_types::names::{self, Scheme};
use serde::{Deserialize, Serialize};

use super::graph::{Body, End, LaneWire, Local, Made, Port, PortRef, gain_param, local_word, made_of, made_word, send_id};
use super::ids::{NodeId, ParamKey};
use super::{Id, Part};

/// The base kind of the stream of a lane that moves a value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum LaneBase {
    /// Values joined by lines, for a parameter of a node.
    #[default]
    Curve,
    /// Indexes of the states of the lane, each held to the next point,
    /// for the state port of a device.
    State,
}

impl LaneBase {
    /// The word of the base kind in the files: `curve` or `state`.
    pub(crate) fn word(self) -> &'static str {
        match self {
            LaneBase::Curve => "curve",
            LaneBase::State => "state",
        }
    }
}

/// A lane of base kind curve or state.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(crate) struct Lane {
    pub id: Id,
    /// The name of the lane: no other curve or state lane of its part has
    /// it, and a new lane takes a name that no clip lane has either. The
    /// text of the part graph names the lane by it.
    #[serde(default)]
    pub name: String,
    #[serde(rename = "kind")]
    pub base: LaneBase,
    /// A lane that is off keeps its points but does not move its target.
    pub enabled: bool,
    /// `(beat, value)` in the units of the target, sorted by beat. Values
    /// are joined by straight lines; before the first point and after the
    /// last the nearest value holds. The files keep each point as a record
    /// (`{ "beat": 8, "value": -18 }`), so a field of a point is an
    /// addition to the format.
    #[serde(with = "point_records")]
    pub points: Vec<(f64, f64)>,
    /// How the curve goes from a point to the next where it does not go in
    /// a straight line, by the beat of the point it leaves.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub shapes: Vec<Segment>,
    /// For a state lane: the states its device takes. The value of a
    /// point is the index of one of them, and it holds up to the next
    /// point.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub states: Vec<Arc<LaneState>>,
}

/// The points of a lane as the files keep them: a list of records.
mod point_records {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    #[derive(Serialize, Deserialize)]
    struct Point {
        beat: f64,
        value: f64,
    }

    pub(super) fn serialize<S: Serializer>(points: &[(f64, f64)], serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(points.iter().map(|&(beat, value)| Point { beat, value }))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Vec<(f64, f64)>, D::Error> {
        let points = Vec::<Point>::deserialize(deserializer)?;
        Ok(points.into_iter().map(|p| (p.beat, p.value)).collect())
    }
}

/// One of the states a state lane gives its device: a whole saved state,
/// a request that changes it (an LV2 property set to a file), parameter
/// values, a program change, or some of these together. A state the device
/// takes on its audio thread (parameters, a program, a request its
/// controller can prepare) lands on the point's frame; a whole saved state
/// is loaded on the main thread. See the explanation of state lanes.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "DeviceCallData")]
pub(crate) struct StateCall {
    pub method: String,
    pub data: String,
}

/// The shape of the stretch of a lane from one point to the next.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "LaneSegment")]
pub(crate) struct Segment {
    /// The beat of the point the stretch leaves from.
    pub beat: f64,
    pub shape: Shape,
    /// For a smooth stretch, -1 to 1: above 0 it moves early and settles,
    /// below 0 it waits and then moves.
    #[serde(default)]
    pub tension: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "LaneShape")]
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
    /// An empty lane of base `base` with no name: [`Part::add_lane`] names
    /// it.
    pub(crate) fn new(id: Id, base: LaneBase) -> Self {
        Self { id, name: String::new(), base, enabled: true, points: Vec::new(), shapes: Vec::new(), states: Vec::new() }
    }

    /// The points as they are played: joined by straight lines, a held
    /// stretch as a jump at the next point and a smooth one as many short
    /// lines. The points themselves when every stretch is straight. Each
    /// point of a state lane holds to the next one.
    pub(crate) fn played(&self) -> std::borrow::Cow<'_, [(f64, f64)]> {
        self.played_holding(self.base == LaneBase::State)
    }

    /// The points as they are played when the lane moves `target`: as
    /// [`Lane::played`], and each point of the lane of a switch holds to
    /// the next one.
    pub(crate) fn played_for(&self, target: Option<&Target>) -> std::borrow::Cow<'_, [(f64, f64)]> {
        self.played_holding(self.base == LaneBase::State || target.is_some_and(Target::is_switch))
    }

    fn played_holding(&self, states: bool) -> std::borrow::Cow<'_, [(f64, f64)]> {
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


/// What the end of the wire of a lane moves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Target {
    /// The fader of the head of the part, in dB.
    Volume,
    /// The pan of the head of the part, -1 to 1.
    Pan,
    /// A parameter, by key, of a device on the part.
    Param { device: Id, param: String },
    /// The state of a device on the part: a lane of states, whose points
    /// each name one of the [`Lane::states`] and hold it up to the next
    /// point, with no curve between.
    State { device: Id },
    /// A macro of the chain of the part, by its node id: 0 to 1.
    Macro { node: Id },
    /// The level or the mute of a send node of the part.
    Send { node: NodeId, param: SendParam },
    /// The mute of the head of the part: 1 mutes the part, 0 lets it play.
    Mute,
}

/// The parameters of a send node that a lane moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SendParam {
    /// The level, in dB.
    Level,
    /// 1 mutes the send, 0 lets it play.
    Mute,
}

impl SendParam {
    /// The key of the parameter on the send node.
    pub(crate) fn key(self) -> &'static str {
        match self {
            SendParam::Level => "level",
            SendParam::Mute => "mute",
        }
    }

    fn of(key: &str) -> Option<Self> {
        match key {
            "level" => Some(SendParam::Level),
            "mute" => Some(SendParam::Mute),
            _ => None,
        }
    }
}

/// The key of the value of a macro, as the end of a wire names it.
pub(crate) const MACRO_VALUE: &str = "value";

impl Target {
    pub(crate) fn device(&self) -> Option<Id> {
        match self {
            Target::Param { device, .. } | Target::State { device } => Some(*device),
            _ => None,
        }
    }

    /// Whether the target is a switch, on or off: a lane of it holds each
    /// point to the next one, as a state lane does, and has no curve
    /// between.
    pub(crate) fn is_switch(&self) -> bool {
        matches!(self, Target::Mute | Target::Send { param: SendParam::Mute, .. })
    }

    /// The base kind of a lane that moves the target.
    pub(crate) fn base(&self) -> LaneBase {
        match self {
            Target::State { .. } => LaneBase::State,
            _ => LaneBase::Curve,
        }
    }

    /// The end of the wire from a lane of `part` to the target: `None`
    /// for the volume or the pan of a part with no head.
    pub(crate) fn end(&self, part: &Part) -> Option<PortRef> {
        let param = |node: NodeId, key: &str| PortRef { end: End::Param(node, ParamKey::from(key)), port: None };
        Some(match self {
            Target::Volume => PortRef { end: End::Param(part.graph.head?, gain_param()), port: None },
            Target::Pan => param(part.graph.head?, "pan"),
            Target::Mute => param(part.graph.head?, MUTE),
            Target::Param { device, param: key } => param(NodeId::new(*device), key),
            Target::State { device } => PortRef { end: End::Node(NodeId::new(*device)), port: Some(Port::State) },
            Target::Macro { node } => param(NodeId::new(*node), MACRO_VALUE),
            Target::Send { node, param: key } => param(*node, key.key()),
        })
    }

    /// The name of a new lane for the target on `part`.
    pub(crate) fn lane_name(&self, part: &Part) -> String {
        let device = |id: Id| {
            part.devices().iter().find(|d| d.id == id).map_or_else(|| id.to_string(), |d| d.name.clone().unwrap_or_else(|| d.kind.clone()))
        };
        match self {
            Target::Volume => "Volume".into(),
            Target::Pan => "Pan".into(),
            Target::Mute => "Mute".into(),
            Target::Param { device: id, param } => format!("{} {param}", device(*id)),
            Target::State { device: id } => format!("{} state", device(*id)),
            Target::Macro { node } => {
                let chain = part.chain().map(|c| &**c);
                let name = chain.and_then(|c| c.find_macro((*node).into())).map_or_else(|| node.to_string(), |m| m.name.clone());
                format!("Macro {name}")
            }
            Target::Send { node, param } => {
                let index = made_of(*node).and_then(|made| match made {
                    Made::Send(index) => Some(index + 1),
                    Made::MidiOut | Made::Producer(_) | Made::LaneStrip(_) => None,
                });
                format!("Send {} {}", index.unwrap_or_default(), param.key())
            }
        }
    }
}

/// The end of the wire of a lane as the text of its part writes it: the
/// local id of the node, a dot and the key of the parameter or `state`
/// (`28.gain`, `s1.level`, `29.state`).
pub(crate) fn end_text(end: &PortRef) -> String {
    let (node, key) = match (&end.end, end.port) {
        (End::Param(node, key), _) => (*node, key.to_string()),
        (End::Node(node), _) => (*node, STATE.to_owned()),
    };
    format!("{}.{key}", made_of(node).map_or_else(|| node.get().to_string(), made_word))
}

/// The end of the wire of a lane of base `base` of part `part` from its
/// text ([`end_text`]), or `None` when the text names no node.
pub(crate) fn end_of_text(part: Id, base: LaneBase, text: &str) -> Option<PortRef> {
    let (word, key) = text.split_once('.')?;
    let node = match local_word(word)? {
        Local::Made(Made::Send(index)) => send_id(part, index),
        Local::Made(Made::MidiOut | Made::Producer(_) | Made::LaneStrip(_)) => return None,
        Local::Number(id) => NodeId::new(id),
    };
    Some(match base {
        LaneBase::State if key == STATE => PortRef { end: End::Node(node), port: Some(Port::State) },
        LaneBase::State => return None,
        LaneBase::Curve => PortRef { end: End::Param(node, ParamKey::from(key)), port: None },
    })
}

/// The key of the mute of a head, as the end of a wire names it.
const MUTE: &str = "mute";

/// The key of the state port of a device in the text of a wire.
const STATE: &str = "state";

impl Part {
    /// What the wire end `end` of a lane of the part moves: a parameter or
    /// the state of a node of the part. `None` for an end that names no
    /// such thing.
    pub(crate) fn target_at(&self, end: &PortRef) -> Option<Target> {
        match (&end.end, end.port) {
            (End::Node(node), Some(Port::State)) => {
                self.devices().iter().any(|d| d.id == node.get()).then(|| Target::State { device: node.get() })
            }
            (End::Param(node, key), None) => self.param_target(*node, key.as_str()),
            _ => None,
        }
    }

    fn param_target(&self, node: NodeId, key: &str) -> Option<Target> {
        if self.graph.head == Some(node) {
            return match key {
                "gain" => Some(Target::Volume),
                "pan" => Some(Target::Pan),
                MUTE => Some(Target::Mute),
                _ => None,
            };
        }
        if let Some(found) = self.graph.nodes.get(&node) {
            return match found.body {
                Body::Send(_) => SendParam::of(key).map(|param| Target::Send { node, param }),
                _ => None,
            };
        }
        if self.devices().iter().any(|d| d.id == node.get()) {
            return Some(Target::Param { device: node.get(), param: key.to_owned() });
        }
        let is_macro = self.chain().is_some_and(|chain| chain.is_macro(node));
        (is_macro && key == MACRO_VALUE).then(|| Target::Macro { node: node.get() })
    }

    /// What lane `lane` of the part moves, by its wire: `None` for a lane
    /// with no wire, or a wire to a node that is gone.
    pub(crate) fn lane_target(&self, lane: Id) -> Option<Target> {
        let wire = self.graph.lane_wires.iter().find(|w| w.lane == lane)?;
        self.target_at(&wire.to)
    }

    /// Each lane of the part that has a target, with its target.
    pub(crate) fn targeted_lanes(&self) -> impl Iterator<Item = (&Arc<Lane>, Target)> + '_ {
        self.curve_lanes().filter_map(|lane| Some((lane, self.lane_target(lane.id)?)))
    }

    /// The lane of the part that moves `target`.
    pub(crate) fn curve_for(&self, target: &Target) -> Option<&Arc<Lane>> {
        self.targeted_lanes().find(|(_, t)| t == target).map(|(lane, _)| lane)
    }


    /// Add `lane` with a wire to `target`. A lane with no name takes the
    /// name of its target, and a name that another lane of the part has
    /// takes a number. The base kind of the lane follows the target.
    pub(crate) fn add_lane(&mut self, mut lane: Lane, target: &Target) {
        if lane.name.is_empty() {
            lane.name = target.lane_name(self);
        }
        lane.name = self.free_lane_name(&lane.name, None);
        lane.base = target.base();
        if let Some(to) = target.end(self) {
            Arc::make_mut(&mut self.graph).lane_wires.push(LaneWire { lane: lane.id, to });
        }
        self.lanes.push(lane.into());
    }

    /// `name`, or `name` with a number, so that no other lane of the part
    /// than `own` has it: neither a curve lane nor a clip lane.
    pub(crate) fn free_lane_name(&self, name: &str, own: Option<Id>) -> String {
        let taken = |candidate: &str| {
            self.lanes.iter().any(|l| Some(l.id()) != own && l.name() == candidate)
        };
        names::free(taken, name, "", Scheme::Space)
    }

    /// The end of the wire of lane `lane`, when it has one.
    pub(crate) fn lane_end(&self, lane: Id) -> Option<&PortRef> {
        self.graph.lane_wires.iter().find(|w| w.lane == lane).map(|w| &w.to)
    }

    /// Keep only the lanes that `keep` takes, given each lane and the end
    /// of its wire, and drop the wires of the others.
    pub(crate) fn retain_lanes(&mut self, mut keep: impl FnMut(&Lane, Option<&PortRef>) -> bool) {
        let gone: Vec<Id> = self.curve_lanes().filter(|l| !keep(l, self.lane_end(l.id))).map(|l| l.id).collect();
        if gone.is_empty() {
            return;
        }
        self.lanes.retain(|l| l.as_curve().is_none_or(|l| !gone.contains(&l.id)));
        Arc::make_mut(&mut self.graph).lane_wires.retain(|w| !gone.contains(&w.lane));
    }

    /// Remove the lanes whose wire ends at device or node `node`.
    pub(crate) fn drop_lanes_of(&mut self, node: Id) {
        self.retain_lanes(|_, end| end.is_none_or(|end| end.end.node().get() != node));
    }
}

#[cfg(test)]
mod tests {
    use paw_types::automation::value_at;

    use super::*;

    fn lane(shapes: Vec<Segment>) -> Lane {
        Lane { points: vec![(0.0, -12.0), (4.0, 0.0), (8.0, -6.0)], shapes, ..Lane::new(1, LaneBase::Curve) }
    }

    #[test]
    fn a_state_lane_holds_each_state_to_the_next_point() {
        let mut states = lane(Vec::new());
        states.base = LaneBase::State;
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

    #[test]
    fn the_head_of_a_part_has_the_id_of_the_part_and_a_volume_lane_feeds_its_gain() {
        let mut part = Part::new(28);
        assert_eq!(part.graph.head, Some(NodeId::new(28)), "the head");
        part.add_lane(Lane::new(1, LaneBase::Curve), &Target::Volume);
        let wire = &part.graph.lane_wires[0];
        assert_eq!((wire.lane, end_text(&wire.to)), (1, "28.gain".to_owned()));
        assert_eq!((part.lanes[0].name(), part.lane_target(1)), ("Volume", Some(Target::Volume)));
    }

    #[test]
    fn a_send_lane_feeds_the_level_of_its_send_node_and_its_record_has_the_new_form() {
        let mut project = crate::model::Project::default();
        project.parts.push(Arc::new(Part::new(28)));
        project.parts.push(Arc::new(Part::new(40)));
        project.set_sends(28, &[crate::model::Send { target: 40, level: -6.0, pre: false }]);
        let part = project.part_mut(28).unwrap();
        let target = Target::Send { node: send_id(28, 0), param: SendParam::Level };
        part.add_lane(Lane { points: vec![(0.0, -3.0)], ..Lane::new(1, LaneBase::Curve) }, &target);
        let record = serde_json::to_value(&*part).unwrap();
        assert_eq!(record["lane_wires"], serde_json::json!([{ "lane": 1, "to": "s1.level" }]));
        assert_eq!(
            record["lanes"],
            serde_json::json!([{ "id": 1, "name": "Send 1 level", "kind": "curve", "enabled": true, "points": [{ "beat": 0.0, "value": -3.0 }] }])
        );
        let back: crate::model::Project = serde_json::from_value(serde_json::to_value(&project).unwrap()).unwrap();
        assert_eq!(back.part(28).unwrap().lane_target(1), Some(target), "the wire comes back");
        let mute = Target::Send { node: send_id(28, 0), param: SendParam::Mute };
        let part = project.part_mut(28).unwrap();
        part.add_lane(Lane::new(2, LaneBase::Curve), &mute);
        assert_eq!(end_text(&part.graph.lane_wires[1].to), "s1.mute");
    }
}
