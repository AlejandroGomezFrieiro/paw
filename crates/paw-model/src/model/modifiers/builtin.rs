//! The built-in kinds of modifier: their tables of values ([`Field`]),
//! their values read ([`Builtin`]), what each does to the notes, and the
//! words of each entry for `K` and the label of a clip.
//!
//! Each kind is pure: the same notes, values and version give the same
//! notes, bit for bit. A kind that draws chance (`humanize`, `chance`)
//! draws from its `seed` only.

use std::cmp::Ordering;

use serde_json::Value;
use strum::VariantNames;

use super::fields::{Field, Values};
use super::{Midi, ModError, ModKind, Scope};
use crate::model::{Control, Note, Velocity};

/// The shortest note that a kind leaves: a 64th note.
const MIN_LENGTH: f64 = 1.0 / 64.0;

const TRANSPOSE: &[Field] = &[Field::whole("semitones", -127.0, 127.0, 0.0)];
const VELOCITY: &[Field] = &[
    Field::whole("add", -127.0, 127.0, 0.0),
    Field::percent("scale", 0.0, 400.0, 100.0),
    Field::whole("curve", -100.0, 100.0, 0.0),
    Field::whole("fixed", 0.0, 127.0, 0.0),
];
const QUANTIZE: &[Field] = &[
    Field::number("strength", 0.0, 1.0, 1.0),
    Field::beats("grid", MIN_LENGTH, 16.0, 0.25),
    Field::number("swing", 0.0, 1.0, 0.0),
    Field::switch("lengths", false),
];
const LENGTH: &[Field] = &[Field::number("factor", 0.01, 16.0, 1.0), Field::switch("legato", false)];
const HUMANIZE: &[Field] = &[
    Field::beats("time", 0.0, 1.0, 0.02),
    Field::whole("velocity", 0.0, 127.0, 8.0),
    Field::number("length", 0.0, 1.0, 0.0),
    Field::whole("seed", 1.0, 2_147_483_646.0, 1.0),
];
const RANGE: &[Field] = &[
    Field::whole("low", 0.0, 127.0, 0.0),
    Field::whole("high", 0.0, 127.0, 127.0),
    Field::choice("mode", &["fold", "drop"], "fold"),
];
const DELAY: &[Field] = &[Field::beats("beats", -16.0, 16.0, 0.0)];
const CHANCE: &[Field] =
    &[Field::percent("percent", 0.0, 100.0, 100.0), Field::whole("seed", 1.0, 2_147_483_646.0, 1.0)];
const ARPEGGIATE: &[Field] = &[
    Field::beats("step", MIN_LENGTH, 16.0, 0.25),
    Field::choice("mode", <ArpMode as VariantNames>::VARIANTS, "up"),
    Field::number("gate", 0.01, 1.0, 1.0),
    Field::beats("together", 0.0, 1.0, 1.0 / 16.0),
];

impl BuiltinKind {
    /// The name of the kind in a project and in Lua: `transpose`.
    pub const fn word(self) -> &'static str {
        self.into_str()
    }

    /// The title of the kind, for `paw.kinds` and the tools.
    pub fn title(self) -> &'static str {
        match self {
            Self::Transpose => "Transpose: move each note by semitones",
            Self::Velocity => "Velocity: add, scale, curve or fix the velocities",
            Self::Quantize => "Quantize: move the starts to a grid",
            Self::Length => "Length: scale the lengths, or hold each note to the next",
            Self::Humanize => "Humanize: move starts, velocities and lengths by chance, from a seed",
            Self::Range => "Range: keep the notes between two pitches",
            Self::Delay => "Delay: move the notes later or earlier by beats",
            Self::Chance => "Chance: play each note with a chance, from a seed",
            Self::Arpeggiate => "Arpeggiate: play each chord as a broken chord",
        }
    }

    /// The values of the kind, the main value first: `+ -` change it.
    pub fn fields(self) -> &'static [Field] {
        match self {
            Self::Transpose => TRANSPOSE,
            Self::Velocity => VELOCITY,
            Self::Quantize => QUANTIZE,
            Self::Length => LENGTH,
            Self::Humanize => HUMANIZE,
            Self::Range => RANGE,
            Self::Delay => DELAY,
            Self::Chance => CHANCE,
            Self::Arpeggiate => ARPEGGIATE,
        }
    }

    /// The name of the main value of the kind.
    pub fn main(self) -> &'static str {
        self.fields()[0].name
    }

    /// The built-in kind of the name `word`, or `None` for the name of
    /// an extension kind.
    pub fn named(word: &str) -> Option<Self> {
        <Self as strum::VariantArray>::VARIANTS.iter().copied().find(|kind| kind.word() == word)
    }

    pub fn kind(self) -> ModKind {
        self.word().parse().expect("a built-in kind has a valid name")
    }
}

/// The values of a `velocity` entry.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dynamics {
    pub add: i64,
    /// In percent: 100 changes nothing.
    pub scale: f64,
    /// From -100 to 100: above 0 lifts the soft notes, below 0 lowers them.
    pub curve: f64,
    /// A velocity for each note, or 0 for none.
    pub fixed: i64,
}

/// The values of a `quantize` entry, as `paw.notes.quantize` takes them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Quantize {
    pub grid: f64,
    pub strength: f64,
    pub swing: f64,
    pub lengths: bool,
}

/// The order of the notes of an arpeggio, by the word of its `mode`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::Display, strum::EnumString, strum::VariantNames)]
#[strum(serialize_all = "lowercase")]
pub enum ArpMode {
    Up,
    Down,
    UpDown,
    Played,
}

/// A built-in modifier with its values read. The derive makes
/// [`BuiltinKind`] from it: the same variants without the values.
#[derive(Clone, Copy, Debug, PartialEq, strum::EnumDiscriminants)]
#[strum_discriminants(
    name(BuiltinKind),
    doc = "The built-in kinds of modifier, as the registry holds them.",
    derive(strum::IntoStaticStr, strum::VariantArray),
    strum(serialize_all = "lowercase", const_into_str)
)]
pub enum Builtin {
    /// Semitones up (down below 0). A note that this takes outside 0 to
    /// 127 does not play.
    Transpose { semitones: i8 },
    Velocity(Dynamics),
    Quantize(Quantize),
    /// Each length times `factor`; with `legato`, each note is held to the
    /// next start first.
    Length { factor: f64, legato: bool },
    /// Each start moves by up to `time` beats, each velocity by up to
    /// `velocity`, each length by up to the fraction `length`.
    Humanize { time: f64, velocity: f64, length: f64, seed: f64 },
    /// The notes from `low` to `high`: the others fold in by octaves, or
    /// do not play.
    Range { low: u8, high: u8, drop: bool },
    Delay { beats: f64 },
    /// Each note plays with a chance of `percent`.
    Chance { percent: f64, seed: f64 },
    /// A chord is the notes that start within `together` beats of its
    /// first note.
    Arpeggiate { step: f64, gate: f64, mode: ArpMode, together: f64 },
}

/// The version of the data of the built-in kinds.
pub(super) const BUILTIN_VERSION: crate::model::kinds::Version = crate::model::kinds::Version::ONE;

/// Park and Miller's numbers from a seed, in plain floating point: the
/// same numbers on each machine, and the same as musicops gave before
/// the kinds ran its humanize.
/// Each number stays under 2^53, so a float holds it exactly.
struct Draws(f64);

impl Draws {
    const MODULUS: f64 = 2_147_483_647.0;

    fn new(seed: f64) -> Self {
        Self(seed.abs().floor() % (Self::MODULUS - 1.0) + 1.0)
    }

    /// The next number, from 0 up to 1.
    fn next(&mut self) -> f64 {
        self.0 = self.0 * 16_807.0 % Self::MODULUS;
        (self.0 - 1.0) / (Self::MODULUS - 1.0)
    }

    /// The next number, from -1 up to 1.
    fn swing(&mut self) -> f64 {
        self.next() * 2.0 - 1.0
    }
}

/// `n` to the nearest whole number, a half up, as Lua's `paw.util.round`.
fn round(n: f64) -> i64 {
    (n + 0.5).floor() as i64
}

fn velocity_of(n: i64) -> Velocity {
    Velocity(n.clamp(1, 127) as u8)
}

/// The order of the notes after a kind that moves their starts: by start,
/// then by pitch, else as they came.
fn by_time(a: &Note, b: &Note) -> Ordering {
    a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch))
}

/// The lines that quantize moves a note to, in beats of the song.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lines<'a> {
    /// A line each `grid` beats from beat 0. Each second line is `swing`
    /// of a step later.
    Steps { grid: f64, swing: f64 },
    /// The lines of the song's grid in order, as `paw.timegrid` gives
    /// them: lines that start again at each bar and obey the meter, the
    /// triplets and the swing.
    Given(&'a [f64]),
}

impl Lines<'_> {
    /// Call `f` with lines in order that hold the lines on each side of
    /// `x`: all the given lines, or the five steps around `x`.
    #[expect(clippy::float_cmp, reason = "an odd line is found by its remainder of exactly one")]
    fn around<R>(self, x: f64, f: impl FnOnce(&[f64]) -> R) -> R {
        match self {
            Self::Steps { grid, swing } => {
                let k = (x / grid).floor();
                let line = |k: f64| k * grid + if k.rem_euclid(2.0) == 1.0 { swing * grid } else { 0.0 };
                f(&[-2.0, -1.0, 0.0, 1.0, 2.0].map(|d| line(k + d)))
            }
            Self::Given(lines) => f(lines),
        }
    }

    /// The line nearest `x`; halfway, the later one. With no line, `x`.
    pub fn nearest(self, x: f64) -> f64 {
        self.around(x, |lines| {
            let i = lines.partition_point(|l| *l <= x);
            match (i.checked_sub(1).map(|b| lines[b]), lines.get(i).copied()) {
                (Some(before), Some(after)) => {
                    if x - before < after - x {
                        before
                    } else {
                        after
                    }
                }
                (Some(line), None) | (None, Some(line)) => line,
                (None, None) => x,
            }
        })
    }

    /// The last line before `x`.
    pub fn before(self, x: f64) -> Option<f64> {
        self.around(x, |lines| lines.partition_point(|l| *l < x).checked_sub(1).map(|i| lines[i]))
    }

    /// The first line after `x`.
    pub fn after(self, x: f64) -> Option<f64> {
        self.around(x, |lines| lines.get(lines.partition_point(|l| *l <= x)).copied())
    }
}

impl Quantize {
    /// The lines of the values: a step of `grid` with its `swing`.
    pub fn steps(&self) -> Lines<'static> {
        Lines::Steps { grid: self.grid, swing: self.swing }
    }

    /// The start and length that quantize gives a note of `start` and
    /// `length` on `lines`. `offset` is added to a start to find its place
    /// on the lines (the start of the clip, for the lines of the song). A
    /// note starts on the last line before `within` at the latest, and
    /// stops at `within`, when it is given. With no line before `within`,
    /// a note does not move later, and it stays `MIN_LENGTH` long at
    /// least. With `lengths`, the end goes to the nearest line, one line
    /// after the start at least.
    /// `paw.notes.quantize` and the kind both call it.
    #[expect(clippy::float_cmp, reason = "a strength of exactly one moves a note onto its target")]
    pub fn place(&self, lines: Lines<'_>, start: f64, length: f64, offset: f64, within: Option<f64>) -> (f64, f64) {
        let Self { strength, lengths, .. } = *self;
        let target = lines.nearest(start + offset) - offset;
        let mut at = if strength == 1.0 { target } else { start + (target - start) * strength };
        let no_line_before_end = within.is_some_and(|end| lines.before(end + offset).is_none());
        if let Some(end) = within {
            at = match lines.before(end + offset) {
                Some(last) => at.min(last - offset),
                None => at.min(start),
            };
        }
        let at = at.max(0.0);
        let mut length = length;
        if lengths {
            let from = at + offset;
            let mut finish = lines.nearest(from + length);
            if finish <= from {
                finish = lines.after(from).unwrap_or(finish);
            }
            if finish > from {
                length += (finish - from - length) * strength;
            }
        }
        if let Some(end) = within {
            length = length.min(end - at);
            if no_line_before_end {
                length = length.max(MIN_LENGTH);
            }
        }
        (at, length)
    }
}

impl Dynamics {
    #[expect(clippy::float_cmp, reason = "a scale of exactly one hundred leaves the value as it is")]
    fn velocity(&self, velocity: u8) -> Velocity {
        if self.fixed > 0 {
            return velocity_of(self.fixed);
        }
        let mut v = f64::from(velocity);
        if self.curve != 0.0 {
            v = 127.0 * (v / 127.0).powf(2f64.powf(-self.curve / 50.0));
        }
        if self.scale != 100.0 {
            v = v * self.scale / 100.0;
        }
        velocity_of(round(v) + self.add)
    }

    /// True when only `add` changes the velocities, which Lua can take
    /// back (the piano roll shows the notes through it).
    #[expect(clippy::float_cmp, reason = "a modifier is the identity only when its values are exactly the neutral ones")]
    pub fn only_adds(&self) -> bool {
        self.scale == 100.0 && self.curve == 0.0 && self.fixed == 0
    }
}

impl ArpMode {
    /// The notes of `chord` (in the order they began) in the order that
    /// the arpeggio plays them.
    fn order<'a>(self, chord: &[&'a Note]) -> Vec<&'a Note> {
        if self == Self::Played {
            return chord.to_vec();
        }
        let mut up = chord.to_vec();
        up.sort_by_key(|n| n.pitch);
        match self {
            Self::Down => up.into_iter().rev().collect(),
            Self::UpDown => {
                let back: Vec<&Note> = up.iter().rev().skip(1).take(up.len().saturating_sub(2)).copied().collect();
                up.extend(back);
                up
            }
            Self::Up | Self::Played => up,
        }
    }
}

/// A grid of beats in words: `1/16` for a quarter of a beat, else beats.
fn grid_words(grid: f64) -> String {
    let parts = 4.0 / grid;
    if parts.fract() == 0.0 && parts >= 1.0 { format!("1/{parts}") } else { format!("{grid} beats") }
}

/// A fraction as a percent.
fn percent(fraction: f64) -> String {
    format!("{}%", (fraction * 100.0).round())
}

const EPS: f64 = 1e-9;

impl Builtin {
    /// Read the values of an entry of the kind `which`.
    pub fn read(which: BuiltinKind, params: &Value) -> Result<Self, ModError> {
        Self::of(which, &Values::read(which.word(), which.fields(), params)?)
    }

    /// The values of an entry of `which` as a file writes them, after a
    /// check: whole numbers with no fraction.
    pub fn written(which: BuiltinKind, params: &Value) -> Result<Value, ModError> {
        let values = Values::read(which.word(), which.fields(), params)?;
        Self::of(which, &values)?;
        Ok(values.params())
    }

    fn of(which: BuiltinKind, v: &Values) -> Result<Self, ModError> {
        Ok(match which {
            BuiltinKind::Transpose => Self::Transpose { semitones: v.whole("semitones") as i8 },
            BuiltinKind::Velocity => Self::Velocity(Dynamics {
                add: v.whole("add"),
                scale: v.number("scale"),
                curve: v.number("curve"),
                fixed: v.whole("fixed"),
            }),
            BuiltinKind::Quantize => Self::Quantize(Quantize {
                grid: v.number("grid"),
                strength: v.number("strength"),
                swing: v.number("swing"),
                lengths: v.switch("lengths"),
            }),
            BuiltinKind::Length => Self::Length { factor: v.number("factor"), legato: v.switch("legato") },
            BuiltinKind::Humanize => Self::Humanize {
                time: v.number("time"),
                velocity: v.number("velocity"),
                length: v.number("length"),
                seed: v.number("seed"),
            },
            BuiltinKind::Range => {
                let (low, high) = (v.whole("low") as u8, v.whole("high") as u8);
                if low > high {
                    return Err(ModError::Params {
                        kind: which.word().to_owned(),
                        reason: format!("its low pitch {low} is above its high pitch {high}"),
                    });
                }
                Self::Range { low, high, drop: v.word("mode") == "drop" }
            }
            BuiltinKind::Delay => Self::Delay { beats: v.number("beats") },
            BuiltinKind::Chance => Self::Chance { percent: v.number("percent"), seed: v.number("seed") },
            BuiltinKind::Arpeggiate => Self::Arpeggiate {
                step: v.number("step"),
                gate: v.number("gate"),
                mode: v.word("mode").parse().unwrap_or(ArpMode::Up),
                together: v.number("together"),
            },
        })
    }

    /// The entry in a few characters, for the label of a clip: `+3`,
    /// `v-10`, `q16`.
    pub fn short(&self) -> String {
        match *self {
            Self::Transpose { semitones } => format!("{semitones:+}"),
            Self::Velocity(d) if d.only_adds() => format!("v{:+}", d.add),
            Self::Velocity(_) => "vel".to_owned(),
            Self::Quantize(q) => match 4.0 / q.grid {
                parts if parts.fract() == 0.0 && parts >= 1.0 => format!("q{parts}"),
                _ => "q".to_owned(),
            },
            Self::Length { .. } => "len".to_owned(),
            Self::Humanize { .. } => "hum".to_owned(),
            Self::Range { .. } => "rng".to_owned(),
            Self::Delay { beats } => format!("d{beats:+}"),
            Self::Chance { percent, .. } => format!("{percent}%"),
            Self::Arpeggiate { .. } => "arp".to_owned(),
        }
    }

    /// The entry in words, for `K` and `:clip.stack`: `transpose +3`,
    /// `quantize 1/16 60%`.
    #[expect(clippy::float_cmp, reason = "a scale of exactly one hundred leaves the value as it is")]
    pub fn long(&self) -> String {
        match *self {
            Self::Transpose { semitones } => format!("transpose {semitones:+}"),
            Self::Velocity(d) => {
                let mut words = format!("velocity {:+}", d.add);
                if d.scale != 100.0 {
                    words += &format!(" scale {}%", d.scale);
                }
                if d.curve != 0.0 {
                    words += &format!(" curve {:+}", d.curve);
                }
                if d.fixed > 0 {
                    words += &format!(" fixed {}", d.fixed);
                }
                words
            }
            Self::Quantize(q) => {
                let mut words = format!("quantize {}", grid_words(q.grid));
                if q.strength != 1.0 {
                    words += &format!(" {}", percent(q.strength));
                }
                if q.swing != 0.0 {
                    words += &format!(" swing {}", percent(q.swing));
                }
                if q.lengths {
                    words += " lengths";
                }
                words
            }
            Self::Length { factor, legato } => {
                format!("length {}{}", percent(factor), if legato { " legato" } else { "" })
            }
            Self::Humanize { time, velocity, length, seed } => {
                let mut words = format!("humanize time {time} velocity {velocity}");
                if length != 0.0 {
                    words += &format!(" length {}", percent(length));
                }
                words + &format!(" seed {seed}")
            }
            Self::Range { low, high, drop } => format!("range {low} to {high} {}", if drop { "drop" } else { "fold" }),
            Self::Delay { beats } => format!("delay {beats:+} beats"),
            Self::Chance { percent, seed } => format!("chance {percent}% seed {seed}"),
            Self::Arpeggiate { step, gate, mode, .. } => {
                format!("arpeggiate {mode} {} gate {}", grid_words(step), percent(gate))
            }
        }
    }

    /// The pitch that a note of `pitch` plays at, or `None` when it does
    /// not play.
    fn pitch(&self, pitch: u8) -> Option<u8> {
        match *self {
            Self::Transpose { semitones } => {
                u8::try_from(i16::from(pitch) + i16::from(semitones)).ok().filter(|p| *p <= 127)
            }
            Self::Range { low, high, drop } => {
                if (low..=high).contains(&pitch) {
                    return Some(pitch);
                }
                if drop {
                    return None;
                }
                let mut p = i16::from(pitch);
                while p < i16::from(low) {
                    p += 12;
                }
                while p > i16::from(high) {
                    p -= 12;
                }
                u8::try_from(p).ok().filter(|p| (low..=high).contains(p))
            }
            _ => Some(pitch),
        }
    }

    /// A controller move as it plays. A move of one key (a note's own bend
    /// or pressure) follows its note to its new key, and does not play
    /// when its note does not. A delay moves every move.
    fn control(&self, control: &Control) -> Option<Control> {
        let mut out = match control.key {
            Some(key) => Control { key: Some(self.pitch(key)?), ..control.clone() },
            None => control.clone(),
        };
        if let Self::Delay { beats } = *self {
            out.start += beats;
        }
        Some(out)
    }

    /// True when each note changes alone and keeps its start, so that the
    /// notes stay in order and in their runs.
    fn each_note(&self) -> bool {
        matches!(self, Self::Transpose { .. } | Self::Velocity(_) | Self::Range { .. } | Self::Chance { .. })
    }

    /// `note` as it plays, or `None` when it does not play, for a kind of
    /// [`Self::each_note`].
    fn note(&self, note: &Note, draws: &mut Draws) -> Option<Note> {
        let mut out = note.clone();
        out.pitch = self.pitch(note.pitch)?;
        match *self {
            Self::Velocity(d) => out.velocity = d.velocity(note.velocity.0),
            Self::Chance { percent, .. } if draws.next() * 100.0 >= percent => return None,
            _ => {}
        }
        Some(out)
    }

    /// The notes after a kind that looks at more than one note at a time.
    /// Gives them by start.
    fn notes(&self, notes: Vec<Note>) -> Vec<Note> {
        let mut out = match *self {
            Self::Quantize(q) => notes
                .into_iter()
                .map(|mut n| {
                    (n.start, n.length) = q.place(q.steps(), n.start, n.length, 0.0, None);
                    n
                })
                .collect(),
            Self::Length { factor, legato } => length(notes, factor, legato),
            Self::Humanize { time, velocity, length, seed } => humanize(notes, time, velocity, length, seed),
            Self::Delay { beats } => notes
                .into_iter()
                .map(|mut n| {
                    n.start += beats;
                    n
                })
                .collect(),
            Self::Arpeggiate { step, gate, mode, together } => arpeggiate(&notes, step, gate, mode, together),
            _ => notes,
        };
        out.sort_by(by_time);
        out
    }

    /// The content after this modifier, in `scope`: the notes that start
    /// in it change, and the controller moves that start in it.
    pub(super) fn apply(&self, input: &Midi, scope: Option<Scope>) -> Midi {
        let notes = if self.each_note() {
            let mut draws = self.draws();
            input.notes.map_runs(|run| {
                run.iter()
                    .filter_map(|n| if Scope::holds(scope, n.start) { self.note(n, &mut draws) } else { Some(n.clone()) })
                    .collect()
            })
        } else {
            let (inside, mut outside): (Vec<Note>, Vec<Note>) =
                input.notes.iter().cloned().partition(|n| Scope::holds(scope, n.start));
            outside.extend(self.notes(inside));
            outside.sort_by(by_time);
            outside.into()
        };
        let controls = input
            .controls
            .iter()
            .filter_map(|c| if Scope::holds(scope, c.start) { self.control(c) } else { Some(c.clone()) })
            .collect();
        Midi { notes, controls }
    }

    fn draws(&self) -> Draws {
        match *self {
            Self::Humanize { seed, .. } | Self::Chance { seed, .. } => Draws::new(seed),
            _ => Draws::new(1.0),
        }
    }
}

/// Each note held to the next later start when `legato` (the notes of a
/// chord all reach the next chord, the last notes keep their length),
/// then each length times `factor`.
fn length(mut notes: Vec<Note>, factor: f64, legato: bool) -> Vec<Note> {
    if legato {
        let starts: Vec<f64> = notes.iter().map(|n| n.start).collect();
        for n in &mut notes {
            if let Some(next) = starts.iter().copied().filter(|s| *s > n.start + EPS).min_by(f64::total_cmp) {
                n.length = next - n.start;
            }
        }
    }
    for n in &mut notes {
        n.length = (n.length * factor).max(MIN_LENGTH);
    }
    notes
}

/// Each note moved by chance, three numbers for each note in the order of
/// [`by_time`]: the start, the velocity, the length. A start stays at 0 or
/// later.
fn humanize(mut notes: Vec<Note>, time: f64, velocity: f64, length: f64, seed: f64) -> Vec<Note> {
    notes.sort_by(by_time);
    let mut draws = Draws::new(seed);
    for n in &mut notes {
        let (dt, dv, dl) = (draws.swing(), draws.swing(), draws.swing());
        n.start = (n.start + dt * time).max(0.0);
        n.velocity = velocity_of(i64::from(n.velocity.0) + round(dv * velocity));
        n.length = (n.length * (1.0 + dl * length)).max(MIN_LENGTH);
    }
    notes
}

/// The chords of notes that start at `starts`: each a list of places in
/// `starts`, in order of start (notes that start together keep their
/// order). A chord is the notes that start within `together` beats of its
/// first note. `arpeggiate` and `paw.notes.chords` group notes by it.
pub fn chords(starts: &[f64], together: f64) -> Vec<Vec<usize>> {
    let mut order: Vec<usize> = (0..starts.len()).collect();
    order.sort_by(|&a, &b| starts[a].total_cmp(&starts[b]));
    let mut chords: Vec<Vec<usize>> = Vec::new();
    for i in order {
        match chords.last_mut() {
            Some(chord) if starts[i] - starts[chord[0]] <= together + EPS => chord.push(i),
            _ => chords.push(vec![i]),
        }
    }
    chords
}

/// Each chord (notes that start within `together` beats of its first
/// note) as a broken chord: a note each `step` beats while the chord
/// lasts, each `gate` of a step long. A lone note stays.
fn arpeggiate(notes: &[Note], step: f64, gate: f64, mode: ArpMode, together: f64) -> Vec<Note> {
    let starts: Vec<f64> = notes.iter().map(|n| n.start).collect();
    let mut out = Vec::with_capacity(notes.len());
    for places in chords(&starts, together) {
        let chord: Vec<&Note> = places.iter().map(|&i| &notes[i]).collect();
        if chord.len() < 2 {
            out.push(chord[0].clone());
            continue;
        }
        let start = chord[0].start;
        let end = chord.iter().map(|n| n.start + n.length).fold(f64::NEG_INFINITY, f64::max);
        let order = mode.order(&chord);
        let (mut i, mut steps) = (0, 0.0);
        let mut at = start;
        while at < end - EPS {
            let mut n = order[i % order.len()].clone();
            n.start = at;
            n.length = (step * gate).min(end - at);
            out.push(n);
            i += 1;
            steps += 1.0;
            at = start + steps * step;
        }
    }
    out
}
