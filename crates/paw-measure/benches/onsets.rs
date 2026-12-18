//! What the onsets and the tempo of a long sound cost: a pattern of hits
//! at 120 BPM over a low tone, made here.
//!
//! `cargo bench -p paw-measure --bench onsets -- [minutes] [make-only]`
//! prints one JSON line: the onsets found and the tempo. With `make-only`
//! it makes the sound and does not measure it, so that a count of
//! instructions (`bench/profile/icount.py`) of the two runs gives the cost
//! of the measurement alone.

#![expect(clippy::cast_possible_truncation, reason = "a bench of whole numbers of samples")]
#![expect(clippy::cast_precision_loss, reason = "a bench of whole numbers of samples")]
#![expect(clippy::cast_sign_loss, reason = "a bench of whole numbers of samples")]

use paw_measure::{OnsetFinder, TempoRange, estimate_tempo};

const RATE: f64 = 48000.0;
/// The hits are eighth notes at 120 BPM.
const HIT_SECONDS: f64 = 0.25;

/// A noise burst of 30 ms at each eighth note, louder on the beats, over a
/// tone of 110 Hz. The noise is a linear congruential generator, so each
/// run makes the same sound.
fn sound(minutes: f64) -> Vec<f32> {
    let frames = (minutes * 60.0 * RATE) as usize;
    let hit = (HIT_SECONDS * RATE) as usize;
    let burst = (0.03 * RATE) as usize;
    let mut seed: u32 = 1;
    (0..frames)
        .map(|i| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = f64::from(seed >> 8) / f64::from(1u32 << 24) * 2.0 - 1.0;
            let (n, offset) = (i / hit, i % hit);
            let gain = if n % 2 == 0 { 0.6 } else { 0.2 };
            let hit = if offset < burst { gain * noise * (-(offset as f64) / (0.2 * burst as f64)).exp() } else { 0.0 };
            let tone = 0.1 * (std::f64::consts::TAU * 110.0 * i as f64 / RATE).sin();
            (hit + tone) as f32
        })
        .collect()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).filter(|a| a != "--bench").collect();
    let minutes: f64 = args.first().and_then(|a| a.parse().ok()).unwrap_or(10.0);
    let make_only = args.iter().any(|a| a == "make-only");
    let sound = std::hint::black_box(sound(minutes));
    if make_only {
        println!("{{\"minutes\":{minutes},\"frames\":{}}}", sound.len());
        return;
    }
    let mut finder = OnsetFinder::new(RATE);
    for piece in sound.chunks(1 << 16) {
        finder.push(piece, piece);
    }
    let onsets = finder.finish(0.5);
    let tempo = estimate_tempo(&onsets, TempoRange::default());
    let (bpm, confidence) = tempo.map_or((0.0, 0.0), |t| (t.bpm, t.confidence));
    println!("{{\"minutes\":{minutes},\"onsets\":{},\"bpm\":{bpm:.3},\"confidence\":{confidence:.3}}}", onsets.len());
}
