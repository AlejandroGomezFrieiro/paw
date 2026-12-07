//! The revision of each part and of the song: numbers that an edit
//! raises, so that a painter keeps what it drew of a row while they stay.

use std::collections::HashMap;

use crate::events::KernelEvent as E;
use crate::model::Id;
use crate::sync::ModelEvent;

/// The fields of a part whose change can change the row of another part:
/// a send or an output to the part shows its name.
const SEEN_BY_OTHER_ROWS: [&str; 1] = ["name"];

/// The revision of each part that the syncs of the engine saw change, and
/// the revision of the song.
#[derive(Default)]
pub(crate) struct PartRevisions {
    last: u64,
    of: HashMap<Id, u64>,
    song: u64,
}

impl PartRevisions {
    /// Raise the revision of each part that `events` add or change, or
    /// whose devices they add, change, remove or load: the route of a row
    /// names the devices of its own part. Forget the parts that they
    /// remove. Raise the revision of the song for each event that can
    /// change the row of a part that it does not name: a part that comes,
    /// goes or moves renumbers the rows after it, and a new name shows in
    /// the sends and outputs of the other parts.
    pub(crate) fn note(&mut self, events: &[ModelEvent]) {
        for ModelEvent { event, .. } in events {
            match event {
                E::PartAdded(part) => {
                    self.raise(part.id);
                    self.raise_song();
                }
                E::PartChanged(change) => {
                    self.raise(change.id);
                    if change.fields.iter().any(|field| SEEN_BY_OTHER_ROWS.contains(field)) {
                        self.raise_song();
                    }
                }
                E::PartRemoved(part) => {
                    self.of.remove(&part.id);
                    self.raise_song();
                }
                E::DeviceAdded(device) | E::DeviceChanged(device) | E::DeviceRemoved(device) => {
                    if let Some(part) = device.part {
                        self.raise(part);
                    }
                }
                E::DeviceReady(ready) => {
                    if let Some(part) = ready.part {
                        self.raise(part);
                    }
                }
                E::PartMoved(_) | E::ProjectLoaded(_) => {
                    self.raise_song();
                }
                _ => {}
            }
        }
    }

    fn raise(&mut self, part: Id) {
        self.last += 1;
        self.of.insert(part, self.last);
    }

    fn raise_song(&mut self) {
        self.last += 1;
        self.song = self.last;
    }

    /// The revision of `part`: 0 for a part that no sync saw change.
    pub(crate) fn of(&self, part: Id) -> u64 {
        self.of.get(&part).copied().unwrap_or(0)
    }

    /// The revision of the song: 0 before the first change of a row that
    /// another part can see.
    pub(crate) fn song(&self) -> u64 {
        self.song
    }
}
