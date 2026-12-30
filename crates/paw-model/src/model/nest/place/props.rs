//! The lengths of the clips in a subproject depend on the tempos alone:
//! edits of tempos that end with the tempos of the start give each length
//! back, whatever the way was.

use paw_types::{SigPoint, TempoPoint};
use proptest::collection::vec;
use proptest::prelude::*;
use serde_json::json;

use super::*;
use crate::model::nest::fixtures::{add_nest, nest_clip, song};
use crate::model::{NestTempo, TempoChange, Timebase};

const VERSE: NestId = NestId(10);
const BRIDGE: NestId = NestId(20);
const CHORUS: NestId = NestId(30);
const BLOCK: Id = 5;
const SOUND: Id = 6;
const PLACE: Id = 100;
/// The last quarter of a beat at which a tempo changes, with room for each
/// place.
const END: u32 = 320 * 4;

/// The changes of a tempo: a quarter of the beat of each, its bpm, and
/// whether it is a ramp to the next one.
type Points = Vec<(u32, u32, bool)>;

fn bpm() -> impl Strategy<Value = u32> {
    prop_oneof![Just(60u32), Just(120), 30u32..300]
}

fn points() -> impl Strategy<Value = Points> {
    let ramp = || prop::bool::weighted(0.3);
    (bpm(), ramp(), vec((1..END, bpm(), ramp()), 0..4)).prop_map(|(bpm, ramp, mut rest)| {
        rest.push((0, bpm, ramp));
        rest.sort_unstable();
        rest.dedup_by_key(|point| point.0);
        rest
    })
}

/// A block of Bridge or of Chorus: its start, its offset, and its mute.
type Block = (u32, u32, bool);

fn blocks(count: std::ops::Range<usize>) -> impl Strategy<Value = Vec<Block>> {
    let block = (0u32..40, 0u32..4, prop::bool::weighted(0.2));
    vec(block.prop_map(|(start, offset, muted)| (start * 4, offset, muted)), count)
}

#[derive(Clone, Debug)]
struct Case {
    /// The blocks of Bridge in the song and in Chorus, and those of Chorus.
    direct: Vec<Block>,
    deep: Vec<Block>,
    chorus_at: Vec<Block>,
    song: Points,
    /// The tempos of Verse, and of Bridge and Chorus when they have their own.
    verse: Points,
    bridge: Option<Points>,
    chorus: Option<Points>,
    /// The block of Verse and the audio clip in Bridge: start and length.
    block: (u32, u32),
    sound: (u32, u32),
    timebase: Timebase,
}

fn case() -> impl Strategy<Value = Case> {
    let within = || (0u32..24, 1u32..24);
    let own = || prop::option::weighted(0.4, points());
    (
        (blocks(0..4), blocks(0..3), blocks(1..3)),
        (points(), points(), own(), own()),
        (within(), within(), prop::sample::select(vec![Timebase::Time, Timebase::Beats])),
    )
        .prop_map(|((direct, deep, chorus_at), (song, verse, bridge, chorus), (block, sound, timebase))| Case {
            direct,
            deep,
            chorus_at,
            song,
            verse,
            bridge,
            chorus,
            block,
            sound,
            timebase,
        })
}

/// What an edit does to the changes of a tempo.
#[derive(Clone, Debug)]
enum Edit {
    All(Points),
    First(u32),
    At(u32, u32, bool),
    Remove(prop::sample::Index),
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        points().prop_map(Edit::All),
        bpm().prop_map(Edit::First),
        (1..END, bpm(), any::<bool>()).prop_map(|(at, bpm, ramp)| Edit::At(at, bpm, ramp)),
        any::<prop::sample::Index>().prop_map(Edit::Remove),
    ]
}

impl Edit {
    fn make(&self, points: &mut Points) {
        match self {
            Self::All(to) => points.clone_from(to),
            Self::First(bpm) => points[0].1 = *bpm,
            Self::At(at, bpm, ramp) => {
                points.retain(|point| point.0 != *at);
                points.push((*at, *bpm, *ramp));
                points.sort_unstable();
            }
            Self::Remove(index) if points.len() > 1 => {
                points.remove(1 + index.index(points.len() - 1));
            }
            Self::Remove(_) => {}
        }
    }
}

/// What has tempos of its own. None is the song.
type Owner = Option<NestId>;

fn give(project: &mut Project, owner: Owner, points: &Points) {
    let at = |quarter: u32| f64::from(quarter) / 4.0;
    match owner {
        Some(nest) => {
            let was = project.clone();
            let points = points.iter().map(|&(beat, bpm, ramp)| TempoChange { beat: at(beat), bpm: bpm.into(), ramp }).collect();
            Arc::make_mut(project.nests.get_mut(&nest).expect("the nest")).tempo = NestTempo::Own { points };
            project.keep_times(&was);
        }
        None => project.retime(map(points)),
    }
}

fn map(points: &Points) -> TempoMap {
    let points: Vec<TempoPoint> =
        points.iter().map(|&(beat, bpm, ramp)| TempoPoint { beat: f64::from(beat) / 4.0, bpm: bpm.into(), ramp }).collect();
    TempoMap::new(&points, &[SigPoint { beat: 0.0, num: 4, den: 4 }])
}

impl Case {
    /// Each thing that has tempos of its own, with them.
    fn owners(&self) -> Vec<(Owner, Points)> {
        let nests = [(VERSE, Some(&self.verse)), (BRIDGE, self.bridge.as_ref()), (CHORUS, self.chorus.as_ref())];
        let own = nests.into_iter().filter_map(|(nest, points)| Some((Some(nest), points?.clone())));
        std::iter::once((None, self.song.clone())).chain(own).collect()
    }

    /// The song plays Bridge, and Chorus, which plays Bridge too. Bridge has
    /// an audio clip, and a block of Verse.
    fn build(&self) -> Project {
        let mut ids = PLACE..;
        let mut place = |nest: NestId, blocks: &[Block]| -> Vec<Arc<Clip>> {
            let block = |(&(start, offset, muted), id): (&Block, Id)| {
                let mut clip = (*nest_clip(id, nest.0, start.into(), json!("master"))).clone();
                clip.muted = muted;
                if let ClipContent::Nest { offset: held, .. } = &mut clip.content {
                    *held = offset.into();
                }
                Arc::new(clip)
            };
            blocks.iter().zip(&mut ids).map(block).collect()
        };
        let mut verse = (*nest_clip(BLOCK, VERSE.0, self.block.0.into(), json!("master"))).clone();
        verse.length = self.block.1.into();
        let file = ClipContent::Audio { file: "a.wav".into(), offset: 0.0, gain: Default::default(), edits: Default::default() };
        let sound = Clip {
            start: self.sound.0.into(),
            length: self.sound.1.into(),
            timebase: Some(self.timebase),
            ..Clip::new(SOUND, file)
        };
        let mut project = song(BRIDGE.0);
        add_nest(&mut project, VERSE.0, "Verse", Vec::new());
        add_nest(&mut project, BRIDGE.0, "Bridge", vec![Arc::new(verse), Arc::new(sound)]);
        add_nest(&mut project, CHORUS.0, "Chorus", place(BRIDGE, &self.deep));
        let row = Arc::make_mut(&mut project.parts[0]);
        row.clips.retain(|_| false);
        row.clips.extend(place(BRIDGE, &self.direct).into_iter().chain(place(CHORUS, &self.chorus_at)));
        for (owner, points) in self.owners() {
            give(&mut project, owner, &points);
        }
        for (id, (_, length)) in [(BLOCK, self.block), (SOUND, self.sound)] {
            project.clip_mut(id).expect("a clip").length = length.into();
        }
        project
    }
}

fn length(project: &Project, id: Id) -> f64 {
    project.clip(id).expect("a clip").length
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn edits_of_tempos_that_end_where_they_started_give_each_length_back(
        case in case(),
        edits in vec((any::<prop::sample::Index>(), edit()), 1..5),
        last in any::<prop::sample::Index>(),
    ) {
        let mut project = case.build();
        let start = case.owners();
        let mut now = start.clone();
        let before = [BLOCK, SOUND].map(|id| length(&project, id));
        for (owner, edit) in &edits {
            let (owner, points) = owner.get_mut(&mut now);
            edit.make(points);
            give(&mut project, *owner, points);
        }
        let mut back: Vec<_> = start.iter().zip(&now).filter(|(old, now)| old != now).map(|(old, _)| old).collect();
        if !back.is_empty() {
            let turn = last.index(back.len());
            back.rotate_left(turn);
        }
        for (owner, points) in back {
            give(&mut project, *owner, points);
        }
        for (id, want) in [BLOCK, SOUND].into_iter().zip(before) {
            let got = length(&project, id);
            prop_assert!((got - want).abs() < 1e-6, "clip {id}: {got} beats, not {want}");
        }
    }

    /// The block keeps its seconds when Bridge has one place or its own
    /// tempo, and else its beats. The audio clip has the length that it gets
    /// with its first place alone.
    #[test]
    fn a_tempo_changes_a_block_only_in_a_subproject_with_one_place_or_its_own_tempo(
        case in case(),
        direct in blocks(1..4),
        to in points(),
    ) {
        let case = Case { direct, deep: Vec::new(), ..case };
        let owner = case.bridge.is_some().then_some(BRIDGE);
        let from = case.bridge.as_ref().unwrap_or(&case.song);
        let mut project = case.build();
        give(&mut project, owner, &to);
        let block = f64::from(case.block.1);
        let want = if owner.is_some() || case.direct.len() == 1 {
            let (start, offset, _) = case.direct[0];
            let zero = if owner.is_some() { 0.0 } else { f64::from(start) - f64::from(offset) };
            let at = zero + f64::from(case.block.0);
            let (old, new) = (map(from), map(&to));
            new.beat(new.seconds(at) + old.seconds_between(at, at + block)) - at
        } else {
            block
        };
        let got = length(&project, BLOCK);
        prop_assert!((got - want).abs() < 1e-6, "the block: {got} beats, not {want}");

        let first = *case.direct.iter().min_by_key(|place| i64::from(place.0) - i64::from(place.1)).expect("a place");
        let mut alone = Case { direct: vec![first], ..case.clone() }.build();
        give(&mut alone, owner, &to);
        let (got, want) = (length(&project, SOUND), length(&alone, SOUND));
        prop_assert!((got - want).abs() < 1e-9, "the audio clip: {got} beats, not {want}");
    }
}
