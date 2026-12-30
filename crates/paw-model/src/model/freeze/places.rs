//! Where a part of a subproject played when its freeze was rendered.
//!
//! The file of a part freeze starts with the song, also for a part inside
//! a subproject: it holds the part at each place where a block plays it,
//! with the tempo and the meter that its devices had there, and what rings
//! on after each block. So the file is right only while the part plays at
//! those places. The provenance of the freeze keeps them, and the file
//! plays only while they are the places of now ([`fits`]). Else the part
//! plays live.

use serde::{Deserialize, Serialize};

use super::{Id, NestPlay, Part, Project, freeze_of, replaced_blocks};
use crate::model::nest::{Place, passes};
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

/// One stretch of the song in which blocks play a part, in steps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
struct Stretch {
    /// The seconds of the song.
    seconds: [i64; 2],
    /// The beats of the part that play there.
    beats: [i64; 2],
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
            })
            .collect();
        stretches.sort_unstable();
        Self(stretches)
    }

    /// Whether these are the places `other`, but for one step of rounding.
    fn are(&self, other: &Self) -> bool {
        let near = |a: [i64; 2], b: [i64; 2]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1);
        self.0.len() == other.0.len()
            && self.0.iter().zip(&other.0).all(|(a, b)| near(a.seconds, b.seconds) && near(a.beats, b.beats))
    }
}

/// The places where live blocks play the part `id` of a subproject: a
/// frozen block plays its own file, which has the part in it.
pub fn live(project: &Project, id: Id) -> Vec<Place> {
    let frozen = |block: &Id| {
        let row = project.find_clip(*block).and_then(|(row, _)| project.part(row));
        row.is_some_and(|row| replaced_blocks(row).any(|id| id == *block))
    };
    Place::sounding(project, id).into_iter().filter(|place| place.from < place.to && !place.path.iter().any(frozen)).collect()
}

/// The row through whose devices a block plays the clips of `part`, which
/// has no sound of its own then ([`passes`]).
pub(super) fn passed_to(project: &Project, part: &Part, places: &[Place]) -> Option<Id> {
    if !passes(part) {
        return None;
    }
    let stem = |block: &&Id| project.clip(**block).is_some_and(|clip| matches!(clip.content, ClipContent::Nest { play: NestPlay::Part(_), .. }));
    let block = places.iter().filter_map(|place| place.path.last()).find(stem)?;
    Some(project.find_clip(*block)?.0)
}

/// Whether the file of the freeze that `clip` of `part` plays has the part
/// where it plays now. The file of a part of the song always does.
pub(super) fn fits(project: &Project, part: &Part, clip: &Clip) -> bool {
    let kept = freeze_of(clip).and_then(|made| made.params.get(PARAM));
    match (part.nest, kept) {
        (None, None) => true,
        (Some(_), Some(kept)) => {
            let now = live(project, part.id());
            let kept = Places::deserialize(kept).ok();
            passed_to(project, part, &now).is_none() && kept.is_some_and(|kept| kept.are(&Places::of(project, &now)))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::model::freeze::{Replaces, States, freeze_on, playing_file, rests};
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
        let at = |project: &Project| Places::of(project, &live(project, KEYS));
        let made = at(&verse());
        let edited = |change: fn(&mut Clip)| {
            let mut project = verse();
            let row = Arc::make_mut(&mut project.parts[0]);
            change(Arc::make_mut(row.clips.get_mut(1).expect("the second block")));
            frozen(project, KEYS, Some(&made))
        };
        let rows: [(&str, Project, Id, bool); 9] = [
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
            let want = plays.then(|| PathBuf::from("/m/keys.wav"));
            assert_eq!((playing_file(&project, part), rests(&project, part)), (want, !plays), "{what}");
        }
    }

    #[test]
    fn a_part_that_a_frozen_group_holds_does_not_play_live_when_its_own_freeze_rests() {
        let mut project = verse();
        project.parts.push(Arc::new(Part::new(4)));
        let made = Places::of(&project, &live(&project, KEYS));
        let mut project = frozen(project, 4, Some(&made));
        assert_eq!(States::of(&project).resting, [4], "with no group");
        project.set_output(4, Some(1));
        let states = States::of(&frozen(project, 1, None));
        assert_eq!((states.parts.get(&4), states.resting), (Some(&"held"), Vec::new()), "in the frozen group");
    }
}
