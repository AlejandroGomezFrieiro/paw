//! What goes last: the slots that no node has any more, and what the
//! engine kept of the parts that are gone. Nothing in the schedule or a
//! plan refers to them by then.

use paw_engine::{Msg, PartSlot};

use super::domains::{Domain, Turn};
use crate::events::{KernelEvent as E, PartId};

/// The domain of the removals. It keeps no record: the slots are in the
/// [`Ledger`](super::mapper::Ledger).
#[derive(Default)]
pub(super) struct Removals;

impl Domain for Removals {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let heads = turn.told.unslotted.iter().map(|(_, _, slot)| *slot);
        for slot in heads.chain(turn.told.unslotted_strips.iter().map(|(_, slot)| *slot)) {
            if slot != PartSlot::MASTER {
                turn.removals.push(Msg::RemovePart { slot });
                turn.map.free_parts.push(slot);
            }
        }
        for (node, _) in &turn.told.unslotted_strips {
            turn.map.pieces.remove(&node.get());
        }
        for id in turn.gone_parts() {
            let map = &mut *turn.map;
            map.pieces.remove(&id);
            map.cue_rows.remove(&id);
            map.cue_events.remove(&id);
            map.played.remove(&id);
            turn.emit(E::PartRemoved(PartId { id }));
        }
    }
}
