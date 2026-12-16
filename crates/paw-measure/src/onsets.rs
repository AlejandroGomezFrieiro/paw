//! Onsets: the places in a sound where a new note or hit starts.
//!
//! [`OnsetFinder`] takes the sound in pieces of any length. It keeps one
//! small record for each hop of about 5 ms, so a long file needs little
//! memory. The method has two stages:
//!
//! 1. The spectral flux finds the hop of each onset. The flux of a frame is
//!    the sum of the rises of its magnitude spectrum against the frame
//!    before. A frame is an onset when its flux is the peak of its
//!    neighbors, rises above the mean flux around it (the adaptive
//!    threshold), and is no more than the range of the sensitivity below
//!    the strongest flux of the sound.
//! 2. The rise of the energy places the onset to the sample. The rise at a
//!    sample is the energy of the millisecond after it less the energy of
//!    the millisecond before it. The onset is the sample of the largest rise
//!    in the frame of the flux peak.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::sync::Arc;

use realfft::num_complex::Complex;
use realfft::{RealFftPlanner, RealToComplex};
use serde::Serialize;

/// A frame of 1024 samples at 48 kHz (21 ms), and the same time at the other rates.
const FRAME_SECONDS: f64 = 1024.0 / 48000.0;
/// Hops in a frame.
const HOPS_IN_FRAME: usize = 4;
/// The flux of an onset is the largest in this time before and after it.
const PEAK_SECONDS: f64 = 0.016;
/// The mean of the adaptive threshold is taken over this time before and after a frame.
const MEAN_BEFORE_SECONDS: f64 = 0.1;
const MEAN_AFTER_SECONDS: f64 = 0.07;
/// Two onsets closer than this are one onset: the stronger one stays.
const MIN_GAP_SECONDS: f64 = 0.03;
/// The two windows of energy of the rise.
const RISE_SECONDS: f64 = 0.001;
/// The range below the strongest onset that sensitivity 1 keeps.
const SENSITIVITY_RANGE_DB: f64 = 60.0;
/// The sensitivity when the caller gives none.
pub const DEFAULT_SENSITIVITY: f64 = 0.5;
/// A frame quieter than this (-70 dBFS, as a mean square) has no onset.
const SILENCE: f32 = 1e-7;

/// One onset: where it is, in seconds from the start of the sound, and its
/// strength, from 0 to 1, where 1 is the strongest onset of the sound.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Onset {
    pub at: f64,
    pub strength: f64,
}

/// What one frame keeps after its spectrum is gone.
#[derive(Clone, Copy)]
struct Frame {
    flux: f32,
    /// The mean square of the windowed frame.
    level: f32,
}

/// The sample of the largest rise of energy in one hop, and that rise.
#[derive(Clone, Copy)]
struct Rise {
    at: u64,
    value: f64,
}

/// The energy of the millisecond before and after each sample, as running sums.
struct RiseTracker {
    /// The squares of the last `2 * length` samples, as a ring.
    squares: Vec<f64>,
    length: usize,
    next: usize,
    /// The sum of the newest `length` squares, and of the `length` before them.
    after: f64,
    before: f64,
    /// The samples given so far.
    count: u64,
    hop: usize,
    /// The rises placed in the hop of `best`.
    in_hop: usize,
    best: Rise,
    hops: Vec<Rise>,
}

impl RiseTracker {
    fn new(length: usize, hop: usize) -> Self {
        Self {
            squares: vec![0.0; 2 * length],
            length,
            next: 0,
            after: 0.0,
            before: 0.0,
            count: 0,
            hop,
            in_hop: 0,
            best: Rise { at: 0, value: f64::NEG_INFINITY },
            hops: Vec::new(),
        }
    }

    fn push(&mut self, sample: f32) {
        let square = f64::from(sample) * f64::from(sample);
        let middle = if self.next < self.length { self.next + self.length } else { self.next - self.length };
        self.before += self.squares[middle] - self.squares[self.next];
        self.after += square - self.squares[middle];
        self.squares[self.next] = square;
        self.next = if self.next + 1 == self.squares.len() { 0 } else { self.next + 1 };
        self.count += 1;
        let Some(at) = self.count.checked_sub(self.length as u64) else { return };
        self.place(Rise { at, value: self.after - self.before });
    }

    /// Keep the largest rise of each hop. Of equal rises the later one
    /// stays: a click of one sample rises by the same amount in each sample
    /// of the millisecond before it.
    fn place(&mut self, rise: Rise) {
        if rise.value >= self.best.value {
            self.best = rise;
        }
        self.in_hop += 1;
        if self.in_hop == self.hop {
            self.hops.push(self.best);
            self.best.value = f64::NEG_INFINITY;
            self.in_hop = 0;
        }
    }

    /// The largest rise of each hop. The samples of the last millisecond
    /// rise against silence after the end.
    fn finish(&mut self) -> Vec<Rise> {
        for _ in 0..self.length {
            self.push(0.0);
        }
        if self.in_hop > 0 {
            self.hops.push(self.best);
        }
        std::mem::take(&mut self.hops)
    }
}

/// Finds the onsets of a sound given in pieces: [`push`](Self::push) each
/// piece, then [`finish`](Self::finish).
pub struct OnsetFinder {
    rate: f64,
    size: usize,
    hop: usize,
    fft: Arc<dyn RealToComplex<f32>>,
    window: Vec<f32>,
    /// The scale that makes a full-scale sine a magnitude of 1 in its bin.
    scale: f32,
    /// The sum of the squares of the window, for the level of a frame.
    window_power: f32,
    /// The samples of the next frame. It starts with zeros, so that the
    /// first frame ends one hop into the sound and an onset at its start counts.
    pending: Vec<f32>,
    input: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    /// The magnitudes of this frame and of the frame before, with a zero
    /// bin at each end for the maximum filter.
    magnitudes: Vec<f32>,
    previous: Vec<f32>,
    frames: Vec<Frame>,
    rises: RiseTracker,
}

impl OnsetFinder {
    pub fn new(sample_rate: f64) -> Self {
        let rate = sample_rate.max(1.0);
        let size = ((rate * FRAME_SECONDS) as usize).next_power_of_two().max(4 * HOPS_IN_FRAME);
        let hop = size / HOPS_IN_FRAME;
        let window: Vec<f32> = (0..size)
            .map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / size as f64).cos()) as f32)
            .collect();
        let scale = 2.0 / window.iter().sum::<f32>();
        let window_power = window.iter().map(|w| w * w).sum();
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(size);
        let input = fft.make_input_vec();
        let spectrum = fft.make_output_vec();
        let previous = vec![0.0; spectrum.len() + 2];
        let rise_length = ((rate * RISE_SECONDS).round() as usize).max(1);
        Self {
            rate,
            size,
            hop,
            fft,
            window,
            scale,
            window_power,
            pending: vec![0.0; size - hop],
            input,
            magnitudes: previous.clone(),
            spectrum,
            previous,
            frames: Vec::new(),
            rises: RiseTracker::new(rise_length, hop),
        }
    }

    /// Add the next piece of the sound. The two channels are mixed to one.
    pub fn push(&mut self, left: &[f32], right: &[f32]) {
        for (l, r) in left.iter().zip(right) {
            self.push_sample(0.5 * (l + r));
        }
    }

    fn push_sample(&mut self, sample: f32) {
        self.rises.push(sample);
        self.pending.push(sample);
        if self.pending.len() == self.size {
            self.frame();
            self.pending.drain(..self.hop);
        }
    }

    fn frame(&mut self) {
        for ((x, sample), w) in self.input.iter_mut().zip(&self.pending).zip(&self.window) {
            *x = sample * w;
        }
        let level = self.input.iter().map(|x| x * x).sum::<f32>() / self.window_power;
        self.fft
            .process(&mut self.input, &mut self.spectrum)
            .expect("an FFT frame of the planned length");
        for (magnitude, bin) in self.magnitudes[1..].iter_mut().zip(&self.spectrum) {
            *magnitude = bin.norm() * self.scale;
        }
        let flux = self.magnitudes[1..]
            .iter()
            .zip(self.previous.windows(3))
            .map(|(magnitude, before)| (magnitude - before[0].max(before[1]).max(before[2])).max(0.0))
            .sum();
        std::mem::swap(&mut self.magnitudes, &mut self.previous);
        self.frames.push(Frame { flux, level });
    }

    /// The onsets of the sound, in time order. `sensitivity` goes from 0
    /// (only the strongest onsets) to 1 (onsets down to 60 dB below the
    /// strongest). A value outside is taken as the nearest end.
    /// The onsets at a sensitivity `s` are the onsets at sensitivity 1
    /// whose strength is at least `10^(-3 s)`: a caller that changes the
    /// sensitivity often can measure once and filter.
    ///
    /// No frame reaches past the end of the sound: silence after the end
    /// would make the cut at the end look like an onset.
    pub fn finish(mut self, sensitivity: f64) -> Vec<Onset> {
        let rises = self.rises.finish();
        Picker::new(&self, sensitivity).pick(&self.frames, &rises)
    }
}

/// The choice of the frames that are onsets, from the flux of all frames.
struct Picker {
    rate: f64,
    hops_in_frame: usize,
    peak: usize,
    mean_before: usize,
    mean_after: usize,
    min_gap: u64,
    strongest: f32,
    floor: f32,
}

impl Picker {
    fn new(finder: &OnsetFinder, sensitivity: f64) -> Self {
        let hops = |seconds: f64| ((seconds * finder.rate / finder.hop as f64).round() as usize).max(1);
        let strongest = finder.frames.iter().map(|f| f.flux).fold(0.0, f32::max);
        let range_db = SENSITIVITY_RANGE_DB * sensitivity.clamp(0.0, 1.0);
        Self {
            rate: finder.rate,
            hops_in_frame: finder.size / finder.hop,
            peak: hops(PEAK_SECONDS),
            mean_before: hops(MEAN_BEFORE_SECONDS),
            mean_after: hops(MEAN_AFTER_SECONDS),
            min_gap: (MIN_GAP_SECONDS * finder.rate) as u64,
            strongest,
            floor: strongest * 10f64.powf(-range_db / 20.0) as f32,
        }
    }

    fn pick(&self, frames: &[Frame], rises: &[Rise]) -> Vec<Onset> {
        if self.strongest <= 0.0 {
            return Vec::new();
        }
        let sums: Vec<f64> = std::iter::once(0.0)
            .chain(frames.iter().scan(0.0, |sum, f| {
                *sum += f64::from(f.flux);
                Some(*sum)
            }))
            .collect();
        let mut found: Vec<(u64, f32)> = Vec::new();
        for (n, frame) in frames.iter().enumerate() {
            if !self.is_onset(frames, &sums, n, frame) {
                continue;
            }
            let Some(at) = self.place(n, rises) else { continue };
            match found.last_mut() {
                Some(last) if at.abs_diff(last.0) < self.min_gap => {
                    if frame.flux > last.1 {
                        *last = (at, frame.flux);
                    }
                }
                _ => found.push((at, frame.flux)),
            }
        }
        found.sort_by_key(|&(at, _)| at);
        found
            .into_iter()
            .map(|(at, flux)| Onset { at: at as f64 / self.rate, strength: f64::from(flux / self.strongest) })
            .collect()
    }

    fn is_onset(&self, frames: &[Frame], sums: &[f64], n: usize, frame: &Frame) -> bool {
        frame.flux >= self.floor
            && frame.level >= SILENCE
            && self.is_local_peak(frames, n, frame)
            && self.is_above_mean(frames, sums, n, frame)
    }

    /// No frame near `n` has more flux. Of equal neighbors the first is the peak.
    fn is_local_peak(&self, frames: &[Frame], n: usize, frame: &Frame) -> bool {
        let earlier = &frames[n.saturating_sub(self.peak)..n];
        let later = &frames[n + 1..(n + 1 + self.peak).min(frames.len())];
        earlier.iter().all(|f| f.flux < frame.flux) && later.iter().all(|f| f.flux <= frame.flux)
    }

    /// The adaptive threshold: the flux of `n` is above the mean flux around it.
    fn is_above_mean(&self, frames: &[Frame], sums: &[f64], n: usize, frame: &Frame) -> bool {
        let (from, to) = (n.saturating_sub(self.mean_before), (n + 1 + self.mean_after).min(frames.len()));
        let mean = (sums[to] - sums[from]) / (to - from) as f64;
        f64::from(frame.flux) > mean
    }

    /// The sample of the largest rise in the samples of frame `n`. Frame
    /// `n` ends at sample `(n + 1) * hop`, so it holds the hops from
    /// `n + 1 - hops_in_frame` to `n`.
    fn place(&self, n: usize, rises: &[Rise]) -> Option<u64> {
        let first = (n + 1).saturating_sub(self.hops_in_frame);
        let last = (n + 1).min(rises.len());
        rises.get(first..last)?.iter().max_by(|a, b| a.value.total_cmp(&b.value)).map(|rise| rise.at)
    }
}
