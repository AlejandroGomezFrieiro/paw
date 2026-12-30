//! Where one part plays in the song: the beats of the part at a beat of
//! the song, through the blocks that place its subproject ([`Place`]). A
//! take and a pass of automation keep the place of their part from their
//! start, so that an edit of a block does not move what is recorded.

use std::cell::OnceCell;
use std::collections::HashMap;
use std::sync::Arc;

use paw_types::tempo::EPS;
use paw_types::{TempoMap, TempoPoint};
use serde::{Deserialize, Serialize};

use super::{MAX_DEPTH, NestId, Timing};
use crate::model::{Clip, ClipContent, Id, NestPlay, Project};

/// The beats from an edge of a place to where [`Place::tempos`] reads its
/// tempo: more than what a tempo edit and the edit back round.
const EDGE: f64 = 1e-4;

/// The time of a part in the song, by the blocks of `path`. A safety copy
/// keeps the place of a take, so that the take comes back where a stop puts
/// it: only a place with blocks, whose beats are all finite.
#[derive(Clone, Debug, Serialize, Deserialize)]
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
        let (row, _) = project.find_clip(clip.id)?;
        Self::on(project, row, clip, at, through)
    }

    /// [`Pace::of`] for a block of the part `row`, which the project need
    /// not have yet. In a subproject that no block plays, the block has the
    /// tempo of that subproject from its beat 0.
    pub fn on(project: &Project, row: Id, clip: &Clip, at: f64, through: &[Id]) -> Option<Self> {
        Self::in_place(project, row, clip, &Place::of(project, row, at, through))
    }

    /// The pace of the block `clip` of the part `row` in each place of that
    /// part, or the one of [`Pace::on`] when no block plays the part.
    pub(crate) fn all(project: &Project, row: Id, clip: &Clip) -> Vec<Self> {
        let places = Place::all(project, row);
        if places.is_empty() {
            return Self::on(project, row, clip, 0.0, &[]).into_iter().collect();
        }
        places.iter().filter_map(|place| Self::in_place(project, row, clip, place)).collect()
    }

    fn in_place(project: &Project, row: Id, clip: &Clip, place: &Place) -> Option<Self> {
        let ClipContent::Nest { nest, offset, .. } = clip.content else { return None };
        let host = project.part(row).and_then(|part| part.nest).and_then(|nest| project.nest(nest));
        let outer = match host {
            Some(host) if place.path.is_empty() => host.timing(project.tempo_map(), None, 0.0, 0.0),
            _ => place.timing.clone(),
        };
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
    /// The seconds of the take from after the end of the blocks, which are
    /// in the span and make no sound in them.
    pub past: f64,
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
        let away = |place: &Self| (place.from - at).max(at - place.to).max(0.0);
        Blocks::of(project)
            .paths_to(nest, row, sounds)
            .iter()
            .filter_map(|path| Self::along(project, path))
            .min_by(|a, b| b.shared(through).cmp(&a.shared(through)).then(away(a).total_cmp(&away(b))))
            .unwrap_or_else(song)
    }

    /// Every place where the part `row` sounds, one for each path of blocks
    /// that plays it: none when no block does, and one with no blocks for a
    /// part of the song.
    pub fn sounding(project: &Project, row: Id) -> Vec<Self> {
        Self::by(&Blocks::of(project), row, sounds)
    }

    /// [`Place::sounding`] with the places of muted blocks: what the user can
    /// hear again must fit too.
    pub(crate) fn all(project: &Project, row: Id) -> Vec<Self> {
        Self::by(&Blocks::of(project), row, |_| true)
    }

    /// [`Place::sounding`] for one of many parts of a project.
    pub(crate) fn sounding_by(blocks: &Blocks<'_>, row: Id) -> Vec<Self> {
        Self::by(blocks, row, sounds)
    }

    fn by(blocks: &Blocks<'_>, row: Id, counts: fn(&Clip) -> bool) -> Vec<Self> {
        let project = blocks.project;
        match project.part(row).and_then(|part| part.nest) {
            None => vec![Self::song(project.tempo_map().clone())],
            Some(nest) => blocks.paths_to(nest, row, counts).iter().filter_map(|path| Self::along(project, path)).collect(),
        }
    }

    /// The place that plays the most of the part `row` from its beat `from`
    /// to its beat `to`. Of places that play as much, the one that agrees
    /// most with `through` wins, and of these the first in the song. None
    /// when no block plays the part.
    pub fn fullest(project: &Project, row: Id, from: f64, to: f64, through: &[Id]) -> Option<Self> {
        let played = |place: &Self| (place.beat(place.to).min(to) - place.beat(place.from).max(from)).max(0.0);
        let places = Self::sounding(project, row);
        let most = places.iter().map(played).fold(0.0, f64::max);
        places
            .into_iter()
            .filter(|place| played(place) >= most - EPS)
            .min_by(|a, b| b.shared(through).cmp(&a.shared(through)).then(a.from.total_cmp(&b.from)))
    }

    /// The place of the part `row` in the block that plays it at the beat
    /// `at` of the song, or in the next block that will. Of the blocks that
    /// play it there, the one that agrees most with `through` wins. None
    /// when no block plays it from there on.
    pub fn next(project: &Project, row: Id, at: f64, through: &[Id]) -> Option<Self> {
        let Some(nest) = project.part(row)?.nest else {
            return Some(Self::song(project.tempo_map().clone()));
        };
        Blocks::of(project)
            .paths_to(nest, row, sounds)
            .iter()
            .filter_map(|path| Self::along(project, path))
            .filter(|place| place.to > at.max(place.from))
            .min_by(|a, b| a.from.max(at).total_cmp(&b.from.max(at)).then(b.shared(through).cmp(&a.shared(through))))
    }

    /// How many blocks of its path, from the song inwards, are those of
    /// `through`.
    fn shared(&self, through: &[Id]) -> usize {
        self.path.iter().zip(through).take_while(|(a, b)| a == b).count()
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

    /// The beat of the song at which the beat `beat` of the part plays.
    pub fn song_beat(&self, beat: f64) -> f64 {
        self.timing.song_beat(beat)
    }

    /// The beat of the part `seconds` after its beat `from`.
    pub(crate) fn beat_after(&self, from: f64, seconds: f64) -> f64 {
        self.beat(self.song.beat(self.song.seconds(self.song_beat(from)) + seconds))
    }

    /// The tempo that the part plays at, at the beat `beat` of the song.
    pub fn tempo(&self, beat: f64) -> f64 {
        match &self.timing {
            Timing::Shift(_) => self.song.tempo(beat),
            Timing::Warp(warp) => warp.nest.tempo(self.beat(beat) + warp.shift),
        }
    }

    /// The tempo points that the part plays between its edges, in beats
    /// from its start there, with the tempo near each edge. A point at an
    /// edge is no point inside.
    pub(crate) fn tempos(&self) -> Vec<TempoPoint> {
        let (map, shift) = match &self.timing {
            Timing::Shift(_) => (&self.song, None),
            Timing::Warp(warp) => (&warp.nest, Some(warp.shift)),
        };
        let at = |beat: f64| shift.map_or(beat, |shift| self.beat(beat) + shift);
        let (start, first, last) = (at(self.from), at(self.from) + EDGE, at(self.to) - EDGE);
        let near = |beat: f64| TempoPoint { beat, bpm: map.tempo(beat), ramp: false };
        let inside = map.tempos().filter(|point| point.beat > first && point.beat < last);
        let points = [near(first)].into_iter().chain(inside).chain([near(last)]);
        points.map(|point| TempoPoint { beat: point.beat - start, ..point }).collect()
    }

    /// The beats of the part from the beat `from` to the beat `to` of the
    /// song, cut at beat 0. A piece that ended before beat 0 is moved there
    /// whole, so that nothing of it is lost.
    pub fn span(&self, from: f64, to: f64) -> Span {
        let (origin, end) = (self.beat(from), self.beat(to));
        let past = if to > self.to { self.song.seconds_between(from.max(self.to), to) } else { 0.0 };
        if origin >= 0.0 || end <= 0.0 {
            return Span { start: origin.max(0.0), origin, length: end - origin, cut: 0.0, past };
        }
        Span { start: 0.0, origin: 0.0, length: end, cut: self.song.seconds_between(from, self.timing.zero()), past }
    }
}

/// Whether `clip` is a block of `nest`, and with `row` whether it plays
/// that part of it.
fn plays(clip: &Clip, nest: NestId, row: Option<Id>) -> bool {
    let ClipContent::Nest { nest: held, play, .. } = clip.content else { return false };
    held == nest && row.is_none_or(|row| play == NestPlay::Master || play == NestPlay::Part(row))
}

/// Whether the block `clip` plays now.
fn sounds(clip: &Clip) -> bool {
    !clip.muted
}

/// The blocks of each subproject of a project, with their rows, in the
/// order of the parts: made one time for the places of many parts.
pub struct Blocks<'a> {
    pub(crate) project: &'a Project,
    rows: OnceCell<HashMap<NestId, Vec<(Id, &'a Clip)>>>,
}

impl<'a> Blocks<'a> {
    pub fn of(project: &'a Project) -> Self {
        Self { project, rows: OnceCell::new() }
    }

    fn rows(&self) -> &HashMap<NestId, Vec<(Id, &'a Clip)>> {
        self.rows.get_or_init(|| {
            let mut rows: HashMap<NestId, Vec<(Id, &'a Clip)>> = HashMap::new();
            for part in self.project.all_parts() {
                for clip in &part.clips {
                    if let ClipContent::Nest { nest, .. } = clip.content {
                        rows.entry(nest).or_default().push((part.id(), clip));
                    }
                }
            }
            rows
        })
    }

    /// The blocks from the song down to each block that plays the part `row`
    /// of `nest`, in the order of the parts. Only the blocks that `counts`
    /// takes are on a path.
    fn paths_to(&self, nest: NestId, row: Id, counts: fn(&Clip) -> bool) -> Vec<Vec<Id>> {
        self.paths_within(nest, row, counts, MAX_DEPTH)
    }

    fn paths_within(&self, nest: NestId, row: Id, counts: fn(&Clip) -> bool, depth: usize) -> Vec<Vec<Id>> {
        if depth == 0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        for held in self.rows().get(&nest).into_iter().flat_map(|held| held.chunk_by(|a, b| a.0 == b.0)) {
            let blocks: Vec<Id> = held.iter().filter(|(_, clip)| counts(clip) && plays(clip, nest, Some(row))).map(|(_, clip)| clip.id).collect();
            let Some(part) = self.project.part(held[0].0).filter(|_| !blocks.is_empty()) else { continue };
            let outer = part.nest.map_or_else(|| vec![Vec::new()], |outer| self.paths_within(outer, part.id(), counts, depth - 1));
            for path in outer {
                out.extend(blocks.iter().map(|&block| path.iter().copied().chain([block]).collect()));
            }
        }
        out
    }
}

#[cfg(test)]
mod props;
#[cfg(test)]
mod tests;
