//! Property tests of the way into a nest and back out: a cursor on whole
//! ticks, through nests inside nests, each with its own tempo or not.

use proptest::collection::vec;
use proptest::prelude::*;

use super::tests::nest;
use super::*;
use crate::model::TempoChange;

/// The ticks of a beat of the cursor.
const TICKS: f64 = 61440.0;

/// The nearest tick of a beat, as the cursor keeps it.
fn tick(beat: f64) -> f64 {
    (beat * TICKS + 0.5).floor()
}

/// Tempo points on whole beats, the first at beat 0, which hold.
fn tempos() -> impl Strategy<Value = Vec<TempoChange>> {
    (20.0..400.0f64, vec((1..256u32, 20.0..400.0f64), 0..5)).prop_map(|(first, later)| {
        let mut points = vec![TempoChange { beat: 0.0, bpm: first, ramp: false }];
        points.extend(later.into_iter().map(|(beat, bpm)| TempoChange { beat: f64::from(beat), bpm, ramp: false }));
        points.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        points.dedup_by_key(|point| point.beat.to_bits());
        points
    })
}

/// A nest: its tempo, and the start and the offset of its block in ticks.
fn blocks() -> impl Strategy<Value = Vec<(Option<Vec<TempoChange>>, u32, u32)>> {
    vec((proptest::option::of(tempos()), 0..2_000_000u32, 0..1_000_000u32), 1..4)
}

fn innermost(song: &Arc<TempoMap>, blocks: Vec<(Option<Vec<TempoChange>>, u32, u32)>) -> Timing {
    let mut timing = Timing::Shift(0.0);
    for (points, start, offset) in blocks {
        let tempo = points.map_or_else(NestTempo::default, |points| NestTempo::Own { points });
        timing = nest(tempo).timing(song, Some(&timing), f64::from(start) / TICKS, f64::from(offset) / TICKS);
    }
    timing
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    /// The way out of a nest is the inverse of the way in. On whole ticks,
    /// the song tick that comes back is the first one, or the one next to
    /// the nearest tick of the nest where that nest has the coarser ticks.
    /// A second way in and out changes nothing.
    #[test]
    fn a_cursor_that_goes_in_and_out_keeps_its_moment(song in tempos(), blocks in blocks(), at in 0..30_000_000u32) {
        let points: Vec<TempoPoint> = song.iter().map(|c| TempoPoint { beat: c.beat, bpm: c.bpm, ramp: c.ramp }).collect();
        let timing = innermost(&Arc::new(TempoMap::new(&points, &[])), blocks);
        let at = f64::from(at);
        prop_assert!((timing.song_beat(timing.nest_beat(at / TICKS)) - at / TICKS).abs() < 1e-6, "the inverse with no rounding");

        let inside = |at: f64| tick(timing.nest_beat(at / TICKS));
        let outside = |at: f64| tick(timing.song_beat(at / TICKS));
        let back = outside(inside(at));

        let edge = |by: f64| timing.song_beat((inside(at) + by) / TICKS) * TICKS;
        prop_assert!(back >= edge(-0.5) - 0.51 && back <= edge(0.5) + 0.51, "tick {} comes back as {}", at, back);
        prop_assert!(at >= edge(-0.51) && at <= edge(0.51), "tick {} is nearest to {} inside", at, inside(at));
        prop_assert!((outside(inside(back)) - back).abs() < 0.5, "tick {} moves again", back);
    }
}
