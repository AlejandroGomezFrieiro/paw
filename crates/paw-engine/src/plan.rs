//! A plan of a chain: the flat list of operations that the audio thread
//! runs for one processor slot, made from the chain of the model.
//!
//! The main thread gives [`compile`] the chain (`paw_types::chain`) and the
//! slots of its devices, and [`Program::plan`] turns the result into a
//! [`GraphPlan`]. The plan owns everything its operations need: its work buffers and delay
//! lines in one `Box<[f32]>`, an event list for each branch that needs
//! its own, the state of its crossover filters, and the gains of its
//! branches. The audio thread runs the operations in order. It never
//! allocates for a plan, and a plan that is replaced goes back to the main
//! thread to be freed.
//!
//! Buffer 0 ([`Buf::SLOT`]) is the slot's own buffer: the input of the
//! chain and its output. A chain in series compiles to one run of each
//! device on buffer 0, so it does the same work as a list of devices.
//!
//! The compiler reads the row of the kind of each split (`paw_types::chain::kinds`):
//! a kind that the engine does not play plays its first branch in series.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

mod compile;
mod crossover;
pub mod modulation;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering::Relaxed;

use atomic_float::AtomicF32;
use paw_measure::bs1770::{Biquad, k_weighting, lufs};

use crate::engine::MAX_BLOCK;
use crate::event::EventBuf;
use crate::slot::DeviceSlot;

pub use compile::{Compiled, Devices, Layout, Program, UnplayedSplit, compile};
pub(crate) use crossover::{Allpass, Crossover};
use modulation::{ModLink, ModState};

/// The longest delay that lines up the branches of a split, in frames.
pub const MAX_PLAN_DELAY: u32 = 1 << 17;


/// A stereo buffer of a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Buf(u16);

impl Buf {
    /// The slot's own buffer: the input of the chain and its output.
    pub const SLOT: Self = Self(0);

    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

/// An event list of a plan. 0 is the slot's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ev(u16);

impl Ev {
    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

/// Which notes a copy of an event list keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Filter {
    All,
    Keys(u8, u8),
    Velocities(u8, u8),
}

/// What part of a stereo signal goes into a branch, or how a branch goes
/// back into the merge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Part {
    Stereo,
    Mid,
    Side,
    Left,
    Right,
}

/// One operation of a plan. The values that can change without a change
/// of the shape (gains, crossover frequencies) are not here, so two plans
/// with equal operations have the same shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Op {
    /// Run a device on a buffer with an event list.
    Run {
        device: DeviceSlot,
        buf: Buf,
        events: Ev,
    },
    Clear {
        buf: Buf,
    },
    Copy {
        from: Buf,
        to: Buf,
    },
    /// Copy an event list, with only the notes of `filter`.
    Events {
        from: Ev,
        to: Ev,
        filter: Filter,
    },
    /// The part of `from` that a branch takes, in both channels of `to`.
    Take {
        from: Buf,
        to: Buf,
        part: Part,
    },
    /// Crossover `xover`: `low` gets the low band of `rest`, and `rest`
    /// keeps the high band.
    Band {
        rest: Buf,
        low: Buf,
        xover: u16,
    },
    /// An allpass filter that lines up a low band with a crossover above it.
    Allpass {
        buf: Buf,
        filter: u16,
    },
    /// Hold a buffer back by its delay line `ring`.
    Delay {
        buf: Buf,
        ring: u16,
    },
    /// Add `from` into `to` with the gains `gain`, as `part`.
    Merge {
        from: Buf,
        to: Buf,
        gain: u16,
        part: Part,
    },
    /// `to` (the dry signal) with the gain `dry_gain`, plus `wet` with the
    /// gain `wet_gain`: the mix and the gain of a split.
    Out {
        wet: Buf,
        to: Buf,
        wet_gain: u16,
        dry_gain: u16,
    },
    /// Measure the peak of a buffer into a meter.
    Meter {
        buf: Buf,
        meter: u16,
    },
    /// Move each source of modulation on by the block, and add its links
    /// to their parameters.
    Modulate,
    /// The follower `source` hears a buffer: the input of its split.
    Follow {
        buf: Buf,
        source: u16,
    },
    /// Copy a buffer into the side-chain of the device `key`, held back by
    /// its delay line `ring` when the path to the device adds latency.
    Tap {
        buf: Buf,
        key: DeviceSlot,
        ring: Option<u16>,
    },
}

/// A gain for each channel that moves from where the last block left it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Gain {
    pub(crate) target: [f32; 2],
    pub(crate) applied: [f32; 2],
}

/// A delay line in the plan's buffer, after the work buffers: `len`
/// frames for each channel at `start`, left then right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ring {
    pub(crate) start: usize,
    pub(crate) len: usize,
    pub(crate) at: usize,
}

/// The tag of the meter of a plan's input: what goes into the chain.
pub const INPUT_TAG: u64 = u64::MAX;
/// The tag of the meter of a plan's output: what comes out of the chain.
pub const OUTPUT_TAG: u64 = u64::MAX - 1;

/// How many parts a window of mean power has: each holds an equal share of
/// its time.
const WINDOW_BUCKETS: usize = 12;

/// The loudness that a silent window reads, in LUFS: the absolute gate of
/// BS.1770. A window never reads less.
pub const LOUDNESS_FLOOR: f32 = -70.0;

/// The level under which a meter shows nothing: -60 dB, linear. A held
/// peak that falls under it is stored as exactly zero, so a silent engine
/// makes no new meter value.
pub const METER_FLOOR: f32 = 0.001;

/// A held peak `held` after one block of fall: `held * fall`, or zero
/// when that is under [`METER_FLOOR`].
#[inline]
pub(crate) fn fallen(held: f32, fall: f32) -> f32 {
    let fell = held * fall;
    if fell < METER_FLOOR { 0.0 } else { fell }
}

/// The frames of each of the 12 parts of a window of mean power, at a
/// sample rate.
#[derive(Clone, Copy)]
pub(crate) struct WindowSpec {
    /// The frames of one of the 12 parts of the window.
    bucket: f64,
    rate: f64,
}

impl WindowSpec {
    /// The spec of a window of `seconds` at the sample rate `rate`, which
    /// is above 0 ([`crate::Engine::new`] refuses another).
    pub(crate) fn new(rate: f64, seconds: f64) -> Self {
        Self { bucket: (rate * seconds / WINDOW_BUCKETS as f64).max(1.0), rate }
    }
}

/// The mean power of a signal over about the last seconds of a
/// [`WindowSpec`], from the sums of its blocks. The window moves on by a
/// twelfth of its time at once, so it holds between eleven and twelve
/// twelfths of the time. On the audio thread: it allocates nothing.
#[derive(Clone, Copy, Default)]
pub(crate) struct PowerWindow {
    /// The power of each frame added up, in each part of the window.
    sums: [f64; WINDOW_BUCKETS],
    frames: [u32; WINDOW_BUCKETS],
    at: usize,
    /// Each part has been filled once: the window holds its whole time.
    full: bool,
}

impl PowerWindow {
    /// The seconds of sound that the window holds: its whole time once it
    /// went round, though it then holds 11 to 12 of its 12 parts.
    pub(crate) fn seconds(&self, spec: &WindowSpec) -> f32 {
        let frames = if self.full {
            spec.bucket * WINDOW_BUCKETS as f64
        } else {
            f64::from(self.frames.iter().sum::<u32>())
        };
        (frames / spec.rate) as f32
    }

    /// Add the power `sum` of `frames` frames, and give the mean power of
    /// the window.
    pub(crate) fn add(&mut self, sum: f64, frames: u32, spec: &WindowSpec) -> f64 {
        if f64::from(self.frames[self.at]) >= spec.bucket {
            self.at = (self.at + 1) % WINDOW_BUCKETS;
            self.full |= self.at == 0;
            self.sums[self.at] = 0.0;
            self.frames[self.at] = 0;
        }
        self.sums[self.at] += sum;
        self.frames[self.at] += frames;
        let frames: u32 = self.frames.iter().sum();
        self.sums.iter().sum::<f64>() / f64::from(frames.max(1))
    }
}

/// What each loudness window of a block shares: the parts of the window,
/// and the K-weighting filter of the sample rate.
#[derive(Clone, Copy)]
pub(crate) struct LoudnessSpec {
    window: WindowSpec,
    k: [Biquad; 2],
}

impl LoudnessSpec {
    /// The spec of a window of `seconds` at the sample rate `rate`, which
    /// is above 0 ([`crate::Engine::new`] refuses another).
    pub(crate) fn new(rate: f64, seconds: f64) -> Self {
        Self { window: WindowSpec::new(rate, seconds), k: k_weighting(rate) }
    }
}

/// The loudness of BS.1770 of a signal: the K-weighted power of both
/// channels summed, over the time of its [`LoudnessSpec`] (3 s for the
/// short-term loudness of EBU R 128, 0.4 s for the momentary loudness), from
/// its blocks. On the audio thread: it allocates nothing.
#[derive(Clone, Copy, Default)]
pub(crate) struct LoudnessWindow {
    power: PowerWindow,
    /// The state of the two stages of the K-weighting of each channel.
    k: [[Biquad; 2]; 2],
    /// It measured the last block: what it holds goes on. A window that
    /// starts to measure again starts empty.
    measuring: bool,
}

impl LoudnessWindow {
    /// Measure nothing: nobody reads this window now. It costs nothing,
    /// and the next block that it measures starts it empty.
    pub(crate) fn rest(&mut self) {
        self.measuring = false;
    }

    /// The seconds of sound that the window holds: its whole time once it
    /// went round, though it then holds 11 to 12 of its 12 parts.
    pub(crate) fn seconds(&self, spec: &LoudnessSpec) -> f32 {
        self.power.seconds(&spec.window)
    }

    fn start(&mut self) {
        if !self.measuring {
            *self = Self { measuring: true, ..Self::default() };
        }
    }

    /// Add a stereo block and give the loudness of the window in LUFS, at
    /// least [`LOUDNESS_FLOOR`].
    pub(crate) fn add(&mut self, left: &[f32], right: &[f32], spec: &LoudnessSpec) -> f32 {
        self.start();
        for channel in &mut self.k {
            for (stage, design) in channel.iter_mut().zip(&spec.k) {
                stage.b = design.b;
                stage.a = design.a;
            }
        }
        let mut sum = 0.0;
        for (&l, &r) in left.iter().zip(right) {
            for (channel, x) in self.k.iter_mut().zip([l, r]) {
                let shelved = channel[0].run(f64::from(x));
                let weighted = channel[1].run(shelved);
                sum += weighted * weighted;
            }
        }
        for stage in self.k.iter_mut().flatten() {
            stage.flush_denormals();
        }
        self.add_power(sum, u32::try_from(left.len()).unwrap_or(u32::MAX), spec)
    }

    /// Add `frames` frames of silence, as a device that sleeps plays.
    pub(crate) fn add_silence(&mut self, frames: u32, spec: &LoudnessSpec) -> f32 {
        self.start();
        self.k = Default::default();
        self.add_power(0.0, frames, spec)
    }

    fn add_power(&mut self, sum: f64, frames: u32, spec: &LoudnessSpec) -> f32 {
        let power = self.power.add(sum, frames, &spec.window);
        if power <= 0.0 {
            return LOUDNESS_FLOOR;
        }
        (lufs(power) as f32).max(LOUDNESS_FLOOR)
    }
}

/// The peaks and the loudness of the splits and branches of a plan, and
/// of its input and output, which the audio thread writes and the main
/// thread reads. Each meter has the tag of its node, or [`INPUT_TAG`] or
/// [`OUTPUT_TAG`].
#[derive(Debug, Default)]
pub struct PlanMeters {
    tags: Box<[u64]>,
    peaks: Box<[[AtomicF32; 2]]>,
    loudness: Box<[AtomicF32]>,
    /// The loudness of the chain and of its devices is measured: someone
    /// reads it ([`PlanMeters::measure_loudness`]).
    measuring: AtomicBool,
    /// The seconds of sound that the window of the output holds.
    heard: AtomicF32,
}

impl PlanMeters {
    /// Measure the loudness of this chain and of its devices, or stop.
    /// It costs nothing while it is off: the peaks are measured always.
    /// The audio thread reads the flag at each block, so a change takes
    /// no message, no lock and no allocation.
    pub fn measure_loudness(&self, on: bool) {
        if self.measuring.swap(on, Relaxed) != on {
            self.heard.store(0.0, Relaxed);
        }
    }

    /// Whether the loudness is measured.
    pub fn measures_loudness(&self) -> bool {
        self.measuring.load(Relaxed)
    }

    /// The seconds of sound behind the loudness of the output: 0 while it
    /// is not measured and until the first block of a new measure, then up
    /// to 3, and 3 once the window is full.
    pub fn loudness_seconds(&self) -> f32 {
        self.heard.load(Relaxed)
    }

    pub(crate) fn is_output(&self, meter: u16) -> bool {
        self.tags.get(meter as usize) == Some(&OUTPUT_TAG)
    }

    pub(crate) fn hear(&self, seconds: f32) {
        self.heard.store(seconds, Relaxed);
    }

    fn at(&self, tag: u64) -> Option<usize> {
        self.tags.iter().position(|t| *t == tag)
    }

    /// The peak `(left, right)` of the split or branch `tag`, linear,
    /// falling as a part's meter falls.
    pub fn peak(&self, tag: u64) -> Option<(f32, f32)> {
        let [l, r] = &self.peaks[self.at(tag)?];
        Some((l.load(Relaxed), r.load(Relaxed)))
    }

    /// The loudness of the node `tag` in LUFS: the short-term loudness of
    /// EBU R 128, over about the last 3 s that played, at least
    /// [`LOUDNESS_FLOOR`].
    pub fn loudness(&self, tag: u64) -> Option<f32> {
        Some(self.loudness[self.at(tag)?].load(Relaxed))
    }

    pub(crate) fn store(&self, meter: u16, peak: [f32; 2], fall: f32, loudness: f32) {
        let meter = meter as usize;
        if let Some(m) = self.peaks.get(meter) {
            for (ch, p) in peak.into_iter().enumerate() {
                let held = fallen(m[ch].load(Relaxed), fall);
                m[ch].store(p.max(held), Relaxed);
            }
        }
        if let Some(l) = self.loudness.get(meter) {
            l.store(loudness, Relaxed);
        }
    }
}

/// A compiled chain: what the audio thread runs for one processor slot.
/// Only [`compile`] makes one.
pub struct GraphPlan {
    pub(crate) ops: Box<[Op]>,
    /// The work buffers (from buffer 1, `2 * MAX_BLOCK` each), then the
    /// delay lines.
    pub(crate) arena: Box<[f32]>,
    /// How many work buffers are at the start of `arena`.
    pub(crate) bufs: usize,
    /// The event lists from 1.
    pub(crate) events: Box<[EventBuf]>,
    pub(crate) crossovers: Box<[Crossover]>,
    pub(crate) allpasses: Box<[Allpass]>,
    pub(crate) gains: Box<[Gain]>,
    pub(crate) rings: Box<[Ring]>,
    pub(crate) meters: Arc<PlanMeters>,
    /// The loudness window of each meter, which only the audio thread uses.
    pub(crate) windows: Box<[LoudnessWindow]>,
    /// The sources of modulation that a link reads.
    pub(crate) mods: Box<[ModState]>,
    /// The links, in the order of their device and parameter.
    pub(crate) links: Box<[ModLink]>,
    latency: u32,
}

impl GraphPlan {
    /// The frames by which the output of the chain is behind its input.
    pub fn latency(&self) -> u32 {
        self.latency
    }

    /// The meters of the plan's splits and branches.
    pub fn meters(&self) -> &Arc<PlanMeters> {
        &self.meters
    }

    /// How many stereo buffers the plan holds besides the slot's own.
    pub fn buffers(&self) -> usize {
        self.bufs
    }

    /// True when `other` has the same operations and delay lines: then the
    /// state of one goes on in the other.
    pub fn same_shape(&self, other: &GraphPlan) -> bool {
        self.ops == other.ops
            && self.rings.len() == other.rings.len()
            && self.rings.iter().zip(other.rings.iter()).all(|(a, b)| a.len == b.len)
    }

    /// Go on from where `old`, of the same shape, is: its filters, its
    /// delay lines and the gains it applied. The new values become the
    /// targets the gains move to. On the audio thread: no allocation.
    pub(crate) fn adopt(&mut self, old: &mut GraphPlan) {
        debug_assert!(self.same_shape(old));
        for (new, old) in self.crossovers.iter_mut().zip(old.crossovers.iter()) {
            new.adopt(old);
        }
        for (new, old) in self.allpasses.iter_mut().zip(old.allpasses.iter()) {
            new.adopt(old);
        }
        for (new, old) in self.gains.iter_mut().zip(old.gains.iter()) {
            new.applied = old.applied;
        }
        let lines = self.bufs * 2 * MAX_BLOCK;
        self.arena[lines..].copy_from_slice(&old.arena[lines..]);
        for (new, old) in self.rings.iter_mut().zip(old.rings.iter()) {
            new.at = old.at;
        }
        // The meters go on in the new plan's table.
        for (new, old) in self.meters.peaks.iter().zip(old.meters.peaks.iter()) {
            for ch in 0..2 {
                new[ch].store(old[ch].load(Relaxed), Relaxed);
            }
        }
        for (new, old) in self.meters.loudness.iter().zip(old.meters.loudness.iter()) {
            new.store(old.load(Relaxed), Relaxed);
        }
        self.meters.hear(old.meters.loudness_seconds());
        for (new, old) in self.windows.iter_mut().zip(old.windows.iter()) {
            *new = *old;
        }
        for new in self.mods.iter_mut() {
            if let Some(old) = old.mods.iter().find(|old| new.same_kind(old)) {
                new.adopt(old);
            }
        }
    }

    /// Give the macro `tag` the value of its lane, 0 to 1. A macro that no
    /// link reads is not in the plan, and nothing happens.
    pub(crate) fn automate_macro(&mut self, tag: u64, value: f32) {
        if let Some(m) = self.mods.iter_mut().find(|m| m.tag == tag) {
            m.automate(value);
        }
    }

    /// Give each macro back the value of the project: the lanes changed.
    pub(crate) fn release_macros(&mut self) {
        for m in self.mods.iter_mut() {
            m.release();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use paw_test_support::assert_close;

    /// A block of `n` frames of a sine of `hz` with the peak `peak`, from the frame `from`.
    fn sine(hz: f64, peak: f64, from: usize, n: usize) -> Vec<f32> {
        (from..from + n).map(|i| (peak * (std::f64::consts::TAU * hz * i as f64 / 48000.0).sin()) as f32).collect()
    }

    #[test]
    fn a_held_peak_falls_to_exactly_zero_when_it_passes_the_floor() {
        let fall = (-128.0_f32 / (48000.0 * 0.3)).exp();
        let mut peak = 0.5_f32;
        let mut blocks = 0;
        while peak != 0.0 {
            let before = peak;
            peak = fallen(peak, fall);
            blocks += 1;
            assert!(peak == 0.0 || peak >= METER_FLOOR, "a level under the floor is kept: {before} -> {peak}");
            assert!(blocks <= 700, "the peak still falls after 700 blocks: {peak}");
        }
        assert_eq!(blocks, 700, "the blocks from 0.5 to the floor: 0.3 s * ln(500) at 128 frames");
    }

    #[test]
    fn a_loudness_window_forgets_what_played_more_than_its_time_ago() {
        let spec = LoudnessSpec::new(48000.0, 3.0);
        let mut w = LoudnessWindow::default();
        let mut reading = LOUDNESS_FLOOR;
        for block in 0..150 {
            let loud = sine(997.0, 1.0, block * 480, 480);
            reading = w.add(&loud, &loud, &spec);
        }
        assert_close!(w.seconds(&spec), 1.5, 1e-6, "after 1.5 s the window holds 1.5 s");
        for block in 150..300 {
            let loud = sine(997.0, 1.0, block * 480, 480);
            reading = w.add(&loud, &loud, &spec);
        }
        assert!((reading - 0.0).abs() < 0.05, "a full-scale sine on both channels is about 0 LUFS, not {reading}");
        for block in 300..330 {
            let loud = sine(997.0, 1.0, block * 480, 480);
            reading = w.add(&loud, &loud, &spec);
        }
        assert_close!(w.seconds(&spec), 3.0, 1e-6, "a window that went round holds its whole time, whatever its last part holds");
        for block in 300..600 {
            let quiet = sine(997.0, 0.1, block * 480, 480);
            reading = w.add(&quiet, &quiet, &spec);
        }
        assert!((reading - -20.0).abs() < 0.05, "after 3 s of a sine 20 dB lower, only it counts: {reading}");
        for _ in 0..300 {
            reading = w.add_silence(480, &spec);
        }
        assert_close!(reading, LOUDNESS_FLOOR, 1e-6, "3 s of silence reads the floor");
    }
}
