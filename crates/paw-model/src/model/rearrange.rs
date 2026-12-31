//! A rearrange: the time from `from` to `to` of a timeline goes, and a
//! row of pieces of the old time takes its place from `from`. The time
//! after `to` moves by the change of length. A move, a repeat, a delete
//! and a copy of a section of the song are each one plan.
//!
//! The rules for each kind of thing with a place in time are here: the
//! points of curve and state lanes ([`Lane::rearrange`]), the held values
//! ([`Held`]), the marks and the regions ([`Markings::rearranged`]), the
//! song ([`Project::rearrange_time`]) and a nest ([`Nest::rearrange`]).
//! The session cuts and moves the clips (`session/rearrange.rs`).

use std::fmt;

use anyhow::{Result, bail};
use paw_types::tempo::{EPS, TPQ};
use paw_types::{SigPoint, TempoMap, TempoPoint};
use serde::{Deserialize, Serialize};

use super::{Id, KeyChange, Lane, Mark, Markings, Nest, NestMeter, NestTempo, Project, Region, Segment, SigChange, TempoChange};

/// How long before a cut the end of a ramp is, in beats: one tick, because
/// two tempo changes cannot be at one beat.
const TICK: f64 = 1.0 / TPQ as f64;

/// A span of the old time that a plan puts in its row.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "RearrangePiece")]
pub struct Piece {
    pub from: f64,
    pub to: f64,
}

impl Piece {
    fn length(self) -> f64 {
        self.to - self.from
    }

    /// The piece holds the beat: a thing at the start of the piece is in
    /// it, and a thing at its end is in the next one.
    fn holds(self, beat: f64) -> bool {
        beat >= self.from - EPS && beat < self.to - EPS
    }

    fn holds_span(self, start: f64, end: f64) -> bool {
        start >= self.from - EPS && end <= self.to + EPS
    }

    fn overlaps(self, start: f64, end: f64) -> bool {
        self.from < end - EPS && self.to > start + EPS
    }
}

/// A piece of a plan at its new place.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub piece: Piece,
    /// The new start of the piece.
    pub at: f64,
}

impl Placed {
    /// The new place of a beat of the piece.
    pub fn beat(self, beat: f64) -> f64 {
        beat - self.piece.from + self.at
    }

    pub fn end(self) -> f64 {
        self.at + self.piece.length()
    }
}

/// The plan of a rearrange: the time from `from` to `to` goes, and the
/// pieces take its place in their order. A piece can be a span of the
/// time that goes or of the time around it, and a plan can use a span
/// two times. A plan with no pieces deletes the time.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    from: f64,
    to: f64,
    pieces: Vec<Piece>,
    taken: Option<Piece>,
}

impl Plan {
    /// A plan, when each beat is a number from 0 up, `from` is not after
    /// `to`, each piece is longer than 0 and the plan changes the time.
    ///
    /// # Errors
    ///
    /// The words of the first fault.
    pub fn new(from: f64, to: f64, pieces: Vec<Piece>) -> Result<Self> {
        let beat = |b: f64| b.is_finite() && b >= 0.0;
        if !beat(from) || !beat(to) || to < from {
            bail!("a rearrange goes from a beat to a later beat, not from {from} to {to}");
        }
        if let Some(piece) = pieces.iter().find(|p| !beat(p.from) || !beat(p.to) || p.length() <= EPS) {
            bail!("a piece of a rearrange goes from a beat to a later beat, not from {} to {}", piece.from, piece.to);
        }
        if pieces.is_empty() && to - from <= EPS {
            bail!("the rearrange changes nothing: it has no pieces and no time to delete");
        }
        Ok(Self { from, to, pieces, taken: None })
    }

    /// The same plan as a move of the span `taken`, one of its two pieces,
    /// to the other side of the other one. A region that an edge cuts then
    /// does not stop the plan: it gets shorter where these beats leave it,
    /// and longer where they land inside it.
    ///
    /// # Errors
    ///
    /// The plan does not change the places of two spans, or `taken` is not
    /// one of them.
    pub fn taking(self, taken: Piece) -> Result<Self> {
        let same = |a: f64, b: f64| (a - b).abs() < EPS;
        let swaps = matches!(self.pieces[..], [a, b] if same(b.from, self.from) && same(b.to, a.from) && same(a.to, self.to));
        if !swaps || !self.pieces.contains(&taken) {
            bail!("a move takes one of two spans that change places, not beats {} to {}", taken.from, taken.to);
        }
        Ok(Self { taken: Some(taken), ..self })
    }

    pub fn from(&self) -> f64 {
        self.from
    }

    pub fn to(&self) -> f64 {
        self.to
    }

    pub fn pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Each piece at its new place, in order from `from`.
    pub fn placed(&self) -> impl Iterator<Item = Placed> + '_ {
        self.pieces.iter().scan(self.from, |at, &piece| {
            let placed = Placed { piece, at: *at };
            *at += piece.length();
            Some(placed)
        })
    }

    /// The new place of the old `to`: the end of the last piece.
    pub fn end(&self) -> f64 {
        self.from + self.pieces.iter().map(|p| p.length()).sum::<f64>()
    }

    /// How far the time after `to` moves.
    pub fn by(&self) -> f64 {
        self.end() - self.to
    }

    pub fn is_before(&self, beat: f64) -> bool {
        beat < self.from - EPS
    }

    pub fn is_after(&self, beat: f64) -> bool {
        beat >= self.to - EPS
    }

    /// The beat is in the time that goes.
    pub fn is_inside(&self, beat: f64) -> bool {
        !self.is_before(beat) && !self.is_after(beat)
    }

    /// The seams of the new timeline: for each place where one span of
    /// old time meets the next, the old beat where the first ends and the
    /// old beat where the next starts. The spans are the time before
    /// `from`, the pieces, and the time after `to`.
    fn seams(&self) -> impl Iterator<Item = (f64, f64)> + '_ {
        let ends = std::iter::once(self.from).chain(self.pieces.iter().map(|p| p.to));
        let starts = self.pieces.iter().map(|p| p.from).chain(std::iter::once(self.to));
        ends.zip(starts)
    }

    /// The time changes at the seam: the first span does not end where the
    /// next one starts.
    fn is_broken((end, start): (f64, f64)) -> bool {
        (end - start).abs() >= EPS
    }

    /// The beats where the session cuts the clips: each beat of the time
    /// that goes, its two ends included, where the time changes. The time
    /// changes at a seam where the first span does not end where the next
    /// starts. A clip across a seam where the time goes on stays whole.
    pub fn cuts(&self) -> Vec<f64> {
        let within = |beat: f64| beat >= self.from - EPS && beat <= self.to + EPS;
        let broken = self.seams().filter(|&seam| Self::is_broken(seam));
        let mut cuts: Vec<f64> = broken.flat_map(|(end, start)| [end, start]).filter(|&beat| within(beat)).collect();
        cuts.sort_by(f64::total_cmp);
        cuts.dedup_by(|a, b| (*a - *b).abs() < EPS);
        cuts
    }
}

/// A point of a list that holds its value up to the next point: a tempo
/// change, a signature change, a key change. The written chords of the
/// song are a fourth kind when the model has them. A rearrange starts
/// each piece with the value in effect at its old start
/// ([`rearrange_held`]).
pub trait Held: Clone {
    type Value: Clone + PartialEq;

    fn beat(&self) -> f64;

    fn set_beat(&mut self, beat: f64);

    fn value(&self) -> Self::Value;

    /// A point at `beat` with `value`.
    fn with_value(beat: f64, value: Self::Value) -> Self;

    /// The value in effect at `beat`, which is at or after this point and
    /// before `next`.
    fn value_at(&self, beat: f64, next: Option<&Self>) -> Self::Value {
        let _ = (beat, next);
        self.value()
    }

    /// The point that ends the stretch of this point just before a cut at
    /// `beat`, when the stretch goes to the value of `next` and `then`
    /// follows the cut. None when the stretch only holds its value.
    fn end_at_cut(&self, beat: f64, next: Option<&Self>, then: Option<&Self::Value>) -> Option<Self> {
        let _ = (beat, next, then);
        None
    }

    fn same(a: &Self::Value, b: &Self::Value) -> bool {
        a == b
    }

    /// This point changes nothing after the point `before`.
    fn repeats(&self, before: &Self) -> bool {
        Self::same(&self.value(), &before.value())
    }
}

/// The tempo of a change: beats per minute, and whether it ramps.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tempo {
    pub bpm: f64,
    pub ramp: bool,
}

impl Held for TempoChange {
    type Value = Tempo;

    fn beat(&self) -> f64 {
        self.beat
    }

    fn set_beat(&mut self, beat: f64) {
        self.beat = beat;
    }

    fn value(&self) -> Tempo {
        Tempo { bpm: self.bpm, ramp: self.ramp }
    }

    fn with_value(beat: f64, value: Tempo) -> Self {
        Self { beat, bpm: value.bpm, ramp: value.ramp }
    }

    /// In a ramp, the tempo goes in a straight line in time, so its square
    /// goes in a straight line in beats.
    fn value_at(&self, beat: f64, next: Option<&Self>) -> Tempo {
        match next {
            Some(next) if self.ramp && next.beat - self.beat > EPS => {
                let part = ((beat - self.beat) / (next.beat - self.beat)).clamp(0.0, 1.0);
                let square = self.bpm * self.bpm + (next.bpm * next.bpm - self.bpm * self.bpm) * part;
                Tempo { bpm: square.sqrt(), ramp: true }
            }
            _ => self.value(),
        }
    }

    /// A ramp goes to the next change, so one that a cut goes through needs
    /// an end of its own, with the tempo that it has there. A ramp with no
    /// change after it holds its tempo, and must not go to one that the cut
    /// puts there.
    fn end_at_cut(&self, beat: f64, next: Option<&Self>, then: Option<&Tempo>) -> Option<Self> {
        let end = beat - TICK;
        let goes_on = then.is_some_and(|then| (then.bpm - self.value_at(beat, next).bpm).abs() < EPS);
        (self.ramp && end > self.beat + EPS && !goes_on).then(|| Self { beat: end, bpm: self.value_at(end, next).bpm, ramp: false })
    }

    fn same(a: &Tempo, b: &Tempo) -> bool {
        (a.bpm - b.bpm).abs() < EPS && a.ramp == b.ramp
    }

    fn repeats(&self, before: &Self) -> bool {
        !before.ramp && !self.ramp && (self.bpm - before.bpm).abs() < EPS
    }
}

impl Held for SigChange {
    type Value = (u32, u32);

    fn beat(&self) -> f64 {
        self.beat
    }

    fn set_beat(&mut self, beat: f64) {
        self.beat = beat;
    }

    fn value(&self) -> (u32, u32) {
        (self.num, self.den)
    }

    fn with_value(beat: f64, (num, den): (u32, u32)) -> Self {
        Self { beat, num, den }
    }

    /// A signature change also starts a bar: it repeats the one before
    /// only on a bar line of it.
    fn repeats(&self, before: &Self) -> bool {
        let bar = f64::from(before.num) * 4.0 / f64::from(before.den.max(1));
        let bars = (self.beat - before.beat) / bar;
        self.value() == before.value() && (bars - bars.round()).abs() < EPS
    }
}

impl Held for KeyChange {
    type Value = String;

    fn beat(&self) -> f64 {
        self.beat
    }

    fn set_beat(&mut self, beat: f64) {
        self.beat = beat;
    }

    fn value(&self) -> String {
        self.key.clone()
    }

    fn with_value(beat: f64, key: String) -> Self {
        Self { beat, key }
    }
}

/// The value of a held list at `beat`: the value of the last point at or
/// before it, else `first`.
pub(super) fn held_value<P: Held>(points: &[P], first: Option<&P::Value>, beat: f64) -> Option<P::Value> {
    let i = points.partition_point(|p| p.beat() <= beat + EPS);
    match i.checked_sub(1) {
        Some(i) => Some(points[i].value_at(beat, points.get(i + 1))),
        None => first.cloned(),
    }
}

/// The end of the stretch that goes on at `beat`, where a cut is and
/// `then` follows ([`Held::end_at_cut`]).
pub(super) fn end_at_cut<P: Held>(points: &[P], beat: f64, then: Option<&P::Value>) -> Option<P> {
    let i = points.partition_point(|p| p.beat() < beat - EPS);
    points[..i].last()?.end_at_cut(beat, points.get(i), then)
}

/// A held list after the plan: each piece starts with a point of the
/// value in effect at its old start, and keeps the points inside it.
/// After the last piece, a point of the value at the old `to` keeps the
/// rest of the timeline as it was. Each of these new points that repeats
/// the point before it, or `first` (the value before the first point),
/// goes. A ramp that a cut goes through ends at the cut with the value
/// that it has there. `points` are in order of beat.
pub fn rearrange_held<P: Held>(points: &[P], first: Option<&P::Value>, plan: &Plan) -> Vec<P> {
    let moved = |p: &P, by: f64| {
        let mut p = p.clone();
        p.set_beat(p.beat() + by);
        p
    };
    let mut out: Vec<(P, bool)> = points.iter().filter(|p| plan.is_before(p.beat())).map(|p| (p.clone(), false)).collect();
    let spans = plan.placed().map(|placed| (placed.piece.to, placed.at)).chain(std::iter::once((f64::INFINITY, plan.end())));
    for ((end, start), (to, at)) in plan.seams().zip(spans) {
        let value = held_value(points, first, start);
        if Plan::is_broken((end, start)) {
            out.extend(end_at_cut(points, end, value.as_ref()).map(|p| (moved(&p, at - end), false)));
        }
        out.extend(value.map(|value| (P::with_value(at, value), true)));
        let inner = points.iter().filter(|p| p.beat() > start + EPS && p.beat() < to - EPS);
        out.extend(inner.map(|p| (moved(p, at - start), false)));
    }
    let mut kept: Vec<P> = Vec::with_capacity(out.len());
    for (point, made) in out {
        let repeats = match kept.last() {
            Some(before) => point.repeats(before),
            None => first.is_some_and(|first| P::same(&point.value(), first)),
        };
        if !(made && repeats) {
            kept.push(point);
        }
    }
    kept
}

/// The first stretch of old time with no value that a plan puts where a
/// value is in effect: the stretch would take a value that it never had.
/// Only a list with no `first` value can have such a stretch. A stretch is
/// the start of a piece before its first point, or the time after `to`
/// before its first point. Gives its start and its end in the old time,
/// with no end when the stretch goes to the end of the timeline.
fn valueless<P: Held>(points: &[P], first: Option<&P::Value>, plan: &Plan) -> Option<(f64, Option<f64>)> {
    if first.is_some() || points.is_empty() {
        return None;
    }
    let after = rearrange_held(points, None, plan);
    let next = |beat: f64| points.iter().map(Held::beat).find(|&b| b > beat + EPS);
    let starts = plan.placed().map(|placed| (placed.piece.from, placed.at, Some(placed.piece.to)));
    let starts = starts.chain(std::iter::once((plan.to, plan.end(), None)));
    starts.filter(|&(old, new, _)| held_value(points, None, old).is_none() && held_value(&after, None, new).is_some()).map(|(old, _, end)| {
        let end = match (next(old), end) {
            (Some(point), Some(end)) => Some(point.min(end)),
            (point, end) => point.or(end),
        };
        (old, end)
    }).next()
}

/// For each piece, the value that it brings: the value at its old start
/// when the value at its new place before the plan differs.
fn brought<P: Held>(points: &[P], first: Option<&P::Value>, plan: &Plan) -> Vec<Option<P::Value>> {
    plan.placed()
        .map(|placed| {
            let value = held_value(points, first, placed.piece.from)?;
            let here = held_value(points, first, placed.at);
            (!here.is_some_and(|here| P::same(&here, &value))).then_some(value)
        })
        .collect()
}

/// What a piece carried to its new place: the counts of its marks and
/// regions, and each held value that it brings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carried {
    pub marks: usize,
    pub regions: usize,
    pub tempo: Option<f64>,
    pub meter: Option<(u32, u32)>,
    pub key: Option<String>,
}

/// Why a plan stops before it changes anything.
#[derive(Clone, Debug, PartialEq)]
pub enum Refusal {
    /// A piece edge at `edge` cuts the region.
    CutRegion { region: Region, edge: f64 },
    /// The timeline has key changes and no key before the first one, and
    /// the plan puts the stretch of old time from `from` (to `to`, or to the
    /// end) where a key is in effect: it would play in a key that it never
    /// had.
    NoKey { from: f64, to: Option<f64> },
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CutRegion { region, edge } => {
                let name = region.name.as_deref().unwrap_or("with no name");
                write!(f, "the region {name} crosses the edge at beat {edge}")
            }
            Self::NoKey { from, to: Some(to) } => write!(f, "the beats {from} to {to} have no key: set the key of the song first"),
            Self::NoKey { from, to: None } => write!(f, "the time from beat {from} has no key: set the key of the song first"),
        }
    }
}

impl std::error::Error for Refusal {}

/// What a plan does to a region.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Fate {
    /// It ends before the time that goes.
    Stays,
    /// It starts after the time that goes, and moves by the change of
    /// length.
    Follows,
    /// It holds the whole time that goes, and its length changes.
    Holds,
    /// One piece holds it.
    Inside,
    /// It is in the time that goes, and no piece takes it.
    Goes,
    /// A piece edge at this beat cuts it.
    Cut(f64),
    /// It goes to this place with this length, because beats left it or
    /// landed inside it ([`Plan::taking`]).
    Resized { beat: f64, length: f64 },
}

fn fate(plan: &Plan, start: f64, end: f64) -> Fate {
    match (fate_whole(plan, start, end), plan.taken) {
        (Fate::Cut(_), Some(taken)) => resized(plan, taken, start, end),
        (fate, _) => fate,
    }
}

/// A region that a move of the beats `taken` cuts: it keeps its other beats,
/// and gets the taken ones when they land inside it.
fn resized(plan: &Plan, taken: Piece, start: f64, end: f64) -> Fate {
    let place = if (taken.from - plan.from).abs() < EPS { plan.to } else { plan.from };
    let by = taken.length();
    let first = if taken.holds(start) { taken.to } else { start };
    let leaves = (end.min(taken.to) - start.max(taken.from)).max(0.0);
    let comes = if start < place - EPS && end > place + EPS { by } else { 0.0 };
    let closes = if first >= taken.to - EPS { by } else { 0.0 };
    let opens = if first >= place - EPS { by } else { 0.0 };
    Fate::Resized { beat: first - closes + opens, length: end - start - leaves + comes }
}

/// The fate of a region that no beats leave and that none land in.
fn fate_whole(plan: &Plan, start: f64, end: f64) -> Fate {
    let holds = start <= plan.from + EPS && end >= plan.to - EPS;
    if grows_over_insert(plan, start, end) {
        return Fate::Holds;
    }
    if end <= plan.from + EPS {
        return Fate::Stays;
    }
    if start >= plan.to - EPS {
        return Fate::Follows;
    }
    let within = start >= plan.from - EPS && end <= plan.to + EPS;
    if within && plan.pieces.iter().any(|p| p.holds_span(start, end)) {
        return Fate::Inside;
    }
    if holds {
        return Fate::Holds;
    }
    if !within {
        return Fate::Cut(if start < plan.from { plan.from } else { plan.to });
    }
    let edge = plan.pieces.iter().filter(|p| p.overlaps(start, end)).flat_map(|p| [p.from, p.to]).find(|&b| b > start + EPS && b < end - EPS);
    edge.map_or(Fate::Goes, Fate::Cut)
}

/// The region ends where a plan that deletes no time puts its pieces, and
/// it holds each piece with more before it: it is a parent of the copied
/// sections, as a region over the song is when its last section repeats.
/// It grows over the new time. A region that is the copied span itself
/// stays, and the copy is a new region.
fn grows_over_insert(plan: &Plan, start: f64, end: f64) -> bool {
    let insert = plan.to - plan.from < EPS && !plan.pieces.is_empty();
    let ends_there = (end - plan.from).abs() < EPS;
    insert && ends_there && plan.pieces.iter().all(|p| start < p.from - EPS && p.to <= end + EPS)
}

/// A time of a timeline from a beat to a later one.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Span {
    start: f64,
    end: f64,
}

impl Span {
    fn new(start: f64, end: f64) -> Self {
        Self { start, end }
    }

    fn length(self) -> f64 {
        self.end - self.start
    }

    /// Where the plan puts the time of the span that stays: the longest
    /// stretch of it that is still together. None when no time stays.
    fn longest_left(self, plan: &Plan) -> Option<Self> {
        let before = (0.0, plan.from, 0.0);
        let after = (plan.to, f64::INFINITY, plan.end());
        let row = std::iter::once(before).chain(plan.placed().map(|p| (p.piece.from, p.piece.to, p.at))).chain(std::iter::once(after));
        let mut left: Vec<Self> = Vec::new();
        for (from, to, at) in row {
            let (start, end) = (self.start.max(from), self.end.min(to));
            if end - start <= EPS {
                continue;
            }
            let piece = Self::new(start - from + at, end - from + at);
            match left.last_mut() {
                Some(last) if (last.end - piece.start).abs() < EPS => last.end = piece.end,
                _ => left.push(piece),
            }
        }
        left.into_iter().reduce(|a, b| if b.length() > a.length() + EPS { b } else { a })
    }
}

/// What a plan makes of a list of spans.
struct MovedSpans {
    /// The new place of each span. None for one that goes.
    places: Vec<Option<Span>>,
    /// The piece of each span that moved with one.
    carried: Vec<usize>,
    /// Each copy: its piece, the place of its span in the list, and where
    /// it goes.
    copies: Vec<(usize, usize, Span)>,
}

/// The spans after the plan. A span that is whole in a piece moves with
/// the first one, and each other use is a copy.
fn rearranged_spans(plan: &Plan, spans: &[Span]) -> MovedSpans {
    let fates: Vec<Fate> = spans.iter().map(|s| fate(plan, s.start, s.end)).collect();
    let places = spans.iter().zip(&fates).map(|(&span, fate)| match *fate {
        Fate::Stays => Some(span),
        Fate::Follows => Some(Span::new(span.start + plan.by(), span.end + plan.by())),
        Fate::Holds => Some(Span::new(span.start, span.end + plan.by())),
        Fate::Resized { beat, length } => Some(Span::new(beat, beat + length)),
        Fate::Cut(_) => span.longest_left(plan),
        Fate::Inside | Fate::Goes => None,
    });
    let places = places.map(|place| place.filter(|span| span.length() > EPS)).collect();
    let mut moved = MovedSpans { places, carried: Vec::new(), copies: Vec::new() };
    let mut used = vec![false; spans.len()];
    for (n, placed) in plan.placed().enumerate() {
        for (i, span) in spans.iter().enumerate().filter(|(_, s)| placed.piece.holds_span(s.start, s.end)) {
            if fates[i] == Fate::Holds {
                continue;
            }
            let place = Span::new(placed.beat(span.start), placed.beat(span.end));
            if fates[i] == Fate::Inside && !used[i] {
                used[i] = true;
                moved.places[i] = Some(place);
                moved.carried.push(n);
            } else {
                moved.copies.push((n, i, place));
            }
        }
    }
    moved
}

/// The next free id of a list.
fn next_id(ids: impl Iterator<Item = Id>) -> Id {
    ids.max().map_or(1, |id| id + 1)
}

impl Markings {
    /// The marks, the regions and the key changes after the plan, and
    /// for each piece the counts of its marks and regions and the key that
    /// it brings. A mark or a region of the time that goes moves with the
    /// first piece that holds it, and each other use is a copy with a new
    /// id. A copy of a mark has no letter, because a letter names one
    /// mark. `key` is the key before the first key change.
    ///
    /// # Errors
    ///
    /// The [`Refusal`] of the plan, and nothing changes.
    pub fn rearranged(&self, plan: &Plan, key: Option<&String>) -> std::result::Result<(Self, Vec<Carried>), Refusal> {
        self.refusal(plan, key)?;
        let mut carried = vec![Carried::default(); plan.pieces.len()];
        let marks = self.rearranged_marks(plan, &mut carried);
        let regions = self.rearranged_regions(plan, &mut carried);
        for (carried, key) in carried.iter_mut().zip(brought(&self.key_changes, key, plan)) {
            carried.key = key;
        }
        let key_changes = rearrange_held(&self.key_changes, key, plan);
        Ok((Self { marks, regions, key_changes }, carried))
    }

    /// Whether the plan can go: the [`Refusal`] that stops it, if any. A
    /// region that a piece edge cuts stops it, then a stretch with no key
    /// that would take one. `key` is the key before the first key change.
    ///
    /// # Errors
    ///
    /// The [`Refusal`] of the plan.
    pub fn refusal(&self, plan: &Plan, key: Option<&String>) -> std::result::Result<(), Refusal> {
        for region in &self.regions {
            if let Fate::Cut(edge) = fate(plan, region.beat, region.beat + region.length) {
                return Err(Refusal::CutRegion { region: region.clone(), edge });
            }
        }
        match valueless(&self.key_changes, key, plan) {
            Some((from, to)) => Err(Refusal::NoKey { from, to }),
            None => Ok(()),
        }
    }

    /// The marks after the plan. A mark of a span ([`Markings::pairs`])
    /// goes where the span goes, and a copy of a span is two new marks that
    /// name each other.
    fn rearranged_marks(&self, plan: &Plan, carried: &mut [Carried]) -> Vec<Mark> {
        let pairs = self.pairs();
        let mut spanned = vec![false; self.marks.len()];
        for &(first, last) in &pairs {
            (spanned[first], spanned[last]) = (true, true);
        }
        let mut used = vec![false; self.marks.len()];
        let mut places: Vec<Option<f64>> = self.marks.iter().map(|m| plan.is_before(m.beat).then_some(m.beat)).collect();
        let mut copies = Vec::new();
        let mut id = next_id(self.marks.iter().map(|m| m.id));
        let copy = |mark: &Mark, id: Id, beat: f64, pair: Option<Id>| Mark { id, beat, letter: None, pair, ..mark.clone() };
        for (n, placed) in plan.placed().enumerate() {
            for (i, mark) in self.marks.iter().enumerate().filter(|&(i, m)| !spanned[i] && placed.piece.holds(m.beat)) {
                carried[n].marks += 1;
                if plan.is_inside(mark.beat) && !used[i] {
                    used[i] = true;
                    places[i] = Some(placed.beat(mark.beat));
                } else {
                    copies.push(copy(mark, id, placed.beat(mark.beat), None));
                    id += 1;
                }
            }
        }
        for (place, mark) in places.iter_mut().zip(&self.marks) {
            if plan.is_after(mark.beat) {
                *place = Some(mark.beat + plan.by());
            }
        }
        let spans: Vec<Span> = pairs.iter().map(|&(first, last)| Span::new(self.marks[first].beat, self.marks[last].beat)).collect();
        let moved = rearranged_spans(plan, &spans);
        for (&(first, last), span) in pairs.iter().zip(&moved.places) {
            places[first] = span.map(|s| s.start);
            places[last] = span.map(|s| s.end);
        }
        for (n, i, span) in moved.copies {
            let (first, last) = pairs[i];
            copies.push(copy(&self.marks[first], id, span.start, Some(id + 1)));
            copies.push(copy(&self.marks[last], id + 1, span.end, Some(id)));
            id += 2;
            carried[n].marks += 2;
        }
        for n in moved.carried {
            carried[n].marks += 2;
        }
        let kept = self.marks.iter().zip(places).filter_map(|(mark, place)| Some(Mark { beat: place?, ..mark.clone() }));
        kept.chain(copies).collect()
    }

    fn rearranged_regions(&self, plan: &Plan, carried: &mut [Carried]) -> Vec<Region> {
        let spans: Vec<Span> = self.regions.iter().map(|r| Span::new(r.beat, r.beat + r.length)).collect();
        let moved = rearranged_spans(plan, &spans);
        for &n in moved.carried.iter().chain(moved.copies.iter().map(|(n, ..)| n)) {
            carried[n].regions += 1;
        }
        let put = |region: &Region, id: Id, span: Span| Region { id, beat: span.start, length: span.length(), ..region.clone() };
        let kept = self.regions.iter().zip(moved.places).filter_map(|(r, place)| place.map(|span| put(r, r.id, span)));
        let copies = (next_id(self.regions.iter().map(|r| r.id))..).zip(moved.copies).map(|(id, (_, i, span))| put(&self.regions[i], id, span));
        kept.chain(copies).collect()
    }

    /// Give each mark that holds a time the time of its beat in `map`.
    pub(crate) fn keep_seconds(&mut self, map: &TempoMap) {
        for mark in self.marks.iter_mut().filter(|m| m.seconds.is_some()) {
            mark.seconds = Some(map.seconds(mark.beat));
        }
    }
}

impl Project {
    /// Rearrange the song's marks, regions, key changes and tempo map by
    /// the plan. Gives what each piece carried. The clips and the lanes
    /// stay: the session moves them.
    ///
    /// # Errors
    ///
    /// The [`Refusal`] of the plan, and nothing changes.
    pub fn rearrange_time(&mut self, plan: &Plan) -> std::result::Result<Vec<Carried>, Refusal> {
        let (markings, mut carried) = self.markings.rearranged(plan, self.key.as_ref())?;
        let tempos: Vec<TempoChange> = self.tempo_points().iter().map(|p| TempoChange { beat: p.beat, bpm: p.bpm, ramp: p.ramp }).collect();
        let sigs: Vec<SigChange> = self.sig_points().iter().map(|p| SigChange { beat: p.beat, num: p.num, den: p.den }).collect();
        for ((carried, tempo), meter) in carried.iter_mut().zip(brought(&tempos, None, plan)).zip(brought(&sigs, None, plan)) {
            (carried.tempo, carried.meter) = (tempo.map(|t| t.bpm), meter);
        }
        let tempos: Vec<TempoPoint> = rearrange_held(&tempos, None, plan).iter().map(|c| TempoPoint { beat: c.beat, bpm: c.bpm, ramp: c.ramp }).collect();
        let sigs: Vec<SigPoint> = rearrange_held(&sigs, None, plan).iter().map(|c| SigPoint { beat: c.beat, num: c.num, den: c.den }).collect();
        self.set_tempo_map(TempoMap::new(&tempos, &sigs));
        self.markings = markings;
        let map = self.tempo_map().clone();
        self.markings.keep_seconds(&map);
        Ok(carried)
    }
}

impl Nest {
    /// Rearrange the marks, regions and key changes of the nest, and its
    /// tempo and meter when it has its own. Gives what each piece carried.
    ///
    /// # Errors
    ///
    /// The [`Refusal`] of the plan, and nothing changes.
    pub fn rearrange(&mut self, plan: &Plan) -> std::result::Result<Vec<Carried>, Refusal> {
        let key = self.key();
        let (markings, mut carried) = self.markings.rearranged(plan, key.as_ref())?;
        self.markings = markings;
        if let NestTempo::Own { points } = &mut self.tempo {
            for (carried, tempo) in carried.iter_mut().zip(brought(points, None, plan)) {
                carried.tempo = tempo.map(|t| t.bpm);
            }
            *points = rearrange_held(points, None, plan);
        }
        if let NestMeter::Own { changes } = &mut self.meter {
            for (carried, meter) in carried.iter_mut().zip(brought(changes, None, plan)) {
                carried.meter = meter;
            }
            *changes = rearrange_held(changes, None, plan);
        }
        Ok(carried)
    }
}

impl Nest {
    /// The key of the nest before its first key change.
    pub fn key(&self) -> Option<String> {
        self.meta.get("key").and_then(|key| key.as_str()).map(str::to_owned)
    }
}

/// A point of a lane as a rearrange builds it.
#[derive(Clone, Copy, Debug)]
struct LanePoint {
    beat: f64,
    value: f64,
    shape: Option<Segment>,
    /// The plan made the point at a piece edge.
    made: bool,
}

const SAME_VALUE: f64 = 1e-9;

impl LanePoint {
    fn is_at(&self, other: &Self) -> bool {
        (self.beat - other.beat).abs() < EPS && (self.value - other.value).abs() < SAME_VALUE
    }

    /// A made point changes nothing: another point is at its place with its
    /// value, its value holds on each side, or it is on the straight line
    /// from the point before to the point after.
    fn changes_nothing(&self, before: Option<&Self>, after: Option<&Self>) -> bool {
        let same = |p: Option<&Self>| p.is_none_or(|p| (p.value - self.value).abs() < SAME_VALUE);
        let twice = before.is_some_and(|p| p.is_at(self)) || after.is_some_and(|p| p.is_at(self));
        let on_line = match (before, after) {
            (Some(b), Some(a)) if b.shape.is_none() && self.shape.is_none() && b.beat < self.beat - EPS && a.beat > self.beat + EPS => {
                let line = b.value + (a.value - b.value) * (self.beat - b.beat) / (a.beat - b.beat);
                (line - self.value).abs() < SAME_VALUE * self.value.abs().max(1.0)
            }
            _ => false,
        };
        twice || (same(before) && same(after)) || on_line
    }
}

impl Lane {
    /// The value at `beat`, after a jump there.
    fn value_after(&self, beat: f64) -> f64 {
        self.points.iter().rev().find(|p| (p.0 - beat).abs() < EPS).map_or_else(|| self.value_at(beat), |p| p.1)
    }

    /// The value at `beat`, before a jump there.
    fn value_before(&self, beat: f64) -> f64 {
        self.points.iter().find(|p| (p.0 - beat).abs() < EPS).map_or_else(|| self.value_at(beat), |p| p.1)
    }

    fn shape_of(&self, beat: f64) -> Option<Segment> {
        self.shapes.iter().find(|s| (s.beat - beat).abs() < EPS).copied()
    }

    /// The shape of the stretch that holds `beat`.
    fn shape_over(&self, beat: f64) -> Option<Segment> {
        let i = self.points.partition_point(|p| p.0 <= beat + EPS);
        i.checked_sub(1).and_then(|i| self.shape_of(self.points[i].0))
    }

    /// Rearrange the points by the plan: each piece takes the values of
    /// the lane at its two edges as points, and keeps the points inside it
    /// with their shapes. A point that the plan makes at an edge and that
    /// changes nothing goes. A stretch that is not straight and that an
    /// edge cuts starts again at the edge with its shape.
    pub fn rearrange(&mut self, plan: &Plan) {
        if self.points.is_empty() {
            return;
        }
        let point = |beat: f64, value: f64, shape: Option<Segment>, made: bool| LanePoint { beat, value, shape, made };
        let mut out: Vec<LanePoint> = Vec::with_capacity(self.points.len() + 2 * plan.pieces.len() + 2);
        out.extend(self.points.iter().filter(|p| plan.is_before(p.0)).map(|&(beat, value)| point(beat, value, self.shape_of(beat), false)));
        if plan.from > EPS {
            out.push(point(plan.from, self.value_before(plan.from), None, true));
        }
        for placed in plan.placed() {
            let Piece { from, to } = placed.piece;
            out.push(point(placed.at, self.value_after(from), self.shape_over(from), true));
            let inner = self.points.iter().filter(|p| p.0 > from + EPS && p.0 < to - EPS);
            out.extend(inner.map(|&(beat, value)| point(placed.beat(beat), value, self.shape_of(beat), false)));
            out.push(point(placed.end(), self.value_before(to), None, true));
        }
        out.push(point(plan.end(), self.value_after(plan.to), self.shape_over(plan.to), true));
        let after = self.points.iter().filter(|p| p.0 > plan.to + EPS);
        out.extend(after.map(|&(beat, value)| point(beat + plan.by(), value, self.shape_of(beat), false)));
        let mut kept: Vec<LanePoint> = Vec::with_capacity(out.len());
        for (i, p) in out.iter().enumerate() {
            if !(p.made && p.changes_nothing(kept.last(), out.get(i + 1))) {
                kept.push(*p);
            }
        }
        if kept.is_empty() {
            kept.extend(out.first().copied());
        }
        self.points = kept.iter().map(|p| (p.beat, p.value)).collect();
        self.shapes = Vec::with_capacity(self.shapes.len());
        for p in &kept {
            let Some(shape) = p.shape else { continue };
            self.shapes.retain(|s| (s.beat - p.beat).abs() >= EPS);
            self.shapes.push(Segment { beat: p.beat, ..shape });
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod props;
