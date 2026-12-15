//! Property tests of the tempo map: beats to seconds and back, time that
//! goes forward, and bars that hold their beats.

use proptest::collection::vec;
use proptest::prelude::*;

use super::{EPS, MAX_BPM, MIN_BPM, SigPoint, TempoMap, TempoPoint};

/// How far a beat may come back from where it was: a millionth of a beat,
/// far under a tick of a clip file (1/61440 of a beat). The rounding of
/// `f64` over a song of hours at 1 BPM is about 1e-9 of a beat.
const LIMIT: f64 = 1e-6;

/// Tempo points anywhere in the first 4096 beats, at any tempo the map
/// keeps, held or ramped to the next.
fn points() -> impl Strategy<Value = Vec<TempoPoint>> {
    vec((0.0..4096.0f64, MIN_BPM..=MAX_BPM, any::<bool>()), 0..8)
        .prop_map(|points| points.into_iter().map(|(beat, bpm, ramp)| TempoPoint { beat, bpm, ramp }).collect())
}

/// Signatures of 1 to 16 over 2, 4, 8 or 16, on whole beats.
fn signatures() -> impl Strategy<Value = Vec<SigPoint>> {
    vec((0..4096u32, 1..=16u32, 1..=4u32), 0..8).prop_map(|sigs| {
        sigs.into_iter().map(|(beat, num, den)| SigPoint { beat: f64::from(beat), num, den: 1 << den }).collect()
    })
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    /// A beat made seconds and made a beat again is the same beat, before,
    /// in and after the ramps.
    #[test]
    fn a_beat_to_seconds_and_back_is_the_same_beat(points in points(), beat in 0.0..8192.0f64) {
        let map = TempoMap::new(&points, &[]);

        let back = map.beat(map.seconds(beat));

        prop_assert!((back - beat).abs() <= LIMIT, "beat {} comes back as {}", beat, back);
    }

    /// A later beat is a later time.
    #[test]
    fn time_goes_forward_with_the_beat(points in points(), beat in 0.0..8192.0f64, step in 0.001..64.0f64) {
        let map = TempoMap::new(&points, &[]);

        prop_assert!(map.seconds(beat + step) > map.seconds(beat));
    }

    /// Each beat lies in its bar: from the start of the bar to the start
    /// of the next.
    #[test]
    fn each_beat_lies_in_its_bar(signatures in signatures(), beat in 0.0..8192.0f64) {
        let map = TempoMap::new(&[], &signatures);

        let bar = map.bar_of(beat);

        prop_assert!(map.bar_start(bar) <= beat + EPS && beat < map.bar_start(bar + 1) + EPS, "beat {} in bar {}", beat, bar);
    }
}
