//! The onsets and the tempo of sounds that the tests make: clicks at known
//! samples, silence and a sine.
#![cfg_attr(test, expect(clippy::cast_possible_truncation, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_sign_loss, reason = "debt: pay down"))]

use crate::onsets::{Onset, find_onsets};
use crate::tempo::{TempoRange, estimate_tempo};

/// A click: 2 ms of a 3 kHz sine that decays, at `amplitude`.
fn add_click(sound: &mut [f32], rate: f64, start: usize, amplitude: f64) {
    let length = (0.002 * rate) as usize;
    for (i, sample) in sound[start..].iter_mut().take(length).enumerate() {
        let t = i as f64 / rate;
        *sample += (amplitude * (std::f64::consts::TAU * 3000.0 * t).cos() * (-t / 0.0005).exp()) as f32;
    }
}

/// A sound of `seconds` with a click at each of `clicks`: the sample of its
/// start and its amplitude.
fn clicks(rate: f64, seconds: f64, clicks: &[(usize, f64)]) -> Vec<f32> {
    let mut sound = vec![0.0; (seconds * rate) as usize];
    for &(start, amplitude) in clicks {
        add_click(&mut sound, rate, start, amplitude);
    }
    sound
}

fn onsets(rate: f64, sound: &[f32], sensitivity: f64) -> Vec<Onset> {
    find_onsets(rate, sound, sound, sensitivity)
}

fn assert_at(found: &[Onset], expected: &[f64], what: &str) {
    let at: Vec<f64> = found.iter().map(|o| o.at).collect();
    assert_eq!(at.len(), expected.len(), "{what}: the onsets {at:?}, expected {expected:?}");
    for (got, want) in at.iter().zip(expected) {
        assert!((got - want).abs() < 0.001, "{what}: an onset at {got} s, expected {want} s within 1 ms");
    }
}

#[test]
fn clicks_at_120_bpm_give_each_click_within_a_millisecond_and_a_tempo_of_120() {
    for (rate, first) in [(48000.0, 0.0), (44100.0, 0.0137), (96000.0, 0.2503)] {
        let starts: Vec<usize> = (0..16).map(|beat| ((first + 0.5 * f64::from(beat)) * rate).round() as usize).collect();
        let sound = clicks(rate, 8.5, &starts.iter().map(|&s| (s, 0.8)).collect::<Vec<_>>());
        let found = onsets(rate, &sound, 0.5);
        let expected: Vec<f64> = starts.iter().map(|&s| s as f64 / rate).collect();
        let what = format!("{rate} Hz, first click at {first} s");

        assert_at(&found, &expected, &what);
        let tempo = estimate_tempo(&found, TempoRange::default()).expect("a tempo");
        assert!((tempo.bpm - 120.0).abs() < 0.5, "{what}: {tempo:?}");
        assert!((tempo.first_beat - expected[0]).abs() < 0.001, "{what}: {tempo:?}");
        assert!(tempo.confidence > 0.9, "{what}: {tempo:?}");
    }
}

#[test]
fn silence_has_no_onset_and_a_sustained_sine_has_one_at_its_start() {
    let rate = 48000.0;
    let start = 12_345;
    let sine: Vec<f32> = (0..3 * 48000)
        .map(|i| if i < start { 0.0 } else { (0.25 * (std::f64::consts::TAU * 440.0 * f64::from(i - start) / rate).sin()) as f32 })
        .collect();
    let cases: [(&str, Vec<f32>, &[f64]); 2] =
        [("silence", vec![0.0; 3 * 48000], &[]), ("a sine", sine, &[f64::from(start) / rate])];
    for (what, sound, expected) in cases {
        assert_at(&onsets(rate, &sound, 1.0), expected, what);
    }
}

#[test]
fn a_lower_sensitivity_leaves_out_the_soft_clicks_of_a_pattern() {
    let rate = 48000.0;
    let soft = 10f64.powf(-24.0 / 20.0);
    let pattern: Vec<(usize, f64)> =
        (0..16).map(|i| (i * 12000 + 600, if i % 2 == 0 { 0.8 } else { 0.8 * soft })).collect();
    let sound = clicks(rate, 4.5, &pattern);
    let all: Vec<f64> = pattern.iter().map(|&(s, _)| s as f64 / rate).collect();
    let loud: Vec<f64> = all.iter().step_by(2).copied().collect();

    assert_at(&onsets(rate, &sound, 1.0), &all, "sensitivity 1 keeps hits 60 dB down");
    assert_at(&onsets(rate, &sound, 0.5), &all, "sensitivity 0.5 keeps hits 30 dB down");
    assert_at(&onsets(rate, &sound, 0.3), &loud, "sensitivity 0.3 keeps only hits 18 dB down");
}
