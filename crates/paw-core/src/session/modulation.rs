//! The links of sources to a parameter, written into the automation lane
//! of the parameter (`chain_mod_bake`). The values come from the rules that
//! the engine plays (`paw_engine::plan::modulation`), and the offsets of
//! the links add up and are clamped once, as the engine does, so the lane
//! sounds as the links did while the song played.

use paw_engine::plan::modulation::{Source, lfo_phase, lfo_value, random_at};

use super::*;
use crate::model::chain::edit;
use crate::model::ids::{DeviceId, NodeId, ParamKey};
use crate::model::owner::OwnerRef;
use crate::model::{Segment, Shape};

/// The points of a lane in a beat: enough to draw a fast LFO.
const POINTS_PER_BEAT: f64 = 64.0;
/// The most points that one bake writes.
const MOST_POINTS: u32 = 20_000;

/// A link to bake: its source, the rule of the source, and its depth in
/// the units of the parameter.
struct Baked {
    source: NodeId,
    rule: Source,
    depth: f64,
}

impl Baked {
    /// The offset that the link adds at `beat`.
    fn offset(&self, beat: f64, tempo: &paw_types::tempo::TempoMap) -> f64 {
        self.depth
            * f64::from(match &self.rule {
                Source::Macro { value } => *value,
                Source::Lfo { rate, sync, shape, phase } => {
                    lfo_value(*shape, lfo_phase(*rate, *sync, *phase, beat, tempo.seconds(beat)))
                }
                Source::Random { rate, seed, .. } => random_at(*seed, tempo.seconds(beat), *rate),
                Source::Follower { .. } | Source::Midi(_) => 0.0,
            })
    }
}

impl Session {
    /// Write the links to `param` of `device` into the lane of the
    /// parameter from beat `from` to beat `to`, and remove them, as one
    /// undo step: each link to the parameter, or only the link of `only`.
    /// The offsets add to what the lane plays, or to the value of the
    /// parameter when it has no lane, and the sum is clamped to the range
    /// once, as the engine plays it. The lane outside the stretch plays as
    /// it did.
    pub(crate) fn mod_bake(
        &mut self,
        owner: OwnerRef,
        device: DeviceId,
        param: &str,
        (from, to): (f64, f64),
        only: Option<NodeId>,
    ) -> Result<()> {
        if !(from.is_finite() && to.is_finite() && to > from && from >= 0.0) {
            bail!("a bake needs a stretch of beats: from {from} to {to}");
        }
        let part = self.doc.project.owner(owner).with_context(|| format!("no {owner}"))?;
        let chain = part.chain().map(|c| &**c).context("the chain has no links")?;
        let key = ParamKey::from(param);
        let info = self.live.get(&device.get()).and_then(|l| l.params.iter().find(|p| p.key == param).cloned());
        let info = info.with_context(|| format!("device {device} is not loaded"))?;
        let (min, max) = (f64::from(info.min), f64::from(info.max));
        let mut links = Vec::new();
        for source in chain.root.sources() {
            if only.is_some_and(|o| o != source) {
                continue;
            }
            let Some(home) = chain.root.path_to(source).last().copied() else { continue };
            let Some(link) = home.links.iter().find(|l| l.source == source && l.device == device && l.param == key)
            else {
                continue;
            };
            let rule = match home.macros.iter().find(|m| m.id == source) {
                Some(m) => Source::Macro { value: crate::sync::narrow(m.value) },
                None => {
                    let m = home.modulators.iter().find(|m| m.id == source).context("no macro or modulator")?;
                    match crate::sync::source_of(m) {
                        Some(Source::Follower { .. } | Source::Midi(_)) => {
                            bail!("a {} moves with what plays: it has no lane to write", m.kind)
                        }
                        Some(rule) => rule,
                        None => bail!("the engine does not run the modulator kind `{}`", m.kind),
                    }
                }
            };
            links.push(Baked { source, rule, depth: link.depth * (max - min) });
        }
        if links.is_empty() {
            match only {
                Some(source) => bail!("{source} has no link to `{param}` of device {device}"),
                None => bail!("no link moves `{param}` of device {device}"),
            }
        }
        let set = self.doc.project.device(device.get()).and_then(|d| d.params.get(param)).copied();
        let base = set.unwrap_or(f64::from(info.default));
        let tempo = self.doc.project.tempo_map().clone();
        let target = Target::Param { device: device.get(), param: key.to_string() };
        let lane = part.lanes.iter().find(|l| l.target == target).cloned();
        if lane.as_ref().is_some_and(|l| !l.enabled) {
            bail!("the lane of `{param}` is off: turn it on or remove it, then bake");
        }
        let steps = if links.iter().all(|l| matches!(l.rule, Source::Macro { .. })) {
            1.0
        } else {
            ((to - from) * POINTS_PER_BEAT).ceil().min(f64::from(MOST_POINTS))
        };
        let grid = (0..=MOST_POINTS).map(f64::from).take_while(|&i| i <= steps).map(|i| from + (to - from) * i / steps);
        let mut baked: Vec<(f64, f64)> = match &lane {
            Some(lane) => {
                let corners: Vec<(f64, f64)> =
                    lane.played().iter().copied().filter(|&(b, _)| b > from && b < to).collect();
                grid.map(|b| (b, lane.value_at(b))).chain(corners).collect()
            }
            None => grid.map(|b| (b, base)).collect(),
        };
        baked.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (beat, value) in &mut baked {
            let sum: f64 = links.iter().map(|l| l.offset(*beat, &tempo)).sum();
            *value = (*value + sum).clamp(min.min(max), max.max(min));
        }
        let sources: Vec<NodeId> = links.iter().map(|l| l.source).collect();
        let new_id = self.doc.new_id();
        self.doc.edit(|p| {
            let params = &mut p.device_in(device.get())?.params;
            params.entry(param.to_owned()).or_insert(base);
            let t = p.owner_mut(owner).context("no owner")?;
            let mut chain = t.chain().map(|c| &**c).context("no chain")?.clone();
            for &source in &sources {
                chain = edit::link(&chain, source, device, key.clone(), None)?;
            }
            *t.chain_mut()? = Some(Arc::new(chain));
            match t.lanes.iter_mut().find(|l| l.target == target) {
                Some(lane) => {
                    let lane = Arc::make_mut(lane);
                    let (points, shapes) = rewrite(lane, from, to, baked);
                    lane.points = points;
                    lane.shapes = shapes;
                }
                None => t.lanes.push(Arc::new(Lane {
                    id: new_id,
                    target,
                    enabled: true,
                    points: baked,
                    shapes: Vec::new(),
                    states: Vec::new(),
                })),
            }
            Ok(())
        })
    }
}

/// The points and shapes of `lane` with `baked` in place of its stretch
/// from `from` to `to`. Outside the stretch, the lane plays as it did: a
/// point at each end holds the value of the lane there, and a shaped
/// stretch that crosses an end is cut there into the points that it plays.
fn rewrite(lane: &Lane, from: f64, to: f64, baked: Vec<(f64, f64)>) -> (Vec<(f64, f64)>, Vec<Segment>) {
    let played = lane.played();
    let shape_at = |beat: f64| lane.shapes.iter().find(|s| s.beat.total_cmp(&beat).is_eq()).map(|s| s.shape);
    let crossing = |at: f64| lane.points.windows(2).find(|w| w[0].0 < at && at < w[1].0).map(|w| (w[0], w[1]));
    let pieces = |a: f64, b: f64| played.iter().copied().filter(move |&(beat, _)| a < beat && beat < b);
    let mut cut = None;
    let mut points: Vec<(f64, f64)> = lane.points.iter().copied().filter(|&(b, _)| b < from).collect();
    if let Some(((start, _), _)) = crossing(from)
        && shape_at(start) == Some(Shape::Smooth)
    {
        points.extend(pieces(start, from));
        cut = Some(start);
    }
    points.push((from, lane.value_at(from)));
    points.extend(baked);
    points.push((to, lane.value_at(to)));
    if let Some(((start, value), (end, _))) = crossing(to) {
        match shape_at(start) {
            Some(Shape::Smooth) => points.extend(pieces(to, end)),
            Some(Shape::Hold) => points.push((end, value)),
            Some(Shape::Linear) | None => {}
        }
    }
    points.extend(lane.points.iter().copied().filter(|&(b, _)| b > to));
    let shapes =
        lane.shapes.iter().copied().filter(|s| (s.beat < from && cut != Some(s.beat)) || s.beat >= to).collect();
    (points, shapes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lane(points: &[(f64, f64)], shape: Shape) -> Lane {
        Lane {
            id: 1,
            target: Target::Volume,
            enabled: true,
            points: points.to_vec(),
            shapes: vec![Segment { beat: points[0].0, shape, tension: 0.0 }],
            states: Vec::new(),
        }
    }

    #[test]
    fn a_bake_leaves_the_lane_outside_its_stretch_as_it_played() {
        for shape in [Shape::Smooth, Shape::Hold, Shape::Linear] {
            let before = lane(&[(0.0, 0.0), (8.0, 1.0)], shape);
            let (points, shapes) = rewrite(&before, 4.0, 6.0, vec![(4.0, 0.9), (6.0, 0.9)]);
            let after = Lane { points, shapes, ..before.clone() };
            for beat in [0.0, 1.0, 2.0, 3.0, 3.99, 6.01, 7.0, 7.99, 8.0] {
                let (want, got) = (before.value_at(beat), after.value_at(beat));
                assert!((want - got).abs() < 1e-9, "{shape:?} at beat {beat}: {got}, not {want}");
            }
        }
    }
}
