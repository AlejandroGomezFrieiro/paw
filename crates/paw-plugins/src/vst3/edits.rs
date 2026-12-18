//! The parameter edits that a plugin tells the host through
//! `IComponentHandler`. A plugin can make these calls from any thread: a
//! bridge such as yabridge makes them from a thread of its own, and a
//! plugin can make them from `process`. So each parameter has a slot of
//! atomics, a call only writes its slot, and the main thread takes the
//! edits from the slots.

use std::sync::atomic::Ordering::{Acquire, Relaxed, Release, SeqCst};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64};

use vst3::Steinberg::Vst::ParamID;

/// An edit of a parameter, as the main thread takes it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Edit {
    /// The index of the parameter in the plugin's list.
    pub(super) index: usize,
    pub(super) value: f64,
    /// The edit came inside `beginEdit` and `endEdit`: a person's move,
    /// not the plugin telling of a value it took on itself.
    pub(super) gesture: bool,
}

/// The bits of `Slot::state`.
const PENDING: u8 = 1;
const GESTURE: u8 = 2;

/// The edits of one parameter that the main thread has not taken.
#[derive(Default)]
struct Slot {
    /// The bits of the last value.
    value: AtomicU64,
    /// `PENDING` while an edit waits, with `GESTURE` when an edit since the
    /// last take came inside a gesture.
    state: AtomicU8,
    /// The parameter is between `beginEdit` and `endEdit` now.
    held: AtomicBool,
}

/// The slots of a plugin's parameters. A call records an edit with atomic
/// operations only, with no lock, no allocation and no wait, so any thread
/// can make it. A slot keeps the last value of its parameter until the
/// main thread takes it.
pub(super) struct Edits {
    /// Each parameter id with its index, sorted by id.
    by_id: Box<[(ParamID, usize)]>,
    /// The slot of each parameter, by index.
    slots: Box<[Slot]>,
}

impl Edits {
    /// The slots of the parameters `ids`, in the plugin's order.
    pub(super) fn new(ids: &[ParamID]) -> Self {
        let mut by_id: Box<[(ParamID, usize)]> =
            ids.iter().enumerate().map(|(index, &id)| (id, index)).collect();
        by_id.sort_unstable();
        Self {
            by_id,
            slots: ids.iter().map(|_| Slot::default()).collect(),
        }
    }

    fn slot(&self, id: ParamID) -> Option<&Slot> {
        let at = self.by_id.binary_search_by_key(&id, |(id, _)| *id).ok()?;
        self.slots.get(self.by_id[at].1)
    }

    /// `beginEdit`: a person starts to move the parameter. Any thread.
    pub(super) fn begin(&self, id: ParamID) {
        if let Some(slot) = self.slot(id) {
            slot.held.store(true, Release);
        }
    }

    /// `endEdit`: the move ends. Any thread.
    pub(super) fn end(&self, id: ParamID) {
        if let Some(slot) = self.slot(id) {
            slot.held.store(false, Release);
        }
    }

    /// `performEdit`: the parameter has a new value. Any thread. Gives
    /// whether the parameter is known.
    pub(super) fn perform(&self, id: ParamID, value: f64) -> bool {
        let Some(slot) = self.slot(id) else {
            return false;
        };
        let gesture = if slot.held.load(Acquire) { GESTURE } else { 0 };
        slot.value.store(value.to_bits(), Relaxed);
        slot.state.fetch_or(PENDING | gesture, SeqCst);
        true
    }

    /// Move each edit that waits into `out`, in the order of the
    /// parameters. Main thread. An edit that comes while the take reads its
    /// slot can come out in this take and again in the next, with the same
    /// value.
    pub(super) fn take_into(&self, out: &mut Vec<Edit>) {
        for (index, slot) in self.slots.iter().enumerate() {
            let state = slot.state.swap(0, SeqCst);
            if state & PENDING != 0 {
                out.push(Edit {
                    index,
                    value: f64::from_bits(slot.value.load(Relaxed)),
                    gesture: state & GESTURE != 0,
                });
            }
        }
    }

    /// Forget each edit that waits and came outside a gesture: what the
    /// plugin tells of a state that the host gave it is the echo of the
    /// state. Main thread.
    pub(super) fn drop_echoes(&self) {
        for slot in &self.slots {
            let _ = slot.state.compare_exchange(PENDING, 0, Relaxed, Relaxed);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn taken(edits: &Edits) -> Vec<Edit> {
        let mut out = Vec::new();
        edits.take_into(&mut out);
        out
    }

    fn edit(index: usize, value: f64, gesture: bool) -> Edit {
        Edit { index, value, gesture }
    }

    #[test]
    fn edits_from_another_thread_come_out_by_parameter_with_their_last_value_and_gesture() {
        let edits = Edits::new(&[30, 10, 20]);
        std::thread::scope(|scope| {
            scope.spawn(|| {
                edits.perform(10, 0.1);
                edits.begin(20);
                edits.perform(20, 0.2);
                edits.perform(20, 0.3);
                edits.end(20);
                edits.perform(99, 0.9);
            });
        });
        assert_eq!(taken(&edits), [edit(1, 0.1, false), edit(2, 0.3, true)]);
        assert_eq!(taken(&edits), [], "a take empties the slots");
    }

    #[test]
    fn the_echo_of_a_state_is_dropped_and_a_move_in_a_gesture_is_kept() {
        let edits = Edits::new(&[1, 2]);
        edits.perform(1, 0.5);
        edits.begin(2);
        edits.perform(2, 0.7);
        edits.drop_echoes();
        assert_eq!(taken(&edits), [edit(1, 0.7, true)]);
    }
}
