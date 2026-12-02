//! The song as a whole: the tempo map, and the events of the project's
//! own fields and of the order of its parts.

use std::sync::Arc;

use paw_engine::Msg;

use super::domains::{Domain, Turn};
use crate::events::{KernelEvent as E, Nothing, Order};
use crate::model::Id;

/// The domain of the song. It keeps no record: the tempo map of the old
/// snapshot is what the engine has.
#[derive(Default)]
pub(super) struct Song;

impl Domain for Song {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let (old, new) = (turn.old, turn.new);
        // A project's map is shared by its copies, so an unchanged map is the
        // very same one. One out of step with its fields (set directly rather
        // than through `set_tempo_map`) is built again from them.
        let current = new.tempo_is_current();
        let retimed = !Arc::ptr_eq(old.tempo_map(), new.tempo_map()) || !current;
        if retimed {
            let map = if current {
                (**new.tempo_map()).clone()
            } else {
                paw_types::TempoMap::new(&new.tempo_points(), &new.sig_points())
            };
            (turn.send)(Msg::SetTempoMap(Box::new(map)));
        }
        if retimed || old.name != new.name || old.meta != new.meta || old.markings != new.markings || old.frame_rate != new.frame_rate {
            turn.emit(E::ProjectChanged(Nothing {}));
        }
        // The same parts in another order: nothing the engine needs to hear of,
        // but whoever draws the part list does.
        if old.parts.len() == new.parts.len() && old.parts.iter().zip(&new.parts).any(|(a, b)| a.id() != b.id()) {
            let order: Vec<Id> = new.parts.iter().map(|t| t.id()).collect();
            turn.emit(E::PartMoved(Order { order }));
        }
        turn.told.retimed = retimed;
    }
}
