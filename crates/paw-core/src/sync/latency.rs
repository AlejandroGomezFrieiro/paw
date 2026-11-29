//! The latency of each device as the host's dry signal is told it: a
//! device whose latency changed holds its dry signal back to match, and
//! the plan of its part is compiled again, so its branches wait for it.

use std::collections::{HashMap, HashSet};

use paw_engine::Msg;

use super::domains::{Domain, Turn};
use crate::model::Id;

/// The domain of the latency of the devices.
#[derive(Default)]
pub(super) struct Latency {
    /// Each device's latency as last told to the host's dry signal.
    told: HashMap<Id, u32>,
}

impl Domain for Latency {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let (live, devices) = (&*turn.ctx.live, &turn.map.devices);
        self.told.retain(|id, _| live.contains_key(id) || devices.contains_key(id));
        let mut changed = HashSet::new();
        for (id, live) in live {
            if let Some(&slot) = devices.get(id)
                && self.told.get(id) != Some(&live.latency)
            {
                self.told.insert(*id, live.latency);
                changed.insert(*id);
                (turn.send)(Msg::SetDeviceLatency { device: slot, frames: live.latency });
            }
        }
        if changed.is_empty() {
            return;
        }
        for part in turn.new.all_parts() {
            if part.devices().iter().any(|d| changed.contains(&d.id)) && turn.map.parts.contains_key(&part.id()) {
                turn.told.plans.push((part.id(), false));
            }
        }
    }
}
