//! Where one part plays in the song: the beats of the part at a beat of
//! the song, through the blocks that place its subproject ([`Place`]). A
//! take and a pass of automation keep the place of their part from their
//! start, so that an edit of a block does not move what is recorded.

use std::cmp::Reverse;
use std::sync::Arc;

use paw_types::TempoMap;

use super::{MAX_DEPTH, NestId, Timing};
use crate::model::{Clip, ClipContent, Id, NestPlay, Project};

/// The time of a part in the song, by the blocks of `path`.
#[derive(Clone, Debug)]
pub struct Place {
    /// The blocks from the song down to the subproject of the part: empty
    /// for a part of the song, and for a part that no block plays.
    pub path: Vec<Id>,
    /// The beats of the song from which and to which the blocks play it.
    pub from: f64,
    pub to: f64,
    timing: Timing,
    song: Arc<TempoMap>,
}

/// How the beats of a subproject lie in one of its blocks, by their tempos.
#[derive(Clone, Debug, PartialEq)]
pub struct Pace {
    outer: Timing,
    inner: Timing,
    start: f64,
    offset: f64,
}

impl Pace {
    /// The pace of the block `clip` at the beat `at` of the song, entered
    /// through `through` ([`Place::of`]). None for a clip that is no block.
    pub fn of(project: &Project, clip: &Clip, at: f64, through: &[Id]) -> Option<Self> {
        let ClipContent::Nest { nest, offset, .. } = clip.content else { return None };
        let (row, _) = project.find_clip(clip.id)?;
        let outer = Place::of(project, row, at, through).timing;
        let inner = project.nest(nest)?.timing(project.tempo_map(), Some(&outer), clip.start, offset);
        Some(Self { outer, inner, start: clip.start, offset })
    }

    /// The beats after the start of the block at which the beat `beat` of
    /// its subproject plays.
    pub fn after_start(&self, beat: f64) -> f64 {
        match (&self.outer, &self.inner) {
            (Timing::Shift(_), Timing::Shift(_)) => beat - self.offset,
            (outer, inner) => outer.nest_beat(inner.song_beat(beat)) - self.start,
        }
    }

    /// The beat of the subproject that plays `after` beats after the start
    /// of the block: the inverse of [`Pace::after_start`].
    pub fn beat(&self, after: f64) -> f64 {
        match (&self.outer, &self.inner) {
            (Timing::Shift(_), Timing::Shift(_)) => self.offset + after,
            (outer, inner) => inner.nest_beat(outer.song_beat(self.start + after)),
        }
    }
}

/// A piece of a take in the beats of its part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub start: f64,
    /// The beat of the part that played at `start`: another one only for a
    /// piece that ended before beat 0, which then starts there.
    pub origin: f64,
    pub length: f64,
    /// The seconds of the take from before beat 0 of the part, which are
    /// not in the span.
    pub cut: f64,
}

impl Place {
    /// The place of a part of the song.
    pub fn song(song: Arc<TempoMap>) -> Self {
        Self { path: Vec::new(), from: f64::NEG_INFINITY, to: f64::INFINITY, timing: Timing::Shift(0.0), song }
    }

    /// The place of the part `row` at the beat `at` of the song. When more
    /// blocks play it, the ones that agree most with `through` (the blocks
    /// that a window was entered through) win, and of these the block that
    /// plays at `at`, or else the nearest.
    pub fn of(project: &Project, row: Id, at: f64, through: &[Id]) -> Self {
        let song = || Self::song(project.tempo_map().clone());
        let Some(nest) = project.part(row).and_then(|part| part.nest) else {
            return song();
        };
        let entered = through.iter().position(|&id| project.clip(id).is_some_and(|clip| plays(clip, nest, None)));
        if let Some(place) = entered.and_then(|last| Self::along(project, &through[..=last])) {
            return place;
        }
        let shared = |place: &Self| place.path.iter().zip(through).take_while(|(a, b)| a == b).count();
        let away = |place: &Self| (place.from - at).max(at - place.to).max(0.0);
        paths_to(project, nest, row, MAX_DEPTH)
            .iter()
            .filter_map(|path| Self::along(project, path))
            .min_by(|a, b| Reverse(shared(a)).cmp(&Reverse(shared(b))).then(away(a).total_cmp(&away(b))))
            .unwrap_or_else(song)
    }

    /// The place at the end of `path`, or None when a block of it is gone.
    fn along(project: &Project, path: &[Id]) -> Option<Self> {
        let mut place = Self::song(project.tempo_map().clone());
        for (depth, &id) in path.iter().enumerate() {
            let clip = project.clip(id)?;
            let ClipContent::Nest { nest, offset, .. } = clip.content else { return None };
            let (from, to) = (place.timing.song_beat(clip.start), place.timing.song_beat(clip.start + clip.length));
            place.from = place.from.max(from);
            place.to = place.to.min(to);
            let outer = (depth > 0).then_some(&place.timing);
            place.timing = project.nest(nest)?.timing(project.tempo_map(), outer, clip.start, offset);
        }
        place.path = path.to_vec();
        Some(place)
    }

    /// The beat of the part at the beat `beat` of the song.
    pub fn beat(&self, beat: f64) -> f64 {
        self.timing.nest_beat(beat)
    }

    /// The tempo that the part plays at, at the beat `beat` of the song.
    pub fn tempo(&self, beat: f64) -> f64 {
        match &self.timing {
            Timing::Shift(_) => self.song.tempo(beat),
            Timing::Warp(warp) => warp.nest.tempo(self.beat(beat) + warp.shift),
        }
    }

    /// The beats that `seconds` of sound last from the beat `start` of the
    /// part.
    pub fn beats_of(&self, start: f64, seconds: f64) -> f64 {
        let from = self.song.seconds(self.timing.song_beat(start));
        self.beat(self.song.beat(from + seconds)) - start
    }

    /// The first beat of the part from the beat `from` of the song on, and
    /// the seconds between the two: the part has no beat before 0.
    pub fn start(&self, from: f64) -> (f64, f64) {
        let start = self.beat(from);
        if start < 0.0 {
            return (0.0, self.song.seconds_between(from, self.timing.zero()));
        }
        (start, 0.0)
    }

    /// The beats of the part from the beat `from` to the beat `to` of the
    /// song, cut at beat 0. A piece that ended before beat 0 is moved there
    /// whole, so that nothing of it is lost.
    pub fn span(&self, from: f64, to: f64) -> Span {
        let (start, cut) = self.start(from);
        let (origin, end) = (self.beat(from), self.beat(to));
        if end > start {
            return Span { start, origin: start, length: end - start, cut };
        }
        Span { start, origin, length: end - origin, cut: 0.0 }
    }
}

/// Whether `clip` is a block of `nest`, and with `row` whether it plays
/// that part of it.
fn plays(clip: &Clip, nest: NestId, row: Option<Id>) -> bool {
    let ClipContent::Nest { nest: held, play, .. } = clip.content else { return false };
    held == nest && row.is_none_or(|row| play == NestPlay::Master || play == NestPlay::Part(row))
}

/// The blocks from the song down to each block that plays the part `row`
/// of `nest`, in the order of the parts, at most `depth` deep.
fn paths_to(project: &Project, nest: NestId, row: Id, depth: usize) -> Vec<Vec<Id>> {
    if depth == 0 {
        return Vec::new();
    }
    let mut out = Vec::new();
    for part in project.all_parts() {
        let blocks: Vec<Id> = part.clips.iter().filter(|clip| !clip.muted && plays(clip, nest, Some(row))).map(|clip| clip.id).collect();
        if blocks.is_empty() {
            continue;
        }
        let outer = part.nest.map_or_else(|| vec![Vec::new()], |outer| paths_to(project, outer, part.id(), depth - 1));
        for path in outer {
            out.extend(blocks.iter().map(|&block| path.iter().copied().chain([block]).collect()));
        }
    }
    out
}

#[cfg(test)]
mod tests;
