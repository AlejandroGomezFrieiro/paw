//! Automation lanes: adding one, and the ranges of plugin parameters that
//! the lanes on [`Document`] take. The rest is in
//! `document/automation.rs`.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]

use super::*;
use crate::model::graph::{End, PortRef};
use crate::model::ids::NodeId;
use document::Limits;

impl Session {
    pub(crate) fn lane_add(&mut self, part: Id, opts: LaneOpts) -> Result<Id> {
        let t = self.doc.project.part(part).with_context(|| format!("no part {part}"))?;
        let target = match &opts.to {
            Some(end) => {
                if opts.target.is_some() {
                    bail!("a lane takes a `target` or a `to`, not both");
                }
                let end = end.lane_end()?;
                t.target_at(&end).with_context(|| format!("part {part} has no such parameter to feed: a lane feeds a node of its own part"))?
            }
            None => self.lane_target(part, &opts)?,
        };
        let states = opts
            .states
            .into_iter()
            .map(|s| document::check_lane_state(s).map(Arc::new))
            .collect::<Result<Vec<_>>>()?;
        if !states.is_empty() && !matches!(target, Target::State { .. }) {
            bail!("only a state lane has `states`");
        }
        if self.doc.project.part(part).with_context(|| format!("no part {part}"))?.curve_for(&target).is_some() {
            bail!("part {part} already has a lane for that");
        }
        if let Target::Param { device, param } = &target
            && !self
                .doc.project
                .device(*device)
                .with_context(|| format!("no device {device}"))?
                .params
                .contains_key(param)
        {
            // Give the parameter a value of its own in the project, so that
            // there is something to return to when the lane is turned off.
            let value = self.device_view(*device)?.param(param);
            let key = param.clone();
            self.doc.edit(|p| {
                let params = &mut p.device_in(*device)?.params;
                params.insert(key, value.unwrap_or_default());
                Ok(())
            })?;
        }
        let lane = Lane {
            name: opts.name.map(|name| name.trim().to_owned()).unwrap_or_default(),
            enabled: opts.enabled.unwrap_or(true),
            states,
            ..Lane::new(self.doc.new_id(), target.base())
        };
        let points = Limits::of(Some(&target), &lane, &param_range(&self.host.live)).clean(opts.points)?;
        let id = lane.id;
        self.doc.edit(|p| {
            p.part_in(part)?.add_lane(Lane { points, ..lane }, &target);
            Ok(id)
        })
    }

    /// The target that the options of a new lane name with `target`.
    fn lane_target(&mut self, part: Id, opts: &LaneOpts) -> Result<Target> {
        let kind = match opts.target {
            Some(kind) => kind,
            None => "".parse()?,
        };
        let project = &self.doc.project;
        let on_part = |device: Id| {
            if project.find_device(device).map(|(t, _)| t) != Some(part) {
                bail!("device {device} is not on part {part}");
            }
            Ok(())
        };
        Ok(match kind {
            LaneKind::Volume => Target::Volume,
            LaneKind::Pan => Target::Pan,
            LaneKind::Mute => Target::Mute,
            LaneKind::Param => {
                let device = opts.device.context("parameter lanes need a `device`")?;
                let name = opts.param.as_deref().context("parameter lanes need a `param`")?;
                on_part(device)?;
                Target::Param { device, param: self.param_info(device, name)?.key }
            }
            LaneKind::State => {
                let device = opts.device.context("state lanes need a `device`")?;
                on_part(device)?;
                Target::State { device }
            }
            LaneKind::Macro => {
                let node = opts.node.context("macro lanes need a `node`")?;
                let holds = self.doc.project.part(part).and_then(|t| t.chain().map(|c| &**c)).is_some_and(|c| c.is_macro(node.into()));
                if !holds {
                    bail!("part {part} has no macro {node}");
                }
                Target::Macro { node }
            }
            LaneKind::Send => {
                let node = opts.node.context("send lanes need the send `node`")?;
                let param = opts.param.as_deref().unwrap_or("level");
                let end = PortRef { end: End::Param(NodeId::new(node), param.into()), port: None };
                let t = self.doc.project.part(part).with_context(|| format!("no part {part}"))?;
                match t.target_at(&end) {
                    Some(target @ Target::Send { .. }) => target,
                    _ => bail!("part {part} has no send node {node} with a `{param}`: a send lane moves `level` or `mute`"),
                }
            }
        })
    }

    pub(crate) fn lane_view(&self, id: Id) -> Result<LaneView<'_>> {
        self.doc.lane_view(id, &param_range(&self.host.live))
    }

    /// The automation lanes of a part, without their points.
    pub(crate) fn lane_list(&self, part: Id) -> Result<Vec<LaneView<'_>>> {
        self.doc.lane_list(part, &param_range(&self.host.live))
    }

    /// Make the changes of `patch` to lane `id`, in the order of their keys.
    pub(crate) fn lane_patch(&mut self, id: Id, patch: LanePatch) -> Result<()> {
        for change in patch.changes()? {
            self.doc.lane_set(id, change)?;
        }
        Ok(())
    }

    /// Replace a lane's points, or add one, replacing any already at its beat.
    pub(crate) fn lane_set_points(&mut self, id: Id, new: Vec<(f64, f64)>, add: bool) -> Result<()> {
        self.doc.lane_set_points(id, new, add, &param_range(&self.host.live))
    }
}

/// The range of each plugin parameter, as its live plugin gives it.
fn param_range(live: &LiveDevices) -> impl Fn(Id, &str) -> Option<(f64, f64)> + '_ {
    |device, param| {
        let live = live.get(&device)?;
        let info = live.params.iter().find(|p| p.key == param)?;
        Some((info.min as f64, info.max as f64))
    }
}
