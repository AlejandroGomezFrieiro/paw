//! The reading of windows and bars as paw made it before the sweep of the
//! lowest pitch: each window sorted its notes and cut its pieces itself.
//! The parity tests compare the reading of today with it, to the last bit.

use super::{EPS, Evidence, GRID, Heard, Portion, Span, Tone, Weights, add, beat_of, classes, weights_of};

/// The notes that can sound in a stretch that moves forward in time: the
/// notes start in order, and each stretch starts at or after the one before.
struct Sweep<'a> {
    notes: &'a [Tone],
    next: usize,
    active: Vec<usize>,
}

impl<'a> Sweep<'a> {
    fn new(notes: &'a [Tone]) -> Self {
        Self { notes, next: 0, active: Vec::new() }
    }

    fn over(&mut self, from: f64, to: f64) -> impl Iterator<Item = &'a Tone> + '_ {
        while self.notes.get(self.next).is_some_and(|n| n.start < to) {
            self.active.push(self.next);
            self.next += 1;
        }
        let notes = self.notes;
        self.active.retain(|&i| notes[i].start + notes[i].length > from);
        self.active.iter().map(move |&i| &notes[i])
    }
}

#[derive(Default)]
struct Scratch {
    sounding: Vec<(f64, f64, u8)>,
    ends: Vec<f64>,
    cuts: Vec<f64>,
    by_pitch: Vec<usize>,
    low_of: Vec<Option<u8>>,
    skip: Vec<usize>,
}

fn untaken(skip: &mut [usize], i: usize) -> usize {
    let mut j = i;
    while skip[j] != j {
        j = skip[j];
    }
    let mut k = i;
    while skip[k] != k {
        let after = skip[k];
        skip[k] = j;
        k = after;
    }
    j
}

fn portion<'a>(notes: impl Iterator<Item = &'a Tone>, from: f64, to: f64, s: &mut Scratch) -> Portion {
    let mut p = Portion::default();
    s.sounding.clear();
    s.ends.clear();
    let (from, to) = (on_grid(from), on_grid(to));
    for n in notes {
        let (a, b) = (from.max(on_grid(n.start)), to.min(on_grid(n.start + n.length)));
        if b <= a {
            continue;
        }
        let amount = (b - a) * share(n);
        p.weights[usize::from(n.pitch % 12)] += amount;
        p.total += amount;
        s.sounding.push((a, b, n.pitch));
        if b < to {
            s.ends.push(b);
        }
    }
    if s.sounding.is_empty() {
        return p;
    }
    s.ends.sort_by(f64::total_cmp);
    cut_times(from, to, s);
    lowest_pieces(s, &mut p);
    let mut lowest = u8::MAX;
    for &(a, b, pitch) in &s.sounding {
        if pitch < lowest {
            (lowest, p.lasts) = (pitch, 0.0);
        }
        if pitch == lowest {
            p.lasts += b - a;
        }
    }
    p.lowest = lowest;
    p
}

fn cut_times(from: f64, to: f64, s: &mut Scratch) {
    s.cuts.clear();
    let count = s.sounding.len();
    let mut starts = std::iter::once(from).chain(s.sounding.iter().map(|n| n.0)).peekable();
    let ends = s.ends.len();
    let mut j = 0;
    loop {
        let y = if j < ends { Some(s.ends[j]) } else if j <= count { Some(to) } else { None };
        match (starts.peek().copied(), y) {
            (None, None) => break,
            (x, Some(y)) if x.is_none_or(|x| y < x) => {
                s.cuts.push(y);
                j += 1;
            }
            (Some(x), _) => {
                s.cuts.push(x);
                starts.next();
            }
            (None, Some(_)) => unreachable!("the arm before takes an end when no start is left"),
        }
    }
}

fn lowest_pieces(s: &mut Scratch, p: &mut Portion) {
    let pieces = s.cuts.len() - 1;
    s.low_of.clear();
    s.low_of.resize(pieces + 1, None);
    s.skip.clear();
    s.skip.extend(0..=pieces);
    s.by_pitch.clear();
    s.by_pitch.extend(0..s.sounding.len());
    let sounding = &s.sounding;
    s.by_pitch.sort_by_key(|&k| sounding[k].2);
    for &k in &s.by_pitch {
        let (a, b, pitch) = sounding[k];
        let first = s.cuts[..pieces].partition_point(|&x| a > x + EPS);
        let last = s.cuts[1..=pieces].partition_point(|&x| b >= x - EPS);
        let mut i = untaken(&mut s.skip, first);
        while i < last {
            s.low_of[i] = Some(pitch);
            s.skip[i] = i + 1;
            i = untaken(&mut s.skip, i + 1);
        }
    }
    for i in 0..pieces {
        let (a, b) = (s.cuts[i], s.cuts[i + 1]);
        let Some(low) = s.low_of[i].filter(|_| b - a > EPS) else { continue };
        match p.pieces.last_mut() {
            Some(last) if last.1.partial_cmp(&a) == Some(std::cmp::Ordering::Equal) && last.2 == low => last.1 = b,
            _ => p.pieces.push((a, b, low)),
        }
    }
}

/// The evidence of each window of `spans` from `notes`, which start in
/// order, in windows of `step` beats.
pub(in crate::session::harmony) fn evidence(notes: &[Tone], spans: impl Iterator<Item = Span>, step: f64) -> Vec<Evidence> {
    let (mut sweep, mut beats, mut scratch) = (Sweep::new(notes), Sweep::new(notes), Scratch::default());
    spans
        .map(|span| {
            let own = portion(sweep.over(span.at, span.to), span.at, span.to, &mut scratch);
            let mut evidence = Evidence::of(&span, own, step);
            if evidence.beat {
                let beat = beat_of(span.at);
                let whole = portion(beats.over(beat, beat + 1.0), beat, beat + 1.0, &mut scratch);
                let (w, bass, total, _) = weights_of(&whole, 1.0);
                evidence.heard = if classes(&w, total) >= 2 { Heard::of(&w, bass, total, span.length) } else { Heard::Thin };
            }
            evidence
        })
        .collect()
}

/// The pitch classes of each bar of `bars`, one note at a time.
pub(in crate::session::harmony) fn bar_weights(notes: &[Tone], bars: &[f64]) -> Vec<Weights> {
    let mut hist = vec![[0.0; 12]; bars.len().saturating_sub(1)];
    if !hist.is_empty() {
        for n in notes {
            add(&mut hist, bars, n.pitch, n.start, n.start + n.length, 1.0);
        }
    }
    hist
}

/// What a beat of `n` weighs, as the reading weighed it before.
fn share(n: &Tone) -> f64 {
    let off_beat = (n.start - (n.start + 0.5).floor()).abs() > 1e-6;
    if off_beat && n.length < 0.5 { 0.5 } else { 1.0 }
}

/// `beat` on the grid of the weights, as the reading put it before.
fn on_grid(beat: f64) -> f64 {
    (beat * GRID).round() / GRID
}
