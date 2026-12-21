//! Modulation in a plan: the sources of the containers of a chain (macros,
//! LFOs, followers, MIDI sources, random sources) and the links that move
//! parameters of its devices.
//!
//! The compiler puts only the sources that a link reads into the
//! [`Program`](super::Program). A chain with no link compiles to no
//! operation of modulation, so a modulator that nothing reads costs
//! nothing. [`source_of`] reads the source of a modulator of the chain.
//!
//! Once a block, at the start of the plan, [`Op::Modulate`](super::Op)
//! moves each source on and adds `depth * value` of each link to its
//! parameter. A follower measures the input of its split where the plan
//! reaches it ([`Op::Follow`](super::Op)), so the block after reads it.
//! On the audio thread all of it is plain arithmetic on the plan's own
//! arrays: no allocation, no lock and no wait.
//!
//! The device keeps the base value of each modulated parameter
//! ([`ModTarget`]): the value that the project, a lane or a key gives it.
//! The modulation adds to that base, and the project keeps only the base.

use paw_types::chain::{BuiltinModulator, Modulator};
use paw_types::{Ctl, EventKind};
use serde_json::{Map, Value};

use crate::event::EventBuf;
use crate::slot::DeviceSlot;

/// The shape of an LFO.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LfoShape {
    Sine,
    Triangle,
    Square,
    /// Up from -1 to 1 in each cycle.
    Saw,
}

/// What a MIDI source reads from the events that come into the chain.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiSource {
    /// The velocity of the last note, 0 to 1.
    Velocity,
    /// The key of the last note, 0 (key 0) to 1 (key 127).
    Key,
    /// A control change, 0 to 1.
    Cc(u8),
    /// Channel pressure, 0 to 1.
    Pressure,
    /// The pitch wheel, -1 to 1.
    Bend,
}

/// A source of modulation, as the main thread describes it.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    /// A macro: a value from 0 to 1 that the project or a lane sets.
    Macro { value: f32 },
    /// A wave from -1 to 1.
    Lfo {
        /// Cycles a second, when `sync` is `None`.
        rate: f32,
        /// Beats of one cycle: the LFO follows the song.
        sync: Option<f64>,
        shape: LfoShape,
        /// Where the cycle starts, 0 to 1.
        phase: f32,
    },
    /// The level of the input of a split, 0 to 1.
    Follower {
        /// Seconds to rise to a louder level, and to fall to a quieter one.
        attack: f32,
        release: f32,
    },
    Midi(MidiSource),
    /// A new value from -1 to 1 `rate` times a second, held, and glided
    /// over the share `smooth` (0 to 1) of each step.
    Random { rate: f32, smooth: f32, seed: u64 },
}

/// A source of a container in the tree of a plan.
#[derive(Clone, Debug, PartialEq)]
pub struct Modulation {
    /// What the main thread knows the source by: its node id.
    pub tag: u64,
    pub source: Source,
    /// For a follower: the tag of the split whose input it hears.
    pub hears: Option<u64>,
}

/// A link of a source to a parameter of a device of the chain.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModLink {
    /// The index of the source in the sources of the plan.
    pub source: usize,
    pub device: DeviceSlot,
    /// The index of the parameter in the device's list.
    pub param: u32,
    /// How far a source at 1 moves the parameter, in its own unit.
    pub depth: f32,
}

/// A parameter of a device that links move, as the device holds it. Made
/// on the main thread; the audio thread changes its fields only.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModTarget {
    pub param: u32,
    /// The value without modulation: what the project, a lane or a key set.
    pub base: f32,
    pub min: f32,
    pub max: f32,
    /// The sum of the links in the last block.
    pub offset: f32,
    /// The device moves the parameter itself
    /// ([`Device::modulate`](crate::Device::modulate)).
    pub native: bool,
}

impl ModTarget {
    /// A target with no offset yet.
    pub fn new(param: u32, base: f32, min: f32, max: f32) -> Self {
        Self { param, base, min, max, offset: 0.0, native: false }
    }

    /// The value that the device plays: the base and the offset, in the
    /// range of the parameter.
    pub fn value(&self) -> f32 {
        let value = self.base + self.offset;
        if self.min <= self.max { value.clamp(self.min, self.max) } else { value }
    }
}

/// The value of an LFO of `shape` at `phase` (cycles; only the part after
/// the point counts), from -1 to 1. The engine and a bake of a link to
/// automation use this one function.
pub fn lfo_value(shape: LfoShape, phase: f64) -> f32 {
    let p = phase.rem_euclid(1.0);
    let v = match shape {
        LfoShape::Sine => (std::f64::consts::TAU * p).sin(),
        LfoShape::Triangle => {
            if p < 0.25 {
                4.0 * p
            } else if p < 0.75 {
                2.0 - 4.0 * p
            } else {
                4.0 * p - 4.0
            }
        }
        LfoShape::Square => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        LfoShape::Saw => 2.0 * p - 1.0,
    };
    v as f32
}

/// The value of step `step` of a random source of `seed`, from -1 to 1. The
/// same seed and step give the same value, in the engine and in a bake.
pub fn random_step(seed: u64, step: u64) -> f32 {
    let mut x = seed ^ step.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^= x >> 31;
    let unit = (x >> 11) as f64 / (1u64 << 53) as f64;
    (unit * 2.0 - 1.0) as f32
}

/// The phase of an LFO at a place of the song: `beats` and `seconds` from
/// its start. A bake of a link and the engine while the song plays agree.
/// The held value of a random source of `seed` that steps `rate` times a
/// second, `seconds` into the song.
#[expect(clippy::cast_sign_loss, reason = "the count of steps is not negative after max")]
pub fn random_at(seed: u64, seconds: f64, rate: f32) -> f32 {
    random_step(seed, (seconds * f64::from(rate.max(0.0))).max(0.0).floor() as u64)
}

pub fn lfo_phase(rate: f32, sync: Option<f64>, phase: f32, beats: f64, seconds: f64) -> f64 {
    let cycles = match sync {
        Some(len) if len > 0.0 => beats / len,
        _ => seconds * f64::from(rate.max(0.0)),
    };
    f64::from(phase) + cycles
}

/// The time of a block, as a source reads it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    pub(crate) playing: bool,
    pub(crate) beats: f64,
    pub(crate) seconds: f64,
    pub(crate) tempo: f64,
    pub(crate) frames: usize,
    pub(crate) rate: f32,
}

impl Moment {
    fn block_seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.rate.max(1.0))
    }
}

/// A source and what it keeps from block to block.
#[derive(Clone, Debug)]
pub(crate) struct ModState {
    pub(crate) tag: u64,
    pub(crate) source: Source,
    /// The cycles of a free LFO, or the seconds of a free random source,
    /// while the song does not play.
    pub(crate) free: f64,
    /// The level of a follower, or the glided value of a random source.
    level: f32,
    /// The last value that a MIDI source read.
    midi: f32,
    /// The value that a lane gives a macro, over the project's.
    automated: Option<f32>,
    /// The value of this block.
    pub(crate) value: f32,
}

impl ModState {
    pub(crate) fn new(m: &Modulation) -> Self {
        let value = if let Source::Macro { value } = m.source { value } else { 0.0 };
        Self { tag: m.tag, source: m.source.clone(), free: 0.0, level: 0.0, midi: 0.0, automated: None, value }
    }

    /// True when `other` is a source of the same kind: then its state goes
    /// on in this one.
    pub(crate) fn same_kind(&self, other: &ModState) -> bool {
        std::mem::discriminant(&self.source) == std::mem::discriminant(&other.source) && self.tag == other.tag
    }

    /// Go on from `old`: its phase, level, last values and the value of a
    /// lane. A macro keeps the new value of the project.
    pub(crate) fn adopt(&mut self, old: &ModState) {
        self.free = old.free;
        self.level = old.level;
        self.midi = old.midi;
        self.automated = old.automated;
        if !matches!(self.source, Source::Macro { .. }) {
            self.value = old.value;
        }
    }

    /// Give a macro the value of its lane, 0 to 1.
    pub(crate) fn automate(&mut self, value: f32) {
        if matches!(self.source, Source::Macro { .. }) {
            self.automated = Some(value.clamp(0.0, 1.0));
        }
    }

    /// Give a macro back the value of the project: its lane stopped.
    pub(crate) fn release(&mut self) {
        self.automated = None;
    }

    /// Move the source on by one block and keep its value.
    pub(crate) fn advance(&mut self, at: &Moment, events: &EventBuf) {
        self.value = match self.source {
            Source::Macro { value } => self.automated.unwrap_or(value),
            Source::Lfo { rate, sync, shape, phase } => {
                let cycles = if at.playing {
                    lfo_phase(rate, sync, phase, at.beats, at.seconds)
                } else {
                    let step = match sync {
                        Some(len) if len > 0.0 => at.block_seconds() * at.tempo / 60.0 / len,
                        _ => at.block_seconds() * f64::from(rate.max(0.0)),
                    };
                    let now = f64::from(phase) + self.free;
                    self.free = (self.free + step).rem_euclid(1.0);
                    now
                };
                lfo_value(shape, cycles)
            }
            Source::Follower { .. } => self.level,
            Source::Midi(which) => {
                for event in events.as_slice() {
                    self.midi = midi_value(which, &event.kind).unwrap_or(self.midi);
                }
                self.midi
            }
            Source::Random { rate, smooth, seed } => {
                let seconds = if at.playing {
                    at.seconds
                } else {
                    self.free += at.block_seconds();
                    self.free
                };
                let held = random_at(seed, seconds, rate);
                let glide = f64::from(smooth.clamp(0.0, 1.0)) / f64::from(rate.max(1e-3));
                self.level = if glide <= 0.0 {
                    held
                } else {
                    let k = 1.0 - (-at.block_seconds() / glide).exp();
                    self.level + (held - self.level) * k as f32
                };
                self.level
            }
        };
    }

    /// A follower hears a block of the input of its split.
    pub(crate) fn hear(&mut self, left: &[f32], right: &[f32], rate: f32) {
        let Source::Follower { attack, release } = self.source else { return };
        let peak = left.iter().chain(right).fold(0.0f32, |m, s| m.max(s.abs())).min(1.0);
        let seconds = left.len() as f32 / rate.max(1.0);
        let time = if peak > self.level { attack } else { release };
        let k = if time <= 0.0 { 1.0 } else { 1.0 - (-seconds / time).exp() };
        self.level += (peak - self.level) * k;
        if self.level < SILENT {
            self.level = 0.0;
        }
    }
}

/// The level under which a follower is at rest: 0, so that its level
/// never becomes a denormal number in a long silence.
const SILENT: f32 = 1e-20;

/// What a MIDI source of kind `which` reads from `kind`, if it reads it.
fn midi_value(which: MidiSource, kind: &EventKind) -> Option<f32> {
    match (which, *kind) {
        (MidiSource::Velocity, EventKind::NoteOn { vel, .. }) => Some(vel.clamp(0.0, 1.0)),
        (MidiSource::Key, EventKind::NoteOn { key, .. }) => Some(f32::from(key) / 127.0),
        (MidiSource::Cc(n), EventKind::Control { ctl: Ctl::Cc(c), value, .. }) if c == n => {
            Some(value.clamp(0.0, 1.0) as f32)
        }
        (MidiSource::Pressure, EventKind::Control { ctl: Ctl::Pressure, value, .. }) => {
            Some(value.clamp(0.0, 1.0) as f32)
        }
        (MidiSource::Bend, EventKind::Control { ctl: Ctl::Bend, value, .. }) => Some(value.clamp(-1.0, 1.0) as f32),
        _ => None,
    }
}

/// `v` at the width of the engine's values.
#[expect(clippy::cast_possible_truncation, reason = "the engine plays its values as f32")]
pub fn narrow(v: f64) -> f32 {
    v as f32
}

fn number(values: &Map<String, Value>, key: &str, default: f64) -> f64 {
    values.get(key).and_then(Value::as_f64).filter(|v| v.is_finite()).unwrap_or(default)
}

fn word<'a>(values: &'a Map<String, Value>, key: &str) -> Option<&'a str> {
    values.get(key).and_then(Value::as_str)
}

/// The beats of a note length such as `1/4` (a quarter note, one beat),
/// `1/8.` (dotted) or `1/8t` (a triplet).
pub fn note_beats(text: &str) -> Option<f64> {
    let (text, scale) = match text.strip_suffix('.') {
        Some(rest) => (rest, 1.5),
        None => match text.strip_suffix('t') {
            Some(rest) => (rest, 2.0 / 3.0),
            None => (text, 1.0),
        },
    };
    let (num, den) = text.split_once('/').unwrap_or((text, "1"));
    let (num, den): (f64, f64) = (num.trim().parse().ok()?, den.trim().parse().ok()?);
    (num > 0.0 && den > 0.0).then(|| 4.0 * num / den * scale)
}

/// The shape of an LFO by its name.
pub fn lfo_shape(name: &str) -> Option<LfoShape> {
    Some(match name {
        "sine" => LfoShape::Sine,
        "triangle" => LfoShape::Triangle,
        "square" => LfoShape::Square,
        "saw" => LfoShape::Saw,
        _ => return None,
    })
}

/// What a MIDI source reads, by its name, and the controller of `cc`.
pub fn midi_source(name: &str, cc: u8) -> Option<MidiSource> {
    Some(match name {
        "velocity" => MidiSource::Velocity,
        "key" => MidiSource::Key,
        "cc" => MidiSource::Cc(cc.min(127)),
        "pressure" => MidiSource::Pressure,
        "bend" => MidiSource::Bend,
        _ => return None,
    })
}

/// The source of a modulator of a kind that the engine runs, from its
/// values. A value that is not there has its default; see the reference of
/// the devices view for each value.
pub fn source_of(m: &Modulator) -> Option<Source> {
    let v = &m.values;
    Some(match BuiltinModulator::of(&m.kind)? {
        BuiltinModulator::Lfo => Source::Lfo {
            rate: narrow(number(v, "rate", 1.0).max(0.0)),
            sync: word(v, "sync").and_then(note_beats),
            shape: word(v, "shape").and_then(lfo_shape).unwrap_or(LfoShape::Sine),
            phase: narrow((number(v, "phase", 0.0) / 100.0).rem_euclid(1.0)),
        },
        BuiltinModulator::Follower => Source::Follower {
            attack: narrow(number(v, "attack", 10.0).max(0.0) / 1000.0),
            release: narrow(number(v, "release", 200.0).max(0.0) / 1000.0),
        },
        BuiltinModulator::Midi => {
            let cc = v.get("cc").and_then(Value::as_u64).and_then(|c| u8::try_from(c).ok()).unwrap_or(1);
            Source::Midi(word(v, "source").and_then(|s| midi_source(s, cc)).unwrap_or(MidiSource::Velocity))
        }
        BuiltinModulator::Random => Source::Random {
            rate: narrow(number(v, "rate", 4.0).max(0.0)),
            smooth: narrow(number(v, "smooth", 0.0).clamp(0.0, 1.0)),
            seed: v.get("seed").and_then(Value::as_u64).unwrap_or(m.id.get()),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use paw_test_support::assert_close;

    #[test]
    fn each_shape_of_an_lfo_starts_and_turns_where_its_name_says() {
        let at = |shape, phase| lfo_value(shape, phase);
        assert_close!([at(LfoShape::Sine, 0.25), at(LfoShape::Sine, 0.75)], [1.0, -1.0], 1e-6);
        assert_close!([at(LfoShape::Triangle, 0.0), at(LfoShape::Triangle, 0.25), at(LfoShape::Triangle, 0.75)], [0.0, 1.0, -1.0], 1e-6);
        assert_close!([at(LfoShape::Square, 0.1), at(LfoShape::Square, 0.6)], [1.0, -1.0], 1e-6);
        assert_close!([at(LfoShape::Saw, 0.0), at(LfoShape::Saw, 0.5), at(LfoShape::Saw, 1.25)], [-1.0, 0.0, -0.5], 1e-6);
    }

    #[test]
    fn a_random_source_gives_the_same_steps_for_the_same_seed() {
        let steps: Vec<f32> = (0..64).map(|k| random_step(7, k)).collect();
        assert_eq!(steps, (0..64).map(|k| random_step(7, k)).collect::<Vec<_>>());
        assert_ne!(steps, (0..64).map(|k| random_step(8, k)).collect::<Vec<_>>(), "another seed, other steps");
        assert!(steps.iter().all(|v| (-1.0..=1.0).contains(v)), "each step is from -1 to 1");
        assert!(steps.iter().any(|v| *v > 0.5) && steps.iter().any(|v| *v < -0.5), "the steps spread over the range");
    }

    #[test]
    fn a_follower_rises_with_a_loud_input_and_falls_in_silence() {
        let mut f = ModState::new(&Modulation { tag: 1, source: Source::Follower { attack: 0.0, release: 0.1 }, hears: None });
        f.hear(&[0.5; 64], &[-0.8; 64], 48000.0);
        assert_close!(f.level, 0.8, 1e-6, "an attack of 0 s takes the peak of both channels at once");
        for _ in 0..100 {
            f.hear(&[0.0; 480], &[0.0; 480], 48000.0);
        }
        assert!(f.level < 0.01, "a second of silence takes it down: {}", f.level);
        for _ in 0..800 {
            f.hear(&[0.0; 480], &[0.0; 480], 48000.0);
        }
        assert_eq!(f.level.to_bits(), 0, "a long silence takes it to 0, not to a denormal number");
    }

    #[test]
    fn a_midi_source_keeps_the_last_value_that_it_read() {
        let mut m = ModState::new(&Modulation { tag: 1, source: Source::Midi(MidiSource::Cc(1)), hears: None });
        let mut events = EventBuf::with_capacity(4);
        events.push(crate::event::Event { frame: 0, kind: EventKind::Control { ctl: Ctl::Cc(1), value: 0.25, ch: 0 } });
        events.push(crate::event::Event { frame: 1, kind: EventKind::Control { ctl: Ctl::Cc(2), value: 0.9, ch: 0 } });
        let at = Moment { playing: false, beats: 0.0, seconds: 0.0, tempo: 120.0, frames: 64, rate: 48000.0 };
        m.advance(&at, &events);
        assert_close!(m.value, 0.25, 1e-6, "CC 1, not CC 2");
        m.advance(&at, &EventBuf::with_capacity(1));
        assert_close!(m.value, 0.25, 1e-6, "a block with no CC 1 keeps the value");
    }

    #[test]
    fn a_note_length_gives_its_beats() {
        let cases = [("1/4", Some(1.0)), ("1/1", Some(4.0)), ("1/8.", Some(0.75)), ("1/4t", Some(2.0 / 3.0)), ("2", Some(8.0)), ("0/4", None), ("x", None)];
        for (text, beats) in cases {
            assert_eq!(note_beats(text), beats, "{text}");
        }
    }

    #[test]
    fn a_modulator_with_no_values_has_the_defaults_of_its_kind_and_one_of_another_kind_moves_nothing() {
        let m = |kind: &str| Modulator { id: 5.into(), kind: kind.parse().unwrap(), name: String::new(), values: Map::new() };
        assert_eq!(source_of(&m("lfo")), Some(Source::Lfo { rate: 1.0, sync: None, shape: LfoShape::Sine, phase: 0.0 }));
        assert_eq!(source_of(&m("follower")), Some(Source::Follower { attack: 0.01, release: 0.2 }));
        assert_eq!(source_of(&m("midi")), Some(Source::Midi(MidiSource::Velocity)));
        assert_eq!(source_of(&m("random")), Some(Source::Random { rate: 4.0, smooth: 0.0, seed: 5 }));
        assert_eq!(source_of(&m("drums.envelope")), None);
    }
}
