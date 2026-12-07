//! How a window of the arrange view counts time: the map of its beats,
//! and the parts that it shows later than their beats. The edits of the
//! kernel on the beats of a window read it here (`paw.time.window`).

use schemars::JsonSchema;
use serde::Deserialize;

use super::Session;
use crate::model::Id;
use crate::tempo_api::NestTime;

/// How the window counts time, as `paw.time` does: the own map of the
/// subproject that the block `clip` places, when it has one; else the
/// song's map from `origin`, the song's beat of beat 0 of the window. The
/// sound of a piece of an audio clip starts where the seconds of this map
/// say. `folds` is true when the window folds time away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct WindowTime {
    pub clip: Option<Id>,
    pub origin: f64,
    pub folds: bool,
}

impl WindowTime {
    /// The song's beat of beat 0 of the window, when the window counts its
    /// bars in the time of the song: not in a time of its own and with no
    /// fold of time. A scroll by bars needs it.
    pub(crate) fn bars_origin(self) -> Option<f64> {
        (self.clip.is_none() && !self.folds).then_some(self.origin)
    }
}

/// A block of a return row that is open in place (`za`): the window shows
/// the clips of the part `part` of its subproject `shift` beats later,
/// from beat `from` to beat `to` of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct InPlace {
    pub part: Id,
    pub from: f64,
    pub to: f64,
    pub shift: f64,
}

/// How many beats later than its beats the window shows `part` at the beat
/// `beat` of the window: the shift of the block there, or of the first
/// block of the part; 0 for a part that is not open in place
/// (`paw.cursor.shift`).
pub(crate) fn shift_of(places: &[InPlace], part: Id, beat: f64) -> f64 {
    let mut blocks = places.iter().filter(|place| place.part == part);
    let first = blocks.clone().min_by(|a, b| a.from.total_cmp(&b.from));
    blocks.find(|place| beat >= place.from && beat < place.to).or(first).map_or(0.0, |place| place.shift)
}

impl Session {
    /// The seconds of `beats` beats from the beat `at` of the window, in
    /// the time of the window (`paw.time.seconds`).
    pub(crate) fn window_seconds(&self, time: WindowTime, beats: f64, at: f64) -> f64 {
        let project = &self.doc.project;
        let own = time.clip.and_then(|clip| NestTime::of(project, clip));
        let (map, at) = match &own {
            Some(own) => (&own.map, at),
            None => (&**project.tempo_map(), at + time.origin),
        };
        map.seconds(at + beats) - map.seconds(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_open_in_place_shows_its_clips_by_the_block_under_the_beat() {
        let places = [InPlace { part: 7, from: 96.0, to: 112.0, shift: 96.0 }, InPlace { part: 7, from: 32.0, to: 48.0, shift: 32.0 }];
        for (beat, want) in [(40.0, 32.0), (100.0, 96.0), (60.0, 32.0)] {
            assert!((shift_of(&places, 7, beat) - want).abs() < 1e-12, "beat {beat}: the shift of its block, else of the first");
        }
        assert!(shift_of(&places, 8, 40.0).abs() < 1e-12, "a part that is not open in place has no shift");
    }
}
