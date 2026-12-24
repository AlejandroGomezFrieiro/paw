use serde_json::json;

use super::*;
use crate::model::nest::fixtures::{add_nest, nest_clip, song};
use crate::model::{NestTempo, TempoChange};

fn own(project: &mut Project, nest: u64, points: &[(f64, f64)]) {
    let points = points.iter().map(|&(beat, bpm)| TempoChange { beat, bpm, ramp: false }).collect();
    let nest = project.nests.get_mut(&NestId(nest)).expect("the nest");
    Arc::make_mut(nest).tempo = NestTempo::Own { points };
}

fn block(project: &mut Project, row: usize, id: Id, nest: u64, start: f64) {
    Arc::make_mut(&mut project.parts[row]).clips.push(nest_clip(id, nest, start, json!("master")));
}

/// The song at 120 plays Verse (10, with Keys, 12) in the blocks 2 at 0
/// and 3 at 64, and Bridge (20) in the block 4 at 128. The part Keys (22)
/// of Bridge plays Verse too, in the block 5 at its beat 4. Verse plays
/// at 60 up to its beat 8 and at 120 from there on.
fn nested() -> Project {
    let mut project = song(10);
    block(&mut project, 0, 3, 10, 64.0);
    block(&mut project, 0, 4, 20, 128.0);
    add_nest(&mut project, 10, "Verse", Vec::new());
    add_nest(&mut project, 20, "Bridge", vec![nest_clip(5, 10, 4.0, json!("master"))]);
    own(&mut project, 10, &[(0.0, 60.0), (8.0, 120.0)]);
    project
}

/// What the row is, the part, the beat of the song, the blocks that were
/// entered, and the path that comes out.
type Choice = (&'static str, Id, f64, &'static [Id], &'static [Id]);

#[test]
fn a_part_of_a_subproject_plays_in_the_block_that_was_entered_or_the_nearest_one() {
    let rows: [Choice; 8] = [
        ("a part of the song", 1, 70.0, &[3], &[]),
        ("the block that plays there", 12, 70.0, &[], &[3]),
        ("the nearest block before", 12, 40.0, &[], &[2]),
        ("the nearest block after", 12, 60.0, &[], &[3]),
        ("a block inside another subproject", 12, 135.0, &[], &[4, 5]),
        ("the block that was entered", 12, 70.0, &[2], &[2]),
        ("a part above the subproject that was entered", 22, 0.0, &[4, 5], &[4]),
        ("a part below the subproject that was entered", 12, 0.0, &[4], &[4, 5]),
    ];
    let project = nested();
    for (what, row, at, through, want) in rows {
        assert_eq!(Place::of(&project, row, at, through).path, want, "{what}");
    }
}

/// Each row is a piece of the song, and what it is in Verse in the block
/// at beat 64, where beat 8 of Verse is beat 80 of the song.
#[test]
fn a_span_of_the_song_is_cut_at_beat_0_of_the_subproject_and_follows_its_tempo() {
    let project = nested();
    let place = Place::of(&project, 12, 64.0, &[]);
    let span = |start, length, cut| Span { start, origin: start, length, cut };
    let rows = [
        ("inside", (66.0, 70.0), span(1.0, 2.0, 0.0)),
        ("over the change of tempo", (76.0, 84.0), span(6.0, 6.0, 0.0)),
        ("from before the block", (60.0, 68.0), span(0.0, 2.0, 2.0)),
        ("before the block", (56.0, 60.0), Span { start: 0.0, origin: -4.0, length: 2.0, cut: 0.0 }),
    ];
    for (what, (from, to), want) in rows {
        assert_eq!(place.span(from, to), want, "{what}");
    }
    assert_eq!([place.tempo(70.0), place.tempo(84.0)], [60.0, 120.0]);
    assert_eq!(place.beats_of(6.0, 4.0), 6.0, "2 seconds at 60 and 2 at 120");
}

/// The beats of Verse at 60 in a block of the song at 120 are 2 beats of
/// the row each, and in a block of Bridge at 60 one.
#[test]
fn a_block_shows_the_beats_of_its_subproject_at_the_pace_of_both_tempos() {
    let mut project = nested();
    own(&mut project, 20, &[(0.0, 60.0)]);
    for (what, id, want) in [("in the song", 3, 8.0), ("in a subproject at the same tempo", 5, 4.0)] {
        let clip = project.clip(id).expect("a block").clone();
        let pace = Pace::of(&project, &clip, 0.0, &[]).expect("a pace");
        assert_eq!((pace.after_start(4.0), pace.beat(want)), (want, 4.0), "{what}");
    }
}
