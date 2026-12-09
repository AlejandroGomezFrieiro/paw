//! When the end of a turn calls its part in Lua (`paw._kernel.close_turn`).
//! The kernel ends each turn in Rust: it pushes the edits to the engine
//! and closes the undo step. It calls the part in Lua only when Lua has
//! work there (ADR 0127): the events that a listener hears, the edit
//! hooks, the commands that the kernel ran, the state and the scenes of a
//! connection that watches the screen, the collector, and what Lua gives
//! the kernel for the next keys. A turn in which only the kernel ran
//! calls no Lua at its end.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use crate::events::KernelEvent;

/// What the kernel knows of the work for the part in Lua of the end of a
/// turn, between two calls of it. A reload of the runtime (`:reload`)
/// keeps `on_redraw` and `heap`, while Lua forgets its watchers: the next
/// turns can call Lua with no work there, and a new runtime tells them
/// again.
#[derive(Default)]
pub(crate) struct TurnEnd {
    /// Lua ran after the last call of the part in Lua: a call of the
    /// kernel that does more than draw (`Entry::leaves_turn_work`), or a
    /// Lua callback that took turns of the loop. Lua state that only Lua
    /// reads can have changed.
    lua_ran: Cell<bool>,
    /// The events of the view state that a listener hears, taken at the
    /// end of a turn or of a frame and not delivered yet
    /// (`paw.api.events_take` gives them first).
    told: RefCell<Vec<KernelEvent>>,
    /// The kernel changed a mode or a scope after the last call.
    reshaped: Cell<bool>,
    /// The modules of Lua that send the screen to a connection
    /// (`paw.api.turn_on_redraw`): while one is here, a redraw is work.
    on_redraw: RefCell<BTreeSet<String>>,
    /// The count of redraws (`Screen::redraws`) at the last call.
    seen_redraws: Cell<u64>,
    /// The size of the Lua heap in bytes, under and over which the
    /// collector of Lua has work (`paw.api.turn_heap`). None until Lua
    /// gives it: then each end of a turn is work.
    heap: Cell<Option<(u64, u64)>>,
}

/// What the kernel finds at the end of a turn, besides what [`TurnEnd`]
/// keeps.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Found {
    /// The session has change events to deliver.
    pub events: bool,
    /// The seat of the turn has what the commands of the kernel left to Lua.
    pub done: bool,
    /// The count of redraws now.
    pub redraws: u64,
    /// The bytes of the Lua heap now.
    pub heap: u64,
}

impl TurnEnd {
    /// Lua ran: the next end of a turn calls the part in Lua.
    pub(crate) fn lua_ran(&self) {
        self.lua_ran.set(true);
    }

    /// Keep what the view state told at the end of a turn or a frame.
    pub(crate) fn keep(&self, told: crate::view_state::Heard) {
        self.told.borrow_mut().extend(told.events);
        if told.reshaped {
            self.reshaped.set(true);
        }
    }

    /// Keep an event that a listener hears, for the end of the turn.
    pub(crate) fn tell(&self, event: KernelEvent) {
        self.told.borrow_mut().push(event);
    }

    /// Give the events of the view state that were kept, oldest first.
    pub(crate) fn take_told(&self) -> Vec<KernelEvent> {
        std::mem::take(&mut *self.told.borrow_mut())
    }

    /// The module `name` of Lua sends the screen to a connection (`on`),
    /// or stopped.
    pub(crate) fn on_redraw(&self, name: &str, on: bool) {
        let mut names = self.on_redraw.borrow_mut();
        if on {
            names.insert(name.to_owned());
        } else {
            names.remove(name);
        }
    }

    /// The collector of Lua has work when the heap is under `low` or over
    /// `high` bytes.
    pub(crate) fn heap_bounds(&self, low: u64, high: u64) {
        self.heap.set(Some((low, high)));
    }

    /// True when the part in Lua of the end of a turn has work.
    pub(crate) fn due(&self, found: Found) -> bool {
        let heap_out = self.heap.get().is_none_or(|(low, high)| found.heap < low || found.heap > high);
        let redrawn = found.redraws != self.seen_redraws.get() && !self.on_redraw.borrow().is_empty();
        self.lua_ran.get()
            || found.events
            || found.done
            || !self.told.borrow().is_empty()
            || self.reshaped.get()
            || redrawn
            || heap_out
    }

    /// The part in Lua starts: what Lua runs from now is work for the next
    /// call.
    pub(crate) fn calling(&self) {
        self.lua_ran.set(false);
        self.reshaped.set(false);
    }

    /// The part in Lua ended with `redraws` redraws asked.
    pub(crate) fn called(&self, redraws: u64) {
        self.seen_redraws.set(redraws);
    }
}

#[cfg(test)]
mod tests {
    use super::{Found, TurnEnd};
    use crate::view_state::Heard;

    /// Gives the work of one case to a quiet turn end.
    type Work = fn(&TurnEnd) -> Found;

    /// A turn end after a call of the part in Lua, with the collector in
    /// bounds and no module that sends the screen.
    fn quiet() -> TurnEnd {
        let end = TurnEnd::default();
        end.heap_bounds(0, 100);
        end.calling();
        end.called(0);
        end
    }

    #[test]
    fn each_kind_of_work_alone_makes_the_end_of_a_turn_call_lua() {
        let cases: [(&str, Work); 9] = [
            ("nothing", |_| Found::default()),
            ("lua ran", |end| {
                end.lua_ran();
                Found::default()
            }),
            ("events of the session", |_| Found { events: true, ..Found::default() }),
            ("commands of the kernel", |_| Found { done: true, ..Found::default() }),
            ("an event a listener hears", |end| {
                end.keep(Heard { events: vec![crate::events::KernelEvent::Changed(crate::events::Nothing {})], reshaped: false });
                Found::default()
            }),
            ("a mode or a scope", |end| {
                end.keep(Heard { events: Vec::new(), reshaped: true });
                Found::default()
            }),
            ("a redraw with no module that sends the screen", |_| Found { redraws: 1, ..Found::default() }),
            ("a redraw while a module sends the screen", |end| {
                end.on_redraw("scene", true);
                Found { redraws: 1, ..Found::default() }
            }),
            ("a heap over its bound", |_| Found { heap: 101, ..Found::default() }),
        ];
        let got: Vec<(&str, bool)> = cases.iter().map(|(name, found)| {
            let end = quiet();
            let found = found(&end);
            (*name, end.due(found))
        }).collect();
        let want = [false, true, true, true, true, true, false, true, true];
        let want: Vec<(&str, bool)> = cases.iter().map(|(name, _)| *name).zip(want).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn a_call_of_lua_takes_the_work_that_it_does() {
        let end = quiet();
        end.on_redraw("state", true);
        end.lua_ran();
        end.keep(Heard { events: Vec::new(), reshaped: true });
        assert!(end.due(Found { redraws: 3, ..Found::default() }));
        end.calling();
        end.called(3);
        assert!(!end.due(Found { redraws: 3, ..Found::default() }), "the call took the work");
        end.on_redraw("state", false);
        assert!(!end.due(Found { redraws: 4, ..Found::default() }), "no module sends the screen now");
    }

    #[test]
    fn with_no_bounds_of_the_heap_each_end_of_a_turn_calls_lua() {
        let end = TurnEnd::default();
        end.calling();
        assert!(end.due(Found::default()));
        end.heap_bounds(10, 20);
        assert!(end.due(Found { heap: 9, ..Found::default() }), "under the low bound");
        assert!(!end.due(Found { heap: 15, ..Found::default() }));
    }
}
