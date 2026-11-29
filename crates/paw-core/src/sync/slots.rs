//! The processor slots: one for each strip, bus and master node of the
//! composed graph (ADR 0053). A VCA and a folder have none, and the master
//! of the song has slot 0.

use std::collections::HashSet;

use paw_engine::{Msg, PartRt, PartSlot};

use super::domains::{Domain, Turn};
use crate::model::MASTER_ID;
use crate::model::ids::NodeId;

/// The domain of the slots. The slots themselves are in the
/// [`Ledger`](super::mapper::Ledger), since each domain sends to them.
#[derive(Default)]
pub(super) struct Slots {
    /// A node that has a slot in the graph got none, for want of room: the
    /// next sync looks again.
    waiting: bool,
}

impl Domain for Slots {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let graph = turn.graph;
        if !graph.stats().order && !self.waiting && !turn.map.slots.is_empty() {
            return;
        }
        let wanted: HashSet<NodeId> = graph.order().iter().copied().collect();
        let was = turn.map.graph.as_ref();
        let mut lost: Vec<_> = turn
            .map
            .slots
            .iter()
            .filter(|(node, _)| !wanted.contains(node))
            .filter_map(|(node, slot)| Some((was?.part_of(*node)?, *node, *slot)))
            .collect();
        lost.sort_by_key(|(_, _, slot)| *slot);
        for (part, node, _) in &lost {
            turn.map.slots.remove(node);
            turn.map.parts.remove(part);
        }
        turn.told.unslotted = lost;
        self.waiting = false;
        for &part in graph.screen() {
            let Some(node) = graph.slot_head(part) else { continue };
            if turn.map.slots.contains_key(&node) {
                continue;
            }
            let slot = if part == MASTER_ID {
                PartSlot::MASTER
            } else {
                let Some(slot) = turn.map.alloc_part() else {
                    self.waiting = true;
                    if !turn.old_parts.contains_key(&part) {
                        let name = graph.part(part).map_or("?", |p| p.name.as_str());
                        turn.ctx.warnings.push(format!("too many parts: `{name}` will be silent"));
                    }
                    continue;
                };
                (turn.send)(Msg::InsertPart { slot, part: PartRt::new() });
                turn.told.fresh.insert(part);
                slot
            };
            turn.map.slots.insert(node, slot);
            turn.map.parts.insert(part, slot);
        }
    }
}
