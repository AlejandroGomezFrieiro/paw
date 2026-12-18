//! The buffers of the devices that are routed: a buffer for each device
//! that listens to a side-chain or a tap, and buffers for the further
//! output pairs of a device that play into other slots.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use paw_engine::{DeviceSlot, Msg};

use crate::model::project_graph::Edge;
use super::domains::{Domain, Turn};
use crate::model::Id;

/// The domain of the buffers of routed devices.
#[derive(Default)]
pub(super) struct Routing {
    /// Devices given a buffer for a side-chain or a tap.
    keyed: HashSet<Id>,
    /// Devices given buffers for further output pairs, and which.
    outs: HashMap<Id, Vec<usize>>,
    /// The edges of the graph as last read.
    edges: Option<Arc<[Edge]>>,
}

impl Domain for Routing {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let edges = turn.graph.edges();
        let same = self.edges.as_ref().is_some_and(|e| Arc::ptr_eq(e, edges));
        if same && !turn.told.device_slots && !turn.told.moved.taps {
            return;
        }
        self.edges = Some(edges.clone());
        let devices = &turn.map.devices;
        let keyed: HashSet<Id> = edges
            .iter()
            .filter_map(|edge| match edge {
                Edge::Key { device, .. } => Some(device.get()),
                _ => None,
            })
            .chain(turn.map.tapped.values().flatten().copied())
            .filter(|id| devices.contains_key(id))
            .collect();
        let mut outs: HashMap<Id, Vec<usize>> = HashMap::new();
        for edge in edges.iter() {
            if let Edge::Out { device, pair, .. } = edge
                && devices.contains_key(&device.get())
                && let Ok(pair) = usize::try_from(*pair - 2)
            {
                let pairs = outs.entry(device.get()).or_default();
                if !pairs.contains(&pair) {
                    pairs.push(pair);
                    pairs.sort_unstable();
                }
            }
        }
        reconcile(self, keyed, outs, devices, turn.send);
    }
}

/// Give the devices of `keyed` a buffer for a side-chain, and those of
/// `outs` buffers for their further output pairs, before the schedule or
/// a plan fills them; those that no longer need theirs give them back.
fn reconcile(
    record: &mut Routing,
    keyed: HashSet<Id>,
    outs: HashMap<Id, Vec<usize>>,
    devices: &HashMap<Id, DeviceSlot>,
    send: &mut dyn FnMut(Msg),
) {
    for id in keyed.difference(&record.keyed) {
        send(Msg::SetKey { device: devices[id], key: Some(paw_engine::key_buf()) });
    }
    for id in record.keyed.difference(&keyed) {
        if let Some(&device) = devices.get(id) {
            send(Msg::SetKey { device, key: None });
        }
    }
    record.keyed = keyed;
    for (id, pairs) in &outs {
        if record.outs.get(id) != Some(pairs) {
            send(Msg::SetOutputs { device: devices[id], outs: Some(paw_engine::out_bufs(pairs)) });
        }
    }
    for id in record.outs.keys().filter(|id| !outs.contains_key(id)) {
        if let Some(&device) = devices.get(id) {
            send(Msg::SetOutputs { device, outs: None });
        }
    }
    record.outs = outs;
}
