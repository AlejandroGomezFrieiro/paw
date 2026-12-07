//! How a window of the arrange view counts time: the map of its beats,
//! and the parts that it shows later than their beats. The edits of the
//! kernel on the beats of a window read it here (`paw.time.window`).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::session::Session;
use crate::model::{Id, Project};
use crate::tempo_api::NestTime;

/// How the window counts time, as `paw.time` does: the own map of the
/// subproject that the block `clip` places, when it has one; else the
/// song's map. `origin` is the beat of that map at beat 0 of the window. The
/// sound of a piece of an audio clip starts where the seconds of this map
/// say. `folds` is true when the window folds time away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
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
/// clip of the return row `row` that plays the subproject there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, JsonSchema)]
pub(crate) struct InPlace {
    pub part: Id,
    pub row: Id,
    pub from: f64,
    pub to: f64,
    pub shift: f64,
    pub clip: Id,
}

/// How the window shows a part at a beat: how many beats later than its
/// own beats, the time that its beats count in, and the beats `from` to
/// `to` of the window where it shows them: the block, or all of time for
/// a part that is not open in place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Lens {
    pub shift: f64,
    pub time: WindowTime,
    pub from: f64,
    pub to: f64,
}

impl Lens {
    /// The beats of the part under the beats `span` of the window.
    pub(crate) fn on_part(&self, span: (f64, f64)) -> (f64, f64) {
        (span.0 - self.shift, span.1 - self.shift)
    }
}

/// The words for a part open in place with no block under the cursor:
/// `no block of Ballad here`.
pub(crate) fn no_block(project: &Project, part: Id) -> String {
    let nest = project.part(part).and_then(|part| part.nest).and_then(|nest| project.nest(nest));
    format!("no block of {} here", nest.map_or("its subproject", |nest| nest.name.as_str()))
}

/// The words for a part open in place that an edit of many rows passes
/// by, with no block under the cursor: `nothing on Strings: no block of
/// Ballad here`.
pub(crate) fn skipped_words(project: &Project, part: Id) -> String {
    let name = project.part(part).map_or("a part", |part| part.name.as_str());
    format!("nothing on {name}: {}", no_block(project, part))
}

/// How the window in the time `time` shows `part` at its beat `beat`. A
/// part that is not open in place shows at its own beats in `time`. A part
/// open in place shows in the block under the beat, in the time of its
/// subproject: the own time of the block when the subproject has one, else
/// the time of the window `shift` beats on. None for a part
/// open in place where no block is under the beat: the window shows no
/// beat of it there.
pub(crate) fn lens(project: &Project, places: &[InPlace], part: Id, beat: f64, time: WindowTime) -> Option<Lens> {
    let mut blocks = places.iter().filter(|place| place.part == part).peekable();
    if blocks.peek().is_none() {
        return Some(Lens { shift: 0.0, time, from: f64::NEG_INFINITY, to: f64::INFINITY });
    }
    blocks.find(|place| beat >= place.from && beat < place.to).map(|place| Lens {
        shift: place.shift,
        from: place.from,
        to: place.to,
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
        let map = match &own {
            Some(own) => &own.map,
            None => &**project.tempo_map(),
        };
        let at = at + time.origin;
        map.seconds(at + beats) - map.seconds(at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_open_in_place_shows_in_the_block_under_the_beat_and_nowhere_else() {
        let places = [
            InPlace { part: 7, row: 3, from: 96.0, to: 100.0, shift: 96.0, clip: 31 },
            InPlace { part: 7, row: 3, from: 32.0, to: 36.0, shift: 32.0, clip: 30 },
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
