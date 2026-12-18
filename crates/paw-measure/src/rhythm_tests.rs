//! The onsets and the tempo of sounds that the tests make: clicks at known
//! samples, silence and a sine.
#![cfg_attr(test, expect(clippy::cast_possible_truncation, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_sign_loss, reason = "debt: pay down"))]

use crate::onsets::{Onset, OnsetFinder};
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
    let mut finder = OnsetFinder::new(rate);
    finder.push(sound, sound);
    finder.finish(sensitivity)
}

fn assert_at(found: &[Onset], expected: &[f64], what: &str) {
    let at: Vec<f64> = found.iter().map(|o| o.at).collect();
    assert_eq!(at.len(), expected.len(), "{what}: the onsets {at:?}, expected {expected:?}");
    for (got, want) in at.iter().zip(expected) {
        assert!((got - want).abs() < 0.001, "{what}: an onset at {got} s, expected {want} s within 1 ms");
    }
}

/// Steady clicks: the rate, the time of the first click in seconds and the tempo.
const STEADY: [(f64, f64, f64); 4] = [(48000.0, 0.0, 120.0), (44100.0, 0.0137, 120.0), (96000.0, 0.2503, 120.0), (48000.0, 0.05, 80.0)];

/// Sixteen clicks at `bpm`: the sound, and the times of the clicks in seconds.
fn steady_clicks(rate: f64, first: f64, bpm: f64) -> (Vec<f32>, Vec<f64>) {
    let starts: Vec<usize> = (0..16).map(|beat| ((first + 60.0 / bpm * f64::from(beat)) * rate).round() as usize).collect();
    let sound = clicks(rate, 12.5, &starts.iter().map(|&s| (s, 0.8)).collect::<Vec<_>>());
    (sound, starts.iter().map(|&s| s as f64 / rate).collect())
}

#[test]
fn clicks_at_a_steady_tempo_give_each_click_within_a_millisecond() {
    for (rate, first, bpm) in STEADY {
        let (sound, expected) = steady_clicks(rate, first, bpm);

        assert_at(&onsets(rate, &sound, 0.5), &expected, &format!("{rate} Hz, {bpm} BPM, first click at {first} s"));
    }
}

#[test]
fn the_tempo_of_clicks_at_a_steady_tempo_is_theirs_within_half_a_bpm() {
    for (rate, first, bpm) in STEADY {
        let (sound, expected) = steady_clicks(rate, first, bpm);
        let what = format!("{rate} Hz, {bpm} BPM, first click at {first} s");

        let tempo = estimate_tempo(&onsets(rate, &sound, 0.5), TempoRange::default()).expect("a tempo");
        assert!((tempo.bpm - bpm).abs() < 0.5, "{what}: {tempo:?}");
        assert!((tempo.first_beat - expected[0]).abs() < 0.001, "{what}: {tempo:?}");
        assert!(tempo.confidence > 0.9, "{what}: {tempo:?}");
    }
}

#[test]
fn a_steady_sound_has_an_onset_only_where_it_starts() {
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

/// A hit of noise that decays over about 0.3 s, as a snare drum does. The
/// noise is a linear congruential generator, so each run makes the same sound.
fn add_noise_hit(sound: &mut [f32], rate: f64, start: usize, seed: &mut u32) {
    for (i, sample) in sound[start..].iter_mut().take((0.3 * rate) as usize).enumerate() {
        *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = f64::from(*seed >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0;
        *sample += (0.5 * noise * (-(i as f64) / (0.06 * rate)).exp()) as f32;
    }
}

#[test]
fn the_noise_in_the_decay_of_a_hit_is_no_onset() {
    let rate = 48000.0;
    let starts: Vec<usize> = (0..8).map(|hit| 1000 + hit * 24000).collect();
    let mut sound = vec![0.0; 4 * 48000];
    let mut seed = 7;
    for &start in &starts {
        add_noise_hit(&mut sound, rate, start, &mut seed);
    }
    let expected: Vec<f64> = starts.iter().map(|&s| s as f64 / rate).collect();

    assert_at(&onsets(rate, &sound, 1.0), &expected, "hits of noise at sensitivity 1");
}

#[test]
fn the_onsets_of_a_sensitivity_are_those_of_sensitivity_1_that_are_strong_enough() {
    let rate = 48000.0;
    let mut sound = vec![0.0; 6 * 48000];
    let mut seed = 3;
    for (hit, db) in [0.0, -6.0, -14.0, -22.0, -31.0, -40.0, -52.0, -12.0, -27.0, -45.0].into_iter().enumerate() {
        add_click(&mut sound, rate, 2000 + hit * 14000, 0.8 * 10f64.powf(db / 20.0));
        add_noise_hit(&mut sound, rate, 9000 + hit * 14000, &mut seed);
    }
    let all = onsets(rate, &sound, 1.0);
    for sensitivity in [0.0, 0.2, 0.45, 0.7, 0.9] {
        let floor = 10f64.powf(-3.0 * sensitivity);
        let kept: Vec<Onset> = all.iter().filter(|o| o.strength >= floor).copied().collect();

        assert_eq!(onsets(rate, &sound, sensitivity), kept, "sensitivity {sensitivity}");
    }
}

#[test]
fn the_foot_of_a_hit_after_silence_is_its_first_sample_and_of_a_slow_attack_the_start_of_the_attack() {
    let rate = 48000.0;
    let mut sound = vec![0.0f32; 2 * 48000];
    add_click(&mut sound, rate, 12_000, 0.8);
    let swell = 48_000;
    for (i, sample) in sound[swell..swell + 9600].iter_mut().enumerate() {
        let rise = (i as f64 / 4800.0).min(1.0);
        *sample = (0.5 * rise * (std::f64::consts::TAU * 220.0 * i as f64 / rate).sin()) as f32;
    }

    let found = onsets(rate, &sound, 1.0);

    let swelled = found.iter().find(|onset| onset.at > 1.0).expect("an onset in the swell");
    assert!((found[0].foot - 12_000.0 / rate).abs() < 0.0005, "the click: {:?}", found[0]);
    assert!(swelled.at - swelled.foot > 0.01, "the swell rises before its onset: {swelled:?}");
    assert!((swelled.foot - swell as f64 / rate).abs() < 0.006, "the swell: {swelled:?}");
}

#[test]
fn the_foot_of_a_hit_in_the_decay_of_the_hit_before_is_after_that_hit() {
    let rate = 48000.0;
    let starts = [1000, 1000 + 6000];
    let mut sound = vec![0.0; 48000];
    let mut seed = 11;
    for &start in &starts {
        add_noise_hit(&mut sound, rate, start, &mut seed);
    }

    let found = onsets(rate, &sound, 1.0);

    assert_at(&found, &starts.map(|s| s as f64 / rate), "two hits of noise 125 ms apart");
    assert!(found[1].foot > found[0].at + 0.05, "the foot is in the decay of the first hit: {found:?}");
    assert!(found[1].foot <= found[1].at, "{found:?}");
}
