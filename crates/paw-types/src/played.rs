//! The events of a part as it plays them, by beat, and the switches of its
//! instrument: the keyswitches and controllers that playback sends again
//! when it starts after them.

use std::ops::Range;

use crate::EventKind;

/// An event of a part at a place in the project.
#[derive(Clone, Copy, Debug)]
pub struct MidiEv {
    /// Project position in beats.
    pub beat: f64,
    pub kind: EventKind,
}

impl MidiEv {
    /// The order of events on the same beat: a note ends before a
    /// channel's controllers move, they move before a note starts, and a
    /// note's own controllers come after it has started.
    pub fn rank(&self) -> u8 {
        match self.kind {
            EventKind::NoteOff { .. } | EventKind::AllNotesOff => 0,
            EventKind::Control { .. } | EventKind::Program { .. } => 1,
            EventKind::NoteOn { .. } => 2,
            EventKind::NoteControl { .. } => 3,
        }
    }
}

/// Sort `events` by beat, and by [`MidiEv::rank`] on the same beat. The
/// sort is stable.
pub fn sort(events: &mut [MidiEv]) {
    events.sort_by(|a, b| a.beat.total_cmp(&b.beat).then(a.rank().cmp(&b.rank())));
}

/// One change of what the instrument is told to play: from `beat` on, the
/// events [`Switches::events`]`[events]` are in force.
#[derive(Clone, Debug, PartialEq)]
pub struct Switch {
    pub beat: f64,
    pub events: Range<usize>,
}

/// Where what a part's instrument is told to play changes, by beat.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Switches {
    /// Sorted by beat.
    pub list: Vec<Switch>,
    /// The events of each switch: [`Switch::events`] is a range of it.
    pub events: Vec<EventKind>,
}

impl Switches {
    /// What the last switch before `beat` sends: none before the first.
    pub fn before(&self, beat: f64) -> &[EventKind] {
        let at = self.list.partition_point(|s| s.beat < beat);
        match at.checked_sub(1).and_then(|i| self.list.get(i)) {
            Some(switch) => self.events.get(switch.events.clone()).unwrap_or_default(),
            None => &[],
        }
    }
}
