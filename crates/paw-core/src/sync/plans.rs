//! The plan of the chain of each slot: the chain compiled for the engine,
//! the parameters that links move, and the devices that hear a tap of the
//! chain.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use std::collections::HashMap;
use std::sync::Arc;

use paw_engine::plan::modulation::ModTarget;
use paw_engine::plan::{PlanMeters, Program};
use paw_engine::{DeviceSlot, Msg};

use super::chains;
use super::domains::{Domain, Turn};
use crate::model::{DeviceInst, Id};

/// The domain of the plans.
#[derive(Default)]
pub(super) struct Plans {
    /// The program of each part's chain as last compiled and sent.
    programs: HashMap<Id, Program>,
    /// The parameters that links move, for each device of each part.
    mod_targets: HashMap<Id, HashMap<DeviceSlot, Vec<ModTarget>>>,
    /// The meters of the splits and branches of each part's plan.
    meters: HashMap<Id, Arc<PlanMeters>>,
}

impl Plans {
    /// The meters of the plan of part `part`, as last sent.
    pub(super) fn meters(&self, part: Id) -> Option<&Arc<PlanMeters>> {
        self.meters.get(&part)
    }

    fn forget(&mut self, part: Id) {
        self.programs.remove(&part);
        self.mod_targets.remove(&part);
        self.meters.remove(&part);
    }
}

impl Domain for Plans {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let unslotted: Vec<Id> = turn.unslotted_parts().chain(turn.graph.removed().iter().copied()).collect();
        for part in unslotted {
            if turn.map.tapped.remove(&part).is_some() {
                turn.told.moved.taps = true;
            }
            self.forget(part);
            turn.map.chain_latency.remove(&part);
        }
        for (id, fresh) in std::mem::take(&mut turn.told.plans) {
            let (Some(part), Some(&slot)) = (turn.graph.part(id), turn.map.parts.get(&id)) else { continue };
            let held = turn.map.played.contains_key(&id);
            self.send(turn, part, slot, held, fresh);
        }
    }
}

impl Plans {
    /// Compile the chain of `part` and send the plan to its processor,
    /// when it is not what the engine has (or always, when `fresh`: the
    /// processor is new). The devices of a frozen or held part hold
    /// nothing back.
    fn send(&mut self, turn: &mut Turn<'_, '_, '_>, part: &crate::model::Part, slot: paw_engine::PartSlot, held: bool, fresh: bool) {
        let live = &*turn.ctx.live;
        let latency = |d: &DeviceInst| -> u32 {
            if held || d.bypass {
                return 0;
            }
            live.get(&d.id).map_or(0, |l| l.latency.min(paw_engine::MAX_DELAY as u32))
        };
        let params = |id: Id| live.get(&id).map(|l| l.params.clone());
        let slots = chains::Slots { devices: &turn.map.devices, latency: &latency, kinds: turn.ctx.kinds, params: &params };
        let paw_engine::plan::Compiled { program, unplayed, targets, tapped } = chains::compile(part, &slots);
        let tapped: Vec<Id> = tapped.into_iter().map(|d| d.get()).collect();
        self.mod_targets(turn, part.id(), targets);
        let was_tapped = turn.map.tapped.get(&part.id()).map_or(&[][..], Vec::as_slice);
        if was_tapped != tapped.as_slice() {
            turn.told.moved.taps = true;
        }
        if tapped.is_empty() {
            turn.map.tapped.remove(&part.id());
        } else {
            turn.map.tapped.insert(part.id(), tapped);
        }
        if !fresh && self.programs.get(&part.id()) == Some(&program) {
            return;
        }
        if turn.map.chain_latency.insert(part.id(), program.latency()) != Some(program.latency()) {
            turn.told.moved.latency = true;
        }
        let plan = program.plan(turn.ctx.sample_rate);
        plan.meters().measure_loudness(turn.asked.measured.contains(&part.id()));
        self.meters.insert(part.id(), plan.meters().clone());
        self.programs.insert(part.id(), program);
        turn.ctx.warnings.extend(unplayed.iter().map(ToString::to_string));
        (turn.send)(Msg::SetGraph { slot: slot.into(), plan });
    }

    /// Tell the engine which parameters of each device of `part` links
    /// move, when that changed: a device that no link moves any more is
    /// told so, and its parameters go back to their base values.
    fn mod_targets(&mut self, turn: &mut Turn<'_, '_, '_>, part: Id, targets: HashMap<DeviceSlot, Vec<ModTarget>>) {
        let shape = |t: &[ModTarget]| t.iter().map(|t| (t.param, t.min.to_bits(), t.max.to_bits())).collect::<Vec<_>>();
        let old = self.mod_targets.remove(&part).unwrap_or_default();
        for slot in old.keys().filter(|slot| !targets.contains_key(slot)) {
            (turn.send)(Msg::SetModTargets { device: *slot, targets: None });
        }
        for (slot, now) in &targets {
            if old.get(slot).is_none_or(|was| shape(was) != shape(now)) {
                (turn.send)(Msg::SetModTargets { device: *slot, targets: Some(now.clone().into_boxed_slice()) });
            }
        }
        if !targets.is_empty() {
            self.mod_targets.insert(part, targets);
        }
    }
}
