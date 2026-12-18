//! The parameter edits that a plugin tells the host through
//! `IComponentHandler`. A plugin can make these calls from any thread: a
//! bridge such as yabridge makes them from a thread of its own, and a
//! plugin can make them from `process`. So a call only pushes what it
//! tells into a bounded lock-free queue, in the order of the plugin, and
//! the main thread takes it from the queue.

use crossbeam_queue::ArrayQueue;
use vst3::Steinberg::Vst::ParamID;

/// The edits that a queue holds at most. A plugin that tells more between
/// two looks of the main thread loses the rest.
const CAPACITY: usize = 1024;

/// What a plugin tells of a parameter, by its id.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Told {
    /// `beginEdit`: a person starts to move the parameter.
    Begin(ParamID),
    /// `performEdit`: the parameter has a new value.
    Value(ParamID, f64),
    /// `endEdit`: the move ends.
    End(ParamID),
}

/// What a plugin told and the main thread did not take yet. A push is
/// lock-free and does not allocate, so any thread can make it.
pub(super) struct Edits(ArrayQueue<Told>);

impl Default for Edits {
    fn default() -> Self {
        Self(ArrayQueue::new(CAPACITY))
    }
}

impl Edits {
    /// Record what the plugin told. Any thread. Gives false when the queue
    /// is full, and drops it.
    pub(super) fn push(&self, told: Told) -> bool {
        self.0.push(told).is_ok()
    }

    /// Whether the plugin told something that the main thread did not take.
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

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

/// The main thread's side of the edits: the parameters inside a gesture
/// now, and the edits taken and not passed on yet.
#[derive(Default)]
pub(super) struct Taken {
    /// The ids of the parameters between `beginEdit` and `endEdit`.
    held: Vec<ParamID>,
    /// The edits in the order of the plugin.
    pub(super) edits: Vec<Edit>,
}

impl Taken {
    /// Whether a person holds a parameter of the plugin now.
    pub(super) fn held(&self) -> bool {
        !self.held.is_empty()
    }

    /// Take what waits in `from`, in order. `ids` gives the index of each
    /// parameter: an edit of another parameter is dropped. Main thread.
    pub(super) fn take(&mut self, from: &Edits, ids: &[ParamID]) {
        while let Some(told) = from.0.pop() {
            match told {
                Told::Begin(id) => {
                    if !self.held.contains(&id) {
                        self.held.push(id);
                    }
                }
                Told::End(id) => self.held.retain(|held| *held != id),
                Told::Value(id, value) => {
                    if let Some(index) = ids.iter().position(|known| *known == id) {
                        let gesture = self.held.contains(&id);
                        self.edits.push(Edit { index, value, gesture });
                    }
                }
            }
        }
    }

    /// Forget the parameters inside a gesture: a full queue lost an edit,
    /// and the end of a gesture can be lost with it. A later edit of the
    /// parameter then is no gesture, until the plugin begins one again.
    pub(super) fn let_go(&mut self) {
        self.held.clear();
    }

    /// Take what waits in `from` as the echo of a state that the host
    /// gave: the new edits outside a gesture are dropped, and the edits
    /// taken before stay. Main thread.
    pub(super) fn take_echo(&mut self, from: &Edits, ids: &[ParamID]) {
        let before = self.edits.len();
        self.take(from, ids);
        let mut at = 0;
        self.edits.retain(|edit| {
            at += 1;
            at <= before || edit.gesture
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(index: usize, value: f64, gesture: bool) -> Edit {
        Edit { index, value, gesture }
    }

    #[test]
    fn edits_from_another_thread_come_out_in_order_with_their_gestures() {
        let edits = Edits::default();
        std::thread::scope(|scope| {
            scope.spawn(|| {
                for told in [
                    Told::Value(10, 0.1),
                    Told::Begin(20),
                    Told::Value(20, 0.2),
                    Told::Value(99, 0.9),
                    Told::Value(20, 0.3),
                    Told::End(20),
                    Told::Value(20, 0.4),
                ] {
                    assert!(edits.push(told));
                }
            });
        });
        let mut taken = Taken::default();
        taken.take(&edits, &[30, 10, 20]);
        assert_eq!(
            taken.edits,
            [edit(1, 0.1, false), edit(2, 0.2, true), edit(2, 0.3, true), edit(2, 0.4, false)],
            "the unknown parameter 99 is dropped"
        );
        assert!(edits.is_empty(), "a take empties the queue");
    }

    #[test]
    fn the_echo_of_a_state_drops_only_the_new_edits_outside_a_gesture() {
        let (edits, ids) = (Edits::default(), [1, 2]);
        let mut taken = Taken::default();
        edits.push(Told::Value(1, 0.1));
        taken.take(&edits, &ids);
        for told in [Told::Value(1, 0.5), Told::Begin(2), Told::Value(2, 0.7)] {
            edits.push(told);
        }
        taken.take_echo(&edits, &ids);
        assert_eq!(taken.edits, [edit(0, 0.1, false), edit(1, 0.7, true)]);
    }
}
