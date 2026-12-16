//! The tempo of a sound, from the intervals between its onsets.
//!
//! The method has three stages:
//!
//! 1. A histogram of the intervals between each onset and the onsets after
//!    it, each weighted by the strength of the two onsets, and smoothed.
//! 2. Each tempo of the range gets a score: the histogram at one, two,
//!    three and four beats, with weights 1, 1/2, 1/3 and 1/4. The tempo of
//!    the best score wins. The weights make a tempo that explains the short
//!    intervals win over half of it.
//! 3. A fit of the beat grid to the onsets near it gives the exact beat and
//!    the time of the first beat.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use serde::Serialize;

use crate::onsets::Onset;

/// The histogram has one bin for each millisecond.
const BINS_PER_SECOND: f64 = 1000.0;
/// The smoothing of the histogram, in bins: a deviation of 5 ms.
const SMOOTHING: f64 = 5.0;
/// The longest interval in the histogram, unless one beat of the slowest
/// tempo is longer.
const LONGEST_INTERVAL: f64 = 2.0;
/// The onsets after each onset that give an interval.
const NEIGHBORS: usize = 16;
/// The beats of the score.
const HARMONICS: [f64; 4] = [1.0, 2.0, 3.0, 4.0];
/// The step of the tempos that get a score.
const BPM_STEP: f64 = 0.1;
/// An onset is on the grid of the fit when it is this share of a beat from it.
const FIT_TOLERANCE: f64 = 0.1;
/// The confidence counts the onsets this share of a beat from a sixteenth note.
const GRID_TOLERANCE: f64 = 0.03;
const GRID_DIVISIONS: f64 = 4.0;

/// The tempos to look for, in beats per minute.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoRange {
    slowest: f64,
    fastest: f64,
}

impl TempoRange {
    /// A range from `slowest` to `fastest`, or `None` when it is empty or
    /// not finite and positive.
    pub fn new(slowest: f64, fastest: f64) -> Option<Self> {
        let valid = slowest.is_finite() && fastest.is_finite() && slowest > 0.0 && fastest > slowest;
        valid.then_some(Self { slowest, fastest })
    }

    pub fn slowest(&self) -> f64 {
        self.slowest
    }

    pub fn fastest(&self) -> f64 {
        self.fastest
    }
}

impl Default for TempoRange {
    fn default() -> Self {
        Self { slowest: 60.0, fastest: 200.0 }
    }
}

/// A tempo found in a sound.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Tempo {
    pub bpm: f64,
    /// From 0 to 1: the share of the onsets' strength that falls on the
    /// sixteenth notes of the tempo, above the share that onsets at random
    /// places give.
    pub confidence: f64,
    /// The first beat of the grid at or after the start of the sound, in seconds.
    pub first_beat: f64,
}

/// The tempo of the onsets in `range`, or `None` when fewer than three
/// onsets give no interval in it.
pub fn estimate_tempo(onsets: &[Onset], range: TempoRange) -> Option<Tempo> {
    if onsets.len() < 3 {
        return None;
    }
    let histogram = Histogram::of(onsets, range);
    let beat = best_beat(&histogram, range)?;
    let (beat, first) = fit_grid(onsets, beat, phase(onsets, beat));
    Some(Tempo {
        bpm: 60.0 / beat,
        confidence: confidence(onsets, beat, first),
        first_beat: first.rem_euclid(beat),
    })
}

struct Histogram(Vec<f64>);

impl Histogram {
    fn of(onsets: &[Onset], range: TempoRange) -> Self {
        let longest = LONGEST_INTERVAL.max(60.0 / range.slowest);
        let mut bins = vec![0.0; (longest * BINS_PER_SECOND) as usize + 2];
        for (i, a) in onsets.iter().enumerate() {
            for b in onsets[i + 1..].iter().take(NEIGHBORS) {
                let interval = b.at - a.at;
                if interval > longest {
                    break;
                }
                bins[(interval * BINS_PER_SECOND).round() as usize] += (a.strength * b.strength).sqrt();
            }
        }
        Self(smooth(&bins))
    }

    /// The histogram at `seconds`, between its bins.
    fn at(&self, seconds: f64) -> f64 {
        let x = seconds * BINS_PER_SECOND;
        let i = x.floor() as usize;
        let (Some(a), Some(b)) = (self.0.get(i), self.0.get(i + 1)) else { return 0.0 };
        let t = x - x.floor();
        a + (b - a) * t
    }
}

fn smooth(bins: &[f64]) -> Vec<f64> {
    let reach = (3.0 * SMOOTHING).ceil() as usize;
    let kernel: Vec<f64> = (0..=2 * reach)
        .map(|k| {
            let d = k as f64 - reach as f64;
            (-0.5 * (d / SMOOTHING).powi(2)).exp()
        })
        .collect();
    (0..bins.len())
        .map(|i| {
            kernel
                .iter()
                .enumerate()
                .filter_map(|(k, weight)| bins.get((i + k).checked_sub(reach)?).map(|v| v * weight))
                .sum()
        })
        .collect()
}

/// The length of the beat of the best score, in seconds.
fn best_beat(histogram: &Histogram, range: TempoRange) -> Option<f64> {
    let steps = ((range.fastest - range.slowest) / BPM_STEP).ceil() as usize;
    let score = |beat: f64| HARMONICS.iter().map(|m| histogram.at(m * beat) / m).sum::<f64>();
    (0..=steps)
        .map(|step| 60.0 / (range.slowest + step as f64 * BPM_STEP).min(range.fastest))
        .map(|beat| (beat, score(beat)))
        .filter(|&(_, score)| score > 0.0)
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(beat, _)| beat)
}

/// The time of a beat of the grid: the mean of the onsets' places in the
/// beat, as angles, weighted by strength.
fn phase(onsets: &[Onset], beat: f64) -> f64 {
    let (sin, cos) = onsets.iter().fold((0.0, 0.0), |(sin, cos), onset| {
        let angle = std::f64::consts::TAU * onset.at / beat;
        (sin + onset.strength * angle.sin(), cos + onset.strength * angle.cos())
    });
    f64::atan2(sin, cos) / std::f64::consts::TAU * beat
}

/// The beat and the time of a beat of the grid that fit the onsets near
/// the grid best: a weighted line through the onsets by their beat number.
fn fit_grid(onsets: &[Onset], mut beat: f64, mut first: f64) -> (f64, f64) {
    for _ in 0..2 {
        let near = onsets.iter().filter_map(|onset| {
            let n = ((onset.at - first) / beat).round();
            let off = onset.at - first - n * beat;
            (off.abs() < FIT_TOLERANCE * beat).then_some((n, onset.at, onset.strength))
        });
        let (mut w, mut wn, mut wt, mut wnn, mut wnt) = (0.0, 0.0, 0.0, 0.0, 0.0);
        for (n, t, weight) in near {
            w += weight;
            wn += weight * n;
            wt += weight * t;
            wnn += weight * n * n;
            wnt += weight * n * t;
        }
        let spread = w * wnn - wn * wn;
        if spread <= f64::EPSILON * w * wnn.max(1.0) {
            break;
        }
        beat = (w * wnt - wn * wt) / spread;
        first = (wt - beat * wn) / w;
    }
    (beat, first)
}

fn confidence(onsets: &[Onset], beat: f64, first: f64) -> f64 {
    let step = beat / GRID_DIVISIONS;
    let tolerance = GRID_TOLERANCE * beat;
    let chance = 2.0 * tolerance / step;
    let total: f64 = onsets.iter().map(|o| o.strength).sum();
    let on_grid: f64 = onsets
        .iter()
        .filter(|o| {
            let off = (o.at - first).rem_euclid(step);
            off.min(step - off) < tolerance
        })
        .map(|o| o.strength)
        .sum();
    if total <= 0.0 {
        return 0.0;
    }
    ((on_grid / total - chance) / (1.0 - chance)).clamp(0.0, 1.0)
}
