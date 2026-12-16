//! The domains of the sync, and the order that [`super::sync`] runs them
//! in.
//!
//! Each domain owns the record of what it last sent to the engine, and
//! one step that compares the project with that record and sends the
//! difference. A domain reads what the domains before it found in the
//! [`Turn`], and writes there what the domains after it need.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use paw_engine::{Msg, PartSlot};

use crate::model::project_graph::ProjectGraph;
use super::items::PartIndex;
use super::mapper::{Follow, Ledger};
use super::{ModelEvent, SyncCtx, inputs, latency, mix, nests, parts, plans, removals, routing, schedule, slots, song};
use crate::events::KernelEvent as E;
use crate::model::ids::NodeId;
use crate::model::nest::Placed;
use crate::model::{DeviceInst, Id, Part, Project};

/// One domain of the sync.
pub(super) trait Domain {
    /// Bring the engine to the project of `turn` for this domain.
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>);
}

/// The record of each domain.
#[derive(Default)]
pub(super) struct Domains {
    pub song: song::Song,
    pub slots: slots::Slots,
    pub parts: parts::Parts,
    pub devices: super::devices::Removed,
    pub items: super::items::Items,
    pub mix: mix::Mix,
    pub inputs: inputs::Inputs,
    pub lane_strips: super::lane_strips::LaneStrips,
    pub latency: latency::Latency,
    pub plans: plans::Plans,
    pub routing: routing::Routing,
    pub schedule: schedule::Schedule,
    pub local: nests::LocalTimes,
    pub removals: removals::Removals,
}

/// A step of the order: the domain that it runs.
type Step = for<'a> fn(&'a mut Domains) -> &'a mut dyn Domain;

/// The order of the domains. The engine relies on it: a slot is there
/// before its devices, clips and mix; a plan comes after the devices it
/// runs; the schedule comes after the slots and plans it names; and what
/// is removed goes last.
pub(super) const ORDER: [Step; 14] = [
    |d| &mut d.song,
    |d| &mut d.slots,
    |d| &mut d.parts,
    |d| &mut d.devices,
    |d| &mut d.items,
    |d| &mut d.mix,
    |d| &mut d.inputs,
    |d| &mut d.lane_strips,
    |d| &mut d.latency,
    |d| &mut d.plans,
    |d| &mut d.routing,
    |d| &mut d.schedule,
    |d| &mut d.local,
    |d| &mut d.removals,
];

/// What the session sets beside the project, that the domains read.
pub(super) struct Asked<'m> {
    pub held_files: &'m HashMap<Id, std::path::PathBuf>,
    pub audible: Option<&'m HashSet<Id>>,
    pub follow: Follow,
    pub measured: &'m HashSet<Id>,
}

/// One sync: the two snapshots, the composed graph, the shared slots, and
/// what the domains tell the domains after them.
pub(super) struct Turn<'p, 'm, 'c> {
    pub old: &'p Project,
    pub new: &'p Project,
    pub graph: &'p ProjectGraph,
    /// The nest parts as the engine plays them, now and at the last sync.
    pub shown: &'p nests::ExpandedParts,
    pub old_shown: &'p HashMap<Id, Arc<Part>>,
    /// Where each nest plays, and the part its master plays into.
    pub placed: &'p Placed,
    pub old_parts: PartIndex<'p>,
    /// The graph of the last sync was there: compose found the parts that
    /// changed and that went.
    pub composed_before: bool,
    /// Each device of the old snapshot, with the part it was on.
    pub old_devices: HashMap<Id, (Id, &'p Arc<DeviceInst>)>,
    pub asked: Asked<'m>,
    pub map: &'m mut Ledger,
    pub ctx: &'m mut SyncCtx<'c>,
    pub send: &'m mut dyn FnMut(Msg),
    pub events: &'m mut Vec<ModelEvent>,
    /// Sent last, once nothing in the schedule or a chain refers to them.
    pub removals: Vec<Msg>,
    pub told: Told,
}

/// What a domain tells the domains after it in one sync.
#[derive(Default)]
pub(super) struct Told {
    /// The tempo map changed.
    pub retimed: bool,
    /// The parts whose head got a slot in this sync: they are built whole.
    pub fresh: HashSet<Id>,
    /// The parts whose head lost its slot, with the node and the slot: the
    /// slot goes with the removals.
    pub unslotted: Vec<(Id, NodeId, PartSlot)>,
    /// The lane strips that got a slot in this sync.
    pub fresh_strips: HashSet<NodeId>,
    /// The lane strips that lost their slot, with the slot: the slot goes
    /// with the removals.
    pub unslotted_strips: Vec<(NodeId, PartSlot)>,
    /// The parts whose copy in the engine the parts domain looked at.
    pub looked: HashSet<Id>,
    /// What kinds of item of the parts changed.
    pub items: ItemsChanged,
    /// A device got a slot or lost one: side-chains and outputs name
    /// device slots.
    pub device_slots: bool,
    /// The parts whose plan to compile, and whether their processor is new.
    pub plans: Vec<(Id, bool)>,
    /// What the new plans moved.
    pub moved: PlansMoved,
}

/// The kinds of item that a part gained, lost or changed.
#[derive(Default)]
pub(super) struct ItemsChanged {
    pub clips: bool,
    pub lanes: bool,
}

/// What the plans compiled in one sync changed beside themselves.
#[derive(Default)]
pub(super) struct PlansMoved {
    /// The latency of a chain.
    pub latency: bool,
    /// The devices that hear a tap of their chain.
    pub taps: bool,
}

impl Turn<'_, '_, '_> {
    pub(super) fn emit(&mut self, event: E) {
        self.events.push(event.into());
    }

    /// The parts of the old snapshot that the new one does not have.
    pub(super) fn gone_parts(&self) -> Vec<Id> {
        if self.composed_before {
            return self.graph.removed().to_vec();
        }
        let mut gone: Vec<Id> = self.old_parts.keys().copied().filter(|id| self.graph.part(*id).is_none()).collect();
        gone.sort_unstable();
        gone
    }

    /// The parts whose head lost its slot in this sync, by id.
    pub(super) fn unslotted_parts(&self) -> impl Iterator<Item = Id> + '_ {
        self.told.unslotted.iter().map(|(part, _, _)| *part)
    }
}
