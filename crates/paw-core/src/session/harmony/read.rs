//! The built-in reading of harmony: which chord sounds when, and in which
//! key, from notes alone. Pure functions on notes in song beats.
//!
//! Chords. Time is cut into windows (`step` beats). Each window weighs its
//! pitch classes by how long they sound in it, a short note off the beat
//! counts half, and the lowest pitch that sounds counts half again. Each
//! chord template (twelve roots times the [`QUALITIES`]) gets a score
//! against these weights: the weight of its tones less the weight of the
//! rest, less a cost for each tone that does not sound (a small one for a
//! fifth), less a cost for each tone past three, plus a bonus when the bass
//! is its root. A chord then holds across windows unless the next is better
//! by more than the cost of a change, so a passing note does not make a
//! chord of its own (a dynamic programme, as Viterbi's, over the windows).
//!
//! Keys. The pitch classes of each bar, with half of the classes of the
//! bars next to it, are correlated with the major and minor profiles of
//! Krumhansl and Kessler for all twelve tonics. A key holds over bars
//! unless another fits better by more than the cost of a modulation.
//!
//! Each time of a weight is on a grid, so that each sum is exact in any
//! order: the same notes give the same reading to the last bit. The lowest
//! pitch over time comes from one sweep over the starts and the ends of the
//! notes, and each window takes the part of it that is in the window.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

/// The kind of a chord, by the name that paw gives it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "HarmonyChordKind")]
pub(crate) enum Kind {
    #[serde(rename = "maj")]
    Maj,
    #[serde(rename = "min")]
    Min,
    #[serde(rename = "dim")]
    Dim,
    #[serde(rename = "aug")]
    Aug,
    #[serde(rename = "sus4")]
    Sus4,
    #[serde(rename = "sus2")]
    Sus2,
    #[serde(rename = "5")]
    Fifth,
    #[serde(rename = "7")]
    Seventh,
    #[serde(rename = "maj7")]
    Maj7,
    #[serde(rename = "m7")]
    M7,
    #[serde(rename = "m7b5")]
    M7b5,
    #[serde(rename = "dim7")]
    Dim7,
    #[serde(rename = "mmaj7")]
    Mmaj7,
    #[serde(rename = "6")]
    Sixth,
    #[serde(rename = "m6")]
    M6,
    #[serde(rename = "7sus4")]
    SeventhSus4,
    #[serde(rename = "add9")]
    Add9,
    #[serde(rename = "9")]
    Ninth,
    #[serde(rename = "maj9")]
    Maj9,
    #[serde(rename = "m9")]
    M9,
}

/// A key mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "HarmonyMode")]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    Major,
    Minor,
}

/// A chord quality: the steps above the root, its names, and what it costs.
#[derive(Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "HarmonyQuality")]
pub(crate) struct Quality {
    pub name: Kind,
    pub steps: &'static [u8],
    /// What follows the root in a chord symbol: "m7" of "Am7".
    pub suffix: &'static str,
    /// What follows the numeral of the root: "7" of "V7".
    pub roman: &'static str,
    /// A minor third: the numeral is in lower case.
    pub minor: bool,
    /// What it takes to prefer it to a plainer chord with fewer tones.
    pub cost: f64,
}

const fn quality(name: Kind, steps: &'static [u8], suffix: &'static str, roman: &'static str, minor: bool, cost: f64) -> Quality {
    Quality { name, steps, suffix, roman, minor, cost }
}

/// The qualities, in the order of the labels of a window.
pub(crate) const QUALITIES: [Quality; 20] = [
    quality(Kind::Maj, &[0, 4, 7], "", "", false, 0.0),
    quality(Kind::Min, &[0, 3, 7], "m", "", true, 0.0),
    quality(Kind::Dim, &[0, 3, 6], "dim", "°", true, 0.02),
    quality(Kind::Aug, &[0, 4, 8], "aug", "+", false, 0.04),
    quality(Kind::Sus4, &[0, 5, 7], "sus4", "sus4", false, 0.03),
    quality(Kind::Sus2, &[0, 2, 7], "sus2", "sus2", false, 0.04),
    quality(Kind::Fifth, &[0, 7], "5", "5", false, 0.05),
    quality(Kind::Seventh, &[0, 4, 7, 10], "7", "7", false, 0.01),
    quality(Kind::Maj7, &[0, 4, 7, 11], "maj7", "maj7", false, 0.02),
    quality(Kind::M7, &[0, 3, 7, 10], "m7", "7", true, 0.01),
    quality(Kind::M7b5, &[0, 3, 6, 10], "m7b5", "ø7", true, 0.02),
    quality(Kind::Dim7, &[0, 3, 6, 9], "dim7", "°7", true, 0.02),
    quality(Kind::Mmaj7, &[0, 3, 7, 11], "m(maj7)", "(maj7)", true, 0.05),
    quality(Kind::Sixth, &[0, 4, 7, 9], "6", "6", false, 0.04),
    quality(Kind::M6, &[0, 3, 7, 9], "m6", "6", true, 0.04),
    quality(Kind::SeventhSus4, &[0, 5, 7, 10], "7sus4", "7sus4", false, 0.03),
    quality(Kind::Add9, &[0, 2, 4, 7], "add9", "add9", false, 0.04),
    quality(Kind::Ninth, &[0, 2, 4, 7, 10], "9", "9", false, 0.02),
    quality(Kind::Maj9, &[0, 2, 4, 7, 11], "maj9", "maj9", false, 0.03),
    quality(Kind::M9, &[0, 2, 3, 7, 10], "m9", "9", true, 0.02),
];

const EXTRA: f64 = 0.06;
const MISSING: f64 = 0.12;
const MISSING_FIFTH: f64 = 0.04;
const MISSING_ROOT: f64 = 0.2;
const ROOT_IN_BASS: f64 = 0.2;
/// What a change of chord costs, in beats of a perfect fit.
const CHANGE: f64 = 0.45;
/// The score of "no chord" where something sounds.
const NONE: f64 = -0.5;
/// Twelve roots times the qualities, then "no chord".
const LABELS: usize = 12 * QUALITIES.len() + 1;
const NO_CHORD: usize = LABELS - 1;
const EPS: f64 = 1e-9;

/// The shortest window of a reading, in beats.
pub(crate) const MIN_STEP: f64 = 1.0 / 64.0;
/// The most windows that one reading reads: past them, the end of a long
/// stretch is not read.
const MAX_WINDOWS: usize = 1 << 20;

/// `step` as the length of a window of a reading: finite, and at least
/// [`MIN_STEP`] beats. A shorter step reads without end. The error names
/// `function`, the function of `paw.api` that was given the step.
pub(crate) fn check_step(function: &str, step: f64) -> anyhow::Result<f64> {
    if !step.is_finite() || step < MIN_STEP {
        anyhow::bail!("{function}: a step of the chord reading is at least {MIN_STEP} beats, not {step}");
    }
    Ok(step)
}

/// A note in song beats: what the reading reads of a note.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "HarmonyNote")]
pub(crate) struct Tone {
    pub pitch: u8,
    pub start: f64,
    pub length: f64,
}

/// A chord that sounds: pitch classes 0 to 11.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "HarmonyChord")]
pub(crate) struct Chord {
    pub at: f64,
    pub length: f64,
    pub root: u8,
    pub quality: Kind,
    pub bass: u8,
    pub tones: Vec<u8>,
}

/// A key over a stretch of the song: its tonic and its mode.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "HarmonyKey")]
pub(crate) struct Key {
    pub at: f64,
    pub length: f64,
    pub tonic: u8,
    pub mode: Mode,
}

/// What the reading of keys takes of a chord: where it sounds, its root,
/// and its bass (the root when not given).
#[derive(Clone, Copy, Debug, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "HarmonyChordTime")]
pub(crate) struct ChordTime {
    pub at: f64,
    pub length: f64,
    pub root: u8,
    pub bass: Option<u8>,
}

impl From<&Chord> for ChordTime {
    fn from(c: &Chord) -> Self {
        Self { at: c.at, length: c.length, root: c.root, bass: Some(c.bass) }
    }
}

/// The weights of the twelve pitch classes.
pub(crate) type Weights = [f64; 12];

/// What the bass of a stretch of time comes from: for each pitch class, how
/// long it is the lowest that sounds (`held`), and the lowest pitch of all
/// with how long it sounds. Two stretches side by side add up.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(test, derive(PartialEq))]
struct Bass {
    held: Weights,
    lowest: u8,
    lasts: f64,
}

/// What sounds in one stretch of time, before its bass is chosen. Each
/// time in it is on [`GRID`], so its sums are exact in any order.
#[derive(Clone, Debug, Default)]
#[cfg_attr(test, derive(PartialEq))]
struct Portion {
    weights: Weights,
    total: f64,
    lowest: u8,
    lasts: f64,
    /// The lowest pitch over time, as `(from, to, pitch)`, in order.
    pieces: Vec<(f64, f64, u8)>,
}

/// One window of the chord reading: where it is, and how much sounds in it.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(test, derive(PartialEq))]
struct Window {
    at: f64,
    length: f64,
    total: f64,
}

/// What sounds in a window, and its bass: none when nothing sounds.
#[derive(Clone, Debug)]
#[cfg_attr(test, derive(PartialEq))]
struct Sound {
    portion: Portion,
    bass: Option<Bass>,
}

/// A note on the grid of the weights: where it sounds, its pitch, and what
/// a beat of it weighs.
#[derive(Clone, Copy, Debug)]
struct GridTone {
    from: f64,
    to: f64,
    pitch: u8,
    share: f64,
}

impl GridTone {
    /// `n` on the grid: none when it does not sound there, as a note that
    /// ends where it starts.
    fn of(n: &Tone) -> Option<Self> {
        let (from, to) = (on_grid(n.start), on_grid(n.start + n.length));
        (to > from).then(|| Self { from, to, pitch: n.pitch, share: share(n) })
    }

    /// Where the note sounds from `from` to `to` (both on the grid): the end
    /// is not after the start when it does not sound there.
    fn within(&self, from: f64, to: f64) -> (f64, f64) {
        (from.max(self.from), to.min(self.to))
    }
}

/// What a beat of `n` weighs: a short note off the beat weighs half.
fn share(n: &Tone) -> f64 {
    let off_beat = || (n.start - round(n.start)).abs() > 1e-6;
    if n.length < 0.5 && off_beat() { 0.5 } else { 1.0 }
}

/// The step of the grid at `x`, a time on the grid, as a key of the order
/// of the times: the times of a song differ in few bits of it. The order
/// holds while a time stays under 2^43 beats.
fn step_of(x: f64) -> u64 {
    #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the cast saturates, so the order holds")]
    let step = (x * GRID) as i64 as u64;
    step ^ 1 << 63
}

/// Sort `items` by `key`, and keep the order of the items of one key: a
/// radix sort with digits of 11 bits, from the lowest bit that differs
/// between the keys to the highest.
fn sort_by_key<T: Copy>(items: &mut Vec<T>, key: impl Fn(&T) -> u64) {
    const DIGIT: usize = 11;
    let Some(first) = items.first().map(&key) else { return };
    let differ = items.iter().fold(0, |differ, item| differ | (key(item) ^ first));
    if differ == 0 {
        return;
    }
    let digit = |item: &T, shift: usize| ((key(item) >> shift) & ((1 << DIGIT) - 1)) as usize;
    let (low, high) = (differ.trailing_zeros(), u64::BITS - differ.leading_zeros());
    let mut sorted = items.clone();
    let mut next = vec![0usize; 1 << DIGIT];
    for shift in (low as usize..high as usize).step_by(DIGIT) {
        next.fill(0);
        for item in items.iter() {
            next[digit(item, shift)] += 1;
        }
        let mut sum = 0;
        for at in &mut next {
            (*at, sum) = (sum, sum + *at);
        }
        for item in items.iter() {
            let at = &mut next[digit(item, shift)];
            sorted[*at] = *item;
            *at += 1;
        }
        std::mem::swap(items, &mut sorted);
    }
}

/// The notes that can sound in a stretch that moves forward in time: the
/// notes start in order, and each stretch starts at or after the one before.
#[derive(Default)]
struct Sweep {
    next: usize,
    active: Vec<usize>,
}

impl Sweep {
    /// The notes of `tones` that start before `to` and end after `from`
    /// (both on the grid), in order.
    fn over<'t>(&mut self, tones: &'t [GridTone], from: f64, to: f64) -> impl Iterator<Item = &'t GridTone> {
        while tones.get(self.next).is_some_and(|n| n.from < to) {
            self.active.push(self.next);
            self.next += 1;
        }
        self.active.retain(|&i| tones[i].to > from);
        self.active.iter().map(move |&i| &tones[i])
    }
}

/// The pitches that sound at one time: how many notes sound each pitch.
struct Pitches {
    counts: [u32; 256],
    /// One bit for each pitch that a note sounds.
    sounding: [u64; 4],
}

impl Pitches {
    fn new() -> Self {
        Self { counts: [0; 256], sounding: [0; 4] }
    }

    fn start(&mut self, pitch: u8) {
        let p = usize::from(pitch);
        self.counts[p] += 1;
        self.sounding[p / 64] |= 1 << (p % 64);
    }

    fn end(&mut self, pitch: u8) {
        let p = usize::from(pitch);
        self.counts[p] -= 1;
        if self.counts[p] == 0 {
            self.sounding[p / 64] &= !(1 << (p % 64));
        }
    }

    fn lowest(&self) -> Option<u8> {
        (0u32..).zip(self.sounding).find(|&(_, bits)| bits != 0).and_then(|(word, bits)| u8::try_from(word * 64 + bits.trailing_zeros()).ok())
    }
}

/// The lowest pitch that sounds over time, as runs `(from, to, pitch)` in
/// order: none where no note sounds, and no two runs side by side with one
/// pitch.
struct Lowest(Vec<(f64, f64, u8)>);

impl Lowest {
    /// The runs of `tones`, which start in order: one sweep over their
    /// starts and their ends.
    fn of(tones: &[GridTone]) -> Self {
        let mut ends: Vec<(f64, u8)> = tones.iter().map(|n| (n.to, n.pitch)).collect();
        sort_by_key(&mut ends, |end| step_of(end.0));
        let mut pitches = Pitches::new();
        let mut runs: Vec<(f64, f64, u8)> = Vec::new();
        let (mut started, mut ended) = (0, 0);
        let mut at = f64::NEG_INFINITY;
        while let Some(&(end, _)) = ends.get(ended) {
            let now = tones.get(started).map_or(end, |n| n.from.min(end));
            if let Some(low) = pitches.lowest() {
                match runs.last_mut() {
                    Some(last) if last.1.partial_cmp(&at) == Some(Ordering::Equal) && last.2 == low => last.1 = now,
                    _ => runs.push((at, now, low)),
                }
            }
            while let Some(&(_, pitch)) = ends.get(ended).filter(|e| e.0 <= now) {
                pitches.end(pitch);
                ended += 1;
            }
            while let Some(n) = tones.get(started).filter(|n| n.from <= now) {
                pitches.start(n.pitch);
                started += 1;
            }
            at = now;
        }
        Self(runs)
    }

    /// The runs from `from` to `to`, cut at both.
    fn within(&self, from: f64, to: f64) -> Vec<(f64, f64, u8)> {
        let first = self.0.partition_point(|run| run.1 <= from);
        self.0[first..].iter().take_while(|run| run.0 < to).map(|&(a, b, low)| (a.max(from), b.min(to), low)).collect()
    }
}

/// What `tones` sound from `from` to `to` (both on the grid), and the
/// runs of `lowest` there. A note counts for how long it sounds there, a
/// short note off the beat half.
fn portion<'a>(tones: impl Iterator<Item = &'a GridTone>, from: f64, to: f64, lowest: &Lowest) -> Portion {
    let mut p = Portion { lowest: u8::MAX, ..Portion::default() };
    let mut heard = false;
    for n in tones {
        let (a, b) = n.within(from, to);
        if b <= a {
            continue;
        }
        heard = true;
        let amount = (b - a) * n.share;
        p.weights[usize::from(n.pitch % 12)] += amount;
        p.total += amount;
        if n.pitch < p.lowest {
            (p.lowest, p.lasts) = (n.pitch, 0.0);
        }
        if n.pitch == p.lowest {
            p.lasts += b - a;
        }
    }
    if !heard {
        return Portion::default();
    }
    p.pieces = lowest.within(from, to);
    p
}

impl Portion {
    /// True when `pitch` from `a` to `b` is not the lowest pitch anywhere in
    /// the portion, with the note (when `adding`) or without it: the pieces
    /// of the lowest pitch and the lowest pitch of all stay as they are.
    fn keeps_lowest(&self, pitch: u8, a: f64, b: f64, adding: bool) -> bool {
        if self.pieces.is_empty() || pitch <= self.lowest {
            return false;
        }
        let mut over = self.pieces.iter().filter(|&&(x, y, _)| x < b && y > a);
        if !adding {
            return over.all(|&(_, _, low)| low < pitch);
        }
        let mut covered = a;
        for &(x, y, low) in over {
            if x > covered || low >= pitch {
                return false;
            }
            covered = y;
        }
        covered >= b
    }
}

/// The bass of a stretch `span` beats long, from what it is read from: of
/// the lowest pitches over time, the class that lasts longest, and how
/// long. The lowest pitch of all is the bass when it sounds an eighth of
/// the time: the bass of an arpeggio sounds a moment.
fn choose(b: &Bass, span: f64) -> Option<(u8, f64)> {
    let mut bass: Option<(u8, f64)> = None;
    for (pc, &d) in (0u8..).zip(&b.held) {
        if d > bass.map_or(0.0, |(_, most)| most) {
            bass = Some((pc, d));
        }
    }
    let low = b.lowest % 12;
    if bass.is_none_or(|(pc, _)| pc != low) && b.lasts >= span / 8.0 {
        bass = Some((low, b.lasts));
    }
    bass
}

/// The weights of a portion with the share of its bass, its bass, its
/// total, and what the bass comes from (none in silence).
fn weights_of(p: &Portion, span: f64) -> (Weights, Option<u8>, f64, Option<Bass>) {
    let mut w = p.weights;
    let mut total = p.total;
    if total == 0.0 {
        return (w, None, 0.0, None);
    }
    let mut held = [0.0; 12];
    for &(a, b, pitch) in &p.pieces {
        if b - a > EPS {
            held[usize::from(pitch % 12)] += b - a;
        }
    }
    let summary = Bass { held, lowest: p.lowest, lasts: p.lasts };
    let bass = choose(&summary, span);
    if let Some((pc, most)) = bass {
        w[usize::from(pc)] += most * 0.5;
        total += most * 0.5;
    }
    (w, bass.map(|b| b.0), total, Some(summary))
}

/// True when the scores of a window under a beat come from its whole beat:
/// something sounds, but fewer than two pitch classes weigh something.
fn reads_beat(w: &Weights, total: f64, step: f64) -> bool {
    total > EPS && classes(w, total) < 2 && step < 1.0
}

/// How many pitch classes weigh something: a twentieth of the total.
fn classes(w: &Weights, total: f64) -> usize {
    w.iter().filter(|&&v| v > 0.05 * total).count()
}

/// The cost of a step of a quality when it does not sound.
fn missing_cost(step: u8, quality: &Quality) -> f64 {
    match step {
        0 => MISSING_ROOT,
        7 if quality.steps.len() == 3 => MISSING_FIFTH,
        _ => MISSING,
    }
}

/// The score of each label (twelve roots times the qualities, then no
/// chord) for weights `w` with `bass` and `total`, times `length`. Each
/// quality is scored for the twelve roots at once; each sum adds the steps
/// of the quality in their order.
fn scores_of(w: &Weights, bass: Option<u8>, total: f64, length: f64, into: &mut [f64; LABELS]) {
    let low = 0.08 * total;
    let mut twice = [0.0; 24];
    let mut short = [0.0; 24];
    for (i, (v, lacks)) in twice.iter_mut().zip(short.iter_mut()).enumerate() {
        *v = w[i % 12];
        *lacks = if *v < low { 1.0 } else { 0.0 };
    }
    for (q_at, q) in QUALITIES.iter().enumerate() {
        let mut inside = [0.0; 12];
        let mut missing = [0.0; 12];
        for &step in q.steps {
            let cost = missing_cost(step, q);
            let at = usize::from(step);
            let (from, lacks) = (&twice[at..at + 12], &short[at..at + 12]);
            for ((sum, lack), (&v, &lacking)) in inside.iter_mut().zip(missing.iter_mut()).zip(from.iter().zip(lacks)) {
                *sum += v;
                *lack += cost * lacking;
            }
        }
        let rest = (q.steps.len().saturating_sub(3) as f64) * EXTRA + q.cost;
        for (root, (sum, lack)) in (0u8..).zip(inside.iter().zip(&missing)) {
            let in_bass = if bass == Some(root) { ROOT_IN_BASS } else { 0.0 };
            into[usize::from(root) * QUALITIES.len() + q_at] = ((2.0 * sum - total) / total - lack - rest + in_bass) * length;
        }
    }
    into[NO_CHORD] = NONE * length;
}

/// Where a window is, and the end of what it reads.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Span {
    pub at: f64,
    pub length: f64,
    pub to: f64,
}

/// What the path of chords takes of one window: the window, and what its
/// scores come from. It depends only on the notes that sound in the window,
/// and in its beat when the step is under a beat.
#[derive(Clone, Debug)]
#[cfg_attr(test, derive(PartialEq))]
pub(crate) struct Evidence {
    window: Window,
    heard: Heard,
    /// What sounds in the window itself: none for a silent window, so that
    /// a silent window keeps few bytes.
    sound: Option<Box<Sound>>,
    /// The scores come from the notes of the whole beat of the window.
    beat: bool,
}

/// What a note that changed does to the evidence of a window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Delta {
    /// The note does not sound in what the window reads.
    Untouched,
    /// The weights of the window took the note out or added it.
    Weighed,
    /// The note changes the lowest pitch or the beat of the window: the
    /// window is to be read again.
    ReadAgain,
}

impl Evidence {
    /// The evidence of a window that is not read yet: silence.
    pub(crate) fn unread(span: &Span) -> Self {
        let window = Window { at: span.at, length: span.length, total: 0.0 };
        Self { window, heard: Heard::Silent, sound: None, beat: false }
    }

    /// The evidence of `span` from what sounds in it, with its scores when
    /// they do not need the notes of the whole beat.
    fn of(span: &Span, portion: Portion, step: f64) -> Self {
        let mut evidence = Self::unread(span);
        if !portion.pieces.is_empty() {
            evidence.sound = Some(Box::new(Sound { portion, bass: None }));
        }
        evidence.settle(step);
        evidence
    }

    /// Derive the window and its scores from the portion. When fewer than
    /// two pitch classes sound in a window under a beat, the scores wait
    /// for the notes of the whole beat: `beat` is then true.
    pub(crate) fn settle(&mut self, step: f64) {
        let Some(sound) = self.sound.as_mut() else {
            (self.window.total, self.beat, self.heard) = (0.0, false, Heard::Silent);
            return;
        };
        let (w, bass, total, low) = weights_of(&sound.portion, self.window.length);
        (self.window.total, sound.bass) = (total, low);
        self.beat = reads_beat(&w, total, step);
        self.heard = if self.beat { Heard::Thin } else { Heard::of(&w, bass, total, self.window.length) };
    }

    /// Take `tone` out of the weights of the window (`weight` -1) or add it
    /// (`weight` 1) when it does not change the lowest pitch of the window.
    /// In windows of `step` beats. After [`Delta::Weighed`], call
    /// [`Evidence::settle`] before the path reads the window.
    pub(crate) fn change(&mut self, tone: &Tone, weight: f64, step: f64) -> Delta {
        if self.beat {
            return Delta::ReadAgain;
        }
        let Some(note) = GridTone::of(tone) else { return Delta::Untouched };
        let (a, b) = note.within(on_grid(self.window.at), on_grid(self.window.at + step));
        if b <= a {
            return Delta::Untouched;
        }
        let Some(sound) = self.sound.as_mut() else { return Delta::ReadAgain };
        if !sound.portion.keeps_lowest(tone.pitch, a, b, weight > 0.0) {
            return Delta::ReadAgain;
        }
        let amount = weight * (b - a) * note.share;
        sound.portion.weights[usize::from(tone.pitch % 12)] += amount;
        sound.portion.total += amount;
        let (w, _, total, _) = weights_of(&sound.portion, self.window.length);
        if reads_beat(&w, total, step) { Delta::ReadAgain } else { Delta::Weighed }
    }

    /// The window of this evidence in windows of `step` beats.
    pub(crate) fn span(&self, step: f64) -> Span {
        Span { at: self.window.at, length: self.window.length, to: self.window.at + step }
    }
}

/// What sounds in a window, as the scores of its labels see it.
#[derive(Clone, Debug)]
#[cfg_attr(test, derive(PartialEq))]
enum Heard {
    /// Nothing sounds.
    Silent,
    /// Notes sound, but fewer than two pitch classes weigh something.
    Thin,
    /// The score of each label, from the weights, the bass and the total
    /// of what sounds. Kept, because the path of the chords reads the
    /// scores of each window again after each edit.
    Chord(Box<[f64; LABELS]>),
}

impl Heard {
    /// What the path reads of a window of `length` beats from weights `w`
    /// with `bass` and `total`.
    fn of(w: &Weights, bass: Option<u8>, total: f64, length: f64) -> Self {
        if total <= EPS {
            return Self::Silent;
        }
        if classes(w, total) < 2 {
            return Self::Thin;
        }
        let mut scores = Box::new([0.0; LABELS]);
        scores_of(w, bass, total, length, &mut scores);
        Self::Chord(scores)
    }
}

/// Reads windows in order from notes that start in order. Each window
/// starts at or after the one before.
pub(crate) struct WindowReader {
    tones: Vec<GridTone>,
    lowest: Lowest,
    sweep: Sweep,
    beats: Sweep,
    step: f64,
}

impl WindowReader {
    /// A reader of windows of `step` beats over `notes`, in any order,
    /// which hold each note that sounds in the windows to read and in their
    /// beats.
    pub(crate) fn new(notes: &[Tone], step: f64) -> Self {
        let mut tones = Vec::with_capacity(notes.len());
        tones.extend(notes.iter().filter_map(GridTone::of));
        sort_by_key(&mut tones, |n| step_of(n.from));
        let lowest = Lowest::of(&tones);
        Self { tones, lowest, sweep: Sweep::default(), beats: Sweep::default(), step }
    }

    /// The weights of the bars of the notes, as [`bar_weights`].
    pub(crate) fn bar_weights(&self, bars: &[f64]) -> Vec<Weights> {
        weigh_bars(&self.tones, bars)
    }

    /// The evidence of the window `span`. When fewer than two pitch classes
    /// sound in a window under a beat, its whole beat gives the scores.
    pub(crate) fn read(&mut self, span: &Span) -> Evidence {
        let (from, to) = (on_grid(span.at), on_grid(span.to));
        let own = portion(self.sweep.over(&self.tones, from, to), from, to, &self.lowest);
        let mut evidence = Evidence::of(span, own, self.step);
        if evidence.beat {
            let beat = beat_of(span.at);
            let whole = portion(self.beats.over(&self.tones, beat, beat + 1.0), beat, beat + 1.0, &self.lowest);
            let (w, bass, total, _) = weights_of(&whole, 1.0);
            evidence.heard = if classes(&w, total) >= 2 { Heard::of(&w, bass, total, span.length) } else { Heard::Thin };
        }
        evidence
    }
}

/// The beat that holds `at`: the stretch whose notes a thin window reads.
fn beat_of(at: f64) -> f64 {
    (at + EPS).floor()
}

/// The stretch of the song that the evidence of `span` reads, from its
/// start to its end: the window, and its beat when `step` is under a beat.
pub(crate) fn reach(span: &Span, step: f64) -> (f64, f64) {
    if step < 1.0 {
        let beat = beat_of(span.at);
        (span.at.min(beat), span.to.max(beat + 1.0))
    } else {
        (span.at, span.to)
    }
}

/// The chords over windows: a chord holds across windows unless the next is
/// better by more than a change costs. Silence of `bar` beats ends a chord.
/// `windows` gives each window in order, with no gap.
fn decode(notes: &[Tone], windows: impl Iterator<Item = Span>, step: f64, bar: f64) -> Vec<Chord> {
    let mut reader = WindowReader::new(notes, step);
    let evidence: Vec<Evidence> = windows.map(|span| reader.read(&span)).collect();
    path_of(&evidence, bar)
}

/// The chords of the windows of `evidence`, in order and with no gap.
/// Silence of `bar` beats ends a chord.
pub(crate) fn path_of(evidence: &[Evidence], bar: f64) -> Vec<Chord> {
    let Some((first, rest)) = evidence.split_first() else { return Vec::new() };
    let mut firsts: Vec<usize> = Vec::with_capacity(rest.len());
    let mut stays: Vec<[u64; LABELS.div_ceil(64)]> = Vec::with_capacity(rest.len());
    let mut prev = [0.0; LABELS];
    let mut cur = [0.0; LABELS];
    let mut scores_now = [0.0; LABELS];
    let mut quiet = 0.0;
    scores(first, bar, &mut quiet, &mut prev);
    for e in rest {
        let sounds = scores(e, bar, &mut quiet, &mut scores_now);
        let (best, best_l) = first_best(&prev);
        let change = best - CHANGE - if sounds { 0.0 } else { 0.01 };
        for ((next, &p), &s) in cur.iter_mut().zip(&prev).zip(&scores_now) {
            *next = p.max(change) + s;
        }
        let mut bits = [0u64; LABELS.div_ceil(64)];
        for (word, chunk) in bits.iter_mut().zip(prev.chunks(64)) {
            for (k, &p) in chunk.iter().enumerate() {
                *word |= u64::from(p >= change) << k;
            }
        }
        firsts.push(best_l);
        stays.push(bits);
        std::mem::swap(&mut prev, &mut cur);
    }
    let (best, last_label) = first_best(&prev);
    let mut labels = vec![0; evidence.len()];
    let mut label = if best > f64::NEG_INFINITY { last_label } else { NO_CHORD };
    for k in (1..evidence.len()).rev() {
        labels[k] = label;
        if stays[k - 1][label / 64] & (1 << (label % 64)) == 0 {
            label = firsts[k - 1];
        }
    }
    labels[0] = label;
    runs(evidence, &labels)
}

/// The score of each label in the window of `e` into `into`, and true when
/// something sounds in it. `quiet` counts the beats of silence up to it.
fn scores(e: &Evidence, bar: f64, quiet: &mut f64, into: &mut [f64; LABELS]) -> bool {
    match &e.heard {
        Heard::Silent => {
            *quiet += e.window.length;
            if *quiet >= bar - EPS { gap(into) } else { flat(into) }
            false
        }
        Heard::Thin => {
            *quiet = 0.0;
            flat(into);
            true
        }
        Heard::Chord(scores) => {
            *quiet = 0.0;
            into.copy_from_slice(&scores[..]);
            true
        }
    }
}

/// The best score of `scores` and the first label that has it: the first
/// label when each score is minus infinity.
fn first_best(scores: &[f64]) -> (f64, usize) {
    let mut best = (f64::NEG_INFINITY, 0);
    for (l, &v) in scores.iter().enumerate() {
        if v > best.0 {
            best = (v, l);
        }
    }
    best
}

/// No chord, unless the chord before holds.
fn flat(scores: &mut [f64; LABELS]) {
    scores.fill(0.0);
    scores[NO_CHORD] = 1e-6;
}

/// No chord at all: after a bar of silence.
fn gap(scores: &mut [f64; LABELS]) {
    scores.fill(f64::NEG_INFINITY);
    scores[NO_CHORD] = 1e-6;
}

/// The runs of one label as chords. A chord holds over a rest up to the
/// next chord. With nothing after it, it ends where the last of its notes
/// does.
fn runs(evidence: &[Evidence], path: &[usize]) -> Vec<Chord> {
    let mut out = Vec::new();
    let mut k = 0;
    while k < evidence.len() {
        let label = path[k];
        let mut j = k;
        while j + 1 < evidence.len() && path[j + 1] == label {
            j += 1;
        }
        if label != NO_CHORD {
            let (a, mut b) = (evidence[k].window.at, evidence[j].window.at + evidence[j].window.length);
            if j + 1 == evidence.len() || path[j + 1] == NO_CHORD {
                let mut t = j + 1;
                while t > k && evidence[t - 1].window.total <= EPS {
                    b = evidence[t - 1].window.at;
                    t -= 1;
                }
            }
            if b > a {
                let root = u8::try_from(label / QUALITIES.len()).expect("a label has a root under 12");
                let q = &QUALITIES[label % QUALITIES.len()];
                let bass = bass_over(&evidence[k..=j], b - a).unwrap_or(root);
                let tones = q.steps.iter().map(|s| (root + s) % 12).collect();
                out.push(Chord { at: a, length: b - a, root, quality: q.name, bass, tones });
            }
        }
        k = j + 1;
    }
    out
}

/// The bass over the windows of `evidence`, `span` beats: none when nothing sounds.
fn bass_over(evidence: &[Evidence], span: f64) -> Option<u8> {
    let mut sum: Option<Bass> = None;
    for b in evidence.iter().filter_map(|e| e.sound.as_ref().and_then(|s| s.bass)) {
        match &mut sum {
            None => sum = Some(b),
            Some(s) => {
                for (h, d) in s.held.iter_mut().zip(b.held) {
                    *h += d;
                }
                if b.lowest < s.lowest {
                    (s.lowest, s.lasts) = (b.lowest, b.lasts);
                } else if b.lowest == s.lowest {
                    s.lasts += b.lasts;
                }
            }
        }
    }
    sum.map(|s| choose(&s, span).map_or(u8::MAX, |b| b.0)).filter(|&b| b != u8::MAX)
}

/// The chords of the song: windows of `step` beats from beat 0 to the end
/// of the last note. `notes` start in order.
#[cfg(test)]
pub(crate) fn song_chords(notes: &[Tone], step: f64, bar: f64) -> Vec<Chord> {
    decode(notes, song_spans(step, song_end(notes)), step, bar)
}

/// The window `index` of a song that ends at `last`: windows of `step`
/// beats from beat 0, the last one cut at `last`.
pub(crate) fn song_span(index: u32, step: f64, last: f64) -> Span {
    let at = f64::from(index) * step;
    Span { at, length: step.min(last - at), to: at + step }
}

/// The windows of a song that ends at `last`, in order: at most
/// [`MAX_WINDOWS`].
pub(crate) fn song_spans(step: f64, last: f64) -> impl Iterator<Item = Span> {
    (0..).map(move |i| song_span(i, step, last)).take_while(move |span| span.at < last - EPS).take(MAX_WINDOWS)
}

/// Where the last note ends: 0 with no notes.
pub(crate) fn song_end(notes: &[Tone]) -> f64 {
    notes.iter().fold(0.0, |last, n| f64::max(last, n.start + n.length))
}

/// The options of a reading of chords over a list of notes.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "HarmonyChordOptions")]
pub(crate) struct ChordOptions {
    /// The length of a window in beats: 0.5 when not given.
    pub step: Option<f64>,
    /// The first beat to read: the start of the first note when not given.
    pub from: Option<f64>,
    /// The last beat to read: the end of the last note when not given.
    pub to: Option<f64>,
    /// The beats of a bar: silence of a bar ends a chord. 4 when not given.
    pub bar: Option<f64>,
}

/// The chords of `notes` (in any order) from `from` to `to`, in windows of
/// `step` beats from `from` on a multiple of `step`.
pub(crate) fn chords(notes: &[Tone], opts: &ChordOptions) -> Vec<Chord> {
    let step = opts.step.unwrap_or(0.5);
    let mut sorted = notes.to_vec();
    sorted.sort_by(|a, b| a.start.total_cmp(&b.start));
    let Some(first) = sorted.first().map(|n| n.start) else { return Vec::new() };
    let last = song_end(&sorted);
    let from = (opts.from.unwrap_or(first) / step + EPS).floor() * step;
    let to = opts.to.unwrap_or(last).min(last);
    let windows = std::iter::successors(Some(from), |at| Some(at + step)).take_while(|&at| at < to - EPS).map(|at| {
        let length = step.min(to - at);
        Span { at, length, to: at + length }
    });
    decode(&sorted, windows.take(MAX_WINDOWS), step, opts.bar.unwrap_or(4.0))
}

const MAJOR: [f64; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const MINOR: [f64; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];
/// What a change of key costs, in correlation: a few bars of it.
const MODULATION: f64 = 1.0;
/// What a bar loses for the share of it outside the scale of the key.
const OUTSIDE: f64 = 1.5;
/// How much each bar leans to the key of the whole song.
const LEAN: f64 = 0.3;
/// The bars next to a bar that count with it: how far, and how much.
const NEAR: [(isize, f64); 4] = [(-2, 0.25), (-1, 0.5), (1, 0.5), (2, 0.25)];
/// The pitch classes of a major key, and of a minor key with its raised
/// sixth and seventh: melodic and harmonic minor are still the key.
const MAJOR_SCALE: [bool; 12] = [true, false, true, false, true, true, false, true, false, true, false, true];
const MINOR_SCALE: [bool; 12] = [true, false, true, true, false, true, false, true, true, true, true, true];

/// The steps of a beat that the weights of a bar count in: a power of two,
/// so that each amount has few bits and sums of them are exact.
const GRID: f64 = 1_048_576.0;

/// `beat` on the grid of the weights of bars.
fn on_grid(beat: f64) -> f64 {
    round(beat * GRID) / GRID
}

/// `x` rounded as [`f64::round`] rounds it, to the last bit, but with no
/// call into the C library: the reading rounds each note three times.
fn round(x: f64) -> f64 {
    const WHOLE: f64 = 4_503_599_627_370_496.0;
    #[expect(clippy::cast_possible_truncation, clippy::cast_precision_loss, reason = "under 2^52 the cast is exact")]
    let whole = x as i64 as f64;
    if whole.partial_cmp(&x) == Some(Ordering::Equal) || x.is_nan() || x.abs() >= WHOLE {
        return x;
    }
    let fraction = x - whole;
    let rounded = if fraction >= 0.5 {
        whole + 1.0
    } else if fraction <= -0.5 {
        whole - 1.0
    } else {
        whole
    };
    rounded.copysign(x)
}

/// Add pitch class `pc` from `s` to `e` to the bars it sounds in, times
/// `weight`. `bars` holds the starts, then the end of the last bar. The
/// amounts are on [`GRID`], so a sum of them is exact while a weight stays
/// under 2^33 beats: the sum is the same in any order, and `weight` -1 takes
/// back what 1 added.
pub(crate) fn add(hist: &mut [Weights], bars: &[f64], pc: u8, s: f64, e: f64, weight: f64) {
    let first = bars[1..].partition_point(|&end| end <= s);
    for b in first..bars.len() - 1 {
        if bars[b] >= e {
            break;
        }
        let (a, z) = (s.max(bars[b]), e.min(bars[b + 1]));
        if z > a {
            hist[b][usize::from(pc % 12)] += (on_grid(z) - on_grid(a)) * weight;
        }
    }
}

/// The pitch classes of each bar: how long each sounds there. `bars`
/// holds the starts, then the end of the last bar. Each time is on the grid,
/// as [`add`] puts it, so the notes can come in any order.
pub(crate) fn bar_weights(notes: &[Tone], bars: &[f64]) -> Vec<Weights> {
    let mut tones: Vec<GridTone> = notes.iter().filter_map(GridTone::of).collect();
    sort_by_key(&mut tones, |n| step_of(n.from));
    weigh_bars(&tones, bars)
}

/// The weights of the bars of `tones`, which start in order, as
/// [`bar_weights`].
fn weigh_bars(tones: &[GridTone], bars: &[f64]) -> Vec<Weights> {
    let mut hist = vec![[0.0; 12]; bars.len().saturating_sub(1)];
    let edges: Vec<f64> = bars.iter().map(|&b| on_grid(b)).collect();
    let mut first = 0;
    for n in tones {
        while edges.get(first + 1).is_some_and(|&end| end <= n.from) {
            first += 1;
        }
        let pc = usize::from(n.pitch % 12);
        for (weights, bar) in hist[first..].iter_mut().zip(edges[first..].windows(2)) {
            if bar[0] >= n.to {
                break;
            }
            let amount = n.to.min(bar[1]) - n.from.max(bar[0]);
            if amount > 0.0 {
                weights[pc] += amount;
            }
        }
    }
    hist
}

/// How well a histogram of pitch classes fits the profile of a key on
/// `tonic`, from -1 to 1 (the correlation of Pearson).
fn correlate(h: &Weights, profile: &[f64; 12], tonic: u8) -> f64 {
    let (mut hm, mut pm) = (0.0, 0.0);
    for pc in 0..12 {
        (hm, pm) = (hm + h[pc], pm + profile[pc]);
    }
    (hm, pm) = (hm / 12.0, pm / 12.0);
    let (mut num, mut dh, mut dp) = (0.0, 0.0, 0.0);
    for (pc, &v) in (0u8..).zip(h) {
        let (x, y) = (v - hm, profile[usize::from((pc + 12 - tonic) % 12)] - pm);
        (num, dh, dp) = (num + x * y, dh + x * x, dp + y * y);
    }
    if dh == 0.0 { 0.0 } else { num / (dh * dp).sqrt() }
}

/// A key that the path can take.
struct Candidate {
    tonic: u8,
    mode: Mode,
    profile: &'static [f64; 12],
    scale: &'static [bool; 12],
}

/// The keys of `notes` bar by bar, and of the chords: the root and the
/// bass of each chord count too, because the harmony tells more of the
/// tonic than a melody. `bars` holds the starts of the bars, then the end
/// of the last bar.
pub(crate) fn keys(notes: &[Tone], bars: &[f64], chords: &[ChordTime]) -> Vec<Key> {
    key_path(&bar_weights(notes, bars), bars, chords)
}

/// The keys from the pitch classes of each bar (`hist`, as [`bar_weights`]
/// gives them) and the chords.
pub(crate) fn key_path(hist: &[Weights], bars: &[f64], chords: &[ChordTime]) -> Vec<Key> {
    let n = bars.len().saturating_sub(1);
    if n < 1 {
        return Vec::new();
    }
    let mut hist = hist[..n].to_vec();
    for c in chords {
        add(&mut hist, bars, c.root, c.at, c.at + c.length, 1.0);
        add(&mut hist, bars, c.bass.unwrap_or(c.root), c.at, c.at + c.length, 0.5);
    }
    let candidates: Vec<Candidate> = (0..12)
        .flat_map(|tonic| {
            [
                Candidate { tonic, mode: Mode::Major, profile: &MAJOR, scale: &MAJOR_SCALE },
                Candidate { tonic, mode: Mode::Minor, profile: &MINOR, scale: &MINOR_SCALE },
            ]
        })
        .collect();
    let mut whole = [0.0; 12];
    for (pc, sum) in whole.iter_mut().enumerate() {
        for bar in &hist {
            *sum += bar[pc];
        }
    }
    let lean: Vec<f64> = candidates.iter().map(|c| LEAN * correlate(&whole, c.profile, c.tonic)).collect();
    let mut prev: Option<Vec<f64>> = None;
    let mut back: Vec<Vec<usize>> = Vec::with_capacity(n);
    let mut sounding = vec![false; n];
    for b in 0..n {
        let mut h = [0.0; 12];
        let mut sum = 0.0;
        for pc in 0..12 {
            h[pc] = hist[b][pc];
            for (offset, weight) in NEAR {
                if let Some(near) = b.checked_add_signed(offset).and_then(|i| hist.get(i)) {
                    h[pc] += weight * near[pc];
                }
            }
            sum += hist[b][pc];
        }
        sounding[b] = sum > 0.0;
        let (mut best, mut best_c) = (f64::NEG_INFINITY, 0);
        if let Some(prev) = &prev {
            for (c, &v) in prev.iter().enumerate() {
                if v > best {
                    (best, best_c) = (v, c);
                }
            }
        }
        let total: f64 = h.iter().sum();
        let mut cur = vec![0.0; candidates.len()];
        let mut from = vec![0; candidates.len()];
        for (c, cand) in candidates.iter().enumerate() {
            let mut score = 0.0;
            if sum > 0.0 {
                let mut outside = 0.0;
                for (pc, v) in (0u8..).zip(h) {
                    if !cand.scale[usize::from((pc + 12 - cand.tonic) % 12)] {
                        outside += v;
                    }
                }
                score = correlate(&h, cand.profile, cand.tonic) - OUTSIDE * outside / total + lean[c];
            }
            (cur[c], from[c]) = match &prev {
                None => (score, c),
                Some(prev) if prev[c] >= best - MODULATION => (prev[c] + score, c),
                Some(_) => (best - MODULATION + score, best_c),
            };
        }
        back.push(from);
        prev = Some(cur);
    }
    let prev = prev.unwrap_or_default();
    let (mut best, mut best_c) = (f64::NEG_INFINITY, 0);
    for (c, &v) in prev.iter().enumerate() {
        if v > best {
            (best, best_c) = (v, c);
        }
    }
    let mut path = vec![0; n];
    for b in (0..n).rev() {
        path[b] = best_c;
        best_c = back[b][best_c];
    }
    let mut out: Vec<Key> = Vec::new();
    for b in 0..n {
        let cand = &candidates[path[b]];
        match out.last_mut() {
            Some(last) if sounding[b] && last.tonic == cand.tonic && last.mode == cand.mode => {
                last.length = bars[b + 1] - last.at;
            }
            _ if sounding[b] => {
                out.push(Key { at: bars[b], length: bars[b + 1] - bars[b], tonic: cand.tonic, mode: cand.mode });
            }
            Some(last) => last.length = bars[b + 1] - last.at,
            None => {}
        }
    }
    out
}

#[cfg(test)]
pub(super) mod reference;
#[cfg(test)]
mod props;
#[cfg(test)]
mod tests;
