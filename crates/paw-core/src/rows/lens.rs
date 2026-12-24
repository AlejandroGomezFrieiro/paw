//! How a window of the arrange view counts time: the map of its beats,
//! and the parts that it shows later than their beats. The edits of the
//! kernel on the beats of a window read it here (`paw.time.window`).

use std::rc::Rc;

use paw_types::TempoMap;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::session::Session;
use crate::model::freeze::inner_timing;
use crate::model::nest::{MAX_DEPTH, Timing};
use crate::model::{Id, Project};
use crate::api::tempo::NestTime;

/// The blocks from the song to a subproject, outermost first
/// (`model::scope::path_of`): empty for the song.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(try_from = "Vec<Id>", into = "Vec<Id>")]
#[schemars(with = "Vec<Id>")]
pub(crate) struct BlockPath {
    ids: [Id; MAX_DEPTH],
    len: usize,
}

impl BlockPath {
    pub(crate) fn as_slice(&self) -> &[Id] {
        &self.ids[..self.len]
    }

    /// The path to the subproject that `block` plays, a block in the place
    /// at the end of this path. None deeper than subprojects can be.
    fn then(mut self, block: Id) -> Option<Self> {
        *self.ids.get_mut(self.len)? = block;
        self.len += 1;
        Some(self)
    }
}

impl TryFrom<Vec<Id>> for BlockPath {
    type Error = String;

    fn try_from(ids: Vec<Id>) -> Result<Self, String> {
        ids.iter().try_fold(Self::default(), |path, &id| path.then(id)).ok_or_else(|| format!("a path has at most {MAX_DEPTH} blocks"))
    }
}

impl From<BlockPath> for Vec<Id> {
    fn from(path: BlockPath) -> Self {
        path.as_slice().to_vec()
    }
}

/// How the window counts time, as `paw.time` does. `path` has the blocks
/// that the window was entered through: the window counts in the own map
/// of the subproject there when it has one, else in the song's map, with
/// `origin` the song's beat at beat 0 of the window. The sound of a piece
/// of an audio clip starts where the seconds of this map say. `folds` is
/// true when the window folds time away.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct WindowTime {
    pub path: BlockPath,
    pub origin: f64,
    pub folds: bool,
}

impl WindowTime {
    /// The time of a window entered through the blocks `path`.
    pub(crate) fn at(project: &Project, path: BlockPath, folds: bool) -> Self {
        let origin = inner_timing(project, path.as_slice()).ok().flatten().map_or(0.0, |timing| timing.zero());
        Self { path, origin, folds }
    }

    /// The song's beat of beat 0 of the window, when the window counts its
    /// bars in the time of the song: not in a time of its own and with no
    /// fold of time. A scroll by bars needs it.
    pub(crate) fn bars_origin(self, project: &Project) -> Option<f64> {
        (!self.folds && NestTime::of(project, self.path.as_slice()).is_none()).then_some(self.origin)
    }

    /// The clock of the window in `project`: the own time of the subproject
    /// at the end of `path` when it has one, else the song's map from
    /// `origin`.
    pub(crate) fn clock(self, project: &Project) -> WindowClock {
        WindowClock { own: NestTime::of(project, self.path.as_slice()), origin: self.origin }
    }
}

/// The map that a window counts its bars and seconds in, and where the
/// beats of the window are in the song (`paw.time` of the window).
pub(crate) struct WindowClock {
    own: Option<Rc<NestTime>>,
    origin: f64,
}

impl WindowClock {
    /// The map of the bars of the window, and the beat of that map at
    /// beat 0 of the window: the own map from 0, else `song` from the
    /// origin of the window.
    pub(crate) fn bars<'a>(&'a self, song: &'a TempoMap) -> (&'a TempoMap, f64) {
        match &self.own {
            Some(own) => (&own.map, 0.0),
            None => (song, self.origin),
        }
    }

    /// Where the beats of the window are in the song: the beat of the
    /// window of a beat of the song is `nest_beat` (`paw.time.local_beat`).
    pub(crate) fn timing(&self) -> Timing {
        match &self.own {
            Some(own) => own.timing.clone(),
            None => Timing::Shift(self.origin),
        }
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
/// subproject there. None for a part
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
        time: time.path.then(place.clip).map_or(time, |path| WindowTime::at(project, path, time.folds)),
    })
}

impl Session {
    /// The seconds of `beats` beats from the beat `at` of the window, in
    /// the time of the window (`paw.time.seconds`).
    pub(crate) fn window_seconds(&self, time: WindowTime, beats: f64, at: f64) -> f64 {
        window_seconds(&self.doc.project, time, beats, at)
    }
}

/// The seconds of `beats` beats from the beat `at` of a window of
/// `project` that counts time as `time` does.
pub(crate) fn window_seconds(project: &Project, time: WindowTime, beats: f64, at: f64) -> f64 {
    let clock = time.clock(project);
    let (map, origin) = clock.bars(project.tempo_map());
    let at = at + origin;
    map.seconds(at + beats) - map.seconds(at)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::model::nest::fixtures::{add_nest, nest_clip};
    use crate::model::{NestId, Part};

    #[test]
    fn a_part_open_in_place_shows_in_the_block_under_the_beat_and_nowhere_else() {
        let places = [
            InPlace { part: 7, row: 3, from: 96.0, to: 100.0, shift: 96.0, clip: 31 },
            InPlace { part: 7, row: 3, from: 32.0, to: 36.0, shift: 32.0, clip: 30 },
        ];
        let mut project = Project::default();
        let mut row = Part::new(3);
        row.nest = Some(NestId(10));
        row.clips = vec![nest_clip(30, 20, 32.0, json!("master")), nest_clip(31, 20, 96.0, json!("master"))].into();
        project.parts.push(Arc::new(row));
        add_nest(&mut project, 10, "Verse", Vec::new());
        add_nest(&mut project, 20, "Fill", Vec::new());
        let mut song = Part::new(1);
        song.clips = vec![nest_clip(5, 10, 4.0, json!("master"))].into();
        project.parts.push(Arc::new(song));
        let verse = WindowTime::at(&project, BlockPath::default().then(5).expect("one block"), false);
        let shown = |part, beat| lens(&project, &places, part, beat, verse).map(|lens| (lens.shift, lens.time.path.as_slice().to_vec(), lens.time.origin));
        for (beat, want) in [
            (32.0, Some((32.0, vec![5, 30], 36.0))),
            (98.0, Some((96.0, vec![5, 31], 100.0))),
            (99.999, Some((96.0, vec![5, 31], 100.0))),
            (100.0, None),
            (60.0, None),
        ] {
            assert_eq!(shown(7, beat), want, "beat {beat}: the block under it, and none at its end or between blocks");
        }
        assert_eq!(shown(8, 60.0), Some((0.0, vec![5], 4.0)), "a part that is not open in place shows at its own beats");
    }
}
