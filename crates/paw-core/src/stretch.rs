//! Time stretching and pitch shifting of recorded sound.
//!
//! A stretched clip does not stretch as it plays: the stretch of its file is
//! made once, here, on a worker thread (see `stretched.rs`), and the engine
//! plays the result sample for sample, as it plays any file.
//!
//! Two ways of stretching, both keeping the pitch:
//!
//! - [`Mode::Tonal`]: a phase vocoder with identity phase locking (Laroche
//!   and Dolson 1999): each spectral peak's phase moves on at its own
//!   frequency, and the bins around a peak keep their phase relation to
//!   it, which keeps a held note from sounding phasey. Across an onset it
//!   is not stretched at all, for a frame either side, and its phases start
//!   again from the input's, so that the attack lands on its sample, whole
//!   and with no echo before it (see [`Holds`]). Each frame is read at two
//!   lengths, a long one for the low band and a short one for the rest, so
//!   that the close tones of a chord stay apart (see "Close tones" below).
//!   Good for held and melodic sound at any ratio.
//! - [`Mode::Percussive`]: WSOLA, overlapping pieces of the input at its own
//!   speed, each placed where it continues the last one best. An onset is
//!   played once, whole and at the time it should be: the piece that holds
//!   it is placed so that it lands there, and the next one carries on from
//!   it without a jump. Good for drums and speech at modest ratios.
//!
//! [`Mode::Auto`] chooses by how many onsets the sound has a second, and by
//! how much like noise it is ([`choose`]).
//!
//! Stereo stays one image: the phases (for the vocoder) and the places
//! (for WSOLA) are worked out on the sum of the channels and applied to
//! both, so the same sound in both channels comes out the same in both.
//!
//! How long the result is, and where each moment of the input lands in it,
//! is a [`Warp`]: a sound at input frame `x` is at output frame
//! `warp(x)`, evenly `x * ratio`, or by parts stretched differently (warp
//! markers, a clip bent along the tempo). Both ways follow the warp as it
//! goes, frame by frame. A pitch shift is a stretch by the warp times the
//! shift, then a sinc resampling back by the shift. A shift can keep the
//! sound's formants ([`Params::formants`]): the vocoder then moves the
//! spectrum's envelope the other way first, so that the resampling puts it
//! back where it was (see [`Envelope`]).
//!
//! # Close tones
//!
//! A peak of the vocoder holds one tone only if the next tone is outside
//! the main lobe of the window, which for a Hann window is four bins wide
//! (Harris 1978, "On the use of windows for harmonic analysis with the
//! discrete Fourier transform"). Two tones in one lobe make one peak, and
//! identity locking turns them as one: the beat between them follows the
//! stretch, and the result has partials between them. Two lobes apart is
//! not enough either. The region of a peak (Laroche and Dolson 1999) holds
//! the sidelobe of the next tone, about -22 dB at 3.5 bins, and the
//! stretch moves that leak off its frequency. The leak falls under -40 dB
//! at about 7 bins. At 48 kHz a frame of 2048 has bins of 23 Hz, so 7 bins
//! are 164 Hz, but the tones of a chord under middle C are 30 to 60 Hz
//! apart: a minor triad at 220 Hz came out with only 13 dB between its
//! tones and what the stretch put between them.
//!
//! So the vocoder reads each frame at two lengths: 8192 (about 170 ms)
//! under [`CROSSOVER`] and 2048 (about 46 ms) over it, as multiresolution
//! sinusoidal models use longer frames for lower bands (Levine, Verma and
//! Smith 1998, "Multiresolution sinusoidal modeling for wideband audio
//! with modifications"). Tones 41 Hz apart are 7 bins apart in the long
//! frame. The short frame keeps the time detail over the crossover, where
//! the tones of a chord are further apart. These were measured and not
//! taken:
//!
//! - A narrower peak picker, one bin each side in place of two, as PhaVoRIT
//!   changes the width of its peak picking with the frequency (Karrer, Lee
//!   and Borchers 2006, "PhaVoRIT: a phase vocoder for real-time
//!   interactive time-stretching"). It leaves the triad as it was, because
//!   two tones in one lobe are one peak at any width.
//! - One long frame for all frequencies. Its holds, half a frame either
//!   side of an onset, no longer fit between onsets a quarter of a second
//!   apart at half the length, and it blurs a vibrato at all heights.
//! - A long frame of 4096. The tones of the triad are then 3.5 bins apart,
//!   and leak -22 dB between them.
//! - A length chosen region by region (Liuni, Röbel and others 2013,
//!   "Automatic adaptation of the time-frequency resolution for sound
//!   analysis and re-synthesis"), or a constant-Q transform (Schörkhuber,
//!   Klapuri and Sontacchi 2013, "Audio pitch shifting using the constant-Q
//!   transform"): much more code, for what two lengths chosen once for the
//!   whole sound do on these sounds.
//!
//! The two lengths and the crossover are chosen once for each sound, from
//! the tones that it holds ([`Layout`]). An analysis finds the held tones
//! of the sound and the closest two of them. Two tones need about 5.5 bins
//! between them. By default, the long frame is 8192 with the crossover at
//! 400 to 600 Hz, so it keeps apart tones 32 Hz apart, and the short frame
//! tones 128 Hz apart. Closer tones over the crossover move it up, by
//! octaves, to at most 1.6 to 2.4 kHz. Closer tones under it make the long
//! frame 16384, which keeps apart tones 16 Hz apart. A sound with no such
//! tones keeps the default, sample for sample.
//!
//! The analysis reads frames of 16384, and a frame that long also shows a
//! vibrato as tones: the swing of each harmonic has a peak at each end,
//! close to the ends of the swing of the next harmonic. A longer frame or
//! a higher crossover would blur that vibrato. So two tones count only
//! when all of these are true:
//!
//! - They are at least a semitone apart. Of peaks closer than that, only
//!   the loudest counts.
//! - The shortest frame that parts them shows both at once. The ends of the
//!   swings of two harmonics never sound at once, because the harmonics
//!   swing together.
//! - Two frames of the analysis in a row show them so.
//!
//! Two harmonics in a row of one note do not count either (see
//! [`one_series`]): the harmonics of a bass note are closer than the short
//! frame keeps apart, but a higher crossover would only blur its slides
//! and its vibrato.
//!
//! The cost of the long frame: it does about four times the work of the
//! short one at 8192 and eight times at 16384, and it follows a fast change
//! less well, so a vibrato of 5 Hz under the crossover comes out up to a
//! third deeper or a quarter shallower. Tones closer than about 16 Hz under
//! the crossover, or about 128 Hz over 2 kHz, still blur, and so do tones
//! less than a semitone apart.
//!
//! The long frame reaches 85 ms either side, past the hold of an onset,
//! which is half a short frame. A long frame centred before the hold is
//! still stretched, and puts the attack up to half its length early: a
//! pre-echo of the low band, -27 dB at 80 frames before a click. So while
//! the long frame reaches an onset, the short frame takes the whole low
//! band, and the attack comes out of the hold as it went in. Over one long
//! frame either side, the long frame takes the low band back. Its phases
//! follow those of the short frame meanwhile, so the two frames add up in
//! phase, and the low band is divided by the sum of its windows, which do
//! not add up to 1 while the share moves (see [`Bands`]). Close tones blur
//! for about a quarter of a second either side of each onset, and for
//! about half a second with a long frame of 16384.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_possible_wrap, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Result, bail};
use paw_engine::{AudioData, Sink};
use realfft::RealFftPlanner;
use realfft::num_complex::Complex;
use serde::{Deserialize, Serialize};

use crate::resample::Stream;
pub(crate) use crate::warp::Warp;

/// How a clip is stretched: see the module's description.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "StretchMode", description = "How an audio clip is stretched.")]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Auto,
    Tonal,
    Percussive,
}

impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Mode::Auto => "auto",
            Mode::Tonal => "tonal",
            Mode::Percussive => "percussive",
        }
    }
}

/// The shortest and longest a stretch can make a sound: a quarter to four
/// times as long. Past about 0.5 to 2 it is heard.
pub(crate) const RATIO_RANGE: (f64, f64) = (0.25, 4.0);

/// The furthest a pitch moves, in semitones, either way.
pub(crate) const PITCH_RANGE: f64 = 24.0;

/// Onsets a second from which [`Mode::Auto`] takes the sound for drums.
const PERCUSSIVE_DENSITY: f64 = 2.0;

/// The spectral flatness from which [`Mode::Auto`] takes the sound for
/// noise and clicks. A held tone or chord is far under 0.01, white noise or
/// a click near 1, and a sound with clicks or noise between quiet stretches
/// near 1 too.
const NOISE_FLATNESS: f64 = 0.25;

/// What [`Mode::Auto`] chooses for a sound: [`Mode::Percussive`] for a
/// sound with many onsets a second, or one with no tone in it (clicks,
/// noise), else [`Mode::Tonal`], which keeps the time of the onsets that
/// it has (see [`Holds`]).
///
/// # Errors
///
/// The measure of flatness fails (see [`flatness`]).
pub fn choose(data: &AudioData) -> Result<Mode> {
    let mono = mid([&data.channels[0], &data.channels[1]]);
    let onsets = onsets(&mono, data.sample_rate);
    // The first onset is the sound starting, which says nothing of it.
    let seconds = data.seconds().max(1e-9);
    let dense = (onsets.len().saturating_sub(1)) as f64 / seconds >= PERCUSSIVE_DENSITY;
    let noisy = flatness(&mono, data.sample_rate)? >= NOISE_FLATNESS;
    Ok(if dense || noisy {
        Mode::Percussive
    } else {
        Mode::Tonal
    })
}

/// How much like noise `mono` is, from 0 (pure tones) to 1 (white noise):
/// the geometric mean of its mean power spectrum over the arithmetic mean
/// (the spectral flatness), over 50 Hz to 16 kHz. Silence is 0. Each bin
/// has a floor 120 dB under the mean, so that one silent bin does not make
/// the whole sound a tone. An error of the FFT is an error.
fn flatness(mono: &[f32], rate: u32) -> Result<f64> {
    let n = frame_size(rate, 0.046);
    let window = hann(n);
    let fft = RealFftPlanner::<f32>::new().plan_fft_forward(n);
    let mut frame = vec![0.0f32; n];
    let mut spectrum = fft.make_output_vec();
    let mut power = vec![0.0f64; n / 2 + 1];
    let mut from = 0;
    while from < mono.len() {
        read(mono, from as i64, &mut frame);
        for (x, w) in frame.iter_mut().zip(&window) {
            *x *= w;
        }
        fft.process(&mut frame, &mut spectrum)
            .map_err(|e| anyhow::anyhow!("measuring flatness: {e}"))?;
        for (p, c) in power.iter_mut().zip(&spectrum) {
            *p += c.norm_sqr() as f64;
        }
        from += n / 2;
    }
    let bin = |hz: f64| ((hz * n as f64 / rate as f64) as usize).clamp(1, n / 2);
    let band = &power[bin(50.0)..bin(16_000.0)];
    let mean = band.iter().sum::<f64>() / band.len().max(1) as f64;
    if mean <= 0.0 {
        return Ok(0.0);
    }
    let floor = mean * 1e-12;
    let log_mean = band.iter().map(|p| (p + floor).ln()).sum::<f64>() / band.len() as f64;
    Ok(log_mean.exp() / mean)
}

/// What a sound is made into.
#[derive(Clone, Debug)]
pub struct Params {
    /// Where each moment goes, in seconds.
    pub(crate) warp: Warp,
    /// How much higher it plays.
    pub semitones: f64,
    pub mode: Mode,
    /// A shift keeps the formants where they were. Only the vocoder can:
    /// with this, it stretches whatever the mode.
    pub formants: bool,
}

impl Params {
    /// `ratio` times as long, `semitones` higher.
    pub fn even(ratio: f64, semitones: f64, mode: Mode) -> Self {
        Self {
            warp: Warp::even(ratio),
            semitones,
            mode,
            formants: false,
        }
    }
}

/// How many frames `frames` at `rate` make through `warp`.
pub(crate) fn length(frames: usize, rate: u32, warp: &Warp) -> usize {
    warp.in_frames(rate as f64)
        .forward(frames as f64)
        .round()
        .max(0.0) as usize
}

/// `data` made into what `params` say, kept where `sink` keeps it: a
/// growing sink ([`Sink::growing`]) of [`length`] frames can be played as
/// it fills. Gives up, with an error, once `cancel` is set.
pub fn render(
    data: &AudioData,
    params: &Params,
    sink: Sink,
    cancel: &AtomicBool,
) -> Result<AudioData> {
    params.warp.check()?;
    let semitones = params.semitones;
    if !semitones.is_finite() || semitones.abs() > PITCH_RANGE {
        bail!("a pitch shift is at most {PITCH_RANGE} semitones either way, not {semitones}");
    }
    let rate = data.sample_rate;
    let frames = data.frames();
    let wanted = length(frames, rate, &params.warp);
    let shift = (semitones / 12.0).exp2();
    let formants = (params.formants && semitones != 0.0).then_some(shift);
    let mode = match params.mode {
        _ if formants.is_some() => Mode::Tonal,
        Mode::Auto => choose(data)?,
        mode => mode,
    };
    let mut out = if semitones == 0.0 {
        Out::Sink(Box::new(sink))
    } else {
        // Made `shift` times longer still, then played back that much faster.
        Out::Resample(Box::new(Stream::new(1.0 / shift, rate, wanted, sink)?))
    };
    let map = params.warp.in_frames(rate as f64).scaled(shift);
    let length = map.forward(frames as f64).round().max(0.0) as usize;
    let input = [&data.channels[0][..], &data.channels[1][..]];
    match mode {
        Mode::Percussive => wsola(input, rate, &map, length, &mut out, cancel)?,
        _ => vocoder(input, rate, &map, length, formants, &mut out, cancel)?,
    }
    out.finish(rate, wanted)
}

/// Where the stretched sound goes as it is made.
enum Out {
    Sink(Box<Sink>),
    Resample(Box<Stream>),
}

impl Out {
    fn push(&mut self, left: &[f32], right: &[f32]) -> Result<()> {
        match self {
            Out::Sink(sink) => sink.push(left, Some(right)),
            Out::Resample(stream) => stream.push(left, right),
        }
    }

    fn finish(self, rate: u32, wanted: usize) -> Result<AudioData> {
        match self {
            Out::Sink(mut sink) => {
                if sink.frames() < wanted {
                    let silence = vec![0.0; wanted - sink.frames()];
                    sink.push(&silence, Some(&silence))?;
                }
                sink.finish(rate)
            }
            Out::Resample(stream) => stream.finish(),
        }
    }
}

/// Overlap-add of frames into the output, handing on each stretch of it
/// once no later frame can add to it.
struct Ola {
    acc: [Vec<f32>; 2],
    /// Output frame of `acc`'s first.
    base: usize,
    /// Frames the output has; what goes past is dropped.
    length: usize,
}

impl Ola {
    fn new(length: usize) -> Self {
        Self {
            acc: [Vec::new(), Vec::new()],
            base: 0,
            length,
        }
    }

    /// Add `frame` from output frame `at`, scaled by `scale`.
    fn add(&mut self, at: i64, frame: [&[f32]; 2], scale: f32) {
        for (i, (l, r)) in frame[0].iter().zip(frame[1]).enumerate() {
            let pos = at + i as i64;
            if pos < self.base as i64 || pos >= self.length as i64 {
                continue;
            }
            let k = pos as usize - self.base;
            if k >= self.acc[0].len() {
                self.acc[0].resize(k + 1, 0.0);
                self.acc[1].resize(k + 1, 0.0);
            }
            self.acc[0][k] += l * scale;
            self.acc[1][k] += r * scale;
        }
    }

    /// Hand on everything before output frame `to`.
    fn emit(&mut self, to: i64, out: &mut Out) -> Result<()> {
        let n = self.ready(to);
        if n > 0 {
            out.push(&self.acc[0][..n], &self.acc[1][..n])?;
            self.consume(n);
        }
        Ok(())
    }

    /// How many frames of `acc` come before output frame `to`, with `acc`
    /// made at least that long.
    fn ready(&mut self, to: i64) -> usize {
        let to = (to.max(0) as usize).min(self.length);
        let n = to.saturating_sub(self.base);
        if self.acc[0].len() < n {
            self.acc[0].resize(n, 0.0);
            self.acc[1].resize(n, 0.0);
        }
        n
    }

    /// Drops the first `n` frames of `acc`, once they are handed on.
    fn consume(&mut self, n: usize) {
        self.acc[0].drain(..n);
        self.acc[1].drain(..n);
        self.base += n;
    }
}

/// The overlap-add of the vocoder in two bands. In the high band only the
/// short frame sounds. Near an onset, the short frame and the long frame
/// share the low band (see [`short_shares`]), and the windows of the two
/// frames do not add up to 1 while the share moves from one to the other.
/// So the low band is divided by the sum of its windows, and keeps its
/// level.
struct Bands {
    high: Ola,
    low: Ola,
    /// The sum of the windows over the low band, in both channels.
    windows: Ola,
}

impl Bands {
    fn new(length: usize) -> Self {
        Self {
            high: Ola::new(length),
            low: Ola::new(length),
            windows: Ola::new(length),
        }
    }

    /// Adds the frame that `resolution` made last to the low band, from
    /// output frame `at`, with `share` of the low band.
    fn add_low(&mut self, at: i64, resolution: &Resolution, share: f32) {
        self.low.add(at, resolution.output(), resolution.scale);
        self.windows.add(at, [&resolution.squared, &resolution.squared], share);
    }

    /// Hand on everything before output frame `to`.
    fn emit(&mut self, to: i64, out: &mut Out) -> Result<()> {
        let n = self.high.ready(to);
        if n == 0 {
            return Ok(());
        }
        self.low.ready(to);
        self.windows.ready(to);
        for c in 0..2 {
            for ((high, low), sum) in self.high.acc[c][..n]
                .iter_mut()
                .zip(&self.low.acc[c][..n])
                .zip(&self.windows.acc[c][..n])
            {
                *high += if *sum > f32::EPSILON { low / sum } else { *low };
            }
        }
        out.push(&self.high.acc[0][..n], &self.high.acc[1][..n])?;
        self.high.consume(n);
        self.low.consume(n);
        self.windows.consume(n);
        Ok(())
    }
}

/// A periodic Hann window: copies of it `n / 2` apart add up to 1.
fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos()) as f32)
        .collect()
}

/// The power of two nearest `seconds` at `rate`.
fn frame_size(rate: u32, seconds: f64) -> usize {
    let n = (rate as f64 * seconds).max(64.0);
    1 << (n.log2().round() as u32)
}

/// Both channels added, at half level.
fn mid(input: [&[f32]; 2]) -> Vec<f32> {
    input[0]
        .iter()
        .zip(input[1])
        .map(|(l, r)| 0.5 * (l + r))
        .collect()
}

/// Copy `src[from..from + out.len()]` into `out`, with zeros outside `src`.
fn read(src: &[f32], from: i64, out: &mut [f32]) {
    for (i, o) in out.iter_mut().enumerate() {
        let pos = from + i as i64;
        *o = if pos >= 0 && (pos as usize) < src.len() {
            src[pos as usize]
        } else {
            0.0
        };
    }
}

/// Where sounds begin, as input frames, in order: where the energy of the
/// sound's changes (its high frequencies) jumps well above what it was
/// just before, at least 50 ms after the last onset.
pub(crate) fn onsets(mono: &[f32], rate: u32) -> Vec<usize> {
    let block = (rate as usize / 344).max(16);
    let energy: Vec<f64> = mono
        .chunks(block)
        .enumerate()
        .map(|(b, chunk)| {
            let mut prev = if b == 0 { 0.0 } else { mono[b * block - 1] };
            let mut e = 0.0f64;
            for x in chunk {
                e += ((x - prev) as f64).powi(2);
                prev = *x;
            }
            e
        })
        .collect();
    let loudest = energy.iter().cloned().fold(0.0, f64::max);
    if loudest <= 0.0 {
        return Vec::new();
    }
    // Quieter than this is too quiet to have onsets: 60 dB below the loudest.
    let floor = loudest * 1e-6;
    const HISTORY: usize = 16;
    let gap = (rate as f64 * 0.05 / block as f64).ceil() as usize;
    let mut out = Vec::new();
    let mut last: Option<usize> = None;
    for b in 0..energy.len() {
        let from = b.saturating_sub(HISTORY);
        let before = if b > from {
            energy[from..b].iter().sum::<f64>() / (b - from) as f64
        } else {
            0.0
        };
        if energy[b] > floor && energy[b] > 8.0 * before && last.is_none_or(|l| b >= l + gap) {
            // The block's first frame that holds the jump.
            let start = b * block;
            let end = (start + block).min(mono.len());
            let at = (start..end)
                .find(|&i| {
                    let prev = if i == 0 { 0.0 } else { mono[i - 1] };
                    ((mono[i] - prev) as f64).powi(2) * block as f64 > energy[b] * 0.25
                })
                .unwrap_or(start);
            out.push(at);
            last = Some(b);
        }
    }
    out
}

fn wrap(phase: f64) -> f64 {
    use std::f64::consts::{PI, TAU};
    phase - TAU * ((phase + PI) / TAU).floor()
}

/// The map that the vocoder follows: `map`, except across each onset that
/// it can hold, where it goes at the input's own speed and puts the onset
/// exactly where `map` puts it.
///
/// This is the transient handling of Bonada (2000, "Automatic technique in
/// frequency domain for near-lossless time-scale modification of audio"):
/// a frame that holds an onset is not stretched, and the stretch that it
/// does not do is done by the sound around it. A hold reaches half a frame
/// and one sample either side of the onset, so that no frame outside a hold
/// sees the onset.
///
/// The first frame in a hold starts its phases again from the input's
/// (Röbel 2003, "A new approach to transient processing in the phase
/// vocoder"). Each later frame in the hold moves on by the synthesis hop,
/// as the input does, so the phase advance gives back the input's own
/// phases and the frames add up to the input itself, onset included.
struct Holds {
    map: Warp,
    holds: Vec<Hold>,
    /// Output frames: the end of the map.
    length: f64,
}

/// One onset held: output frames `from..to` play the input at its own
/// speed, with input frame `onset` at output frame `place`.
struct Hold {
    onset: f64,
    place: f64,
    from: f64,
    to: f64,
}

impl Hold {
    /// The input frame that goes to output frame `y`, at the input's speed.
    fn input(&self, y: f64) -> f64 {
        self.onset + (y - self.place)
    }
}

impl Holds {
    /// The holds of `onsets` through `map`, `half` frames either side of
    /// each, in `length` output frames. A hold that ends within a frame of
    /// the sound's start or end goes on past it, so that no frame there
    /// sees its onset out of the hold.
    ///
    /// An onset is not held when its hold would overlap the last one, or
    /// when the sound between two holds would have to change its speed by
    /// more than half of the slowest speed of `map` there.
    fn new(map: &Warp, onsets: &[usize], half: f64, length: f64) -> Self {
        let mut holds = Self {
            map: map.clone(),
            holds: Vec::new(),
            length,
        };
        let frame = 2.0 * half;
        for &onset in onsets {
            let onset = onset as f64;
            let place = map.forward(onset);
            let mut hold = Hold {
                onset,
                place,
                from: place - half,
                to: place + half,
            };
            if hold.from < frame {
                hold.from = f64::NEG_INFINITY;
            }
            if hold.to > length - frame {
                hold.to = f64::INFINITY;
            }
            let fits = match holds.holds.last() {
                Some(last) => {
                    hold.from >= last.to && holds.gap_fits(holds.after(last), holds.before(&hold))
                }
                None => {
                    hold.from.is_infinite() || holds.gap_fits(holds.start(), holds.before(&hold))
                }
            };
            if fits {
                holds.holds.push(hold);
            }
        }
        while let Some(last) = holds.holds.last()
            && last.to.is_finite()
            && !holds.gap_fits(holds.after(last), holds.end())
        {
            holds.holds.pop();
        }
        holds
    }

    /// The sound's start and end, and the edges of a hold, as (output
    /// frame, input frame).
    fn start(&self) -> (f64, f64) {
        (0.0, self.map.inverse(0.0))
    }

    fn end(&self) -> (f64, f64) {
        (self.length, self.map.inverse(self.length))
    }

    fn before(&self, hold: &Hold) -> (f64, f64) {
        (hold.from, hold.input(hold.from))
    }

    fn after(&self, hold: &Hold) -> (f64, f64) {
        (hold.to, hold.input(hold.to))
    }

    /// How far from the map an edge is, in input frames.
    fn offset(&self, (y, x): (f64, f64)) -> f64 {
        x - self.map.inverse(y)
    }

    /// Whether the sound from edge `a` to edge `b` can go from the one's
    /// offset to the other's and keep close enough to the map's speed.
    fn gap_fits(&self, a: (f64, f64), b: (f64, f64)) -> bool {
        let span = b.0 - a.0;
        let fastest = self
            .map
            .fastest_between(self.map.inverse(a.0), self.map.inverse(b.0));
        span > 0.0 && (self.offset(b) - self.offset(a)).abs() / span <= 0.5 / fastest
    }

    /// The hold that output frame `y` is in, by its index.
    fn at(&self, y: f64) -> Option<usize> {
        let i = self.holds.partition_point(|h| h.to <= y);
        self.holds.get(i).filter(|h| h.from <= y).map(|_| i)
    }

    /// The input frame that goes to output frame `y`. Between two holds the
    /// offset from the map moves evenly from the one's to the other's.
    fn inverse(&self, y: f64) -> f64 {
        let i = self.holds.partition_point(|h| h.to <= y);
        let next = self.holds.get(i);
        if let Some(hold) = next.filter(|h| h.from <= y) {
            return hold.input(y);
        }
        let a = i
            .checked_sub(1)
            .map_or(self.start(), |j| self.after(&self.holds[j]));
        let b = next.map_or(self.end(), |h| self.before(h));
        let t = if b.0 > a.0 {
            ((y - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let (from, to) = (self.offset(a), self.offset(b));
        self.map.inverse(y) + from + (to - from) * t
    }
}

/// The phase vocoder (see the module's description), following `map` (in
/// frames). With `formants`, the shift that will follow, it moves each
/// frame's spectral envelope by the inverse of the shift.
///
/// Each frame is two frames of one centre: a short one for the high band
/// and a long one for the low band ([`Resolution`]). Both read the input at
/// the same place, move on by the same hop, and start their phases again
/// at the same frames, so that a partial in the band where they cross comes
/// out with one phase from both. Near an onset the short frame takes the
/// low band too (see [`short_shares`]). Frame `m` is centred at output frame
/// `m * hop + hop - long / 2`, so that the first output frames have every
/// frame over them that later ones have.
fn vocoder(
    input: [&[f32]; 2],
    rate: u32,
    map: &Warp,
    length: usize,
    formants: Option<f64>,
    out: &mut Out,
    cancel: &AtomicBool,
) -> Result<()> {
    let mono = mid(input);
    let short = frame_size(rate, SHORT_FRAME);
    let layout = Layout::of(&mono, rate, cancel)?;
    let long = layout.long;
    let hop = short / 8;
    let mut planner = RealFftPlanner::<f32>::new();
    let mut resolutions = [
        Resolution::new(&mut planner, short, hop, rate, layout.crossover, formants),
        Resolution::new(&mut planner, long, hop, rate, layout.crossover, formants),
    ];
    let onsets = onsets(&mono, rate);
    let mut next_onset = 0;
    let holds = Holds::new(map, &onsets, (short / 2 + 1) as f64, length as f64);
    let mut last_hold = None;
    let mut bands = Bands::new(length);
    let mut last_centre: Option<i64> = None;
    let mut last_onset_centre = f64::NEG_INFINITY;
    let reach = (long / 2) as i64;
    let synthesis_centres: Vec<i64> = (0..)
        .map(|m| m * hop as i64 + hop as i64 - reach)
        .take_while(|c| c - reach < length as i64)
        .collect();
    let centres: Vec<f64> = synthesis_centres.iter().map(|&c| holds.inverse(c as f64)).collect();
    let shares = short_shares(&centres, &onsets, reach as f64, long / hop);

    for (m, (&synthesis_centre, &centre)) in synthesis_centres.iter().zip(&centres).enumerate() {
        if m % 64 == 0 && cancel.load(Ordering::Relaxed) {
            bail!("cancelled");
        }
        let a_centre = centre.round() as i64;
        let a_hop = last_centre.map(|c| (a_centre - c) as f64);
        let hold = holds.at(synthesis_centre as f64);
        let mut reset = a_hop.is_none_or(|h| h <= 0.0) || (hold.is_some() && hold != last_hold);
        last_hold = hold;
        while next_onset < onsets.len() && (onsets[next_onset] as f64) <= centre {
            reset |= onsets[next_onset] as f64 > last_onset_centre;
            next_onset += 1;
        }
        last_onset_centre = centre;
        let advance = a_hop.filter(|_| !reset);
        let near = shares[m];

        for resolution in &mut resolutions {
            resolution.analyse(input, a_centre - (resolution.n / 2) as i64)?;
            resolution.advance(advance, hop as f64);
        }
        let [short_frame, long_frame] = &mut resolutions;
        let at = |n: usize| synthesis_centre - (n / 2) as i64;
        short_frame.synthesize(|s| 1.0 - s)?;
        bands.high.add(at(short), short_frame.output(), short_frame.scale);
        if near > 0.0 {
            long_frame.follow(short_frame);
            short_frame.synthesize(|s| near * s)?;
            bands.add_low(at(short), short_frame, near);
        }
        if near < 1.0 {
            long_frame.synthesize(|s| (1.0 - near) * s)?;
            bands.add_low(at(long), long_frame, 1.0 - near);
        }
        last_centre = Some(a_centre);
        bands.emit(synthesis_centre + hop as i64 - reach, out)?;
    }
    bands.emit(length as i64, out)
}

/// The length of the short frame of the vocoder, in seconds: about 46 ms,
/// 2048 frames at 44.1 and 48 kHz.
const SHORT_FRAME: f64 = 0.046;

/// The length of the long frame of the vocoder, in seconds: about 170 ms,
/// 8192 frames at 44.1 and 48 kHz.
const LONG_FRAME: f64 = 0.17;

/// The longest that the long frame of the vocoder gets for a sound with
/// close tones, in seconds: about 340 ms, 16384 frames at 44.1 and 48 kHz.
const LONGEST_FRAME: f64 = 0.34;

/// How many bins of a frame apart two tones must be for the vocoder to keep
/// them apart. Closer tones come out with more than -40 dB of their power
/// between them at half or twice the length: measured on two sines, near
/// 200 Hz in the long frame and near 1 kHz in the short one.
const CLOSE_BINS: f64 = 5.5;

/// Tones closer than this many bins of the longest frame stay as they are:
/// no frame of the vocoder keeps them apart, and the analysis, which reads
/// frames of that length, does not find them reliably.
const UNRESOLVED_BINS: f64 = 4.0;

/// How far apart two peaks must be to count as two tones, as a ratio of
/// their frequencies: a little under a semitone. A vibrato spreads one tone
/// into peaks closer than that, and so does a note with two tones a little
/// out of tune, which the vocoder turns as one tone. Of such peaks only the
/// loudest counts (see [`tone_peaks`]).
const SEPARATE_TONES: f64 = 1.055;

/// How far [`CROSSOVER`] moves up for close tones over it, as factors: at
/// most to 1.6 to 2.4 kHz. Higher, the long frame would blur the fast
/// changes of most of what is heard.
const CROSSOVER_STEPS: [f64; 3] = [1.0, 2.0, 4.0];

/// The long frame of the vocoder and the crossover, chosen for one sound.
/// The default is [`LONG_FRAME`] and [`CROSSOVER`]. A sound with close tones
/// that the default blurs gets a higher crossover, a longer long frame, or
/// both (see [`Layout::for_pairs`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    /// The length of the long frame, in frames.
    long: usize,
    /// Where the long frame gives way to the short one, in Hz.
    crossover: (f64, f64),
}

impl Layout {
    /// The layout for `mono` at `rate`, from its neighboring tones (see
    /// [`neighboring_tones`]).
    ///
    /// # Errors
    ///
    /// The transform of the analysis fails, or `cancel` is set.
    fn of(mono: &[f32], rate: u32, cancel: &AtomicBool) -> Result<Self> {
        Ok(Self::for_pairs(&neighboring_tones(mono, rate, cancel)?, rate))
    }

    /// The layout that keeps apart each pair of tones in `pairs` (lower and
    /// upper, in Hz) that some layout keeps apart:
    ///
    /// 1. The crossover moves up by [`CROSSOVER_STEPS`] until the long frame
    ///    takes each pair that the short frame cannot keep apart.
    /// 2. The long frame doubles, up to [`LONGEST_FRAME`], until it keeps
    ///    apart each pair that it takes.
    ///
    /// The long frame takes a pair when the upper tone is under the middle
    /// of the crossover. A pair over the middle of the highest crossover, or
    /// closer than [`UNRESOLVED_BINS`], changes nothing. With no pair to
    /// keep apart, the layout is the default.
    fn for_pairs(pairs: &[(f64, f64)], rate: u32) -> Self {
        let hz = f64::from(rate);
        let short = frame_size(rate, SHORT_FRAME);
        let longest = frame_size(rate, LONGEST_FRAME);
        let apart = |n: usize, (lower, upper): (f64, f64)| upper - lower >= CLOSE_BINS * hz / n as f64;
        let resolved: Vec<(f64, f64)> = pairs
            .iter()
            .copied()
            .filter(|(lower, upper)| upper - lower >= UNRESOLVED_BINS * hz / longest as f64)
            .collect();
        let middle = (CROSSOVER.0 + CROSSOVER.1) / 2.0;
        let taken = |step: f64, upper: f64| upper <= middle * step;
        let highest = CROSSOVER_STEPS[CROSSOVER_STEPS.len() - 1];
        let step = CROSSOVER_STEPS
            .into_iter()
            .find(|&step| {
                resolved
                    .iter()
                    .filter(|&&pair| !apart(short, pair) && taken(highest, pair.1))
                    .all(|&(_, upper)| taken(step, upper))
            })
            .unwrap_or(highest);
        let mut long = frame_size(rate, LONG_FRAME);
        while long < longest
            && resolved
                .iter()
                .any(|&pair| taken(step, pair.1) && !apart(long, pair))
        {
            long *= 2;
        }
        Self {
            long,
            crossover: (CROSSOVER.0 * step, CROSSOVER.1 * step),
        }
    }
}

/// Each two neighboring tones of `mono` at `rate`, as (lower, upper) in
/// Hz, in frames of [`LONGEST_FRAME`], half a frame apart. A tone is a peak
/// of the frame (see [`tone_peaks`]) that the frame before has too, within
/// one bin, so that a held tone counts and noise and attacks do not. Two
/// tones count when they are not two harmonics of one note (see
/// [`one_series`]), and when they sound at once (see [`Glance`]) in this
/// frame and in the frame before.
///
/// # Errors
///
/// A transform fails, or `cancel` is set.
fn neighboring_tones(mono: &[f32], rate: u32, cancel: &AtomicBool) -> Result<Vec<(f64, f64)>> {
    let n = frame_size(rate, LONGEST_FRAME);
    let bin = f64::from(rate) / n as f64;
    let mut planner = RealFftPlanner::<f32>::new();
    let mut frame = Glance::new(&mut planner, n);
    let mut glances: Vec<Glance> = std::iter::successors(Some(n / 2), |m| Some(m / 2))
        .take_while(|&m| m >= 256)
        .map(|m| Glance::new(&mut planner, m))
        .collect();
    let (mut peaks, mut last_peaks) = (Vec::new(), Vec::new());
    let (mut at_once, mut last_at_once) = (Vec::new(), Vec::new());
    let mut pairs = Vec::new();
    let mut from = 0;
    while from < mono.len() {
        if cancel.load(Ordering::Relaxed) {
            bail!("cancelled");
        }
        frame.read(mono, from as i64)?;
        tone_peaks(&frame.power, &mut peaks);
        let tones: Vec<f64> = peaks
            .iter()
            .filter(|p| last_peaks.iter().any(|q: &f64| (*p - q).abs() <= 1.0))
            .map(|p| p * bin)
            .collect();
        let centre = (from + n / 2) as i64;
        for pair in tones.windows(2) {
            let (lower, upper) = (pair[0], pair[1]);
            if one_series(&tones, lower, upper) {
                continue;
            }
            let shortest = glances
                .iter_mut()
                .rfind(|g| upper - lower >= UNRESOLVED_BINS * f64::from(rate) / g.n as f64);
            let seen = match shortest {
                Some(glance) => glance.sound_at_once(mono, centre, rate, lower, upper)?,
                None => true,
            };
            if seen {
                at_once.push((lower, upper));
            }
        }
        let near = |a: f64, b: f64| (a - b).abs() <= bin;
        pairs.extend(
            at_once
                .iter()
                .filter(|&&(l, u)| last_at_once.iter().any(|&(m, v)| near(l, m) && near(u, v))),
        );
        std::mem::swap(&mut peaks, &mut last_peaks);
        std::mem::swap(&mut at_once, &mut last_at_once);
        at_once.clear();
        from += n / 2;
    }
    Ok(pairs)
}

/// How far from a harmonic of a series a tone can be and still count as
/// that harmonic, as a share of the spacing of the series.
const SERIES_TOLERANCE: f64 = 0.1;

/// The highest harmonic of a series that must sound for the series to
/// count as one note.
const SERIES_LOW_HARMONIC: f64 = 4.0;

/// Whether `lower` and `upper` Hz are two harmonics in a row of one note
/// whose other harmonics sound in `tones`: `lower` is a multiple of the
/// spacing of the two, and a tone other than these two is one of the
/// first [`SERIES_LOW_HARMONIC`] harmonics of that spacing. The harmonics
/// of a low note are closer than the short frame keeps apart, but they
/// keep their phase relation through the stretch as one note, so they do
/// not change the layout. Two notes a step apart are not one series:
/// their spacing has no harmonic that sounds under them.
fn one_series(tones: &[f64], lower: f64, upper: f64) -> bool {
    let spacing = upper - lower;
    let on_series = |f: f64| {
        let harmonic = (f / spacing).round();
        harmonic >= 1.0 && (f - harmonic * spacing).abs() <= SERIES_TOLERANCE * spacing
    };
    on_series(lower)
        && tones.iter().any(|&f| {
            f < lower && (f / spacing).round() <= SERIES_LOW_HARMONIC && on_series(f)
        })
}

/// The power spectrum of one frame of `n` of a sound, read through a Hann
/// window: the frames of the analysis, and the shorter frames that check
/// whether two tones of a long frame sound at once (see "Close tones" in
/// the module's description).
struct Glance {
    n: usize,
    window: Vec<f32>,
    fft: Arc<dyn realfft::RealToComplex<f32>>,
    frame: Vec<f32>,
    spectrum: Vec<Complex<f32>>,
    power: Vec<f64>,
    /// The input frame where the frame in `power` starts.
    start: Option<i64>,
}

impl Glance {
    fn new(planner: &mut RealFftPlanner<f32>, n: usize) -> Self {
        let fft = planner.plan_fft_forward(n);
        Self {
            n,
            window: hann(n),
            frame: vec![0.0; n],
            spectrum: fft.make_output_vec(),
            power: vec![0.0; n / 2 + 1],
            start: None,
            fft,
        }
    }

    /// Reads the frame of `mono` from input frame `start` into `power`.
    fn read(&mut self, mono: &[f32], start: i64) -> Result<()> {
        read(mono, start, &mut self.frame);
        for (x, w) in self.frame.iter_mut().zip(&self.window) {
            *x *= w;
        }
        self.fft
            .process(&mut self.frame, &mut self.spectrum)
            .map_err(|e| anyhow::anyhow!("finding the tones to stretch: {e}"))?;
        for (p, c) in self.power.iter_mut().zip(&self.spectrum) {
            *p = f64::from(c.norm_sqr());
        }
        self.start = Some(start);
        Ok(())
    }

    /// Whether the frame centred at input frame `centre` has a peak within a
    /// bin of `lower` Hz and one within a bin of `upper` Hz.
    fn sound_at_once(&mut self, mono: &[f32], centre: i64, rate: u32, lower: f64, upper: f64) -> Result<bool> {
        let start = centre - (self.n / 2) as i64;
        if self.start != Some(start) {
            self.read(mono, start)?;
        }
        let bins = self.n as f64 / f64::from(rate);
        Ok(self.has_peak_near(lower * bins) && self.has_peak_near(upper * bins))
    }

    /// Whether the loudest bin within a bin of `at` is at least as loud as
    /// the two bins on each side, as the peaks of [`tone_peaks`] are: a
    /// sidelobe of a tone further away is not.
    fn has_peak_near(&self, at: f64) -> bool {
        let last = self.power.len() - 1;
        let k = (at.round() as usize).clamp(1, last - 1);
        let loudest = (k - 1..=k + 1)
            .max_by(|a, b| self.power[*a].total_cmp(&self.power[*b]))
            .unwrap_or(k);
        let around = loudest.saturating_sub(2)..=(loudest + 2).min(last);
        around.into_iter().all(|j| self.power[loudest] >= self.power[j])
    }
}

/// How loud a tone must be, as a share of the power of the loudest bin of
/// its frame: 40 dB under it.
const TONE_FLOOR: f64 = 1e-4;

/// How far a tone stands over the geometric mean of the power of the bins
/// around it, as a ratio of power: 20 dB. The loudest bin of white noise in
/// a frame of 8192 bins stands about 12 dB over that mean.
const TONE_PROMINENCE: f64 = 100.0;

/// The bins on each side of a peak that [`TONE_PROMINENCE`] is measured on.
const TONE_SURROUND: usize = 32;

/// Puts into `peaks` the peaks of `power` that stand out as tones, in order,
/// as fractional bins: each at least as loud as the two bins on each side,
/// over [`TONE_FLOOR`] and [`TONE_PROMINENCE`], with no louder peak less
/// than [`SEPARATE_TONES`] from it. A peak's place between bins is the top
/// of the parabola through the logarithms of it and its two neighbors.
fn tone_peaks(power: &[f64], peaks: &mut Vec<f64>) {
    peaks.clear();
    let loudest = power.iter().copied().fold(0.0, f64::max);
    if loudest <= 0.0 {
        return;
    }
    let tiny = loudest * 1e-12;
    let log: Vec<f64> = power.iter().map(|p| (p + tiny).ln()).collect();
    let mut sums = Vec::with_capacity(log.len() + 1);
    sums.push(0.0);
    for l in &log {
        sums.push(sums[sums.len() - 1] + l);
    }
    let floor = loudest * TONE_FLOOR;
    let prominence = TONE_PROMINENCE.ln();
    let mut candidates = Vec::new();
    for k in 2..power.len().saturating_sub(2) {
        let p = power[k];
        if p < floor || (k - 2..=k + 2).any(|j| power[j] > p) {
            continue;
        }
        let (from, to) = (k.saturating_sub(TONE_SURROUND), (k + TONE_SURROUND + 1).min(log.len()));
        let around = (sums[to] - sums[from]) / (to - from) as f64;
        if log[k] - around < prominence {
            continue;
        }
        let (a, b, c) = (log[k - 1], log[k], log[k + 1]);
        let curve = a - 2.0 * b + c;
        let offset = if curve < 0.0 { 0.5 * (a - c) / curve } else { 0.0 };
        candidates.push((k as f64 + offset, p));
    }
    let louder_near = |&(at, p): &(f64, f64)| {
        candidates
            .iter()
            .any(|&(other, q)| q > p && at.max(other) / at.min(other) < SEPARATE_TONES)
    };
    peaks.extend(candidates.iter().filter(|c| !louder_near(c)).map(|&(at, _)| at));
}

/// Where the long frame of the vocoder gives way to the short one, in Hz,
/// unless the sound has close tones over it (see [`Layout`]): below the
/// first only the long frame sounds, above the second only the short one.
/// The long frame reaches up to where the tones of a chord in a low or
/// middle register are closer than the short frame can tell apart.
const CROSSOVER: (f64, f64) = (400.0, 600.0);

/// The share of the long frame at `frequency` Hz, from 1 under the
/// `crossover` to 0 over it along a raised cosine, so that the shares of
/// the two frames always add up to 1.
fn long_share(frequency: f64, crossover: (f64, f64)) -> f32 {
    let (from, to) = crossover;
    let t = ((frequency - from) / (to - from)).clamp(0.0, 1.0);
    (0.5 + 0.5 * (std::f64::consts::PI * t).cos()) as f32
}

/// How much of the low band the short frame takes from the long one, from
/// 0 to 1, in each frame of input centre `centres`. The long frame reaches
/// `reach` input frames to each side, so near an onset it would read the
/// attack while the frame is still stretched, and put it up to half its
/// length early, before the onset (pre-echo). So in each frame where the
/// long frame reaches an onset, the short frame takes all of the low band,
/// and in the hold (see [`Holds`]) the attack comes out as it went in.
/// Over the `ramp` frames to each side, the long frame takes the low band
/// back along a raised cosine.
fn short_shares(centres: &[f64], onsets: &[usize], reach: f64, ramp: usize) -> Vec<f32> {
    let mut next = 0;
    let mut since = vec![usize::MAX; centres.len()];
    let mut last = None;
    for (m, &centre) in centres.iter().enumerate() {
        while next < onsets.len() && (onsets[next] as f64) < centre - reach {
            next += 1;
        }
        if onsets.get(next).is_some_and(|&o| (o as f64 - centre).abs() < reach) {
            last = Some(m);
        }
        since[m] = last.map_or(usize::MAX, |l| m - l);
    }
    let mut until = usize::MAX;
    for m in (0..centres.len()).rev() {
        until = if since[m] == 0 { 0 } else { until.saturating_add(1) };
        since[m] = since[m].min(until);
    }
    since
        .iter()
        .map(|&d| {
            let t = (d as f64 / ramp as f64).min(1.0);
            (0.5 + 0.5 * (std::f64::consts::PI * t).cos()) as f32
        })
        .collect()
}

/// One frame size of the vocoder: its window and transforms, the state that
/// its phases carry from frame to frame, and the share of each bin that it
/// gives the output.
struct Resolution {
    n: usize,
    window: Vec<f32>,
    forward: Arc<dyn realfft::RealToComplex<f32>>,
    inverse: Arc<dyn realfft::ComplexToReal<f32>>,
    frame: Vec<f32>,
    /// The left and right spectra of the frame.
    spectra: [Vec<Complex<f32>>; 2],
    /// The spectrum of a channel on its way to the output.
    work: Vec<Complex<f32>>,
    outs: [Vec<f32>; 2],
    /// The magnitude and phase of each bin of the frame (see
    /// [`Self::analyse`]), the phase of the last frame, and the phase that
    /// each bin gets in the output.
    magnitude: Vec<f32>,
    phase: Vec<f64>,
    last_phase: Vec<f64>,
    synth: Vec<f64>,
    peaks: Vec<usize>,
    /// The largest of `magnitude`.
    loudest: f32,
    /// The share of the long frame at the frequency of each bin (see
    /// [`long_share`]).
    share: Vec<f32>,
    /// What the frames are scaled by in the overlap-add: Hann windows
    /// applied twice, one hop apart, add up to 3/8 of `n` over the hop, and
    /// the inverse transform scales by `n`.
    scale: f32,
    /// The window applied twice, over that sum: what one frame adds to the
    /// sum of the windows.
    squared: Vec<f32>,
    envelope: Option<Envelope>,
}

impl Resolution {
    fn new(
        planner: &mut RealFftPlanner<f32>,
        n: usize,
        hop: usize,
        rate: u32,
        crossover: (f64, f64),
        formants: Option<f64>,
    ) -> Self {
        let bins = n / 2 + 1;
        let forward = planner.plan_fft_forward(n);
        let inverse = planner.plan_fft_inverse(n);
        let overlap = 3.0 * n as f32 / (8.0 * hop as f32);
        let window = hann(n);
        Self {
            n,
            squared: window.iter().map(|w| w * w / overlap).collect(),
            window,
            frame: vec![0.0; n],
            spectra: std::array::from_fn(|_| forward.make_output_vec()),
            work: forward.make_output_vec(),
            outs: [vec![0.0; n], vec![0.0; n]],
            magnitude: vec![0.0; bins],
            phase: vec![0.0; bins],
            last_phase: vec![0.0; bins],
            synth: vec![0.0; bins],
            peaks: Vec::with_capacity(bins / 2),
            loudest: 0.0,
            share: (0..bins)
                .map(|k| long_share(k as f64 * rate as f64 / n as f64, crossover))
                .collect(),
            scale: 1.0 / (overlap * n as f32),
            envelope: formants.map(|shift| Envelope::new(planner, n, rate, shift)),
            forward,
            inverse,
        }
    }

    /// Takes the spectra of the frame of `input` from input frame `start`,
    /// and the magnitude and phase that set the stretch: those of the sum
    /// of the channels, unless it cancels out (the channels in opposite
    /// phase), where those of the left one.
    fn analyse(&mut self, input: [&[f32]; 2], start: i64) -> Result<()> {
        for (c, src) in input.iter().enumerate() {
            read(src, start, &mut self.frame);
            for (x, w) in self.frame.iter_mut().zip(&self.window) {
                *x *= w;
            }
            self.forward
                .process(&mut self.frame, &mut self.spectra[c])
                .map_err(|e| anyhow::anyhow!("stretching: {e}"))?;
        }
        let [left, right] = &self.spectra;
        self.loudest = 0.0;
        for (k, (&l, &r)) in left.iter().zip(right).enumerate() {
            let sum = 0.5 * (l + r);
            let reference = if sum.norm_sqr() * 4.0 < 0.01 * (l - r).norm_sqr() {
                l
            } else {
                sum
            };
            self.magnitude[k] = reference.norm();
            self.phase[k] = reference.arg() as f64;
            self.loudest = self.loudest.max(self.magnitude[k]);
        }
        Ok(())
    }

    /// Moves the phases on to the next synthesis frame, `hop` frames on,
    /// from an analysis frame `advance` frames on from the last; with no
    /// `advance`, starts them again from the input's.
    fn advance(&mut self, advance: Option<f64>, hop: f64) {
        match advance {
            Some(a_hop) => self.lock_to_peaks(a_hop, hop),
            None => self.synth.copy_from_slice(&self.phase),
        }
        self.last_phase.copy_from_slice(&self.phase);
    }

    /// Finds the peaks of the frame: the bins at least as loud as the two
    /// bins on each side (Laroche and Dolson 1999), and over a floor 100 dB
    /// under the loudest.
    fn pick_peaks(&mut self) {
        let bins = self.magnitude.len();
        let magnitude = &self.magnitude;
        let floor = self.loudest * 1e-5;
        self.peaks.clear();
        for k in 0..bins {
            let v = magnitude[k];
            let around = (k.saturating_sub(2)..=(k + 2).min(bins - 1)).filter(|&j| j != k);
            if v > floor && around.clone().all(|j| v >= magnitude[j]) {
                self.peaks.push(k);
            }
        }
    }

    /// Identity phase locking (Laroche and Dolson 1999): each peak's phase
    /// moves on at the frequency that its phase advance over `a_hop` gives,
    /// and each bin keeps its phase relation to the peak of its region.
    /// Regions part at the lowest bin between two peaks.
    fn lock_to_peaks(&mut self, a_hop: f64, hop: f64) {
        self.pick_peaks();
        let bins = self.magnitude.len();
        let magnitude = &self.magnitude;
        if self.peaks.is_empty() {
            self.synth.copy_from_slice(&self.phase);
            return;
        }
        let n = self.n as f64;
        let omega = |k: usize| std::f64::consts::TAU * k as f64 / n;
        for &p in &self.peaks {
            let expected = a_hop * omega(p);
            let deviation = wrap(self.phase[p] - self.last_phase[p] - expected);
            let frequency = omega(p) + deviation / a_hop;
            self.synth[p] = wrap(self.synth[p] + hop * frequency);
        }
        let mut from = 0;
        for (i, &p) in self.peaks.iter().enumerate() {
            let to = match self.peaks.get(i + 1) {
                Some(&q) => (p..q)
                    .min_by(|a, b| magnitude[*a].total_cmp(&magnitude[*b]))
                    .unwrap_or(p),
                None => bins - 1,
            };
            for k in from..=to {
                if k != p {
                    self.synth[k] = wrap(self.synth[p] + self.phase[k] - self.phase[p]);
                }
            }
            from = to + 1;
        }
    }

    /// Turns the phase of each bin as far as `other` turns the phase of its
    /// bin at the same frequency. Near an onset the long frame reads the
    /// attack outside the hold, and the phase advance there gives wrong
    /// frequencies, so it follows the short frame instead. The two frames
    /// then come out with one phase for each partial where they are added.
    fn follow(&mut self, other: &Self) {
        let ratio = other.n as f64 / self.n as f64;
        let last = other.synth.len() - 1;
        for k in 0..self.synth.len() {
            let j = ((k as f64 * ratio).round() as usize).min(last);
            self.synth[k] = wrap(self.phase[k] + other.synth[j] - other.phase[j]);
        }
    }

    /// The frame of each channel with the phases moved to where
    /// [`Self::advance`] put them, each bin multiplied by `gain` of its
    /// share of the long frame, and the window applied again.
    fn synthesize(&mut self, gain: impl Fn(f32) -> f32) -> Result<()> {
        let gains = match &mut self.envelope {
            Some(envelope) => Some(envelope.gains(&self.magnitude)?),
            None => None,
        };
        let bins = self.magnitude.len();
        for c in 0..2 {
            let spectrum = &mut self.work;
            for k in 0..bins {
                let turn = self.synth[k] - self.phase[k];
                let g = gain(self.share[k]) * gains.map_or(1.0, |g| g[k]);
                spectrum[k] = self.spectra[c][k] * Complex::from_polar(g, turn as f32);
            }
            spectrum[0].im = 0.0;
            spectrum[bins - 1].im = 0.0;
            self.inverse
                .process(spectrum, &mut self.outs[c])
                .map_err(|e| anyhow::anyhow!("stretching: {e}"))?;
            for (x, w) in self.outs[c].iter_mut().zip(&self.window) {
                *x *= w;
            }
        }
        Ok(())
    }

    /// The frame of each channel that [`Self::synthesize`] made last.
    fn output(&self) -> [&[f32]; 2] {
        [&self.outs[0], &self.outs[1]]
    }
}

/// WSOLA (see the module's description), following `map` (in frames).
fn wsola(
    input: [&[f32]; 2],
    rate: u32,
    map: &Warp,
    length: usize,
    out: &mut Out,
    cancel: &AtomicBool,
) -> Result<()> {
    // About 21 ms: 1024 frames at 44.1 and 48 kHz.
    let w = frame_size(rate, 0.025);
    let hop = w / 2;
    // How far a piece may move from where it belongs to fit the last one.
    let tolerance = (hop / 2) as i64;
    let window = hann(w);
    let mono = mid(input);
    let onsets = onsets(&mono, rate);
    let (w64, hop64) = (w as i64, hop as i64);
    // Where an input frame belongs in the output.
    let place = |x: f64| map.forward(x);

    let mut ola = Ola::new(length);
    let mut pieces: [Vec<f32>; 2] = [vec![0.0; w], vec![0.0; w]];
    let mut natural = vec![0.0f32; hop];
    let mut candidate = vec![0.0f32; hop + 2 * tolerance as usize];
    // The onsets played whole so far: those before this index.
    let mut done = 0;
    // The last piece's place in the input.
    let mut last: Option<i64> = None;
    // Whether the next piece must carry straight on from the last.
    let mut carry = false;
    let mut m: i64 = 0;
    loop {
        // Piece m goes to the output from (m - 1) * hop.
        let at = (m - 1) * hop64;
        if at >= length as i64 {
            break;
        }
        if m % 256 == 0 && cancel.load(Ordering::Relaxed) {
            bail!("cancelled");
        }
        let nominal = map.inverse((at + hop64) as f64).round() as i64 - hop64;
        let pos = match last {
            None => nominal,
            Some(prev) if carry => prev + hop64,
            Some(prev) => {
                let next = onsets.get(done).map(|&o| o as i64);
                match next {
                    // The next onset belongs in this piece's second half (or
                    // before it, when it could not be placed earlier): the
                    // piece is placed so that it lands where it belongs.
                    Some(o) if place(o as f64) < (at + w64) as f64 => {
                        let into = (place(o as f64).round() as i64 - at).max(hop64);
                        (o - into).max(prev + 1)
                    }
                    _ => {
                        let natural_at = prev + hop64;
                        read(&mono, natural_at, &mut natural);
                        read(&mono, nominal - tolerance, &mut candidate);
                        let best = best_fit(&natural, &candidate, tolerance);
                        let mut pos = nominal + best;
                        // A piece holds no onset that is still to be placed.
                        if let Some(o) = next {
                            pos = pos.min(o - w64);
                        }
                        // Nor one already played.
                        if done > 0 {
                            pos = pos.max(onsets[done - 1] as i64 + 1);
                        }
                        pos
                    }
                }
            }
        };
        // An onset in this piece's second half is played whole by the next
        // piece carrying straight on.
        carry = false;
        while let Some(&o) = onsets.get(done) {
            let o = o as i64;
            if o < pos + hop64 {
                // In the first half: played by the piece before, or passed.
                done += 1;
            } else if o < pos + w64 {
                carry = true;
                done += 1;
            } else {
                break;
            }
        }
        for c in 0..2 {
            read(input[c], pos, &mut pieces[c]);
            for (x, win) in pieces[c].iter_mut().zip(&window) {
                *x *= win;
            }
        }
        ola.add(at, [&pieces[0], &pieces[1]], 1.0);
        ola.emit(at + hop64, out)?;
        last = Some(pos);
        m += 1;
    }
    ola.emit(length as i64, out)
}

/// How far from `tolerance` into `candidate` the stretch that best
/// continues `natural` begins, from `-tolerance` to `tolerance`: by
/// normalised cross-correlation, coarsely and then to the frame.
fn best_fit(natural: &[f32], candidate: &[f32], tolerance: i64) -> i64 {
    let n = natural.len();
    let score = |offset: usize, step: usize| {
        let (mut dot, mut energy) = (0.0f32, 1e-9f32);
        for i in (0..n).step_by(step) {
            let c = candidate[offset + i];
            dot += natural[i] * c;
            energy += c * c;
        }
        dot / energy.sqrt()
    };
    let span = 2 * tolerance as usize;
    let mut best = (tolerance as usize, f32::NEG_INFINITY);
    for offset in (0..=span).step_by(4) {
        let s = score(offset, 2);
        if s > best.1 {
            best = (offset, s);
        }
    }
    let coarse = best.0;
    best.1 = f32::NEG_INFINITY;
    for offset in coarse.saturating_sub(4)..=(coarse + 4).min(span) {
        let s = score(offset, 1);
        if s > best.1 {
            best = (offset, s);
        }
    }
    best.0 as i64 - tolerance
}

/// The envelope of a spectrum, and the gains that move it.
///
/// The envelope is found by liftering the cepstrum: the log of the
/// magnitudes, transformed back, holds the slow shape of the spectrum (the
/// formants) in its first coefficients and the fine one (the harmonics of
/// a voice) further out; keeping the first ones and transforming forward
/// again gives the shape alone. A voice of up to about 650 Hz keeps its
/// harmonics out of what is kept.
struct Envelope {
    inverse: Arc<dyn realfft::ComplexToReal<f32>>,
    forward: Arc<dyn realfft::RealToComplex<f32>>,
    log: Vec<Complex<f32>>,
    cepstrum: Vec<f32>,
    smooth: Vec<Complex<f32>>,
    /// The envelope, in log magnitude, by bin.
    shape: Vec<f32>,
    gains: Vec<f32>,
    /// Coefficients kept.
    keep: usize,
    shift: f64,
}

impl Envelope {
    fn new(planner: &mut RealFftPlanner<f32>, n: usize, rate: u32, shift: f64) -> Self {
        let inverse = planner.plan_fft_inverse(n);
        let forward = planner.plan_fft_forward(n);
        let bins = n / 2 + 1;
        Self {
            log: inverse.make_input_vec(),
            cepstrum: inverse.make_output_vec(),
            smooth: forward.make_output_vec(),
            inverse,
            forward,
            shape: vec![0.0; bins],
            gains: vec![1.0; bins],
            // 1.5 ms of quefrency.
            keep: ((rate as f64 * 0.0015) as usize).clamp(8, n / 4),
            shift,
        }
    }

    /// The gain for each bin of a spectrum of `magnitude` that, once the
    /// spectrum is moved `shift` times higher, leaves its envelope where it
    /// was: the envelope at `shift` times the bin's frequency, over the
    /// envelope at it.
    fn gains(&mut self, magnitude: &[f32]) -> Result<&[f32]> {
        let bins = magnitude.len();
        let n = self.cepstrum.len();
        let floor = magnitude.iter().cloned().fold(0.0, f32::max) * 1e-6 + 1e-20;
        for (l, m) in self.log.iter_mut().zip(magnitude) {
            *l = Complex::new((m + floor).ln(), 0.0);
        }
        self.inverse
            .process(&mut self.log, &mut self.cepstrum)
            .map_err(|e| anyhow::anyhow!("finding formants: {e}"))?;
        for (q, c) in self.cepstrum.iter_mut().enumerate() {
            if q >= self.keep && q <= n - self.keep {
                *c = 0.0;
            }
        }
        self.forward
            .process(&mut self.cepstrum, &mut self.smooth)
            .map_err(|e| anyhow::anyhow!("finding formants: {e}"))?;
        for (s, c) in self.shape.iter_mut().zip(&self.smooth) {
            *s = c.re / n as f32;
        }
        for k in 0..bins {
            let at = k as f64 * self.shift;
            let i = (at as usize).min(bins - 1);
            let frac = (at - i as f64).min(1.0) as f32;
            let next = self.shape[(i + 1).min(bins - 1)];
            let moved = self.shape[i] + (next - self.shape[i]) * frac;
            // At most 40 dB either way: where the envelope is all but
            // silent its shape says little.
            self.gains[k] = (moved - self.shape[k]).clamp(-4.6, 4.6).exp();
        }
        Ok(&self.gains)
    }
}

/// For tests: `data` stretched whole, in memory.
#[cfg(test)]
pub(crate) fn stretched(data: &AudioData, params: &Params) -> Result<Arc<AudioData>> {
    render(data, params, Sink::memory(), &AtomicBool::new(false)).map(Arc::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RATE: u32 = 48_000;

    fn sound(left: Vec<f32>, right: Vec<f32>) -> AudioData {
        AudioData {
            sample_rate: RATE,
            channels: [left.into(), right.into()],
        }
    }

    fn sine(freq: f64, seconds: f64, amplitude: f64) -> Vec<f32> {
        (0..(RATE as f64 * seconds) as usize)
            .map(|i| (amplitude * (TAU * freq * i as f64 / RATE as f64).sin()) as f32)
            .collect()
    }

    /// The middle of a signal, away from its edges.
    fn middle(s: &[f32]) -> &[f32] {
        &s[s.len() / 5..s.len() * 4 / 5]
    }

    /// Frequency by zero crossings rising, between the first and the last.
    fn frequency(s: &[f32]) -> f64 {
        let s = middle(s);
        let mut crossings = Vec::new();
        for i in 1..s.len() {
            if s[i - 1] < 0.0 && s[i] >= 0.0 {
                let frac = s[i - 1] as f64 / (s[i - 1] - s[i]) as f64;
                crossings.push(i as f64 - 1.0 + frac);
            }
        }
        let span = crossings.last().unwrap() - crossings[0];
        (crossings.len() - 1) as f64 * RATE as f64 / span
    }

    fn rms(s: &[f32]) -> f64 {
        let s = middle(s);
        (s.iter().map(|x| (*x as f64).powi(2)).sum::<f64>() / s.len() as f64).sqrt()
    }

    /// The largest step from one sample to the next, past the first and
    /// last few milliseconds.
    fn largest_step(s: &[f32]) -> f32 {
        let edge = RATE as usize / 100;
        s[edge..s.len() - edge]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max)
    }

    #[test]
    fn a_sine_keeps_its_pitch_and_level_and_has_the_length_asked_for() {
        let freq = 440.0;
        let src = sine(freq, 2.0, 0.5);
        let source_step = largest_step(&src);
        for mode in [Mode::Tonal, Mode::Percussive] {
            for ratio in [0.5, 0.8, 1.25, 2.0] {
                let out = stretched(
                    &sound(src.clone(), src.clone()),
                    &Params::even(ratio, 0.0, mode),
                )
                .unwrap();
                let left = &out.channels[0];
                assert_eq!(
                    out.frames(),
                    (src.len() as f64 * ratio).round() as usize,
                    "{mode:?} {ratio}"
                );
                let f = frequency(left);
                assert!(
                    (f / freq - 1.0).abs() < 0.005,
                    "{mode:?} at {ratio}: {f:.2} Hz"
                );
                let level = 20.0 * (rms(left) / rms(&src)).log10();
                assert!(
                    level.abs() < 1.0,
                    "{mode:?} at {ratio}: level {level:.2} dB"
                );
                let step = largest_step(left);
                assert!(
                    step < source_step * 1.1,
                    "{mode:?} at {ratio}: a step of {step} against the sine's {source_step}"
                );
                eprintln!(
                    "{mode:?} x{ratio}: {f:.3} Hz, {level:+.3} dB, largest step {:.3} of the sine's",
                    step / source_step
                );
            }
        }
    }

    /// The power spectrum of the middle `n` frames of a signal, through a
    /// Hann window.
    struct Spectrum {
        power: Vec<f64>,
        n: usize,
    }

    impl Spectrum {
        fn of(s: &[f32], n: usize) -> Self {
            let from = s.len() / 2 - n / 2;
            let mut frame: Vec<f32> = s[from..from + n]
                .iter()
                .zip(&hann(n))
                .map(|(x, w)| x * w)
                .collect();
            let fft = RealFftPlanner::<f32>::new().plan_fft_forward(n);
            let mut spectrum = fft.make_output_vec();
            fft.process(&mut frame, &mut spectrum).unwrap();
            let power = spectrum.iter().map(|c| f64::from(c.norm_sqr())).collect();
            Self { power, n }
        }

        fn frequency(&self, k: usize) -> f64 {
            k as f64 * f64::from(RATE) / self.n as f64
        }

        /// The power in `band` Hz that is more than `within` Hz from each
        /// of `tones`, in dB of all the power in `band`.
        fn off(&self, tones: &[f64], within: f64, band: (f64, f64)) -> f64 {
            let (mut off, mut all) = (0.0f64, 0.0f64);
            for (k, p) in self.power.iter().enumerate() {
                let f = self.frequency(k);
                if f < band.0 || f > band.1 {
                    continue;
                }
                all += p;
                if tones.iter().all(|t| (f - t).abs() > within) {
                    off += p;
                }
            }
            10.0 * (off / all).log10()
        }

        /// The frequency of the strongest bin in `band` Hz.
        fn strongest(&self, band: (f64, f64)) -> f64 {
            (0..self.power.len())
                .filter(|&k| (band.0..=band.1).contains(&self.frequency(k)))
                .max_by(|a, b| self.power[*a].total_cmp(&self.power[*b]))
                .map_or(0.0, |k| self.frequency(k))
        }
    }

    /// All the frequencies of a [`Spectrum`].
    const ALL: (f64, f64) = (0.0, RATE as f64 / 2.0);

    /// The power of the middle of `s` away from `tones`, in dB of all of it:
    /// what a stretch adds to a held chord, its phasiness among it.
    fn off_the_tones(s: &[f32], tones: &[f64]) -> f64 {
        let n = 16384;
        Spectrum::of(s, n).off(tones, 8.0 * f64::from(RATE) / n as f64, ALL)
    }

    /// Sines of `tones` at 0.2 each, added, for `seconds`.
    fn chord(tones: &[f64], seconds: f64) -> Vec<f32> {
        let mut s = vec![0.0f32; (RATE as f64 * seconds) as usize];
        for f in tones {
            for (x, y) in s.iter_mut().zip(sine(*f, seconds, 0.2)) {
                *x += y;
            }
        }
        s
    }

    /// The tones are five bins of the short frame of the vocoder apart or
    /// more, so that each is a peak of its own in either frame. The hold
    /// of the chord's onset must not add to what the vocoder leaves off the
    /// tones.
    #[test]
    fn a_chord_that_starts_late_stays_a_clean_chord_through_the_vocoder() {
        let tones = [220.0, 330.0, 440.0];
        let mut src = vec![0.0f32; RATE as usize / 2];
        src.extend(chord(&tones, 2.0));
        let data = sound(src.clone(), src.clone());
        for ratio in [0.5, 0.8, 1.25, 1.5, 2.0] {
            let out = stretched(&data, &Params::even(ratio, 0.0, Mode::Tonal)).unwrap();
            let off = off_the_tones(&out.channels[0], &tones);
            assert!(off < -42.0, "x{ratio}: {off:.1} dB off the tones");
        }
    }

    /// The length of a [`Spectrum`] with bins 0.73 Hz apart, which part
    /// tones a few Hz apart and show what a stretch puts between them.
    const FINE: usize = 65536;

    /// The power of the middle of `s` more than 3 Hz from `tones`, in dB of
    /// all of it. Finer than [`off_the_tones`]: it also counts what a
    /// stretch puts between two close tones, which a listener hears as
    /// roughness.
    fn off_the_partials(s: &[f32], tones: &[f64]) -> f64 {
        Spectrum::of(s, FINE).off(tones, 3.0, ALL)
    }

    /// How two tones `beat` Hz apart beat in `s`: the frequency of the
    /// strongest change of the level of `s` from 2 to 150 Hz (the strongest
    /// line of the spectrum of `s` squared), and the power of the other
    /// changes of level there, in dB of all of them.
    fn beating(s: &[f32], beat: f64) -> (f64, f64) {
        let squared: Vec<f32> = s.iter().map(|x| x * x).collect();
        let spectrum = Spectrum::of(&squared, FINE);
        let band = (2.0, 150.0);
        (spectrum.strongest(band), spectrum.off(&[beat], 3.0, band))
    }

    /// A minor triad in the octave under middle C: 220 and 261.63 Hz are
    /// 1.8 bins of the short frame apart, so the short frame alone shows
    /// them as one peak and smears them.
    #[test]
    fn a_minor_triad_keeps_each_tone_at_half_and_twice_the_length() {
        let tones = [220.0, 261.63, 329.63];
        let src = chord(&tones, 4.0);
        let data = sound(src.clone(), src.clone());
        for ratio in [0.5, 2.0] {
            let out = stretched(&data, &Params::even(ratio, 0.0, Mode::Tonal)).unwrap();
            let off = off_the_partials(&out.channels[0], &tones);
            assert!(off < -40.0, "x{ratio}: {off:.1} dB off the tones");
            let level = 20.0 * (rms(&out.channels[0]) / rms(&src)).log10();
            assert!(level.abs() < 0.5, "x{ratio}: level {level:+.2} dB");
        }
    }

    /// Two tones 45 Hz apart beat 45 times a second. Stretched as one peak,
    /// their beat would slow down or speed up with the stretch and their
    /// partials would move. Kept apart, each tone stays where it was and
    /// the beat stays at 45 Hz, with no other change of level.
    #[test]
    fn two_close_tones_keep_their_frequencies_and_their_beat() {
        let tones = [200.0, 245.0];
        let src = chord(&tones, 4.0);
        let data = sound(src.clone(), src);
        for ratio in [0.5, 2.0] {
            let out = stretched(&data, &Params::even(ratio, 0.0, Mode::Tonal)).unwrap();
            let left = &out.channels[0];
            let off = off_the_partials(left, &tones);
            assert!(off < -40.0, "x{ratio}: {off:.1} dB off the tones");
            let (beat, other) = beating(left, 45.0);
            assert!((beat - 45.0).abs() < 1.0, "x{ratio}: a beat at {beat:.2} Hz");
            assert!(other < -30.0, "x{ratio}: {other:.1} dB of other changes of level");
        }
    }

    /// A major ninth chord on C3 with its third and fifth again in the
    /// octave over, up to G4: seven tones 31 to 63 Hz apart, all under the
    /// crossover.
    #[test]
    fn a_chord_from_c3_to_g4_keeps_each_tone() {
        let tones = [130.81, 164.81, 196.0, 246.94, 293.66, 329.63, 392.0];
        let src = chord(&tones, 4.0);
        let data = sound(src.clone(), src);
        for ratio in [0.5, 2.0] {
            let out = stretched(&data, &Params::even(ratio, 0.0, Mode::Tonal)).unwrap();
            let off = off_the_partials(&out.channels[0], &tones);
            assert!(off < -40.0, "x{ratio}: {off:.1} dB off the tones");
        }
    }

    /// Two tones closer than the default frames keep apart: 20 Hz under the
    /// crossover is 3.4 bins of the default long frame, and 70 Hz over it
    /// is 3 bins of the short frame. Each comes out as one peak with the
    /// default frames, and the analysis gives the sound a longer long frame
    /// or a higher crossover.
    #[test]
    fn close_tones_that_the_default_frames_blur_keep_apart() {
        let cases = [
            ([200.0, 220.0], Layout { long: 16384, crossover: (400.0, 600.0) }),
            ([1000.0, 1070.0], Layout { long: 8192, crossover: (1600.0, 2400.0) }),
        ];
        for (tones, layout) in cases {
            let src = chord(&tones, 4.0);
            assert_eq!(Layout::of(&src, RATE, &AtomicBool::new(false)).unwrap(), layout, "{tones:?}");
            let data = sound(src.clone(), src.clone());
            for ratio in [0.5, 2.0] {
                let out = stretched(&data, &Params::even(ratio, 0.0, Mode::Tonal)).unwrap();
                let off = off_the_partials(&out.channels[0], &tones);
                assert!(off < -40.0, "{tones:?} x{ratio}: {off:.1} dB off the tones");
                let level = 20.0 * (rms(&out.channels[0]) / rms(&src)).log10();
                assert!(level.abs() < 0.5, "{tones:?} x{ratio}: level {level:+.2} dB");
            }
        }
    }

    /// A sine of `base` Hz and its `harmonics` with a vibrato of `rate` Hz
    /// and `depth` of its frequency, for four seconds.
    fn tone_with_vibrato(base: f64, harmonics: usize, rate: f64, depth: f64) -> Vec<f32> {
        let mut phase = 0.0f64;
        (0..RATE as usize * 4)
            .map(|i| {
                let t = i as f64 / f64::from(RATE);
                phase += TAU * base * (1.0 + depth * (TAU * rate * t).sin()) / f64::from(RATE);
                let tone: f64 = (1..=harmonics).map(|h| (h as f64 * phase).sin() / h as f64).sum();
                (0.3 * tone) as f32
            })
            .collect()
    }

    /// A tone that slides from `from` to `to` Hz over four seconds, along
    /// the octave, with its `harmonics`.
    fn bass_slide(from: f64, to: f64, harmonics: usize) -> Vec<f32> {
        let mut phase = 0.0f64;
        let frames = RATE as usize * 4;
        (0..frames)
            .map(|i| {
                let t = i as f64 / frames as f64;
                phase += TAU * from * (to / from).powf(t) / f64::from(RATE);
                let tone: f64 = (1..=harmonics).map(|h| (h as f64 * phase).sin() / h as f64).sum();
                (0.3 * tone) as f32
            })
            .collect()
    }

    #[test]
    fn the_analysis_stops_when_the_render_is_cancelled() {
        let src = chord(&[200.0, 220.0], 4.0);
        assert!(Layout::of(&src, RATE, &AtomicBool::new(true)).is_err());
    }

    /// The default layout is the vocoder as it was before the analysis, so
    /// a sound that gets it comes out sample for sample as before: tones a
    /// few bins apart, harmonics, vibratos (whose peaks are less than a
    /// semitone apart, and whose outer peaks are closer to those of the next
    /// harmonic than the short frame keeps apart), the harmonics of one bass
    /// note, which are closer than the short frame keeps apart, noise and
    /// clicks.
    #[test]
    fn sound_with_no_close_tones_keeps_the_default_layout() {
        let default = Layout { long: 8192, crossover: (400.0, 600.0) };
        let mut seed = 7u32;
        let noise: Vec<f32> = (0..RATE as usize * 3)
            .map(|_| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                ((seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 0.5
            })
            .collect();
        let sounds = [
            ("a minor triad", chord(&[220.0, 261.63, 329.63], 4.0)),
            ("two tones 45 Hz apart", chord(&[200.0, 245.0], 4.0)),
            ("a tone with 8 harmonics", tone_with_vibrato(220.0, 8, 0.0, 0.0)),
            ("a vibrato of 2 %", tone_with_vibrato(880.0, 1, 5.0, 0.02)),
            ("a vibrato of 4 % with harmonics", tone_with_vibrato(220.0, 8, 7.0, 0.04)),
            ("a vibrato of 3 % on a low note with harmonics", tone_with_vibrato(147.0, 12, 5.5, 0.03)),
            ("a bass note at 55 Hz with 36 harmonics", tone_with_vibrato(55.0, 36, 0.0, 0.0)),
            ("a bass note at 100 Hz with a vibrato", tone_with_vibrato(100.0, 20, 5.0, 0.02)),
            ("a bass that slides from 55 to 82 Hz", bass_slide(55.0, 82.0, 24)),
            ("noise", noise),
            ("clicks", clicks(8).0),
        ];
        for (name, src) in sounds {
            assert_eq!(Layout::of(&src, RATE, &AtomicBool::new(false)).unwrap(), default, "{name}");
        }
    }

    /// Which pairs of tones change the layout, by the rules of
    /// [`Layout::for_pairs`].
    #[test]
    fn the_layout_keeps_apart_the_close_tones_that_a_layout_can() {
        let default = Layout { long: 8192, crossover: (400.0, 600.0) };
        let check = |name: &str, pairs: &[(f64, f64)], layout: Layout| {
            assert_eq!(Layout::for_pairs(pairs, RATE), layout, "{name}");
        };
        check("no tones", &[], default);
        check("41 Hz under the crossover", &[(220.0, 261.0)], default);
        check("20 Hz under the crossover", &[(200.0, 220.0)], Layout { long: 16384, ..default });
        check("80 Hz at 600 Hz", &[(520.0, 600.0)], Layout { long: 8192, crossover: (800.0, 1200.0) });
        check("70 Hz at 1070 Hz", &[(1000.0, 1070.0)], Layout { long: 8192, crossover: (1600.0, 2400.0) });
        check("both", &[(1000.0, 1070.0), (200.0, 220.0)], Layout { long: 16384, crossover: (1600.0, 2400.0) });
        check("over the highest crossover", &[(3000.0, 3100.0)], default);
        check("closer than the longest frame keeps apart", &[(100.0, 110.0)], default);
    }

    /// Half the width of the swing of the frequency of the middle of `s`,
    /// in % of `base`, by zero crossings four periods apart.
    fn vibrato_depth(s: &[f32], base: f64) -> f64 {
        let s = middle(s);
        let crossings: Vec<f64> = (1..s.len())
            .filter(|&i| s[i - 1] < 0.0 && s[i] >= 0.0)
            .map(|i| i as f64 - 1.0 + f64::from(s[i - 1] / (s[i - 1] - s[i])))
            .collect();
        let frequencies: Vec<f64> = crossings
            .windows(5)
            .map(|w| 4.0 * f64::from(RATE) / (w[4] - w[0]))
            .collect();
        let lowest = frequencies.iter().copied().fold(f64::MAX, f64::min);
        let highest = frequencies.iter().copied().fold(0.0, f64::max);
        (highest - lowest) / 2.0 / base * 100.0
    }

    /// The long frame is too long to follow a vibrato (a vibrato of 5 Hz
    /// swings once in it), so it stops under the crossover: the vibrato of
    /// a voice over the crossover keeps its depth and its level.
    #[test]
    fn a_vibrato_over_the_crossover_keeps_its_depth_and_level() {
        let base = 880.0;
        let mut phase = 0.0f64;
        let src: Vec<f32> = (0..RATE as usize * 4)
            .map(|i| {
                let t = i as f64 / f64::from(RATE);
                phase += TAU * base * (1.0 + 0.02 * (TAU * 5.0 * t).sin()) / f64::from(RATE);
                (0.5 * phase.sin()) as f32
            })
            .collect();
        let depth = vibrato_depth(&src, base);
        let data = sound(src.clone(), src.clone());
        for ratio in [0.5, 2.0] {
            let out = stretched(&data, &Params::even(ratio, 0.0, Mode::Tonal)).unwrap();
            let left = &out.channels[0];
            let kept = vibrato_depth(left, base) / depth;
            assert!((kept - 1.0).abs() < 0.1, "x{ratio}: {kept:.3} of the depth");
            let level = 20.0 * (rms(left) / rms(&src)).log10();
            assert!(level.abs() < 0.5, "x{ratio}: level {level:+.2} dB");
        }
    }

    /// In a hold the output is the input moved in time, so a tone keeps the
    /// input's phase there. Where the hold ends the vocoder moves the phases
    /// on from those, and the tone goes on with no break: for 20 ms after
    /// the end it stays within -40 dB of the tone that the hold played, and
    /// no step from one sample to the next is larger than the tone's own.
    #[test]
    fn a_tone_goes_on_unbroken_where_the_hold_of_an_onset_ends() {
        let (freq, amplitude) = (440.0, 0.5);
        let mut src = sine(freq, 2.5, amplitude);
        let onset = RATE as usize;
        src[onset] += 0.9;
        let data = sound(src.clone(), src.clone());
        let half = frame_size(RATE, 0.046) / 2 + 1;
        let tone_step = largest_step(&sine(freq, 0.1, amplitude));
        for ratio in [0.5, 1.5, 2.0] {
            let out = stretched(&data, &Params::even(ratio, 0.0, Mode::Tonal)).unwrap();
            let left = &out.channels[0];
            let place = (onset as f64 * ratio).round() as usize;
            let end = place + half;
            let after = &left[end..end + RATE as usize / 50];
            let error: f64 = after
                .iter()
                .enumerate()
                .map(|(i, y)| {
                    let x = (end + i - place + onset) as f64 / RATE as f64;
                    let want = amplitude * (TAU * freq * x).sin();
                    (f64::from(*y) - want).powi(2)
                })
                .sum::<f64>()
                / after.len() as f64;
            let error = 10.0 * (error / (amplitude * amplitude / 2.0)).log10();
            assert!(
                error < -40.0,
                "x{ratio}: {error:.1} dB from the tone after the hold"
            );
            let step = left[place + 2..end + 2 * half]
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0, f32::max);
            assert!(
                step < tone_step * 1.1,
                "x{ratio}: a step of {step} after the click, the tone's {tone_step}"
            );
        }
    }

    /// Clicks a quarter of a second apart, with a little noise between.
    fn clicks(count: usize) -> (Vec<f32>, Vec<usize>) {
        let spacing = RATE as usize / 4;
        let mut s = vec![0.0f32; spacing * (count + 1)];
        let mut seed = 1u32;
        for x in s.iter_mut() {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            *x = ((seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5) * 0.002;
        }
        let at: Vec<usize> = (1..=count).map(|i| i * spacing).collect();
        for &i in &at {
            s[i] = 0.9;
        }
        (s, at)
    }

    /// How far, in frames, a stretched click may start from its place:
    /// the vocoder reads its frames from whole input frames, so a click
    /// can land up to a frame either way of the warp's fraction.
    const CLICK_TOLERANCE: f64 = 2.0;

    /// That each click of `at` lands in `out` where `place` puts it: its
    /// first sample over half of its peak within [`CLICK_TOLERANCE`] of its place,
    /// its peak at least `peak`, and nothing from 50 ms to 1 ms before it
    /// louder than `echo` dB under 0.9.
    fn assert_clicks(
        out: &[f32],
        at: &[usize],
        place: impl Fn(usize) -> f64,
        (peak, echo): (f32, f64),
        what: &str,
    ) {
        let (before, gap) = (RATE as usize / 20, RATE as usize / 1000);
        for (i, &a) in at.iter().enumerate() {
            let want = place(a);
            let from = want as usize - before;
            let to = (want as usize + before).min(out.len());
            let loudest = out[from..to].iter().fold(0.0f32, |m, x| m.max(x.abs()));
            let start = (from..to)
                .find(|&i| out[i].abs() > loudest / 2.0)
                .unwrap_or(from + gap);
            let early = out[from..start - gap]
                .iter()
                .fold(1e-9f32, |m, x| m.max(x.abs()));
            let early = 20.0 * f64::from(early / 0.9).log10();
            let off = start as f64 - want;
            assert!(
                off.abs() <= CLICK_TOLERANCE,
                "{what}, click {i}: {off} frames from its place"
            );
            assert!(loudest >= peak, "{what}, click {i}: a peak of {loudest}");
            assert!(early < echo, "{what}, click {i}: pre-echo at {early:.1} dB");
        }
    }

    /// What a stretched click keeps: all its level, and no echo before it.
    const WHOLE: (f32, f64) = (0.8, -40.0);

    #[test]
    fn a_click_lands_on_its_sample_whole_and_with_no_pre_echo_in_each_mode() {
        let (src, at) = clicks(8);
        let data = sound(src.clone(), src);
        for mode in [Mode::Tonal, Mode::Percussive] {
            for ratio in [0.5, 0.8, 1.25, 1.5, 2.0, 3.0] {
                let out = stretched(&data, &Params::even(ratio, 0.0, mode)).unwrap();
                let what = format!("{mode:?} x{ratio}");
                assert_clicks(&out.channels[0], &at, |a| a as f64 * ratio, WHOLE, &what);
            }
        }
    }

    /// A click of half a millisecond has much of its power in the low band,
    /// which the long frame of the vocoder holds away from onsets. Nothing
    /// of it may come out before its sample, down to -60 dB: a waveform
    /// shows the click where the clip says it is.
    #[test]
    fn a_long_click_in_silence_starts_on_its_sample_in_the_tonal_mode() {
        let onset = 24_100;
        let mut src = vec![0.0f32; RATE as usize * 4];
        src[onset..onset + 24].fill(1.0);
        let data = sound(src.clone(), src);
        for ratio in [0.5, 1.5, 2.0, 3.0] {
            let out = stretched(&data, &Params::even(ratio, 0.0, Mode::Tonal)).unwrap();
            let first = out.channels[0].iter().position(|x| x.abs() > 1e-3).unwrap();
            let off = first as f64 - onset as f64 * ratio;
            assert!(
                off.abs() <= CLICK_TOLERANCE,
                "x{ratio}: the click starts {off} frames from its place"
            );
        }
    }

    /// Near an onset the short frame takes the low band from the long one
    /// and gives it back: a low tone keeps its level through that, within
    /// 0.1 dB in each pair of its periods away from the click.
    #[test]
    fn a_low_tone_keeps_its_level_around_an_onset() {
        let amplitude = 0.5;
        for freq in [110.0, 220.0] {
            let mut src = sine(freq, 3.0, amplitude);
            src[RATE as usize] += 0.9;
            let data = sound(src.clone(), src);
            let block = (2.0 * f64::from(RATE) / freq) as usize;
            for ratio in [0.5, 2.0] {
                let out = stretched(&data, &Params::even(ratio, 0.0, Mode::Tonal)).unwrap();
                let place = (f64::from(RATE) * ratio) as usize;
                let around = place - RATE as usize / 4..place + RATE as usize / 4;
                for from in around.step_by(block) {
                    if from + block > place - 300 && from < place + 300 {
                        continue;
                    }
                    let s = &out.channels[0][from..from + block];
                    let power = s.iter().map(|x| f64::from(*x).powi(2)).sum::<f64>() / block as f64;
                    let db = 10.0 * (2.0 * power / (amplitude * amplitude)).log10();
                    assert!(
                        db.abs() < 0.1,
                        "{freq} Hz x{ratio}: {db:+.2} dB at {} frames from the click",
                        from as i64 - place as i64
                    );
                }
            }
        }
    }

    /// The resampling that shifts the pitch takes the click's top off, and
    /// rings for some milliseconds either side.
    #[test]
    fn a_click_shifted_in_pitch_lands_on_its_sample() {
        let (src, at) = clicks(8);
        let data = sound(src.clone(), src);
        for (ratio, semitones) in [(1.5, 3.0), (0.8, -5.0)] {
            for formants in [false, true] {
                let params = Params {
                    formants,
                    ..Params::even(ratio, semitones, Mode::Tonal)
                };
                let out = stretched(&data, &params).unwrap();
                let what = format!("x{ratio} {semitones:+} st, formants {formants}");
                assert_clicks(
                    &out.channels[0],
                    &at,
                    |a| a as f64 * ratio,
                    (0.4, -30.0),
                    &what,
                );
            }
        }
    }

    #[test]
    fn the_holds_of_close_onsets_keep_the_map_increasing() {
        let rate = 48_000.0;
        let half = 1025.0;
        let bent = Warp::new(vec![(0.0, 0.0), (rate, 0.5 * rate)], 0.5, 2.5);
        for (what, map) in [
            ("x0.5", Warp::even(0.5)),
            ("x1.5", Warp::even(1.5)),
            ("x4", Warp::even(4.0)),
            ("bent", bent),
        ] {
            let length = map.forward(2.0 * rate);
            for every in [400, 1500, 4000, 12_000] {
                let onsets: Vec<usize> = (0..2 * rate as usize).step_by(every).collect();
                let holds = Holds::new(&map, &onsets, half, length);
                let mut last = holds.inverse(-2.0 * half - 16.0);
                for y in (-2 * half as i64..length as i64 + 2 * half as i64).step_by(16) {
                    let x = holds.inverse(y as f64);
                    assert!(
                        x > last,
                        "{what}, onsets {every} apart: {x} after {last} at {y}"
                    );
                    last = x;
                }
            }
        }
    }

    #[test]
    fn auto_keeps_onsets_for_drums_and_clicks_and_is_tonal_for_held_tones() {
        let (dense, _) = clicks(8);
        let spaced = |hit: &[f32], every: f64, seconds: f64| {
            let mut s = vec![0.0f32; (RATE as f64 * seconds) as usize];
            let step = (RATE as f64 * every) as usize;
            for start in (step / 2..s.len()).step_by(step) {
                for (x, h) in s[start..].iter_mut().zip(hit) {
                    *x += h;
                }
            }
            s
        };
        let kick: Vec<f32> = (0..RATE as usize / 5)
            .map(|i| {
                let t = i as f64 / RATE as f64;
                (0.8 * (-t * 20.0).exp() * (TAU * 60.0 * t).sin()) as f32
            })
            .collect();
        let mut seed = 7u32;
        let hat: Vec<f32> = (0..RATE as usize / 50)
            .map(|i| {
                seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let noise = (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5;
                noise * 0.4 * (-(i as f32) / 200.0).exp()
            })
            .collect();
        let kicks = spaced(&kick, 0.5, 2.0);
        let hats = spaced(&hat, 0.25, 2.0);
        let drums: Vec<f32> = kicks.iter().zip(&hats).map(|(k, h)| k + h).collect();
        let mut one_click = vec![0.0f32; RATE as usize * 2];
        one_click[RATE as usize] = 0.9;
        let minor = chord(&[220.0, 261.63, 329.63], 2.0);
        let mut late_tone = vec![0.0f32; RATE as usize];
        late_tone.extend(sine(330.0, 1.0, 0.5));
        let tone = sine(220.0, 2.0, 0.5);
        let cases: [(&str, &[f32], Mode); 6] = [
            ("a click train", &dense, Mode::Percussive),
            ("a drum loop", &drums, Mode::Percussive),
            ("one click", &one_click, Mode::Percussive),
            ("a sine", &tone, Mode::Tonal),
            ("a held chord", &minor, Mode::Tonal),
            ("a tone that starts after a second", &late_tone, Mode::Tonal),
        ];
        for (what, s, mode) in cases {
            let data = sound(s.to_vec(), s.to_vec());
            assert_eq!(choose(&data).unwrap(), mode, "{what}");
        }
    }

    #[test]
    fn a_pitch_shift_moves_a_sine_by_the_ratio_and_keeps_its_length() {
        let src = sine(440.0, 2.0, 0.5);
        for (semitones, ratio) in [(3.0, 1.0), (-0.5, 1.0), (7.0, 1.5), (-12.0, 0.8)] {
            for mode in [Mode::Tonal, Mode::Percussive] {
                let out = stretched(
                    &sound(src.clone(), src.clone()),
                    &Params::even(ratio, semitones, mode),
                )
                .unwrap();
                assert_eq!(out.frames(), (src.len() as f64 * ratio).round() as usize);
                let want = 440.0 * (semitones / 12.0f64).exp2();
                let f = frequency(&out.channels[0]);
                assert!(
                    (f / want - 1.0).abs() < 0.005,
                    "{mode:?} {semitones:+} st: {f:.2} Hz, not {want:.2}"
                );
                eprintln!("{mode:?} {semitones:+} st x{ratio}: {f:.3} Hz for {want:.3}");
            }
        }
    }

    #[test]
    fn the_same_sound_in_both_channels_comes_out_the_same_in_both() {
        let (c, _) = clicks(4);
        let s: Vec<f32> = sine(330.0, 1.25, 0.4)
            .iter()
            .zip(&c)
            .map(|(a, b)| a + b)
            .collect();
        for mode in [Mode::Tonal, Mode::Percussive] {
            let out =
                stretched(&sound(s.clone(), s.clone()), &Params::even(1.37, 2.0, mode)).unwrap();
            assert!(
                out.channels[0].iter().eq(out.channels[1].iter()),
                "{mode:?}"
            );
        }
        // A stereo sound keeps the difference between its channels: the
        // right channel half as loud comes out half as loud.
        let half: Vec<f32> = s.iter().map(|x| x * 0.5).collect();
        let out = stretched(&sound(s, half), &Params::even(1.5, 0.0, Mode::Tonal)).unwrap();
        let ratio = rms(&out.channels[1]) / rms(&out.channels[0]);
        assert!((ratio - 0.5).abs() < 0.01, "right against left {ratio}");
    }

    #[test]
    fn a_render_that_is_cancelled_stops() {
        let s = sine(440.0, 1.0, 0.5);
        let cancel = AtomicBool::new(true);
        let data = sound(s.clone(), s);
        assert!(
            render(
                &data,
                &Params::even(2.0, 0.0, Mode::Tonal),
                Sink::memory(),
                &cancel
            )
            .is_err()
        );
        assert!(
            render(
                &data,
                &Params::even(9.0, 0.0, Mode::Tonal),
                Sink::memory(),
                &cancel
            )
            .is_err()
        );
    }

    #[test]
    fn a_warp_puts_each_click_where_it_says_in_both_ways() {
        // Two seconds made into three: the first second into a half, the
        // second into two and a half.
        let (src, at) = clicks(7);
        let warp = Warp::new(vec![(0.0, 0.0), (1.0, 0.5)], 0.5, 2.5);
        let data = sound(src.clone(), src.clone());
        let place = |x: usize| warp.forward(x as f64 / RATE as f64) * RATE as f64;
        for mode in [Mode::Percussive, Mode::Tonal] {
            let params = Params {
                warp: warp.clone(),
                semitones: 0.0,
                mode,
                formants: false,
            };
            let out = stretched(&data, &params).unwrap();
            assert_eq!(out.frames(), length(src.len(), RATE, &warp));
            assert_eq!(
                out.frames(),
                (warp.forward(2.0) * RATE as f64).round() as usize
            );
            assert_clicks(&out.channels[0], &at, place, WHOLE, &format!("{mode:?}"));
        }
    }

    #[test]
    fn a_growing_sink_is_filled_with_what_memory_would_hold() {
        let s = sine(330.0, 1.5, 0.5);
        let data = sound(s.clone(), s);
        let params = Params::even(1.7, 3.0, Mode::Tonal);
        let whole = stretched(&data, &params).unwrap();
        let frames = length(data.frames(), RATE, &params.warp);
        let sink = Sink::growing(frames, RATE, None).unwrap();
        let playing = sink.playing().unwrap();
        let made = render(&data, &params, sink, &AtomicBool::new(false)).unwrap();
        assert!(made.complete() && playing.complete());
        assert!(whole.channels[0].iter().eq(playing.channels[0].iter()));
        assert!(whole.channels[1].iter().eq(made.channels[1].iter()));
    }

    /// A voice-like sound: harmonics of `f0` shaped by one formant at
    /// `formant` Hz.
    fn vowel(f0: f64, formant: f64, seconds: f64) -> Vec<f32> {
        let shape = |f: f64| 0.02 + (-((f - formant) / 250.0).powi(2)).exp();
        let harmonics: Vec<(f64, f64)> = (1..)
            .map(|h| h as f64 * f0)
            .take_while(|f| *f < 8000.0)
            .map(|f| (f, shape(f)))
            .collect();
        (0..(RATE as f64 * seconds) as usize)
            .map(|i| {
                let t = i as f64 / RATE as f64;
                let s: f64 = harmonics.iter().map(|(f, a)| a * (TAU * f * t).sin()).sum();
                (0.1 * s) as f32
            })
            .collect()
    }

    /// The frequency of the loudest harmonic in the middle of `s`.
    fn loudest(s: &[f32]) -> f64 {
        let n = 16384;
        let from = s.len() / 2 - n / 2;
        let window = hann(n);
        let mut frame: Vec<f32> = s[from..from + n]
            .iter()
            .zip(&window)
            .map(|(x, w)| x * w)
            .collect();
        let fft = RealFftPlanner::<f32>::new().plan_fft_forward(n);
        let mut spectrum = fft.make_output_vec();
        fft.process(&mut frame, &mut spectrum).unwrap();
        let (k, _) = spectrum
            .iter()
            .enumerate()
            .max_by(|a, b| a.1.norm().total_cmp(&b.1.norm()))
            .unwrap();
        k as f64 * RATE as f64 / n as f64
    }

    #[test]
    fn a_shift_keeping_formants_leaves_the_formant_where_it_was() {
        let (f0, formant) = (150.0, 1000.0);
        let src = vowel(f0, formant, 1.5);
        let data = sound(src.clone(), src.clone());
        let before = loudest(&src);
        assert!(
            (before - formant).abs() <= f0 / 2.0,
            "the source's at {before:.0} Hz"
        );
        for semitones in [7.0, -5.0] {
            let shift = (semitones / 12.0f64).exp2();
            let mut params = Params::even(1.0, semitones, Mode::Auto);
            let moved = loudest(&stretched(&data, &params).unwrap().channels[0]);
            params.formants = true;
            let out = stretched(&data, &params).unwrap();
            let kept = loudest(&out.channels[0]);
            eprintln!("{semitones:+} st: formant {moved:.0} Hz moved, {kept:.0} Hz kept");
            let spacing = f0 * shift;
            assert!(
                (moved - formant * shift).abs() <= spacing,
                "{semitones:+} st, moved: the loudest harmonic at {moved:.0} Hz"
            );
            assert!(
                (kept - formant).abs() <= spacing,
                "{semitones:+} st, kept: the loudest harmonic at {kept:.0} Hz"
            );
            // And it is a harmonic of the shifted pitch.
            let h = kept / spacing;
            assert!(
                (h - h.round()).abs() < 0.05,
                "harmonic {h:.2} of the new pitch"
            );
            assert_eq!(out.frames(), src.len());
        }
    }
}
