//! When the end of a turn calls its part in Lua (`paw._kernel.close_turn`).
//! The kernel ends each turn in Rust: it pushes the edits to the engine
//! and closes the undo step. It calls the part in Lua only when Lua has
//! work there (ADR 0127): the events that a listener hears, the edit
//! hooks, the commands that the kernel ran, the state and the scenes of a
//! connection that watches the screen, the collector, and what Lua gives
//! the kernel for the next keys. A turn in which only the kernel ran
//! calls no Lua at its end. When the only work is the state of the
//! frontend after moves of the cursor, the kernel sends it itself
//! (`crate::frontend_state`). The part in Lua gives the kernel the keys of
//! each seat in which Lua ran (`TurnEnd::seats`), not only of the seat of
//! the end of the turn: the input of an attached terminal runs in its own
//! seat, and the end of the turn runs in the seat of the instance.

use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

use crate::events::KernelEvent;
use crate::view_state::SeatId;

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
    /// The seats in which a call that leaves work ran after the last call
    /// of the part in Lua. The part in Lua gives the kernel the keys of
    /// each of them.
    seats: RefCell<BTreeSet<SeatId>>,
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
    /// The count of the redraws of moves (`Screen::move_redraws`) at the
    /// last call.
    seen_moves: Cell<u64>,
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
    /// The count of the redraws of moves of a cursor now.
    pub moves: u64,
    /// The bytes of the Lua heap now.
    pub heap: u64,
}

/// The module of Lua that sends the state of the frontend to a
/// connection (runtime/lua/paw/remote.tl), as it names itself to
/// [`TurnEnd::on_redraw`].
const STATE: &str = "frontend.state";

/// Who does the work of the end of a turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Work {
    /// No one: the end of the turn calls no Lua.
    None,
    /// The kernel sent the state of the frontend after moves of the
    /// cursor, and there is no other work.
    Kernel,
    /// The part in Lua.
    Lua,
}

impl TurnEnd {
    /// Lua ran: the next end of a turn calls the part in Lua.
    pub(crate) fn lua_ran(&self) {
        self.lua_ran.set(true);
    }

    /// Lua ran in `seat`: the next end of a turn calls the part in Lua,
    /// and the part in Lua gives the kernel the keys of `seat`.
    pub(crate) fn lua_ran_in(&self, seat: SeatId) {
        self.lua_ran.set(true);
        self.seats.borrow_mut().insert(seat);
    }

    /// Take the seats in which Lua ran, in order.
    pub(crate) fn take_seats(&self) -> Vec<SeatId> {
        std::mem::take(&mut *self.seats.borrow_mut()).into_iter().collect()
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

    /// Who does the work of the end of a turn. A redraw while a module
    /// sends the screen is work for Lua, except when only the state of the
    /// frontend is sent, each redraw since the last call was a move of a
    /// cursor, and `send_by_kernel` sent the state (true).
    pub(crate) fn work(&self, found: Found, send_by_kernel: impl FnOnce() -> bool) -> Work {
        let heap_out = self.heap.get().is_none_or(|(low, high)| found.heap < low || found.heap > high);
        let other = self.lua_ran.get()
            || found.events
            || found.done
            || !self.told.borrow().is_empty()
            || self.reshaped.get()
            || heap_out;
        if other {
            return Work::Lua;
        }
        let redraws = found.redraws.wrapping_sub(self.seen_redraws.get());
        let on_redraw = self.on_redraw.borrow();
        if redraws == 0 || on_redraw.is_empty() {
            return Work::None;
        }
        let moves_only = redraws == found.moves.wrapping_sub(self.seen_moves.get());
        let state_only = on_redraw.len() == 1 && on_redraw.contains(STATE);
        if moves_only && state_only && send_by_kernel() { Work::Kernel } else { Work::Lua }
    }

    /// The part in Lua starts: what Lua runs from now is work for the next
    /// call.
    pub(crate) fn calling(&self) {
        self.lua_ran.set(false);
        self.reshaped.set(false);
    }

    /// The work of the end of a turn ended with `redraws` redraws asked,
    /// `moves` of them moves of a cursor.
    pub(crate) fn called(&self, redraws: u64, moves: u64) {
        self.seen_redraws.set(redraws);
        self.seen_moves.set(moves);
    }
}

#[cfg(test)]
mod tests {
    use super::{Found, STATE, TurnEnd, Work};
    use crate::view_state::Heard;

    /// Gives the work of one case to a quiet turn end.
    type Case = fn(&TurnEnd) -> Found;

    /// A turn end after a call of the part in Lua, with the collector in
    /// bounds and no module that sends the screen.
    fn quiet() -> TurnEnd {
        let end = TurnEnd::default();
        end.heap_bounds(0, 100);
        end.calling();
        end.called(0, 0);
        end
    }

    /// Lua work or not, when the kernel cannot send the state.
    fn due(end: &TurnEnd, found: Found) -> bool {
        end.work(found, || false) == Work::Lua
    }

    #[test]
    fn each_kind_of_work_alone_makes_the_end_of_a_turn_call_lua() {
        let cases: [(&str, Case); 9] = [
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
            (*name, due(&end, found))
        }).collect();
        let want = [false, true, true, true, true, true, false, true, true];
        let want: Vec<(&str, bool)> = cases.iter().map(|(name, _)| *name).zip(want).collect();
        assert_eq!(got, want);
    }

    #[test]
    fn the_kernel_sends_the_state_only_after_moves_alone_while_only_the_state_is_watched() {
        let moves = |redraws, moves| Found { redraws, moves, ..Found::default() };
        let rows: [(&str, &[&str], Found, bool, Work); 6] = [
            ("two moves", &[STATE], moves(2, 2), true, Work::Kernel),
            ("a move and a whole redraw", &[STATE], moves(2, 1), true, Work::Lua),
            ("a move with a scene watched too", &[STATE, "scene"], moves(1, 1), true, Work::Lua),
            ("a move that the kernel cannot send", &[STATE], moves(1, 1), false, Work::Lua),
            ("a move with an edit", &[STATE], Found { done: true, ..moves(1, 1) }, true, Work::Lua),
            ("no redraw", &[STATE], Found::default(), true, Work::None),
        ];
        for (what, watched, found, sends, want) in rows {
            let end = quiet();
            for name in watched {
                end.on_redraw(name, true);
            }
            assert_eq!(end.work(found, || sends), want, "{what}");
        }
    }

    #[test]
    fn a_call_of_lua_takes_the_work_that_it_does() {
        let end = quiet();
        end.on_redraw("state", true);
        end.lua_ran();
        end.keep(Heard { events: Vec::new(), reshaped: true });
        assert!(due(&end, Found { redraws: 3, ..Found::default() }));
        end.calling();
        end.called(3, 0);
        assert!(!due(&end, Found { redraws: 3, ..Found::default() }), "the call took the work");
        end.on_redraw("state", false);
        assert!(!due(&end, Found { redraws: 4, ..Found::default() }), "no module sends the screen now");
    }

    #[test]
    fn with_no_bounds_of_the_heap_each_end_of_a_turn_calls_lua() {
        let end = TurnEnd::default();
        end.calling();
        assert!(due(&end, Found::default()));
        end.heap_bounds(10, 20);
        assert!(due(&end, Found { heap: 9, ..Found::default() }), "under the low bound");
        assert!(!due(&end, Found { heap: 15, ..Found::default() }));
    }
}
