//! The schedule: the slots in the order of the composed graph, each with
//! where its output, its sends, its keys and its further outputs go, and
//! each connection held back until the slowest signal that reaches the
//! same place arrives.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use std::collections::HashMap;
use std::sync::Arc;

use paw_engine::{Delay, DeviceSlot, KeyRt, MAX_DELAY, Msg, OutRt, PartSlot, SchedEntry, SendRt, db_to_gain};

use crate::model::project_graph::{Edge, ProjectGraph};
use super::domains::{Domain, Turn};
use crate::model::ids::NodeId;
use crate::model::{DeviceInst, Id};

/// The domain of the schedule.
#[derive(Default)]
pub(super) struct Schedule {
    /// Frames by which the output is behind the transport, as last
    /// scheduled.
    latency: u32,
    /// The edges and the order of the graph as last scheduled.
    seen: Option<Scheduled>,
}

/// The edges and the order of a graph.
type Scheduled = (Arc<[Edge]>, Arc<[NodeId]>);

impl Schedule {
    pub(super) fn latency(&self) -> u32 {
        self.latency
    }
}

impl Domain for Schedule {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let graph = turn.graph;
        let same_graph = self
            .seen
            .as_ref()
            .is_some_and(|(edges, order)| Arc::ptr_eq(edges, graph.edges()) && Arc::ptr_eq(order, graph.order()));
        let told = &turn.told;
        let routed = || graph.edges().iter().any(|e| matches!(e, Edge::Key { .. } | Edge::Out { .. }));
        let slots_moved = !told.fresh.is_empty() || !told.unslotted.is_empty() || !told.fresh_strips.is_empty() || !told.unslotted_strips.is_empty();
        let stale = !same_graph || slots_moved || told.moved.latency || (told.device_slots && routed());
        if !stale {
            return;
        }
        self.seen = Some((graph.edges().clone(), graph.order().clone()));
        let live = &*turn.ctx.live;
        let device_latency = |d: &DeviceInst| -> u32 {
            if d.bypass {
                return 0;
            }
            live.get(&d.id).map_or(0, |l| l.latency.min(MAX_DELAY as u32))
        };
        let map = &*turn.map;
        // Nor are the devices of a frozen or held part run. The branches of
        // a split play side by side: the chain is as late as its slowest path.
        let latency = |part: Id| -> u32 {
            if map.played.contains_key(&part) {
                return 0;
            }
            map.chain_latency
                .get(&part)
                .copied()
                .unwrap_or_else(|| graph.part(part).map_or(0, |p| p.devices().iter().map(|d| device_latency(d)).sum()))
        };
        let plan = Plan { graph, slots: &map.slots, devices: &map.devices, latency: &latency, device_latency: &device_latency };
        let schedule = plan.build();
        self.latency = schedule.latency;
        (turn.send)(Msg::SetSchedule(Box::new(schedule)));
    }
}

/// What a schedule is built from: the graph, the slots of its nodes and
/// devices, and the latency of each chain and device.
pub(super) struct Plan<'a> {
    pub graph: &'a ProjectGraph,
    pub slots: &'a HashMap<NodeId, PartSlot>,
    pub devices: &'a HashMap<Id, DeviceSlot>,
    /// Frames of latency of the chain of a part.
    pub latency: &'a dyn Fn(Id) -> u32,
    /// Frames of latency of one device.
    pub device_latency: &'a dyn Fn(&DeviceInst) -> u32,
}

impl Plan<'_> {
    /// The latency of the chain of the part of `node`, when `node` is the
    /// head that runs the chain: a lane strip has no inserts.
    fn node_latency(&self, node: NodeId) -> u32 {
        let part = self.graph.part_of(node).filter(|part| self.graph.head_of(*part) == Some(node));
        part.map_or(0, |part| (self.latency)(part))
    }

    /// Frames of latency of the devices of the strip `strip` before the
    /// device `device`, and with it (`with`).
    fn devices_before(&self, strip: NodeId, device: NodeId, with: bool) -> u32 {
        let Some(part) = self.graph.part_of(strip).and_then(|p| self.graph.part(p)) else { return 0 };
        let mut sum = 0;
        for d in part.devices() {
            let own = d.id == device.get();
            if own && !with {
                break;
            }
            sum += (self.device_latency)(d);
            if own {
                break;
            }
        }
        sum
    }

    /// Order the slots so that each one runs after everything that feeds
    /// it, and hold each connection back until the slowest signal reaching
    /// the same place has arrived.
    pub(super) fn build(&self) -> paw_engine::Schedule {
        let graph = self.graph;
        let master = graph.master_head();
        let sources: Vec<NodeId> = graph.order().iter().copied().filter(|n| Some(*n) != master).collect();
        // What feeds each node: the source, and how many frames earlier
        // than its output the place it arrives at is (a side-chain arrives
        // at a device, after the devices before it).
        let slot = |node: NodeId| self.slots.get(&node).copied();
        let output_target = |to: Option<NodeId>| match to {
            Some(t) if slot(t).is_some() => Some(t),
            Some(_) => master,
            None => None,
        };
        let mut feeders: HashMap<NodeId, Vec<(NodeId, u32)>> = HashMap::new();
        let mut by_source: HashMap<NodeId, Vec<&Edge>> = HashMap::new();
        for edge in graph.edges().iter() {
            let (from, to, early) = match edge {
                Edge::Output { from, to } => (*from, output_target(*to), 0),
                Edge::Send { from, to, .. } => (*from, Some(*to), 0),
                Edge::Key { from, device, to, .. } => (*from, Some(*to), self.devices_before(*to, *device, false)),
                Edge::Out { from, device, to, .. } => {
                    let early = self.node_latency(*from).saturating_sub(self.devices_before(*from, *device, true));
                    (*from, Some(*to), early)
                }
            };
            if let Some(to) = to {
                feeders.entry(to).or_default().push((from, early));
            }
            by_source.entry(from).or_default().push(edge);
        }
        // How late each node's output is, and how late the latest signal fed
        // into it is. Feeders come first in the order, so one pass does it.
        let mut arrives: HashMap<NodeId, u32> = HashMap::new();
        let mut leaves: HashMap<NodeId, u32> = HashMap::new();
        let latest = |node: NodeId, leaves: &HashMap<NodeId, u32>| -> u32 {
            feeders
                .get(&node)
                .into_iter()
                .flatten()
                .filter_map(|&(from, early)| leaves.get(&from).map(|l| l.saturating_sub(early)))
                .max()
                .unwrap_or(0)
        };
        for &node in &sources {
            let arrive = latest(node, &leaves);
            arrives.insert(node, arrive);
            leaves.insert(node, arrive + self.node_latency(node));
        }
        let master_arrive = master.map_or(0, |m| latest(m, &leaves));
        if let Some(m) = master {
            arrives.insert(m, master_arrive);
        }
        let master_latency = (self.latency)(graph.master());
        // What a connection into `target` waits: until the latest one gets there.
        let wait = |from: NodeId, target: Option<NodeId>, early: u32| -> Delay {
            let arrive = target.and_then(|t| arrives.get(&t).copied()).unwrap_or(0);
            match (arrive + early).saturating_sub(leaves[&from]) {
                0 => Delay::default(),
                frames => Delay::new(frames as usize),
            }
        };
        let mut entries: Vec<SchedEntry> = Vec::with_capacity(sources.len() + 1);
        for &node in &sources {
            let Some(own) = slot(node) else { continue };
            let mut entry = SchedEntry::new(own, PartSlot::MASTER);
            for edge in by_source.get(&node).into_iter().flatten() {
                match edge {
                    Edge::Output { to, .. } => {
                        let target = output_target(*to);
                        entry.output = match to {
                            None => PartSlot::NONE,
                            Some(_) => target.and_then(slot).unwrap_or(PartSlot::MASTER),
                        };
                        entry.delay = wait(node, target, 0);
                    }
                    Edge::Send { to, node: send, level_db, pre, .. } => {
                        if let Some(target) = slot(*to) {
                            entry.sends.push(SendRt {
                                pre: *pre,
                                delay: wait(node, Some(*to), 0),
                                tag: send.get(),
                                ..SendRt::new(target, db_to_gain(*level_db))
                            });
                        }
                    }
                    Edge::Key { device, to, pre, .. } => {
                        if let (Some(&device_slot), Some(part)) = (self.devices.get(&device.get()), slot(*to)) {
                            let before = self.devices_before(*to, *device, false);
                            entry.keys.push(KeyRt { device: device_slot, part, pre: *pre, delay: wait(node, Some(*to), before) });
                        }
                    }
                    Edge::Out { device, pair, to, .. } => {
                        if let (Some(&device_slot), Some(target), Ok(pair)) =
                            (self.devices.get(&device.get()), slot(*to), usize::try_from(pair - 2))
                        {
                            let early = self.node_latency(node).saturating_sub(self.devices_before(node, *device, true));
                            entry.outs.push(OutRt { device: device_slot, pair, target, delay: wait(node, Some(*to), early) });
                        }
                    }
                }
            }
            entries.push(entry);
        }
        entries.push(SchedEntry::new(PartSlot::MASTER, PartSlot::NONE));
        paw_engine::Schedule::new(entries, master_arrive + master_latency)
    }
}
