//! What goes last: the slots that no node has any more, and what the
//! engine kept of the parts that are gone. Nothing in the schedule or a
//! plan refers to them by then.

use paw_engine::{Msg, PartSlot};

use super::domains::{Domain, Turn};
use crate::events::{KernelEvent as E, PartId};
use crate::model::Id;

/// The domain of the removals. It keeps no record: the slots are in the
/// [`Ledger`](super::mapper::Ledger).
#[derive(Default)]
pub(super) struct Removals;

impl Domain for Removals {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        for &(_, _, slot) in &turn.told.unslotted {
            if slot != PartSlot::MASTER {
                turn.removals.push(Msg::RemovePart { slot });
                turn.map.free_parts.push(slot);
            }
        }
        let graph = turn.graph;
        let mut gone: Vec<Id> = turn.old_parts.keys().copied().filter(|id| graph.part(*id).is_none()).collect();
        gone.sort_unstable();
        for id in gone {
            let map = &mut *turn.map;
            map.pieces.remove(&id);
            map.cue_rows.remove(&id);
            map.cue_events.remove(&id);
            map.played.remove(&id);
            turn.emit(E::PartRemoved(PartId { id }));
        }
    }
}
