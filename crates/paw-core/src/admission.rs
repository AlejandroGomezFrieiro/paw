//! The admission of a call of the kernel into Lua (ADR 0147, amended by
//! the admission table). Each entry point of `paw._kernel` has one kind
//! in the table of `api::calls`. Before an outermost call, the kernel
//! takes the kind and the state of the Lua heap, and decides here if the
//! call runs. A refused call runs no Lua.
//!
//! While the heap is over its cap, the first start after a stop runs at
//! least [`SWEEPS`] full cycles of the collector while the heap stays
//! over its cap, and more while a cycle still gives back [`GAIN`] or more
//! (up to [`MOST_SWEEPS`]). So the heap that the stop left does not hold a
//! buffer of the call of C that caused it, and the next callback has the
//! room that the cap gave the one that stopped. When the heap stays over
//! its cap, it is full: only a reserved entry runs, after one full cycle
//! of the collector. A refused input shows the message of a full heap
//! again, and other refused calls say nothing.

use std::cell::RefCell;
use std::collections::HashSet;

use crate::lua_heap::LuaHeap;
use crate::closing::Closes;
use crate::view_state::{SeatId, WindowId};

/// The full cycles of the collector that a start runs after a stop while
/// the heap stays over its cap.
const SWEEPS: usize = 3;

/// A cycle that gives back at least this many bytes makes the start run
/// one more. LuaJIT keeps the buffer of a large call of C (`string.rep`),
/// and each cycle gives back only half of it.
const GAIN: u64 = 1 << 20;

/// The most full cycles of the collector that a start runs after a stop:
/// a buffer of 1 GiB is under [`GAIN`] after 11 of them.
const MOST_SWEEPS: usize = 16;

/// What a kernel entry is, for the cap of the Lua heap.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// Input of the user: a full heap refuses it, and says so again.
    Input,
    /// The command line: it runs while the heap is full, so that `:w` and
    /// `:q` stay.
    Reserved,
    /// Work that the user did not type: a full heap refuses it with no
    /// message.
    Guarded,
    /// A request of a connection: a guarded call whose error goes to the
    /// connection, not to the message row.
    Request,
    /// Calls that run at all times, with no time limit.
    Free,
}

impl Kind {
    /// The name of the kind, as `paw.api.kernel_entries` gives it.
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Input => "input",
            Self::Reserved => "reserved",
            Self::Guarded => "guarded",
            Self::Request => "request",
            Self::Free => "free",
        }
    }
}

/// The answer of [`admit`] for one call.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) struct Verdict {
    /// The call runs.
    pub runs: bool,
    /// The heap got full at this call: the kernel describes the command
    /// row (`paw._kernel.heap_full`) before it goes on.
    pub first_full: bool,
    /// The message row shows that the heap is full, again.
    pub says_full: bool,
}

impl Verdict {
    const RUN: Self = Self { runs: true, first_full: false, says_full: false };
}

/// Decide whether an outermost call of `kind` runs, on the heap `heap`.
/// `collect` runs one full cycle of the collector.
///
/// # Errors
///
/// The first error of `collect`.
pub(crate) fn admit<E>(heap: &LuaHeap, kind: Kind, mut collect: impl FnMut() -> Result<(), E>) -> Result<Verdict, E> {
    if kind == Kind::Free || !heap.over_or_release() {
        return Ok(Verdict::RUN);
    }
    let mut cycle = || {
        heap.count_cycle();
        collect()
    };
    if heap.sweep_due() {
        for run in 1..=MOST_SWEEPS {
            let before = heap.in_use();
            cycle()?;
            let gain = before.saturating_sub(heap.in_use());
            let wanted = if heap.over_or_release() { run < SWEEPS } else { false };
            if gain < GAIN && !wanted {
                break;
            }
        }
        if !heap.over_or_release() {
            return Ok(Verdict::RUN);
        }
    }
    let (_, first_full) = heap.set_full();
    if kind != Kind::Reserved {
        return Ok(Verdict { runs: false, first_full, says_full: first_full || kind == Kind::Input });
    }
    cycle()?;
    Ok(Verdict { runs: true, first_full, says_full: first_full })
}

/// The seats whose keys go to a prompt of the command line. Lua tells the
/// kernel at the end of each turn and of each reserved call
/// (`paw.api.keys_to_cmdline`). While the Lua heap is over its cap, the
/// kernel gives their keys and pastes to the reserved entries.
#[derive(Default)]
pub(crate) struct CmdlineSeats(RefCell<HashSet<SeatId>>);

impl CmdlineSeats {
    /// Whether the keys of `seat` go to a prompt of the command line.
    pub(crate) fn has(&self, seat: SeatId) -> bool {
        self.0.borrow().contains(&seat)
    }

    /// The seats whose keys go to a prompt of the command line, in order.
    pub(crate) fn list(&self) -> Vec<SeatId> {
        let mut seats: Vec<SeatId> = self.0.borrow().iter().copied().collect();
        seats.sort_unstable();
        seats
    }

    /// Set whether the keys of `seat` go to a prompt of the command line.
    pub(crate) fn set(&self, seat: SeatId, on: bool) {
        let mut seats = self.0.borrow_mut();
        if on {
            seats.insert(seat);
        } else {
            seats.remove(&seat);
        }
    }
}

impl Closes for CmdlineSeats {
    fn window_closed(&self, _: SeatId, _: WindowId) {}

    fn seat_closed(&self, seat: SeatId) {
        self.set(seat, false);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use mlua::Lua;

    use super::*;

    /// A cap of 16 MiB: its reserve is 4 MiB.
    const CAP: u64 = 16 << 20;

    /// A state with the allocator of paw, a cap of [`CAP`], and its
    /// collector stopped.
    fn capped_lua() -> (Lua, Arc<LuaHeap>) {
        let lua = Lua::new();
        let heap = crate::lua_heap::install(&lua).expect("the allocator goes on");
        lua.gc_stop();
        heap.set_cap(Some(CAP));
        (lua, heap)
    }

    /// The verdict for `kind` now, and the full cycles that it ran.
    fn verdict(lua: &Lua, heap: &LuaHeap, kind: Kind) -> (Verdict, u64) {
        let before = heap.cycles();
        let verdict = admit(heap, kind, || lua.gc_collect()).expect("the collector runs");
        (verdict, heap.cycles() - before)
    }

    const fn says(runs: bool, first_full: bool, says_full: bool) -> Verdict {
        Verdict { runs, first_full, says_full }
    }

    #[test]
    fn a_start_after_a_stop_frees_the_buffer_of_the_call_of_c_that_caused_it() {
        let (lua, heap) = capped_lua();
        let live = heap.in_use();
        lua.load(format!("return #string.rep('x', {})", 17 << 20)).exec().expect("the call runs");
        assert!(heap.in_use() > CAP, "the buffer took the heap over the cap");
        assert_eq!(heap.stop(), Some(CAP), "the stop of the callback");
        let (verdict, _) = verdict(&lua, &heap, Kind::Guarded);
        assert_eq!(verdict, Verdict::RUN, "the heap is under the cap again");
        assert!(heap.in_use() < live + GAIN, "the next callback has the room of the one that stopped: {}", heap.in_use());
    }

    #[test]
    fn each_kind_runs_under_the_cap_only_the_reserve_runs_while_full_and_each_runs_again_under_it() {
        let (lua, heap) = capped_lua();
        let kinds = [Kind::Input, Kind::Reserved, Kind::Guarded, Kind::Request, Kind::Free];
        let under = |state: &str| {
            for kind in kinds {
                assert_eq!(verdict(&lua, &heap, kind), (Verdict::RUN, 0), "{kind:?} {state}");
            }
        };
        under("under the cap");
        lua.load(format!("keep = string.rep('x', {})", 17 << 20)).exec().expect("the data is kept");
        let rows = [
            (Kind::Guarded, says(false, true, true), 6, "the first start sweeps while a cycle gives back 1 MiB, finds the heap full and says so"),
            (Kind::Guarded, says(false, false, false), 0, "work that the user did not type is refused with no message"),
            (Kind::Request, says(false, false, false), 0, "a request is refused with no message"),
            (Kind::Input, says(false, false, true), 0, "input is refused, and the message shows again"),
            (Kind::Reserved, says(true, false, false), 1, "the command line runs, after one full cycle"),
            (Kind::Free, Verdict::RUN, 0, "a free call runs and sweeps nothing"),
        ];
        for (kind, want, cycles, what) in rows {
            assert_eq!(verdict(&lua, &heap, kind), (want, cycles), "full, {kind:?}: {what}");
        }
        lua.load("keep = nil").exec().expect("the data goes");
        lua.gc_collect().expect("the collector runs");
        under("back under the cap");
        assert!(!heap.is_full(), "the heap is not full under its cap");
    }
}
