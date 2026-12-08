//! The reading of the song, kept window by window and bar by bar.
//!
//! An update gets the notes that an edit took away and added. A window
//! where such a note sounds takes it out of its weights or adds it, and the
//! bars do the same. Each time of a weight is on a grid, so the sums are
//! exact: the result is what a reading of the whole song gives. A window
//! where the note changes the lowest pitch (the bass), or that reads its
//! whole beat, is read again from the notes of the song that sound there.
//! The path of the chords and the keys then run over all windows and bars.

use std::cmp::Ordering;
use std::sync::Arc;

use paw_types::TempoMap;
use rustc_hash::FxHashMap;

use super::super::read::{self, ChordTime, Delta, Evidence, Span, Tone, Weights, WindowReader};
use super::{Counts, Kept, Placed, Reading, Sounds};
use crate::model::Id;

/// The most notes of one clip that an update takes away and adds one by
/// one. A clip with more changes is taken away and added whole.
const MOST_NOTE_CHANGES: usize = 4096;

/// A margin for the end of a clip, in beats: the end of a note in the song
/// is the sum of two numbers, and the end of the clip another sum of them.
const MARGIN: f64 = 1e-6;

/// What a change does to the notes of the song.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Side {
    Removed,
    Added,
}

impl Side {
    /// The weight of a note of this side in the weights of the bars.
    fn weight(self) -> f64 {
        match self {
            Self::Removed => -1.0,
            Self::Added => 1.0,
        }
    }
}

/// Notes of one clip where it sounds that an update took away or added:
/// all of them, or the ones at `picked`.
struct Change {
    side: Side,
    start: f64,
    notes: Arc<[Sounds]>,
    picked: Option<Vec<usize>>,
}

/// The notes that an update took away from the song and added to it.
#[derive(Default)]
pub(super) struct Changes(Vec<Change>);

impl Changes {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// True when the changes take away and add at least as many notes as
    /// `parts` sound: one reading of the whole song then costs less than
    /// the same number of changes one by one.
    pub(super) fn outweighs(&self, parts: &[Kept]) -> bool {
        let sounding: usize = parts.iter().flat_map(|k| &k.placed).map(|p| p.notes.len()).sum();
        let changed: usize = self.0.iter().map(|c| c.picked.as_ref().map_or(c.notes.len(), Vec::len)).sum();
        changed >= sounding
    }

    /// The changes from the clips `old` of a part to the clips `new`. A
    /// clip at the same place gives the notes that differ, and a clip that
    /// moved gives all its old notes and all its new ones.
    pub(super) fn replace(&mut self, old: &[Placed], new: &[Placed]) {
        let mut before_of: FxHashMap<Id, &Placed> = old.iter().map(|p| (p.clip, p)).collect();
        for now in new {
            match before_of.remove(&now.clip) {
                Some(before) if before.start.to_bits() == now.start.to_bits() => self.differ(before, now),
                Some(before) => {
                    self.whole(Side::Removed, before);
                    self.whole(Side::Added, now);
                }
                None => self.whole(Side::Added, now),
            }
        }
        for before in old.iter().filter(|before| before_of.contains_key(&before.clip)) {
            self.whole(Side::Removed, before);
        }
    }

    fn whole(&mut self, side: Side, placed: &Placed) {
        self.0.push(Change { side, start: placed.start, notes: placed.notes.clone(), picked: None });
    }

    /// The notes that differ between two readings of one clip at one place.
    fn differ(&mut self, before: &Placed, now: &Placed) {
        if Arc::ptr_eq(&before.notes, &now.notes) {
            return;
        }
        let Some((gone, came)) = note_changes(&before.notes, &now.notes) else {
            self.whole(Side::Removed, before);
            self.whole(Side::Added, now);
            return;
        };
        for (side, placed, picked) in [(Side::Removed, before, gone), (Side::Added, now, came)] {
            if !picked.is_empty() {
                self.0.push(Change { side, start: placed.start, notes: placed.notes.clone(), picked: Some(picked) });
            }
        }
    }

    /// Each note that changed, in beats of the song, with its side.
    fn tones(&self) -> impl Iterator<Item = (Tone, Side)> + '_ {
        self.0.iter().flat_map(|change| {
            let count = change.picked.as_ref().map_or(change.notes.len(), Vec::len);
            (0..count).map(move |k| {
                let n = &change.notes[change.picked.as_ref().map_or(k, |picked| picked[k])];
                (Tone { start: change.start + n.tone.start, ..n.tone }, change.side)
            })
        })
    }
}

/// The order of the notes of a clip: by start, then pitch, then length.
pub(super) fn by_tone(a: &Tone, b: &Tone) -> Ordering {
    a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)).then(a.length.total_cmp(&b.length))
}

/// The places in `old` of the notes that `new` does not have, and the
/// places in `new` of the notes that `old` does not have. Both are in the
/// order of [`by_tone`]. `None` past [`MOST_NOTE_CHANGES`].
fn note_changes(old: &[Sounds], new: &[Sounds]) -> Option<(Vec<usize>, Vec<usize>)> {
    let (mut gone, mut came) = (Vec::new(), Vec::new());
    let (mut i, mut j) = (0, 0);
    loop {
        let order = match (old.get(i), new.get(j)) {
            (None, None) => return Some((gone, came)),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (Some(a), Some(b)) => by_tone(&a.tone, &b.tone),
        };
        match order {
            Ordering::Equal => (i, j) = (i + 1, j + 1),
            Ordering::Less => {
                gone.push(i);
                i += 1;
            }
            Ordering::Greater => {
                came.push(j);
                j += 1;
            }
        }
        if gone.len() + came.len() > MOST_NOTE_CHANGES {
            return None;
        }
    }
}

/// The reading of the song in windows of `step` beats and in bars.
pub(super) struct SongReading {
    step: f64,
    /// The beats of the first bar: silence of a bar ends a chord.
    bar: f64,
    /// The evidence of each window of the song, in order.
    windows: Vec<Evidence>,
    /// The starts of the bars, then the end of the last bar.
    bars: Vec<f64>,
    /// The weights of each bar.
    hist: Vec<Weights>,
}

impl SongReading {
    /// The reading of the whole song of `parts`.
    pub(super) fn whole(parts: &[Kept], step: f64, map: &TempoMap, counts: &mut Counts) -> Self {
        let last = song_last(parts);
        let notes = gather(parts, f64::NEG_INFINITY, f64::INFINITY);
        let mut reader = WindowReader::new(&notes, step);
        let windows: Vec<Evidence> = read::song_spans(step, last).map(|span| reader.read(&span)).collect();
        counts.windows += windows.len();
        counts.notes += notes.len();
        let bars = bar_starts(map, last);
        let hist = reader.bar_weights(&bars);
        Self { step, bar: map.bar_length(0.0), windows, bars, hist }
    }

    /// Bring the reading up to date with `parts` after `changes`.
    pub(super) fn update(&mut self, parts: &[Kept], changes: &Changes, map: &TempoMap, counts: &mut Counts) {
        let last = song_last(parts);
        let mut dirty = self.fit_windows(last);
        let mut weighed = Vec::new();
        for (tone, side) in changes.tones() {
            self.weigh_windows(&mut dirty, &mut weighed, &tone, side);
        }
        weighed.sort_unstable();
        weighed.dedup();
        weighed.retain(|&i| !dirty[i]);
        for &i in &weighed {
            self.windows[i].settle(self.step);
        }
        counts.weighed += weighed.len();
        self.read_again(parts, &dirty, counts);
        self.weigh_bars(changes, bar_starts(map, last));
    }

    /// Take the notes that `changes` took away out of the weights of the
    /// bars, and add the notes that it added. `bars` are the bars of the
    /// song now: the same bars as before, more or fewer of them.
    fn weigh_bars(&mut self, changes: &Changes, bars: Vec<f64>) {
        let longer = if bars.len() > self.bars.len() { &bars } else { &self.bars };
        self.hist.resize(longer.len() - 1, [0.0; 12]);
        for (tone, side) in changes.tones() {
            read::add(&mut self.hist, longer, tone.pitch, tone.start, tone.start + tone.length, side.weight());
        }
        self.hist.truncate(bars.len() - 1);
        self.bars = bars;
    }

    /// How many windows the reading has room for.
    #[cfg(test)]
    pub(super) fn room(&self) -> usize {
        self.windows.capacity()
    }

    /// The evidence of each window, the starts of the bars and the weights
    /// of each bar.
    #[cfg(test)]
    pub(super) fn evidence(&self) -> (&[Evidence], &[f64], &[Weights]) {
        (&self.windows, &self.bars, &self.hist)
    }

    /// The chords and the keys of the song.
    pub(super) fn reading(&self) -> Reading {
        let chords = read::path_of(&self.windows, self.bar);
        let times: Vec<ChordTime> = chords.iter().map(ChordTime::from).collect();
        let keys = read::key_path(&self.hist, &self.bars, &times);
        Reading { chords, keys }
    }

    /// Fit the windows to a song that ends at `last`: a window that is new,
    /// or that `last` cuts in another place, is to be read. The marks of
    /// the windows to read, one for each window.
    fn fit_windows(&mut self, last: f64) -> Vec<bool> {
        let mut dirty = Vec::with_capacity(self.windows.len());
        for (i, span) in read::song_spans(self.step, last).enumerate() {
            match self.windows.get_mut(i) {
                Some(kept) if kept.span(self.step).length.to_bits() == span.length.to_bits() => dirty.push(false),
                Some(cut) => {
                    *cut = Evidence::unread(&span);
                    dirty.push(true);
                }
                None => {
                    self.windows.push(Evidence::unread(&span));
                    dirty.push(true);
                }
            }
        }
        self.windows.truncate(dirty.len());
        if self.windows.len() < self.windows.capacity() / 4 {
            self.windows.shrink_to_fit();
        }
        dirty
    }

    /// Take `tone` out of the weights of each window that reads it, or add
    /// it, by its `side`, and push the index of the window to `weighed`.
    /// Mark in `dirty` each window where it changes the lowest pitch or the
    /// beat: that window is read again.
    fn weigh_windows(&mut self, dirty: &mut [bool], weighed: &mut Vec<usize>, tone: &Tone, side: Side) {
        let (s, e) = (tone.start, tone.start + tone.length);
        let before = self.step.max(1.0) + MARGIN;
        let first = self.windows.partition_point(|w| w.span(self.step).at <= s - before);
        let end = self.windows.partition_point(|w| w.span(self.step).at < e + 1.0);
        for (i, w) in self.windows.iter_mut().enumerate().take(end).skip(first) {
            let (from, to) = read::reach(&w.span(self.step), self.step);
            if dirty[i] || s >= to || e <= from {
                continue;
            }
            match w.change(tone, side.weight(), self.step) {
                Delta::Untouched => {}
                Delta::Weighed => weighed.push(i),
                Delta::ReadAgain => dirty[i] = true,
            }
        }
    }

    /// Read again each window marked in `dirty`, a run of them at a time.
    fn read_again(&mut self, parts: &[Kept], dirty: &[bool], counts: &mut Counts) {
        let mut i = 0;
        while i < dirty.len() {
            if !dirty[i] {
                i += 1;
                continue;
            }
            let end = dirty[i..].iter().position(|&d| !d).map_or(dirty.len(), |n| i + n);
            let spans: Vec<Span> = self.windows[i..end].iter().map(|w| w.span(self.step)).collect();
            let from = read::reach(&spans[0], self.step).0;
            let to = spans.iter().map(|span| read::reach(span, self.step).1).fold(f64::NEG_INFINITY, f64::max);
            let notes = gather(parts, from, to);
            let mut reader = WindowReader::new(&notes, self.step);
            for (slot, span) in self.windows[i..end].iter_mut().zip(&spans) {
                *slot = reader.read(span);
            }
            counts.windows += end - i;
            counts.notes += notes.len();
            i = end;
        }
    }
}

/// Where the last note of `parts` ends: 0 with no notes.
fn song_last(parts: &[Kept]) -> f64 {
    parts.iter().flat_map(|k| &k.placed).fold(0.0, |last, p| f64::max(last, p.start + p.reach.end))
}

/// Each note of `parts` that sounds somewhere from `from` to `to`, in
/// beats of the song, in the order of their start: the reading of a window
/// is the same for any order of the notes that start together.
fn gather(parts: &[Kept], from: f64, to: f64) -> Vec<Tone> {
    let clips: Vec<&[Placed]> = parts
        .iter()
        .map(|kept| {
            let first = kept.placed.partition_point(|p| p.start + kept.reach + MARGIN <= from);
            let end = kept.placed.partition_point(|p| p.start < to);
            kept.placed.get(first..end).unwrap_or_default()
        })
        .collect();
    let mut notes = Vec::with_capacity(clips.iter().copied().flatten().map(|placed| placed.notes.len()).sum());
    for placed in clips.into_iter().flatten() {
        gather_clip(placed, from, to, &mut notes);
    }
    read::sort_by_time(&mut notes, |n| n.start);
    notes
}

/// Each note of `placed` that sounds somewhere from `from` to `to`, into
/// `notes`, in beats of the song.
fn gather_clip(placed: &Placed, from: f64, to: f64, notes: &mut Vec<Tone>) {
    if placed.start + placed.reach.end + MARGIN <= from {
        return;
    }
    let earliest = from - placed.start - placed.reach.longest - MARGIN;
    let first = placed.notes.partition_point(|n| n.tone.start < earliest);
    for n in &placed.notes[first..] {
        let start = placed.start + n.tone.start;
        if start >= to {
            break;
        }
        if start + n.tone.length > from {
            notes.push(Tone { start, ..n.tone });
        }
    }
}

/// The starts of the bars from the first to past `last`, by the tempo map.
fn bar_starts(map: &TempoMap, last: f64) -> Vec<f64> {
    let mut bars = Vec::new();
    for n in 0..100_000 {
        let start = map.bar_start(n);
        bars.push(start);
        if start > last {
            break;
        }
    }
    bars
}
