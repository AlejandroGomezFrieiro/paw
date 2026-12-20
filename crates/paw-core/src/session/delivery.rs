//! The delivery of the change events of a turn to the handlers of Lua, and
//! the opening of a project that the delivery can hold open: the changes
//! that the handlers make for the `project.loaded` of a project fix that
//! project, and do not open the gate of the bakes. The changes of the
//! action of an input of the user, outside a delivery, are the user's.

use std::cell::RefCell;

use crate::events::{KernelEvent as E, ModelEvent};
use crate::session::Session;

/// One delivery of events to the handlers of Lua (`deliver` in
/// runtime/lua/paw/init.tl, from the end of a turn, `paw.flush` or a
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

/// A handler of an input that the user played, for as long as it lives:
/// what it changes is the user's. Each exit ends it, also a panic.
pub(crate) struct UserInput<'a>(&'a RefCell<Session>);

impl<'a> UserInput<'a> {
    pub(crate) fn begin(session: &'a RefCell<Session>) -> Self {
        session.borrow_mut().user_input(true);
        Self(session)
    }
}

impl Drop for UserInput<'_> {
    fn drop(&mut self) {
        if let Ok(mut session) = self.0.try_borrow_mut() {
            session.user_input(false);
        }
    }
}

/// Whether the action of an input of the user runs, from the input until
/// the end of the turn pushes its edits, and whether a handler of an input
/// that the user played (a key of a MIDI controller) runs.
#[derive(Default)]
pub(crate) struct UserAction {
    runs: bool,
    input: bool,
}

impl Session {
    /// The action of an input of the user starts (`true`) or ends.
    pub(crate) fn user_action(&mut self, runs: bool) {
        self.user_action.runs = runs;
        self.mark_user_changes();
    }

    /// A handler of an input that the user played starts (`true`) or ends:
    /// what it changes is the user's, also inside a delivery.
    fn user_input(&mut self, runs: bool) {
        self.user_action.input = runs;
        self.mark_user_changes();
    }

    /// The changes of now are the user's while the action of an input runs
    /// and no delivery of events is under way, or while a handler of an
    /// input that the user played runs: a handler of another event is not
    /// the user.
    fn mark_user_changes(&mut self) {
        let action = self.user_action.runs && self.sounds.audio.upkeep.delivery_depth == 0;
        self.doc.user = action || self.user_action.input;
    }

    fn delivery_begins(&mut self) {
        self.sounds.audio.upkeep.delivery_depth += 1;
        self.mark_user_changes();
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
        let depth = &mut self.sounds.audio.upkeep.delivery_depth;
        *depth = depth.saturating_sub(1);
        self.mark_user_changes();
        let upkeep = &mut self.sounds.audio.upkeep;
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
