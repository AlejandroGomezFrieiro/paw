//! The processor slots: one for each strip, bus and master node of the
//! composed graph (ADR 0053). A VCA and a folder have none, and the master
//! of the song has slot 0.

use std::collections::HashSet;

use paw_engine::{Msg, PartRt, PartSlot};

use super::domains::{Domain, Turn};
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
        for (part, node, slot) in &lost {
            turn.map.slots.remove(node);
            if turn.map.parts.get(part) == Some(slot) {
                turn.map.parts.remove(part);
            }
        }
        let (heads, others): (Vec<_>, Vec<_>) = lost.into_iter().partition(|(part, node, _)| was.and_then(|w| w.head_of(*part)) == Some(*node));
        turn.told.unslotted = heads;
        turn.told.unslotted_strips = others.into_iter().map(|(_, node, slot)| (node, slot)).collect();
        self.waiting = false;
        for &part in graph.screen() {
            let Some(node) = graph.slot_head(part) else { continue };
            if turn.map.slots.contains_key(&node) {
                self.lane_strips(turn, part);
                continue;
            }
            let slot = if part == graph.master() {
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
            self.lane_strips(turn, part);
        }
    }
}

impl Slots {
    /// Give a slot to each lane strip of `part` that has none.
    fn lane_strips(&mut self, turn: &mut Turn<'_, '_, '_>, part: crate::model::Id) {
        let strips: Vec<NodeId> = turn.graph.other_slots(part).filter(|node| !turn.map.slots.contains_key(node)).collect();
        for node in strips {
            let Some(slot) = turn.map.alloc_part() else {
                self.waiting = true;
                turn.ctx.warnings.push("too many strips: a lane strip will be silent".to_owned());
                continue;
            };
            (turn.send)(Msg::InsertPart { slot, part: PartRt::new() });
            turn.told.fresh_strips.insert(node);
            turn.map.slots.insert(node, slot);
        }
    }
}
