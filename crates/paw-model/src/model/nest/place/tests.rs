use paw_types::{SigPoint, TempoPoint};
use serde_json::json;

use super::*;
use crate::model::nest::fixtures::{add_nest, nest_clip, song};
use crate::model::{NestTempo, Timebase, TempoChange};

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

/// Each row is what it is, the beat of the song, the blocks that were
/// entered, and the last block of the place.
#[test]
fn the_next_place_of_a_part_is_the_block_that_plays_it_or_the_one_that_starts_next() {
    let mut project = nested();
    block(&mut project, 0, 6, 10, 66.0);
    let end = |id| project.clip(id).map(|clip| clip.start + clip.length).expect("a block");
    let (first, last) = (end(2), 1000.0);
    let rows: [(&str, f64, &[Id], Option<Id>); 6] = [
        ("while a block plays", 1.0, &[], Some(2)),
        ("at the end of a block", first, &[], Some(3)),
        ("after the block that was entered", first, &[2], Some(3)),
        ("where two blocks play", 67.0, &[6], Some(6)),
        ("a block inside another subproject", 100.0, &[], Some(5)),
        ("after every block", last, &[], None),
    ];
    for (what, at, through, want) in rows {
        let place = Place::next(&project, 12, at, through);
        assert_eq!(place.and_then(|place| place.path.last().copied()), want, "{what}");
    }
}

/// Each row is a piece of the song, and what it is in Verse in the block
/// at beat 64, where beat 8 of Verse is beat 80 of the song.
#[test]
fn a_span_of_the_song_is_cut_at_beat_0_of_the_subproject_and_follows_its_tempo() {
    let project = nested();
    let place = Place::of(&project, 12, 64.0, &[]);
    let span = |start, length, cut| Span { start, origin: start, length, cut, past: 0.0 };
    let end = place.to;
    let rows = [
        ("inside", (66.0, 70.0), span(1.0, 2.0, 0.0)),
        ("over the change of tempo", (76.0, 84.0), span(6.0, 6.0, 0.0)),
        ("from before the block", (60.0, 68.0), span(0.0, 2.0, 2.0)),
        ("before the block", (56.0, 60.0), Span { start: 0.0, origin: -4.0, length: 2.0, cut: 0.0, past: 0.0 }),
        ("past the end of the block", (end - 2.0, end + 4.0), Span { past: 2.0, ..span(place.beat(end - 2.0), 6.0, 0.0) }),
        ("after the block", (end + 2.0, end + 4.0), Span { past: 1.0, ..span(place.beat(end + 2.0), 2.0, 0.0) }),
    ];
    for (what, (from, to), want) in rows {
        assert_eq!(place.span(from, to), want, "{what}");
    }
    assert_eq!([place.tempo(70.0), place.tempo(84.0)], [60.0, 120.0]);
    assert_eq!(place.song_beat(8.0), 80.0, "the change of tempo");
}

/// The beats of Verse at 60 in a block of the song at 120 are 2 beats of
/// the row each, and in a block of Bridge at 60 one. Each row has the block
/// that is gone from the song.
#[test]
fn a_block_shows_the_beats_of_its_subproject_at_the_pace_of_both_tempos() {
    let rows = [
        ("in the song", 2, 3, 8.0),
        ("in a subproject at the same tempo", 2, 5, 4.0),
        ("in a subproject at the same tempo that no block plays", 4, 5, 4.0),
    ];
    for (what, gone, id, want) in rows {
        let mut project = nested();
        own(&mut project, 20, &[(0.0, 60.0)]);
        Arc::make_mut(&mut project.parts[0]).clips.retain(|clip| clip.id != gone);
        let clip = project.clip(id).expect("a block").clone();
        let pace = Pace::of(&project, &clip, 0.0, &[]).expect("a pace");
        assert_eq!((pace.after_start(4.0), pace.beat(want)), (want, 4.0), "{what}");
    }
}

/// What a row changes in the project of [`nested`].
type Change = fn(&mut Project);

fn song_at_60(project: &mut Project) {
    let map = TempoMap::constant(60.0, 4, 4);
    project.retime(map);
}

/// Change the tempo of a subproject as [`crate::Document::nest_set`] does.
fn nest_at(project: &mut Project, nest: u64, bpm: f64) {
    let was = project.clone();
    own(project, nest, &[(0.0, bpm)]);
    project.keep_times(&was);
}

/// Verse has 60 bpm, and Bridge plays it in the block 5. Each row is what
/// changes, and how many times as long the blocks 4 (of Bridge, in the
/// song) and 5 (of Verse, in Bridge) are after it.
#[test]
fn a_block_plays_the_same_beats_of_its_subproject_after_a_change_of_a_tempo_around_or_in_it() {
    let rows: [(&str, bool, Change, f64, f64); 5] = [
        ("the song, around a Bridge that follows it", false, song_at_60, 1.0, 0.5),
        ("the song, around a Bridge at 60", true, song_at_60, 0.5, 1.0),
        ("Verse to 30", true, |p| nest_at(p, 10, 30.0), 1.0, 2.0),
        ("Bridge to 120", true, |p| nest_at(p, 20, 120.0), 0.5, 2.0),
        ("Bridge, which followed the song, to 60", false, |p| nest_at(p, 20, 60.0), 2.0, 0.5),
    ];
    for (what, timed, change, bridge, verse) in rows {
        let mut project = nested();
        own(&mut project, 10, &[(0.0, 60.0)]);
        if timed {
            own(&mut project, 20, &[(0.0, 60.0)]);
        }
        let length = |project: &Project, id| project.clip(id).expect("a block").length;
        let before = (length(&project, 4), length(&project, 5));
        change(&mut project);
        let after = (length(&project, 4), length(&project, 5));
        assert_eq!((after.0 / before.0, after.1 / before.1), (bridge, verse), "{what}");
    }
}

/// An audio clip of 4 beats at beat 4 of Bridge, which starts at beat 128.
/// Each row is what changes, and the start and the length of the clip
/// after it.
#[test]
fn an_audio_clip_in_a_subproject_keeps_its_seconds_after_a_change_of_a_tempo() {
    let late: Change = |p| {
        let points = [(0.0, 120.0), (134.0, 60.0)].map(|(beat, bpm)| TempoPoint { beat, bpm, ramp: false });
        p.retime(TempoMap::new(&points, &[SigPoint { beat: 0.0, num: 4, den: 4 }]));
    };
    let early: Change = |p| {
        let points = [(0.0, 60.0), (100.0, 120.0)].map(|(beat, bpm)| TempoPoint { beat, bpm, ramp: false });
        p.retime(TempoMap::new(&points, &[SigPoint { beat: 0.0, num: 4, den: 4 }]));
    };
    let rows: [(&str, bool, Change, [f64; 2]); 5] = [
        ("the song", false, song_at_60, [2.0, 2.0]),
        ("the song, before Bridge only", false, early, [4.0, 4.0]),
        ("the song, in the middle of the clip", false, late, [4.0, 3.0]),
        ("the song, around a Bridge at 60", true, song_at_60, [4.0, 4.0]),
        ("Bridge from 60 to 30", true, |p| nest_at(p, 20, 30.0), [2.0, 2.0]),
    ];
    for (what, timed, change, want) in rows {
        let mut project = nested();
        if timed {
            own(&mut project, 20, &[(0.0, 60.0)]);
        }
        let sound = ClipContent::Audio { file: "a.wav".into(), offset: 0.0, gain: Default::default(), edits: Default::default() };
        let row = project.parts.iter_mut().find(|part| part.id() == 22).expect("Keys of Bridge");
        Arc::make_mut(row).clips.push(Arc::new(Clip { start: 4.0, length: 4.0, ..Clip::new(6, sound) }));
        change(&mut project);
        let clip = project.clip(6).expect("the audio clip");
        let far = (clip.start - want[0]).abs().max((clip.length - want[1]).abs());
        assert!(far < 1e-9, "{what}: {} beats at {}", clip.length, clip.start);
    }
}

fn song_with(project: &mut Project, points: &[(f64, f64)]) {
    let points: Vec<TempoPoint> = points.iter().map(|&(beat, bpm)| TempoPoint { beat, bpm, ramp: false }).collect();
    project.retime(TempoMap::new(&points, &[SigPoint { beat: 0.0, num: 4, den: 4 }]));
}

/// [`nested`] with Bridge in a second block, 7, at 192. The block 5 in it
/// plays Verse, which is 16 beats long at 60, whole in both.
fn bridge_twice() -> Project {
    let mut project = nested();
    block(&mut project, 0, 7, 20, 192.0);
    own(&mut project, 10, &[(0.0, 60.0)]);
    Arc::make_mut(project.nests.get_mut(&NestId(10)).expect("Verse")).length = 16.0;
    project
}

/// The tempos of a song: the beat and the bpm of each.
type Tempos = &'static [(f64, f64)];

const FIRST_AT_60: Tempos = &[(0.0, 60.0), (180.0, 120.0)];
const SECOND_AT_60: Tempos = &[(0.0, 120.0), (180.0, 60.0)];
const SECOND_AT_240: Tempos = &[(0.0, 120.0), (180.0, 240.0)];
const ALL_AT_120: Tempos = &[(0.0, 120.0)];

/// Each row is what it is, the length of the block 5 before, the tempos
/// that the song gets one after the other, and the length after them. At
/// 120 the block needs 32 beats for all of Verse.
#[test]
fn a_block_in_two_places_is_as_long_as_the_place_that_needs_the_most_beats() {
    let rows: [(&str, f64, &[Tempos], f64); 7] = [
        ("the first place is slower", 32.0, &[FIRST_AT_60], 32.0),
        ("the second place is slower", 32.0, &[SECOND_AT_60], 32.0),
        ("the second place is faster", 32.0, &[SECOND_AT_240], 64.0),
        ("both are slower", 32.0, &[&[(0.0, 60.0)]], 16.0),
        ("slower and back, five times", 32.0, &[FIRST_AT_60, ALL_AT_120].repeat(5), 32.0),
        ("a block that stops in the middle of Verse", 16.0, &[FIRST_AT_60], 16.0),
        ("a block with silence after Verse", 48.0, &[FIRST_AT_60, ALL_AT_120], 48.0),
    ];
    for (what, length, songs, want) in rows {
        let mut project = bridge_twice();
        project.clip_mut(5).expect("the block").length = length;
        for points in songs {
            song_with(&mut project, points);
        }
        assert_eq!(project.clip(5).expect("the block").length, want, "{what}");
    }
}

/// The notes of Verse go on after its end, to its beat 24, and the block
/// plays them.
#[test]
fn a_block_in_two_places_keeps_the_clips_after_the_end_of_its_subproject() {
    let mut project = bridge_twice();
    song_with(&mut project, FIRST_AT_60);
    let keys = project.parts.iter_mut().find(|part| part.id() == 12).expect("Keys");
    let notes = ClipContent::Midi { notes: Default::default(), controls: Default::default() };
    Arc::make_mut(keys).clips.push(Arc::new(Clip { length: 24.0, ..Clip::new(8, notes) }));
    song_with(&mut project, ALL_AT_120);
    assert_eq!(project.clip(5).expect("the block").length, 48.0);
}

/// An audio clip of 8 beats, 4 seconds at 120, at beat 4 of Bridge, with
/// a fade of its last 2 beats. Each row is what it is, the tempo that the
/// song gets, and the length and the fade after it.
#[test]
fn an_audio_clip_in_two_places_is_as_long_as_the_place_that_needs_the_most_beats() {
    let rows = [
        ("the first place is slower", FIRST_AT_60, [8.0, 2.0]),
        ("the second place is slower", SECOND_AT_60, [8.0, 2.0]),
        ("the second place is faster", SECOND_AT_240, [16.0, 4.0]),
        ("both are slower", &[(0.0, 60.0)], [4.0, 1.0]),
    ];
    for (what, points, want) in rows {
        let mut project = bridge_twice();
        let sound = ClipContent::Audio { file: "a.wav".into(), offset: 0.0, gain: Default::default(), edits: Default::default() };
        let row = project.parts.iter_mut().find(|part| part.id() == 22).expect("Keys of Bridge");
        let clip = Clip { start: 4.0, length: 8.0, fade_out: 2.0, timebase: Some(Timebase::Beats), ..Clip::new(6, sound) };
        Arc::make_mut(row).clips.push(Arc::new(clip));
        song_with(&mut project, points);
        let clip = project.clip(6).expect("the audio clip");
        let far = (clip.length - want[0]).abs().max((clip.fade_out - want[1]).abs());
        assert!(far < 1e-9, "{what}: {} beats, fade {}", clip.length, clip.fade_out);
    }
}

/// The block 2 of Verse plays its beats 0 to 4, and the block 3 its beats
/// 2 to 16. Each row is the beats that a render needs, the blocks that
/// were entered, and the block that plays the most of them.
#[test]
fn the_fullest_place_of_a_part_plays_the_most_of_the_beats() {
    let mut project = bridge_twice();
    Arc::make_mut(&mut project.parts[0]).clips.retain(|clip| [2, 3].contains(&clip.id));
    project.clip_mut(2).expect("a block").length = 8.0;
    let later = project.clip_mut(3).expect("a block");
    later.length = 28.0;
    let ClipContent::Nest { offset, .. } = &mut later.content else { panic!("a block") };
    *offset = 2.0;
    let rows: [(&str, f64, f64, &[Id], Id); 5] = [
        ("all of it", 0.0, 16.0, &[], 3),
        ("all of it, from the short block", 0.0, 16.0, &[2], 3),
        ("the start, which only the first plays", 0.0, 4.0, &[3], 2),
        ("beats of both", 2.0, 4.0, &[], 2),
        ("beats of both, from the second", 2.0, 4.0, &[3], 3),
    ];
    for (what, from, to, through, want) in rows {
        let place = Place::fullest(&project, 12, from, to, through).expect("a place");
        assert_eq!(place.path, [want], "{what}");
    }
}
