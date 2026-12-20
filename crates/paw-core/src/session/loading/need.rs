//! The order in which the devices that wait start to load: the devices
//! that the song needs first load first.

use std::cmp::Ordering;

use paw_engine::device::Category;

use super::Load;
use crate::model::{Id, Project};
use crate::session::Session;

/// Why a device that waits loads before another. The first class loads
/// first.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Need {
    /// An effect: it loads fast, and each source plays through it.
    Effect,
    /// An instrument of the part under the cursor of the instance.
    AtCursor,
    /// An instrument whose part has a clip that plays at this beat, at or
    /// after the playhead.
    PlaysAt(f64),
    /// An instrument whose part plays nothing after the playhead.
    Later,
    /// An instrument of a muted part.
    Muted,
}

impl Need {
    /// The class of the need, the first loads first, and the beat of a
    /// clip that plays.
    fn key(self) -> (u8, f64) {
        match self {
            Self::Effect => (0, 0.0),
            Self::AtCursor => (1, 0.0),
            Self::PlaysAt(beat) => (2, beat),
            Self::Later => (3, 0.0),
            Self::Muted => (4, 0.0),
        }
    }

    fn order(self, other: Self) -> Ordering {
        let (class, beat) = self.key();
        let (other_class, other_beat) = other.key();
        class.cmp(&other_class).then(beat.total_cmp(&other_beat))
    }
}

impl Session {
    /// The first `slots` devices that wait, in the order in which they
    /// start.
    pub(super) fn waiting_by_need(&self, slots: usize) -> Vec<Id> {
        if slots == 0 {
            return Vec::new();
        }
        let playhead = self.position();
        let mut waiting: Vec<(Need, Id)> = self
            .loads
            .devices
            .iter()
            .filter(|(_, load)| matches!(load, Load::Queued))
            .map(|(id, _)| (self.need_of(*id, &self.doc.project, playhead), *id))
            .collect();
        waiting.sort_by(|a, b| a.0.order(b.0).then(a.1.cmp(&b.1)));
        waiting.into_iter().take(slots).map(|(_, id)| id).collect()
    }

    fn need_of(&self, id: Id, project: &Project, playhead: f64) -> Need {
        let Some(device) = project.device(id) else { return Need::Later };
        let instrument = self
            .host
            .registry
            .get(&device.kind)
            .is_some_and(|factory| factory.info().category == Category::Instrument);
        let Some(part) = project.find_device(id).and_then(|(part, _)| project.part(part)) else {
            return Need::Later;
        };
        if !instrument {
            Need::Effect
        } else if self.loads.cursor_part == Some(part.id()) {
            Need::AtCursor
        } else if part.is_muted() {
            Need::Muted
        } else {
            part.clips
                .iter()
                .filter(|clip| !clip.muted && clip.start + clip.length > playhead)
                .map(|clip| clip.start.max(playhead))
                .min_by(f64::total_cmp)
                .map_or(Need::Later, Need::PlaysAt)
        }
    }

    /// Set the part under the cursor of the instance, whose instruments
    /// load before the others.
    pub(crate) fn set_load_cursor(&mut self, part: Option<Id>) {
        self.loads.cursor_part = part;
    }
}
