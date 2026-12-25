//! An edit of a tempo and the edit back give each clip its length back, in
//! a subproject with one place or more.

use paw_types::{SigPoint, TempoPoint};
use proptest::collection::vec;
use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::model::nest::fixtures::{add_nest, nest_clip, song};
use crate::model::{NestTempo, TempoChange, Timebase};

const VERSE: NestId = NestId(10);
const BRIDGE: NestId = NestId(20);
const BLOCK: Id = 5;
const SOUND: Id = 6;
const PLACE: Id = 100;
/// The last beat at which a tempo can change, with room for each place.
const END: u32 = 320;

/// The changes of a tempo: a quarter of the beat of each, and its bpm.
type Points = Vec<(u32, u32)>;

fn points() -> impl Strategy<Value = Points> {
    let bpm = prop_oneof![Just(60u32), Just(120), 30u32..300];
    (bpm.clone(), vec((1..END * 4, bpm), 0..3)).prop_map(|(first, mut rest)| {
        rest.push((0, first));
        rest.sort_unstable();
        rest.dedup_by_key(|point| point.0);
        rest
    })
}

/// A block of Bridge in the song: its start, its offset, and its mute.
type Block = (u32, u32, bool);

#[derive(Clone, Debug)]
struct Case {
    places: Vec<Block>,
    verse: Points,
    bridge: Option<Points>,
    song: Points,
    /// Where the block of Verse starts in Bridge, and its length.
    block: (u32, u32),
    sound: (u32, u32),
    timebase: Timebase,
}

fn case() -> impl Strategy<Value = Case> {
    let within = || (0u32..24, 1u32..24);
    (
        vec((0u32..40, 0u32..4, prop::bool::weighted(0.2)), 1..4),
        points(),
        prop::option::weighted(0.3, points()),
        points(),
        within(),
        within(),
        prop::sample::select(vec![Timebase::Time, Timebase::Beats]),
    )
        .prop_map(|(places, verse, bridge, song, block, sound, timebase)| Case {
            places: places.into_iter().map(|(start, offset, muted)| (start * 4, offset, muted)).collect(),
            verse,
            bridge,
            song,
            block,
            sound,
            timebase,
        })
}

fn own(project: &mut Project, nest: NestId, points: &Points) {
    let points = points.iter().map(|&(beat, bpm)| TempoChange { beat: f64::from(beat) / 4.0, bpm: bpm.into(), ramp: false }).collect();
    Arc::make_mut(project.nests.get_mut(&nest).expect("the nest")).tempo = NestTempo::Own { points };
}

fn map(points: &Points) -> TempoMap {
    let points: Vec<TempoPoint> =
        points.iter().map(|&(beat, bpm)| TempoPoint { beat: f64::from(beat) / 4.0, bpm: bpm.into(), ramp: false }).collect();
    TempoMap::new(&points, &[SigPoint { beat: 0.0, num: 4, den: 4 }])
}

/// The song plays Bridge in `case.places`. Bridge plays Verse, which has its
/// own tempo, in a block, and has an audio clip.
fn build(case: &Case) -> Project {
    let mut project = song(BRIDGE.0);
    let mut block = (*nest_clip(BLOCK, VERSE.0, case.block.0.into(), json!("master"))).clone();
    block.length = case.block.1.into();
    let file = ClipContent::Audio { file: "a.wav".into(), offset: 0.0, gain: Default::default(), edits: Default::default() };
    let sound = Clip {
        start: case.sound.0.into(),
        length: case.sound.1.into(),
        timebase: Some(case.timebase),
        ..Clip::new(SOUND, file)
    };
    add_nest(&mut project, VERSE.0, "Verse", Vec::new());
    add_nest(&mut project, BRIDGE.0, "Bridge", vec![Arc::new(block), Arc::new(sound)]);
    let row = Arc::make_mut(&mut project.parts[0]);
    row.clips.retain(|_| false);
    for (id, &(start, offset, muted)) in (PLACE..).zip(&case.places) {
        let mut clip = (*nest_clip(id, BRIDGE.0, start.into(), json!("master"))).clone();
        clip.muted = muted;
        if let ClipContent::Nest { offset: held, .. } = &mut clip.content {
            *held = offset.into();
        }
        row.clips.push(Arc::new(clip));
    }
    own(&mut project, VERSE, &case.verse);
    if let Some(points) = &case.bridge {
        own(&mut project, BRIDGE, points);
    }
    project.set_tempo_map(map(&case.song));
    project
}

/// Give the song the tempos `points`, or Bridge when it has its own.
fn edit(project: &mut Project, points: &Points) {
    if project.nest(BRIDGE).is_some_and(|nest| nest.has_own_tempo()) {
        let was = project.clone();
        own(project, BRIDGE, points);
        project.keep_times(&was);
    } else {
        project.retime(map(points));
    }
}

fn length(project: &Project, id: Id) -> f64 {
    project.clip(id).expect("a clip").length
}

/// The tempo at each quarter of a beat of Bridge in the place `block`, by
/// the song alone.
fn heard(tempos: &Points, &(start, offset, _): &Block) -> Vec<f64> {
    let (map, zero) = (map(tempos), f64::from(start) - f64::from(offset));
    (0..(END + 200) * 4).map(|quarter| map.tempo(zero + f64::from(quarter) / 4.0)).collect()
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn a_tempo_and_the_tempo_back_give_each_length_back(case in case(), to in points(), times in 1usize..20) {
        let mut project = build(&case);
        let back = case.bridge.as_ref().unwrap_or(&case.song);
        let before = [BLOCK, SOUND].map(|id| length(&project, id));
        for _ in 0..times {
            edit(&mut project, &to);
            edit(&mut project, back);
        }
        for (id, want) in [BLOCK, SOUND].into_iter().zip(before) {
            let got = length(&project, id);
            prop_assert!((got - want).abs() < 1e-6, "clip {id}: {got} beats, not {want}");
        }
    }

    /// The block keeps its seconds when all places have one tempo before
    /// and after the edit, and else its beats. The audio clip has the length
    /// that it gets with its first place alone.
    #[test]
    fn a_place_with_another_tempo_makes_no_clip_longer(case in case(), to in points()) {
        let mut project = build(&case);
        let block = length(&project, BLOCK);
        edit(&mut project, &to);
        let from = case.bridge.as_ref().unwrap_or(&case.song);
        let alike = case.bridge.is_some()
            || [from, &to].iter().all(|tempos| case.places.iter().all(|place| heard(tempos, place) == heard(tempos, &case.places[0])));
        let want = if alike {
            let (start, offset, _) = case.places[0];
            let zero = if case.bridge.is_some() { 0.0 } else { f64::from(start) - f64::from(offset) };
            let at = zero + f64::from(case.block.0);
            let (old, new) = (map(from), map(&to));
            new.beat(new.seconds(at) + old.seconds_between(at, at + block)) - at
        } else {
            block
        };
        let got = length(&project, BLOCK);
        prop_assert!((got - want).abs() < 1e-6, "the block: {got} beats, not {want}");

        let first = *case.places.iter().min_by_key(|place| i64::from(place.0) - i64::from(place.1)).expect("a place");
        let mut alone = build(&Case { places: vec![first], ..case });
        edit(&mut alone, &to);
        let (got, want) = (length(&project, SOUND), length(&alone, SOUND));
        prop_assert!((got - want).abs() < 1e-9, "the audio clip: {got} beats, not {want}");
    }
}
