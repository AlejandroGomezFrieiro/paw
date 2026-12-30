//! Where a part of a subproject played when its freeze was rendered.
//!
//! The file of a part freeze starts with the song, also for a part inside
//! a subproject: it holds the part at each place where a block plays it,
//! with the tempo and the meter that its devices had there, and what rings
//! on after each block. So the file is right only while the part plays at
//! those places. The provenance of the freeze keeps them, and the file
//! plays only while they are the places of now ([`Now`]). Else the part
//! plays live.

use blake3::Hasher;
use serde::{Deserialize, Serialize};

use super::key::short;
use super::{Id, NestPlay, Part, Project, freeze_of, replaced_blocks};
use crate::model::nest::{Blocks, Place, passes};
use crate::model::{ClipContent, Clip};

/// The name of the places in the params of the provenance of a freeze.
pub const PARAM: &str = "places";

/// The parts of a second and of a beat that places are kept in. A tempo
/// edit and the edit back give a block its length within a millionth of a
/// beat, and a sample is longer than one step.
const STEPS: f64 = 100_000.0;

/// `x` seconds or beats in steps.
#[expect(clippy::cast_possible_truncation, reason = "the seconds and beats of a song are far under the limit")]
pub(super) fn steps(x: f64) -> i64 {
    (x * STEPS).round() as i64
}

/// The parts of a beat and of a beat per minute that the stamp of the
/// tempo in a place is made of: a tempo edit and the edit back give the
/// same stamp.
const TEMPO_STEPS: f64 = 1000.0;

/// One stretch of the song in which blocks play a part, in steps.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Stretch {
    /// The seconds of the song.
    seconds: [i64; 2],
    /// The beats of the part that play there.
    beats: [i64; 2],
    /// A stamp of the tempo inside it: between the same edges, another
    /// tempo gives each beat another moment.
    #[serde(default)]
    tempo: String,
}

/// The stretches of the song in which blocks play a part of a subproject,
/// in the order of the song.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Places(Vec<Stretch>);

impl Places {
    /// The places of `places`, as `project` plays them.
    pub fn of(project: &Project, places: &[Place]) -> Self {
        let map = project.tempo_map();
        let mut stretches: Vec<Stretch> = places
            .iter()
            .map(|place| Stretch {
                seconds: [place.from, place.to].map(|beat| steps(map.seconds(beat))),
                beats: [place.from, place.to].map(|beat| steps(place.beat(beat))),
                tempo: tempo_of(place),
            })
            .collect();
        stretches.sort_unstable();
        Self(stretches)
    }

    /// Whether these are the places `other`, but for one step of rounding.
    fn are(&self, other: &Self) -> bool {
        let near = |a: [i64; 2], b: [i64; 2]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
        let same = |a: &Stretch, b: &Stretch| near(a.seconds, b.seconds) && near(a.beats, b.beats) && a.tempo == b.tempo;
        self.0.len() == other.0.len() && self.0.iter().zip(&other.0).all(|(a, b)| same(a, b))
    }
}

/// The stamp of the tempo inside `place`.
fn tempo_of(place: &Place) -> String {
    let mut hasher = Hasher::new();
    for point in place.tempos() {
        for value in [point.beat, point.bpm] {
            hasher.update(&((value * TEMPO_STEPS).round() / TEMPO_STEPS).to_le_bytes());
        }
        hasher.update(&[u8::from(point.ramp)]);
    }
    short(&hasher)
}

/// The places where live blocks play the part `id` of a subproject: a
/// frozen block plays its own file, which has the part in it.
pub fn live(blocks: &Blocks<'_>, id: Id) -> Vec<Place> {
    let frozen = |block: &Id| {
        let row = blocks.project.find_clip(*block).and_then(|(row, _)| blocks.project.part(row));
        row.is_some_and(|row| replaced_blocks(row).any(|id| id == *block))
    };
    Place::sounding_by(blocks, id).into_iter().filter(|place| place.from < place.to && !place.path.iter().any(frozen)).collect()
}

/// The row of a block of `places` that plays one part alone (a stem), if
/// there is one.
pub(super) fn stem_row(project: &Project, places: &[Place]) -> Option<Id> {
    let stem = |block: &&Id| project.clip(**block).is_some_and(|clip| matches!(clip.content, ClipContent::Nest { play: NestPlay::Part(_), .. }));
    let block = places.iter().filter_map(|place| place.path.last()).find(stem)?;
    Some(project.find_clip(*block)?.0)
}

/// The row through whose devices a block plays the clips of `part`, which
/// has no sound of its own then ([`passes`]).
pub(super) fn passed_to(project: &Project, part: &Part, places: &[Place]) -> Option<Id> {
    if passes(part) { stem_row(project, places) } else { None }
}

/// Where a part plays now, to compare with the files of its freezes.
pub(super) enum Now {
    /// In the song itself.
    Song,
    /// At these places, or at none: no live block plays its subproject.
    Blocks(Places),
    /// Through the devices of a row: no file has its sound.
    Row,
}

impl Now {
    pub(super) fn of(blocks: &Blocks<'_>, part: &Part) -> Self {
        if part.nest.is_none() {
            return Self::Song;
        }
        let live = live(blocks, part.id());
        if passed_to(blocks.project, part, &live).is_some() {
            return Self::Row;
        }
        Self::Blocks(Places::of(blocks.project, &live))
    }

    pub(super) fn is_nowhere(&self) -> bool {
        matches!(self, Self::Blocks(places) if places.0.is_empty())
    }

    /// Whether the file of the freeze `clip` has the part at these places.
    /// The file of a part of the song has none.
    pub(super) fn are_those_of(&self, clip: &Clip) -> bool {
        let kept = freeze_of(clip).and_then(|made| made.params.get(PARAM));
        match (self, kept) {
            (Self::Song, None) => true,
            (Self::Blocks(now), Some(kept)) => Places::deserialize(kept).is_ok_and(|kept| kept.are(now)),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::Arc;

    use paw_types::{TempoMap, TempoPoint};
    use serde_json::json;

    use super::*;
    use crate::model::freeze::{Played, Replaces, States, freeze_on, played, rests};
    use crate::model::nest::fixtures::{add_nest, nest_clip, song};

    /// The part of Verse, which the song plays from beat 0 and from beat 64.
    const KEYS: Id = 12;

    fn verse() -> Project {
        let mut project = song(10);
        Arc::make_mut(&mut project.parts[0]).clips.push(nest_clip(3, 10, 64.0, json!("master")));
        add_nest(&mut project, 10, "Verse", Vec::new());
        project
    }

    /// `project` with its part `id` frozen to a file of `places`.
    fn frozen(mut project: Project, id: Id, places: Option<&Places>) -> Project {
        let part = project.part_mut(id).expect("the part");
        freeze_on(part, 90, "/m/keys.wav".as_ref(), Replaces::Part, (0.0, 32.0));
        let clip = Arc::make_mut(part.clips.iter_mut().find(|clip| clip.id == 90).expect("the clip of the freeze"));
        let takes = Arc::make_mut(clip.takes.as_mut().expect("its takes"));
        if let Some(places) = places {
            let made = takes.list[0].rendered.as_mut().expect("its provenance");
            made.params.insert(PARAM.into(), serde_json::to_value(places).expect("the places"));
        }
        project
    }

    #[test]
    fn a_frozen_file_plays_only_at_the_places_that_it_was_made_for() {
        let at = |project: &Project| Places::of(project, &live(&Blocks::of(project), KEYS));
        let made = at(&verse());
        let edited = |change: fn(&mut Clip)| {
            let mut project = verse();
            let row = Arc::make_mut(&mut project.parts[0]);
            change(Arc::make_mut(row.clips.get_mut(1).expect("the second block")));
            frozen(project, KEYS, Some(&made))
        };
        let at_tempos = |points: &[(f64, f64)]| {
            let mut project = verse();
            let points: Vec<TempoPoint> = [(0.0, 120.0)].iter().chain(points).map(|&(beat, bpm)| TempoPoint { beat, bpm, ramp: false }).collect();
            project.set_tempo_map(TempoMap::new(&points, &[]));
            frozen(project, KEYS, Some(&made))
        };
        let rows: [(&str, Project, Id, bool); 11] = [
            ("another tempo inside a block, with the same edges", at_tempos(&[(64.0, 90.0), (80.0, 180.0), (96.0, 120.0)]), KEYS, false),
            ("another tempo from the end of the last block on", at_tempos(&[(96.0, 90.0)]), KEYS, true),
            ("the places of the file", edited(|_| {}), KEYS, true),
            ("a length that a tempo edit and the edit back round", edited(|clip| clip.length += 1e-6), KEYS, true),
            ("another start", edited(|clip| clip.start += 0.25), KEYS, false),
            ("another length", edited(|clip| clip.length -= 0.25), KEYS, false),
            (
                "another offset",
                edited(|clip| {
                    if let ClipContent::Nest { offset, .. } = &mut clip.content {
                        *offset = 1.0;
                    }
                }),
                KEYS,
                false,
            ),
            ("a muted block", edited(|clip| clip.muted = true), KEYS, false),
            ("a file with no places in a subproject", frozen(verse(), KEYS, None), KEYS, false),
            ("a file with places on a part of the song", frozen(verse(), 1, Some(&made)), 1, false),
            ("a file of a part of the song", frozen(verse(), 1, None), 1, true),
        ];
        for (what, project, id, plays) in rows {
            let part = project.part(id).expect("the part");
            let want = plays.then(|| Played::Frozen(PathBuf::from("/m/keys.wav")));
            assert_eq!((played(&project, &HashMap::new()).remove(&id), rests(&project, part)), (want, !plays), "{what}");
        }
    }

    #[test]
    fn a_part_that_a_frozen_group_holds_does_not_play_live_when_its_own_freeze_rests() {
        let mut project = verse();
        project.parts.push(Arc::new(Part::new(4)));
        let made = Places::of(&project, &live(&Blocks::of(&project), KEYS));
        let mut project = frozen(project, 4, Some(&made));
        assert_eq!(States::of(&project).resting, [4], "with no group");
        project.set_output(4, Some(1));
        let states = States::of(&frozen(project, 1, None));
        assert_eq!((states.parts.get(&4), states.resting), (Some(&"held"), Vec::new()), "in the frozen group");
    }
}
