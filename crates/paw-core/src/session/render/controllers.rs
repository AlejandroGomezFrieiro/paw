//! The MIDI controllers that a part plays, and which of them turn its
//! instrument down (ADR 0273). No controller does so in each instrument:
//! the modulation wheel is the volume of one and the vibrato of another.

use std::collections::HashMap;

use paw_engine::ClipSet;
use paw_types::{Ctl, EventKind};

/// The controllers that MIDI defines as a level: the channel volume and the
/// expression.
const LEVELS: [u8; 2] = [7, 11];
/// The controllers that are a level in some instruments: the modulation
/// wheel and the breath.
const DOUBTFUL: [u8; 2] = [1, 2];
/// A level at which a controller lets no sound through, in dB.
const REST_DB: f64 = -70.0;

/// How far a controller at `value` puts the sound under a full one, in dB.
fn value_db(value: f64) -> f64 {
    40.0 * value.log10()
}

/// The values of a controller on a channel, each with its beat, in order.
type Points = Vec<(f64, f64)>;

/// The values of the controllers that a part plays, by number and channel.
pub(super) struct Controllers(HashMap<(u8, u8), Points>);

impl Controllers {
    pub(super) fn of(clips: &ClipSet) -> Self {
        let mut values: HashMap<(u8, u8), Points> = HashMap::new();
        for ev in clips.midi.iter().copied().chain(clips.all_pieces().iter().flat_map(|piece| piece.events())) {
            if let EventKind::Control { ctl: Ctl::Cc(number), value, ch } = ev.kind {
                values.entry((number, ch)).or_default().push((ev.beat, value));
            }
        }
        for points in values.values_mut() {
            points.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        Self(values)
    }

    /// Whether the part plays a controller that only its instrument knows
    /// as a level or not.
    pub(super) fn are_doubtful(&self) -> bool {
        self.0.keys().any(|(number, _)| !LEVELS.contains(number))
    }

    /// The value of controller `number` at beat `from`, and its largest one
    /// from there up to beat `to`. None before its first value.
    fn values(&self, number: u8, channel: u8, from: f64, to: f64) -> Option<(f64, f64)> {
        let points = self.0.get(&(number, channel))?;
        let next = points.partition_point(|point| point.0 <= from);
        let first = points[next.checked_sub(1)?].1;
        let most = points[next..].iter().take_while(|point| point.0 < to).fold(first, |most, point| most.max(point.1));
        Some((first, most))
    }
}

/// A note, or a part of it, on its channel, in beats.
#[derive(Clone, Copy)]
pub(super) struct Reach {
    pub(super) channel: u8,
    pub(super) from: f64,
    pub(super) to: f64,
}

/// What the controllers of a part do to the level of its instrument, from
/// what the instrument tells and from the notes that sounded.
pub(super) struct Volumes<'a> {
    controllers: &'a Controllers,
    /// The controllers that turn the sound down.
    levels: Vec<u8>,
    /// The controllers that can do so, each with the least value at which a
    /// note sounded: infinite when no such note has a value.
    doubtful: Vec<(u8, f64)>,
}

impl<'a> Volumes<'a> {
    /// `told` has the controllers that the instrument tells as a level, and
    /// `heard` the time of each note up to its sound.
    pub(super) fn of(controllers: &'a Controllers, told: &[u8], heard: &[Reach]) -> Self {
        let least = |number: u8| {
            let most = heard.iter().filter_map(|at| controllers.values(number, at.channel, at.from, at.to)).map(|values| values.1);
            most.fold(f64::INFINITY, f64::min)
        };
        let is_level = |number: &u8| value_db(least(*number)) > REST_DB;
        let untold = LEVELS.into_iter().filter(|number| !told.contains(number));
        Self {
            controllers,
            levels: told.iter().copied().chain(untold).filter(is_level).collect(),
            doubtful: DOUBTFUL.into_iter().filter(|number| !told.contains(number)).map(|number| (number, least(number))).collect(),
        }
    }

    /// How far the levels put a note under a full one, in dB: at its start,
    /// and at the most in `reach`. A controller with no value yet is full.
    pub(super) fn db(&self, reach: Reach) -> (f64, f64) {
        let values = self.levels.iter().filter_map(|&number| self.controllers.values(number, reach.channel, reach.from, reach.to));
        values.fold((0.0, 0.0), |db, (first, most)| (db.0 + value_db(first), db.1 + value_db(most)))
    }

    /// How far the doubtful controllers can put a note under a full one at
    /// the most, in dB: only a value under each one at which a note sounded
    /// can do it, and none can when no such note has a value.
    pub(super) fn doubt_db(&self, reach: Reach) -> f64 {
        let most = |&(number, least): &(u8, f64)| self.controllers.values(number, reach.channel, reach.from, reach.to).filter(|values| values.1 < least);
        self.doubtful.iter().filter(|(_, least)| least.is_finite()).filter_map(most).map(|values| value_db(values.1)).sum()
    }

    /// How far a doubtful controller that rises in `reach` puts a note under
    /// a full one at the most, in dB. None when none rises.
    pub(super) fn rise_db(&self, reach: Reach) -> Option<f64> {
        let values = self.doubtful.iter().filter_map(|&(number, _)| self.controllers.values(number, reach.channel, reach.from, reach.to));
        values.filter(|(first, most)| most > first).map(|(_, most)| value_db(most)).reduce(f64::min)
    }
}
