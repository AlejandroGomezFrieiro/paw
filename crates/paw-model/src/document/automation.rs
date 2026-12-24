//! Automation lanes: their points, shapes and states, as the model holds
//! them. The range of a plugin parameter is the live plugin's: the session
//! gives it ([`ParamRange`]). Adding a lane asks the plugin, so it is the
//! session's, in `session/automation.rs`.
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::sync::Arc;

use anyhow::{Context, Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Serialize;

use super::Document;
use super::values::patch;
use super::graph::WireEnd;
use crate::model::{Id, Lane, LaneBase, LaneState, Part, Segment, SendParam, Shape, Target};

/// The lowest and highest value of a plugin's parameter (device, key),
/// or none when the plugin is not there to say.
pub(crate) type ParamRange<'a> = &'a dyn Fn(Id, &str) -> Option<(f64, f64)>;

/// A lane as `paw.api.lane_get` gives it, without its points.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "Lane")]
pub struct LaneView<'a> {
    id: Id,
    part: Id,
    /// The name of the lane, one name in its part.
    name: &'a str,
    /// `curve`, or `state` for a lane of states.
    kind: LaneBase,
    /// A lane that is off keeps its points but does not move its target.
    enabled: bool,
    point_count: usize,
    /// The lowest value of the target.
    min: f64,
    /// The highest value of the target.
    max: f64,
    /// What the lane moves; nil for a lane whose wire names nothing.
    target: Option<LaneTarget>,
    /// The end of the wire of the lane: `{ node = id, param = key }`, or
    /// `{ node = id, port = "state" }` for a state lane.
    to: Option<WireEnd>,
    /// The device of a parameter or state lane.
    device: Option<Id>,
    /// The key of the parameter of a parameter lane, or `level` or `mute`
    /// of a send lane.
    param: Option<String>,
    /// The names of the states of a state lane.
    states: Option<Vec<&'a str>>,
    /// The macro of a macro lane, by its id in the part's chain, or the
    /// send node of a send lane.
    node: Option<Id>,
}

/// What a lane moves.
#[derive(Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
enum LaneTarget {
    Volume,
    Pan,
    Param,
    State,
    Macro,
    Send,
    Mute,
}

impl<'a> LaneView<'a> {
    fn of(l: &'a Lane, part: &Part, param_range: ParamRange) -> Self {
        let target = part.lane_target(l.id);
        let (min, max) = target_range(target.as_ref(), l.base, l.states.len(), param_range);
        let states = (l.base == LaneBase::State).then(|| l.states.iter().map(|s| s.name.as_str()).collect());
        let (kind, device, node, param) = match &target {
            None => (None, None, None, None),
            Some(Target::Volume) => (Some(LaneTarget::Volume), None, None, None),
            Some(Target::Pan) => (Some(LaneTarget::Pan), None, None, None),
            Some(Target::Mute) => (Some(LaneTarget::Mute), None, None, None),
            Some(Target::Param { device, param }) => (Some(LaneTarget::Param), Some(*device), None, Some(param.clone())),
            Some(Target::State { device }) => (Some(LaneTarget::State), Some(*device), None, None),
            Some(Target::Macro { node }) => (Some(LaneTarget::Macro), None, Some(*node), None),
            Some(Target::Send { node, param }) => (Some(LaneTarget::Send), None, Some(node.get()), Some(param.key().to_owned())),
        };
        LaneView {
            id: l.id,
            part: part.id(),
            name: &l.name,
            kind: l.base,
            enabled: l.enabled,
            point_count: l.points.len(),
            min,
            max,
            target: kind,
            to: part.lane_end(l.id).map(WireEnd::of),
            device,
            param,
            states,
            node,
        }
    }
}

patch! {
    /// What `paw.api.lane_set` changes in a lane.
    #[schemars(rename = "LaneChanges")]
    pub struct LanePatch => LaneChange, "lanes have no settable field" {
        /// A lane that is off keeps its points but does not move its target.
        "enabled" enabled: bool => Enabled value,
    }
}

impl Document {
    /// Curve lane `id` and the part that holds it, or the error "no lane `id`".
    fn curve_lane_of(&self, id: Id) -> Result<(&Arc<Part>, &Arc<Lane>)> {
        let part = self.project.find_lane(id).and_then(|part| self.project.part(part));
        part.and_then(|part| Some((part, part.curve_lane(id)?))).with_context(|| format!("no lane {id}"))
    }

    /// A lane as a table, without its points.
    pub fn lane_view<'a>(&'a self, id: Id, param_range: ParamRange) -> Result<LaneView<'a>> {
        let (part, lane) = self.curve_lane_of(id)?;
        Ok(LaneView::of(lane, part, param_range))
    }

    /// The automation lanes of a part, without their points.
    pub fn lane_list<'a>(&'a self, part: Id, param_range: ParamRange) -> Result<Vec<LaneView<'a>>> {
        let t = self
            .project
            .part(part)
            .with_context(|| format!("no part {part}"))?;
        Ok(t.curve_lanes().map(|l| LaneView::of(l, t, param_range)).collect())
    }

    pub fn lane_remove(&mut self, id: Id) -> Result<()> {
        self.edit(|p| {
            let part = p.find_lane(id).with_context(|| format!("no lane {id}"))?;
            p.part_in(part)?.retain_lanes(|lane, _| lane.id != id);
            Ok(())
        })
    }

    /// Make one change of lane `id`. A value that it already holds is no
    /// change.
    pub fn lane_set(&mut self, id: Id, change: LaneChange) -> Result<()> {
        let lane = self.project.lane(id).with_context(|| format!("no lane {id}"))?;
        let LaneChange::Enabled(on) = change;
        if lane.enabled == on {
            return Ok(());
        }
        self.edit(|p| {
            p.lane_in(id)?.enabled = on;
            Ok(())
        })
    }

    pub fn lane_points(&self, id: Id) -> Result<&[(f64, f64)]> {
        Ok(&self
            .project
            .lane(id)
            .with_context(|| format!("no lane {id}"))?
            .points)
    }

    /// Replace a lane's points, or add one, replacing any already at its beat.
    #[expect(clippy::float_cmp, reason = "a shape belongs to the point that has its beat")]
    pub fn lane_set_points(
        &mut self,
        id: Id,
        new: Vec<(f64, f64)>,
        add: bool,
        param_range: ParamRange,
    ) -> Result<()> {
        let (lane, target) = self.lane_and_target(id)?;
        let limits = Limits::of(target.as_ref(), &lane, param_range);
        let mut points = limits.clean(new)?;
        if add {
            let mut all = lane.points;
            all.retain(|p| !points.iter().any(|n| n.0 == p.0));
            all.append(&mut points);
            points = limits.clean(all)?;
        }
        self.edit(|p| {
            let lane = p.lane_in(id)?;
            // A shape stays with a point that stays where it was.
            lane.shapes.retain(|s| points.iter().any(|q| q.0 == s.beat));
            lane.points = points;
            Ok(())
        })
    }

    /// The shapes of a lane's stretches that are not straight.
    pub fn lane_shapes(&self, id: Id) -> Result<&[Segment]> {
        Ok(&self
            .project
            .lane(id)
            .with_context(|| format!("no lane {id}"))?
            .shapes)
    }

    /// Replace the shapes of a lane's stretches: each by the beat of a point
    /// of the lane; a straight one need not be listed.
    #[expect(clippy::float_cmp, reason = "a shape belongs to the point that has its beat")]
    pub fn lane_set_shapes(&mut self, id: Id, shapes: Vec<Segment>) -> Result<()> {
        let lane = self.project.lane(id).with_context(|| format!("no lane {id}"))?;
        let mut kept: Vec<Segment> = Vec::new();
        for mut s in shapes {
            if !s.beat.is_finite() || !s.tension.is_finite() {
                bail!("a shape needs a finite beat and tension");
            }
            if !lane.points.iter().any(|q| q.0 == s.beat) {
                bail!("lane {id} has no point at beat {} to shape", s.beat);
            }
            s.tension = s.tension.clamp(-1.0, 1.0);
            kept.retain(|k| k.beat != s.beat);
            if s.shape != Shape::Linear {
                kept.push(s);
            }
        }
        kept.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        self.edit(|p| {
            p.lane_in(id)?.shapes = kept;
            Ok(())
        })
    }

    /// The lane's value at a beat, or nothing when it has no points.
    pub fn lane_value_at(&self, id: Id, beat: f64) -> Result<Option<f64>> {
        let (part, lane) = self.curve_lane_of(id)?;
        Ok(paw_types::automation::value_at(&lane.played_for(part.lane_target(id).as_ref()), beat))
    }

    /// The part that holds the curve lane `id`.
    pub fn lane_part(&self, id: Id) -> Result<Id> {
        Ok(self.curve_lane_of(id)?.0.id())
    }

    /// Lane `id`, and what its wire moves.
    pub(crate) fn lane_and_target(&self, id: Id) -> Result<(Lane, Option<Target>)> {
        let (part, lane) = self.curve_lane_of(id)?;
        Ok(((**lane).clone(), part.lane_target(id)))
    }

    /// The states of a state lane, whole.
    pub fn lane_states(&self, id: Id) -> Result<Vec<Arc<LaneState>>> {
        let lane = self.project.lane(id).with_context(|| format!("no lane {id}"))?;
        if lane.base != LaneBase::State {
            bail!("lane {id} is not a state lane");
        }
        Ok(lane.states.clone())
    }

    /// Replace the states of a state lane, as one edit. A point that names
    /// a state no longer there names the last; with no states, the points go.
    pub fn lane_set_states(&mut self, id: Id, states: Vec<LaneState>) -> Result<()> {
        self.lane_states(id)?;
        let states = states
            .into_iter()
            .map(|s| check_lane_state(s).map(Arc::new))
            .collect::<Result<Vec<_>>>()?;
        let mut names = std::collections::HashSet::new();
        if let Some(twice) = states.iter().find(|s| !names.insert(s.name.as_str())) {
            bail!("two states are named `{}`", twice.name);
        }
        let lane = self.project.lane(id).with_context(|| format!("no lane {id}"))?.clone();
        let points = if states.is_empty() {
            Vec::new()
        } else {
            Limits::states(states.len()).clean(lane.points.clone())?
        };
        self.edit(|p| {
            let lane = p.lane_in(id)?;
            lane.states = states;
            lane.points = points;
            Ok(())
        })
    }

    /// Add a state to a state lane, or replace the one of the same name,
    /// as one edit. Returns its index, from 0.
    pub fn lane_add_state(&mut self, id: Id, state: LaneState) -> Result<usize> {
        let mut states: Vec<LaneState> =
            self.lane_states(id)?.iter().map(|s| (**s).clone()).collect();
        let state = check_lane_state(state)?;
        let index = match states.iter().position(|s| s.name == state.name) {
            Some(i) => {
                states[i] = state;
                i
            }
            None => {
                states.push(state);
                states.len() - 1
            }
        };
        self.lane_set_states(id, states)?;
        Ok(index)
    }
}

/// The lowest and highest value a target takes: for a state lane with
/// `states` states, the first and the last. `param_range` gives a
/// plugin parameter's. A lane whose wire names nothing takes any value.
fn target_range(target: Option<&Target>, base: LaneBase, states: usize, param_range: ParamRange) -> (f64, f64) {
    match target {
        _ if base == LaneBase::State => (0.0, states.saturating_sub(1) as f64),
        Some(Target::Volume | Target::Send { param: SendParam::Level, .. }) => (-120.0, 24.0),
        Some(Target::Pan) => (-1.0, 1.0),
        Some(Target::Param { device, param }) => param_range(*device, param).unwrap_or((f64::MIN, f64::MAX)),
        Some(Target::Macro { .. } | Target::Mute | Target::Send { param: SendParam::Mute, .. }) => (0.0, 1.0),
        Some(Target::State { .. }) | None => (f64::MIN, f64::MAX),
    }
}

/// What the points of one lane may be: the range of its target, and for
/// a state lane the number of its states.
pub struct Limits {
    range: (f64, f64),
    /// The number of states of a state lane; `None` for a curve lane.
    states: Option<usize>,
    /// The values are whole numbers: the states of a state lane, or 0 and
    /// 1 of a switch.
    whole: bool,
}

impl Limits {
    pub fn of(target: Option<&Target>, lane: &Lane, param_range: ParamRange) -> Self {
        let states = (lane.base == LaneBase::State).then_some(lane.states.len());
        let whole = states.is_some() || target.is_some_and(Target::is_switch);
        Self { range: target_range(target, lane.base, lane.states.len(), param_range), states, whole }
    }

    /// The limits of a lane of `count` states.
    pub(crate) fn states(count: usize) -> Self {
        Self { range: target_range(None, LaneBase::State, count, &|_, _| None), states: Some(count), whole: true }
    }

    /// Points made valid: finite, at beat 0 or later, within the range,
    /// and sorted by beat (points sharing a beat keep their order). A
    /// state lane's points name a state by number, and a switch's are 0 or
    /// 1.
    pub fn clean(&self, points: Vec<(f64, f64)>) -> Result<Vec<(f64, f64)>> {
        let (min, max) = self.range;
        if self.states == Some(0) && !points.is_empty() {
            bail!("the state lane has no states yet: add one first");
        }
        let whole = self.whole;
        let mut points = points
            .into_iter()
            .map(|(beat, value)| {
                if !beat.is_finite() || !value.is_finite() {
                    bail!("automation points need a finite beat and value");
                }
                let value = if whole { value.round() } else { value };
                Ok((beat.max(0.0), value.clamp(min, max)))
            })
            .collect::<Result<Vec<_>>>()?;
        points.sort_by(|a, b| a.0.total_cmp(&b.0));
        Ok(points)
    }
}

/// A state for a state lane, checked: a name, a state that is base64,
/// a program within MIDI's range.
pub fn check_lane_state(mut state: LaneState) -> Result<LaneState> {
    state.name = state.name.trim().to_string();
    if state.name.is_empty() {
        bail!("a lane's state needs a `name`");
    }
    if let Some(text) = &state.state {
        BASE64
            .decode(text)
            .context("a lane's `state` is the plugin's state in base64")?;
    }
    if state.program.is_some_and(|p| p > 127) {
        bail!("a program is from 0 to 127");
    }
    if state.bank.is_some_and(|b| b > 16383) {
        bail!("a bank is from 0 to 16383");
    }
    if state.bank.is_some() && state.program.is_none() {
        bail!("a bank goes with a `program`");
    }
    if let Some(call) = &state.call
        && call.method.is_empty()
    {
        bail!("a lane state's `call` needs a `method`");
    }
    if state.state.is_none()
        && state.call.is_none()
        && state.params.is_empty()
        && state.program.is_none()
    {
        bail!("a lane's state needs a `state`, `call`, `params` or `program`");
    }
    Ok(state)
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::PartOpts;

    #[test]
    fn a_lane_keeps_its_points_within_the_range_of_its_parameter() {
        let mut doc = Document::default();
        let part = doc.part_add(PartOpts::default()).unwrap();
        let id = doc.new_id();
        let filter: crate::model::DeviceInst = serde_json::from_value(serde_json::json!({ "id": 9, "kind": "filter", "bypass": false, "params": {} })).unwrap();
        let t = doc.project.part_mut(part).unwrap();
        t.devices_mut().unwrap().push(Arc::new(filter));
        t.add_lane(Lane::new(id, LaneBase::Curve), &Target::Param { device: 9, param: "cutoff".into() });
        let cutoff = |device: Id, param: &str| (device == 9 && param == "cutoff").then_some((0.0, 1.0));
        doc.lane_set_points(id, vec![(1.0, -5.0), (0.0, 5.0)], false, &cutoff).unwrap();
        assert_eq!(doc.lane_points(id).unwrap(), [(0.0, 1.0), (1.0, 0.0)], "sorted by beat, held to 0 to 1");
    }
}
