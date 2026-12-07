//! How a window of the arrange view counts time: the map of its beats,
//! and the parts that it shows later than their beats. The edits of the
//! kernel on the beats of a window read it here (`paw.time.window`).

use schemars::JsonSchema;
use serde::Deserialize;

use super::Session;
use crate::model::{Id, Project};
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
/// from beat `from` to beat `to` of the window. `clip` is the block, the
/// clip of the return row that plays the subproject there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct InPlace {
    pub part: Id,
    pub from: f64,
    pub to: f64,
    pub shift: f64,
    pub clip: Id,
}

/// How the window shows a part at a beat: how many beats later than its
/// own beats, and the time that its beats count in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lens {
    pub shift: f64,
    pub time: WindowTime,
}

/// How the window in the time `time` shows `part` at its beat `beat`. A
/// part that is not open in place shows at its own beats in `time`. A part
/// open in place shows in the block under the beat, in the time of its
/// subproject: the own time of the block when the subproject has one, else
/// the time of the window from the start of the block. None for a part
/// open in place where no block is under the beat: the window shows no
/// beat of it there.
pub(crate) fn lens(project: &Project, places: &[InPlace], part: Id, beat: f64, time: WindowTime) -> Option<Lens> {
    let mut blocks = places.iter().filter(|place| place.part == part).peekable();
    if blocks.peek().is_none() {
        return Some(Lens { shift: 0.0, time });
    }
    blocks.find(|place| beat >= place.from && beat < place.to).map(|place| Lens {
        shift: place.shift,
        time: match NestTime::of(project, place.clip) {
            Some(_) => WindowTime { clip: Some(place.clip), origin: 0.0, ..time },
            None => WindowTime { origin: time.origin + place.shift, ..time },
        },
    })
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
    fn a_part_open_in_place_shows_in_the_block_under_the_beat_and_nowhere_else() {
        let places = [
            InPlace { part: 7, from: 96.0, to: 100.0, shift: 96.0, clip: 31 },
            InPlace { part: 7, from: 32.0, to: 36.0, shift: 32.0, clip: 30 },
        ];
        let project = Project::default();
        let song = WindowTime { origin: 4.0, ..WindowTime::default() };
        let shown = |part, beat| lens(&project, &places, part, beat, song).map(|lens| (lens.shift, lens.time.clip, lens.time.origin));
        for (beat, want) in [
            (32.0, Some((32.0, None, 36.0))),
            (98.0, Some((96.0, None, 100.0))),
            (99.999, Some((96.0, None, 100.0))),
            (100.0, None),
            (60.0, None),
        ] {
            assert_eq!(shown(7, beat), want, "beat {beat}: the block under it, and none at its end or between blocks");
        }
        assert_eq!(shown(8, 60.0), Some((0.0, None, 4.0)), "a part that is not open in place shows at its own beats");
    }
}
