//! A link of a source to a parameter, written into an automation lane of
//! the parameter (`chain_mod_bake`). The values come from the rules that
//! the engine plays (`paw_engine::plan::modulation`), so the lane sounds as
//! the link did while the song played.

use paw_engine::plan::modulation::{Source, lfo_phase, lfo_value, random_at};

use super::*;
use crate::model::chain::edit;
use crate::model::ids::{DeviceId, NodeId, ParamKey};
use crate::model::owner::OwnerRef;

/// The points of a lane in a beat: enough to draw a fast LFO.
const POINTS_PER_BEAT: f64 = 64.0;
/// The most points that one bake writes.
const MOST_POINTS: u32 = 20_000;

impl Session {
    /// Write the link of `source` to `param` of `device` into the lane of
    /// the parameter from beat `from` to beat `to`, and remove the link,
    /// as one undo step. The link adds to what the lane plays, as it does
    /// while the song plays, or to the value of the parameter when it has
    /// no lane. The points of the lane outside the stretch stay.
    pub(crate) fn mod_bake(
        &mut self,
        owner: OwnerRef,
        source: NodeId,
        device: DeviceId,
        param: &str,
        from: f64,
        to: f64,
    ) -> Result<()> {
        if !(from.is_finite() && to.is_finite() && to > from && from >= 0.0) {
            bail!("a bake needs a stretch of beats: from {from} to {to}");
        }
        let part = self.doc.project.owner(owner).with_context(|| format!("no {owner}"))?;
        let chain = part.chain.as_deref().context("the chain has no links")?;
        let key = ParamKey::from(param);
        let home = chain.root.path_to(source).last().copied().context(format!("no macro or modulator {source}"))?;
        let link = home
            .links
            .iter()
            .find(|l| l.source == source && l.device == device && l.param == key)
            .with_context(|| format!("{source} has no link to `{param}` of device {device}"))?;
        let rule = match home.macros.iter().find(|m| m.id == source) {
            Some(m) => Source::Macro { value: crate::sync::narrow(m.value) },
            None => {
                let m = home.modulators.iter().find(|m| m.id == source).context(format!("no macro or modulator {source}"))?;
                match crate::sync::source_of(m) {
                    Some(Source::Follower { .. } | Source::Midi(_)) => {
                        bail!("a {} moves with what plays: it has no lane to write", m.kind)
                    }
                    Some(rule) => rule,
                    None => bail!("the engine does not run the modulator kind `{}`", m.kind),
                }
            }
        };
        let info = self.live.get(&device.get()).and_then(|l| l.params.iter().find(|p| p.key == param).cloned());
        let info = info.with_context(|| format!("device {device} is not loaded"))?;
        let (min, max) = (f64::from(info.min), f64::from(info.max));
        let set = self.doc.project.device(device.get()).and_then(|d| d.params.get(param)).copied();
        let base = set.unwrap_or(f64::from(info.default));
        let depth = link.depth * (max - min);
        let tempo = self.doc.project.tempo_map().clone();
        let target = Target::Param { device: device.get(), param: key.to_string() };
        let lane = part.lanes.iter().find(|l| l.target == target).cloned();
        if lane.as_ref().is_some_and(|l| !l.enabled) {
            bail!("the lane of `{param}` is off: turn it on or remove it, then bake");
        }
        let offset = |beat: f64| -> f64 {
            depth * f64::from(match &rule {
                Source::Macro { value } => *value,
                Source::Lfo { rate, sync, shape, phase } => {
                    lfo_value(*shape, lfo_phase(*rate, *sync, *phase, beat, tempo.seconds(beat)))
                }
                Source::Random { rate, seed, .. } => random_at(*seed, tempo.seconds(beat), *rate),
                Source::Follower { .. } | Source::Midi(_) => 0.0,
            })
        };
        let clamp = |v: f64| v.clamp(min.min(max), max.max(min));
        let steps = match rule {
            Source::Macro { .. } => 1.0,
            _ => ((to - from) * POINTS_PER_BEAT).ceil().min(f64::from(MOST_POINTS)),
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
        for point in &mut baked {
            point.1 = clamp(point.1 + offset(point.0));
        }
        let new_id = self.doc.new_id();
        self.doc.edit(|p| {
            let params = &mut p.device_in(device.get())?.params;
            params.entry(param.to_owned()).or_insert(base);
            let t = p.owner_mut(owner).context("no owner")?;
            let chain = t.chain.as_deref().context("no chain")?;
            t.chain = Some(Arc::new(edit::link(chain, source, device, key, None)?));
            match t.lanes.iter_mut().find(|l| l.target == target) {
                Some(lane) => {
                    let lane = Arc::make_mut(lane);
                    lane.points.retain(|&(beat, _)| beat < from || beat > to);
                    lane.shapes.retain(|s| s.beat < from || s.beat >= to);
                    lane.points.extend(baked);
                    lane.points.sort_by(|a, b| a.0.total_cmp(&b.0));
                    lane.enabled = true;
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
