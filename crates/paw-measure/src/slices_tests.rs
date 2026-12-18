//! Slices of levels and onsets that the tests make.

use super::*;

/// Blocks of 10 ms.
const BLOCK: f64 = 0.01;

fn onset(at: f64, strength: f64) -> Onset {
    Onset { at, strength, foot: at - 0.002 }
}

/// Levels of 10 ms blocks: `level` from each `from` to each `to`, in
/// seconds, and silence elsewhere, `seconds` long.
fn levels(seconds: f64, loud: &[(f64, f64, f32)]) -> Vec<f32> {
    (0..(seconds / BLOCK).round() as usize)
        .map(|block| {
            let at = block as f64 * BLOCK;
            loud.iter().find(|&&(from, to, _)| at >= from - 1e-9 && at < to - 1e-9).map_or(0.0, |&(_, _, level)| level)
        })
        .collect()
}

fn spans(found: &[Slice]) -> Vec<(f64, f64, bool)> {
    found.iter().map(|s| ((s.from * 1000.0).round() / 1000.0, (s.to * 1000.0).round() / 1000.0, s.quiet)).collect()
}

#[test]
fn a_slice_starts_at_the_foot_of_each_strong_enough_onset_and_ends_at_the_next_or_at_silence() {
    let sound = levels(2.0, &[(0.5, 0.8, 0.5), (0.8, 1.0, 0.4), (1.5, 1.7, 0.01)]);
    let onsets = [onset(0.502, 1.0), onset(0.802, 0.5), onset(0.902, 0.0001), onset(1.1, 0.4), onset(1.507, 0.1)];

    let found = slices(&onsets, &BlockLevels { levels: &sound, block: BLOCK }, 0.5);

    assert_eq!(
        spans(&found),
        [(0.5, 0.8, false), (0.8, 1.0, false), (1.505, 1.7, true)],
        "two hits, the weak onset left out at sensitivity 0.5, the onset of a cut in the silence gives way to the foot of the quiet sound after it, 34 dB down"
    );
}

#[test]
fn two_starts_closer_than_the_gap_are_one_and_a_short_dip_is_no_silence() {
    let sound = levels(1.0, &[(0.0, 0.3, 0.5), (0.32, 0.6, 0.5)]);
    let onsets = [onset(0.0, 1.0), onset(0.012, 0.9)];

    let found = slices(&onsets, &BlockLevels { levels: &sound, block: BLOCK }, 1.0);

    assert_eq!(spans(&found), [(0.0, 0.6, false)], "a dip of 20 ms does not end the slice");
}

#[test]
fn a_silent_sound_has_no_slices() {
    assert!(slices(&[], &BlockLevels { levels: &[0.0; 40], block: BLOCK }, 1.0).is_empty());
}
