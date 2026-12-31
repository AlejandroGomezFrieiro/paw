//! A ripple: a stretch of time that goes from a timeline or comes into it,
//! and moves what follows it. The rules for each kind of thing with a
//! place in time are here: points that hold a value up to the next point
//! (curve and state lanes, tempo and signature changes, key changes),
//! marks, and regions. The session moves the clips (`session/cut.rs`).

use paw_types::{SigPoint, TempoMap, TempoPoint, tempo::EPS};

use super::rearrange::{end_at_cut, held_value};
use super::{Lane, Markings, Nest, NestMeter, NestTempo, Project, TempoChange};

/// A stretch of time that goes or comes. Each thing at or after `from`
/// moves by `by` beats. When `by` is below 0, the time from `from + by` to
/// `from` goes, and so do the things in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ripple {
    pub from: f64,
    pub by: f64,
}

impl Ripple {
    /// The first beat of the time that goes: `from` when time comes.
    fn cut_start(self) -> f64 {
        self.from + self.by.min(0.0)
    }

    fn is_after(self, beat: f64) -> bool {
        beat >= self.from - EPS
    }

    fn is_cut(self, beat: f64) -> bool {
        beat >= self.cut_start() - EPS && !self.is_after(beat)
    }

    /// Where a beat goes: a beat in the time that goes goes to its start.
    pub(crate) fn beat(self, beat: f64) -> f64 {
        if self.is_after(beat) {
            (beat + self.by).max(0.0)
        } else if self.is_cut(beat) {
            self.cut_start()
        } else {
            beat
        }
    }

    /// Where each of the points at `beats` (in order) goes, or `None` for a
    /// point that goes. The points in the time that goes go, but the last
    /// of them moves to the start of that time when no point is at its
    /// end: what the points hold after the cut stays the same.
    pub(crate) fn held(self, beats: &[f64]) -> Vec<Option<f64>> {
        let at_end = beats.iter().any(|&beat| (beat - self.from).abs() < EPS);
        let last_cut = beats.iter().rposition(|&beat| self.is_cut(beat)).filter(|_| !at_end);
        beats
            .iter()
            .enumerate()
            .map(|(i, &beat)| {
                if Some(i) == last_cut {
                    Some(self.cut_start())
                } else if self.is_cut(beat) {
                    None
                } else {
                    Some(self.beat(beat))
                }
            })
            .collect()
    }

    /// Move the points of a held list that `beat_of` reads, in place.
    fn move_held<T>(self, items: &mut Vec<T>, beat_of: impl Fn(&mut T) -> &mut f64) {
        let beats: Vec<f64> = items.iter_mut().map(|item| *beat_of(item)).collect();
        let mut places = self.held(&beats).into_iter();
        items.retain_mut(|item| match places.next().flatten() {
            Some(beat) => {
                *beat_of(item) = beat;
                true
            }
            None => false,
        });
    }

    /// Move the tempo changes, in place. A ramp that the edge of the cut
    /// goes through ends there, and goes on after the cut with the tempo
    /// that it had there. In time that comes inside a ramp, the tempo holds.
    fn move_tempo(self, points: &mut Vec<TempoChange>) {
        let after = held_value(points, None, self.from);
        let then = after.filter(|_| self.by < 0.0);
        let end = end_at_cut(points, self.cut_start(), then.as_ref());
        let is_new = !points.iter().any(|p| (p.beat - self.from).abs() < EPS);
        let start = after.filter(|tempo| is_new && tempo.ramp).map(|tempo| TempoChange { beat: self.from, bpm: tempo.bpm, ramp: true });
        points.extend(end.into_iter().chain(start));
        points.sort_by(|a, b| a.beat.total_cmp(&b.beat));
        self.move_held(points, |point| &mut point.beat);
    }

    /// Whether the ripple changes anything at all.
    pub fn is_empty(self) -> bool {
        self.by.abs() < EPS
    }
}

impl Lane {
    /// Move the points of the lane, and the shape of each stretch with the
    /// point that it leaves from.
    pub fn ripple(&mut self, ripple: Ripple) {
        let beats: Vec<f64> = self.points.iter().map(|&(beat, _)| beat).collect();
        let places = ripple.held(&beats);
        let mut points = Vec::with_capacity(self.points.len());
        let mut moved = Vec::with_capacity(beats.len());
        for (&(beat, value), place) in self.points.iter().zip(&places) {
            if let Some(to) = *place {
                points.push((to, value));
                moved.push((beat, to));
            }
        }
        self.shapes.retain_mut(|shape| match moved.iter().find(|(old, _)| (old - shape.beat).abs() < EPS) {
            Some(&(_, to)) => {
                shape.beat = to;
                true
            }
            None => false,
        });
        self.points = points;
    }
}

impl Markings {
    /// Move the marks, the regions and the key changes. A mark in the time
    /// that goes goes with it. A region keeps the part of it that stays,
    /// and grows when time comes inside it. So does the span of two marks
    /// that name each other: an end in the time that goes goes to the cut. A mark that holds a time gets
    /// the time of its new beat in `map`.
    pub fn ripple(&mut self, ripple: Ripple, map: Option<&TempoMap>) {
        let mut stays: Vec<bool> = self.marks.iter().map(|mark| !ripple.is_cut(mark.beat)).collect();
        for (first, last) in self.pairs() {
            let span = ripple.beat(self.marks[last].beat) - ripple.beat(self.marks[first].beat);
            (stays[first], stays[last]) = (span > EPS, span > EPS);
        }
        let mut stays = stays.into_iter();
        self.marks.retain(|_| stays.next().unwrap_or(true));
        for mark in &mut self.marks {
            mark.beat = ripple.beat(mark.beat);
            if let (Some(map), Some(seconds)) = (map, mark.seconds.as_mut()) {
                *seconds = map.seconds(mark.beat);
            }
        }
        self.regions.retain_mut(|region| {
            let start = ripple.beat(region.beat);
            let end = ripple.beat(region.beat + region.length);
            (region.beat, region.length) = (start, end - start);
            region.length > EPS
        });
        ripple.move_held(&mut self.key_changes, |change| &mut change.beat);
    }
}

impl Project {
    /// Move the tempo and signature changes of the song. The clips keep
    /// their beats: the time of each one after the cut moves with the
    /// tempo under it.
    pub fn ripple_tempo(&mut self, ripple: Ripple) {
        let mut tempos: Vec<TempoChange> = self.tempo_points().iter().map(|p| TempoChange { beat: p.beat, bpm: p.bpm, ramp: p.ramp }).collect();
        let mut sigs: Vec<SigPoint> = self.sig_points();
        ripple.move_tempo(&mut tempos);
        ripple.move_held(&mut sigs, |point| &mut point.beat);
        if tempos.is_empty() || sigs.is_empty() {
            return;
        }
        let tempos: Vec<TempoPoint> = tempos.iter().map(|c| TempoPoint { beat: c.beat, bpm: c.bpm, ramp: c.ramp }).collect();
        self.set_tempo_map(TempoMap::new(&tempos, &sigs));
    }
}

impl Nest {
    /// Move the marks of the nest, and its tempo and meter when it has its
    /// own. Its first tempo point and first meter change stay at beat 0.
    pub fn ripple(&mut self, ripple: Ripple) {
        self.markings.ripple(ripple, None);
        if let NestTempo::Own { points } = &mut self.tempo {
            ripple.move_tempo(points);
        }
        if let NestMeter::Own { changes } = &mut self.meter {
            ripple.move_held(changes, |change| &mut change.beat);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Mark, Region};

    const DELETE: Ripple = Ripple { from: 8.0, by: -4.0 };
    const INSERT: Ripple = Ripple { from: 4.0, by: 4.0 };

    fn check_held(ripple: Ripple, beats: &[f64], want: &[Option<f64>]) {
        assert_eq!(ripple.held(beats), want, "{ripple:?} on {beats:?}");
    }

    #[test]
    fn held_points_move_after_the_cut_and_the_last_in_the_cut_goes_to_its_start() {
        check_held(DELETE, &[0.0, 2.0, 9.0], &[Some(0.0), Some(2.0), Some(5.0)]);
        check_held(DELETE, &[0.0, 5.0, 6.0, 12.0], &[Some(0.0), None, Some(4.0), Some(8.0)]);
        check_held(DELETE, &[4.0, 6.0, 8.0], &[None, None, Some(4.0)]);
        check_held(DELETE, &[2.0, 4.0], &[Some(2.0), Some(4.0)]);
        check_held(INSERT, &[0.0, 4.0, 6.0], &[Some(0.0), Some(8.0), Some(10.0)]);
    }

    fn check_region(ripple: Ripple, (beat, length): (f64, f64), want: Option<(f64, f64)>) {
        let region = Region { id: 1, beat, length, name: None, color: None, key: None };
        let mut markings = Markings { regions: vec![region], ..Default::default() };
        markings.ripple(ripple, None);
        let got = markings.regions.first().map(|r| (r.beat, r.length));
        assert_eq!(got, want, "{ripple:?} on a region at {beat} of {length}");

        let end = |id, beat, pair| Mark { pair: Some(pair), ..Mark::new(id, beat) };
        let mut markings = Markings { marks: vec![end(1, beat, 2), end(2, beat + length, 1)], ..Default::default() };
        markings.ripple(ripple, None);
        let got = markings.pairs().first().map(|&(a, b)| (markings.marks[a].beat, markings.marks[b].beat - markings.marks[a].beat));
        assert_eq!((got, markings.marks.is_empty()), (want, want.is_none()), "{ripple:?} on two marks at {beat} over {length}");
    }

    #[test]
    fn a_region_and_a_span_of_two_marks_keep_what_stays_and_go_when_nothing_stays() {
        check_region(DELETE, (0.0, 2.0), Some((0.0, 2.0)));
        check_region(DELETE, (2.0, 4.0), Some((2.0, 2.0)));
        check_region(DELETE, (5.0, 2.0), None);
        check_region(DELETE, (4.0, 4.0), None);
        check_region(DELETE, (6.0, 6.0), Some((4.0, 4.0)));
        check_region(INSERT, (2.0, 4.0), Some((2.0, 8.0)));
    }

    #[test]
    fn a_mark_in_the_cut_goes_and_one_after_it_moves() {
        let mut markings = Markings { marks: vec![Mark::new(1, 1.0), Mark::new(2, 5.0), Mark::new(3, 10.0)], ..Default::default() };
        markings.ripple(DELETE, None);
        let got: Vec<(u64, f64)> = markings.marks.iter().map(|m| (m.id, m.beat)).collect();
        assert_eq!(got, [(1, 1.0), (3, 6.0)]);
    }
}
