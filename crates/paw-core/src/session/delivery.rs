//! The delivery of the change events of a turn to the handlers of Lua, and
//! the opening of a project that the delivery can hold open: the changes
//! that the handlers make for the `project.loaded` of a project fix that
//! project, and do not open the gate of the bakes.

use std::cell::RefCell;

use crate::events::{KernelEvent as E, ModelEvent};
use crate::session::Session;

/// One delivery of events to the handlers of Lua (`deliver` in
/// runtime/lua/paw/init.lua, from the end of a turn, `paw.flush` or a
/// handler), for as long as it lives: each exit ends it, also a panic.
pub(crate) struct Delivery<'a>(&'a RefCell<Session>);

impl<'a> Delivery<'a> {
    pub(crate) fn begin(session: &'a RefCell<Session>) -> Self {
        session.borrow_mut().delivery_begins();
        Self(session)
    }
}

impl Drop for Delivery<'_> {
    fn drop(&mut self) {
        if let Ok(mut session) = self.0.try_borrow_mut() {
            session.delivery_ends();
        }
    }
}

impl Session {
    fn delivery_begins(&mut self) {
        self.sounds.audio.upkeep.delivery_depth += 1;
    }

    /// True when change events wait for [`Self::take_events`].
    pub(crate) fn has_events(&self) -> bool {
        !self.doc.events.is_empty()
    }

    /// The events to deliver next (`paw.api.events_take`). Inside a
    /// delivery, when they hold the `project.loaded` of the project that
    /// opened, the changes from now until the outermost delivery ends are
    /// part of the opening. Outside a delivery they leave no mark.
    pub(crate) fn take_events(&mut self) -> Vec<ModelEvent> {
        let events = std::mem::take(&mut self.doc.events);
        let changes = self.doc.changes();
        let upkeep = &mut self.sounds.audio.upkeep;
        let marks = upkeep.opening && upkeep.opening_from.is_none() && upkeep.delivery_depth > 0;
        if marks && events.iter().any(|e| matches!(e.event, E::ProjectLoaded(_))) {
            upkeep.opening_from = upkeep.closed_at.map(|at| (changes, at));
        }
        events
    }

    /// When the outermost delivery ends, the changes that its handlers made
    /// since the `project.loaded` of the project that opened fix that
    /// project (a kind of clip that migrates its clips), and are not an
    /// action of the user: they do not open the gate. That ends the
    /// opening.
    fn delivery_ends(&mut self) {
        let changes = self.doc.changes();
        let upkeep = &mut self.sounds.audio.upkeep;
        upkeep.delivery_depth = upkeep.delivery_depth.saturating_sub(1);
        if upkeep.delivery_depth > 0 {
            return;
        }
        let Some((before, base)) = upkeep.opening_from.take() else {
            return;
        };
        upkeep.opening = false;
        if let Some(at) = upkeep.closed_at.as_mut() {
            *at = (*at).max(base + changes.saturating_sub(before));
        }
        self.open_bakes_after_an_edit();
    }
}
