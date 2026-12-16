use proptest::prelude::*;

use super::*;

/// A note of a song of 48 beats: mostly on twelfths of a beat, and some a
/// little off them, under half a step of the grid of the weights (2^-20
/// beats), so that the grid puts the start on the twelfth or next to it.
/// Some notes are so short that the grid gives them no length.
fn note() -> impl Strategy<Value = Tone> {
    let pitch = prop_oneof![9 => 24..96u8, 1 => any::<u8>()];
    let jitter = prop_oneof![4 => Just(0.0), 1 => -4e-7..4e-7f64];
    let start = (0..48 * 12u32, jitter).prop_map(|(twelfths, jitter)| f64::from(twelfths) / 12.0 + jitter);
    let length = prop_oneof![1 => Just(1e-9), 8 => (1..96u32).prop_map(|twelfths| f64::from(twelfths) / 12.0)];
    (pitch, start, length).prop_map(|(pitch, start, length)| Tone { pitch, start, length })
}

/// The keys of a sort: any numbers, or a few keys far apart, so that many
/// items have one key and the keys share their low bits.
fn keys() -> impl Strategy<Value = Vec<u64>> {
    prop_oneof![
        proptest::collection::vec(any::<u64>(), 0..300),
        proptest::collection::vec((0..64u64).prop_map(|step| step << 18 | 1 << 63), 0..300),
    ]
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn the_sweep_gives_the_reading_of_each_window_alone_to_the_last_bit(
        notes in proptest::collection::vec(note(), 0..80),
        step in prop_oneof![Just(0.25), Just(1.0 / 3.0), Just(0.5), Just(1.0), Just(2.0)],
        bar in prop_oneof![Just(3.0), Just(4.0)],
    ) {
        let mut by_tone = notes.clone();
        by_tone.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)).then(a.length.total_cmp(&b.length)));
        let last = song_end(&notes);
        let mut reader = WindowReader::new(&notes, step);
        let windows: Vec<Evidence> = song_spans(step, last).map(|span| reader.read(&span)).collect();
        prop_assert_eq!(windows, reference::evidence(&by_tone, song_spans(step, last), step));
        let bars: Vec<f64> = (0u32..).map(|b| f64::from(b) * bar).take_while(|&start| start <= last + bar).collect();
        prop_assert_eq!(reader.bar_weights(&bars), reference::bar_weights(&by_tone, &bars));
    }

    #[test]
    fn the_rounding_is_the_rounding_of_the_standard_library(x in prop_oneof![
        any::<f64>(),
        (-1000..1000i32).prop_map(|halves| f64::from(halves) / 2.0),
        (-1000..1000i32, -2..=2i32).prop_map(|(halves, ulps)| f64::from_bits((f64::from(halves) / 2.0).to_bits().wrapping_add_signed(i64::from(ulps)))),
        -1.0..1.0f64,
    ]) {
        prop_assert_eq!(round(x).to_bits(), x.round().to_bits(), "{}", x);
    }

    #[test]
    fn a_sort_by_key_keeps_the_order_of_the_items_of_one_key(keys in keys()) {
        let mut items: Vec<(u64, usize)> = keys.into_iter().zip(0..).collect();
        let mut stable = items.clone();
        stable.sort_by_key(|item| item.0);
        sort_by_key(&mut items, |item| item.0);
        prop_assert_eq!(items, stable);
    }
}
