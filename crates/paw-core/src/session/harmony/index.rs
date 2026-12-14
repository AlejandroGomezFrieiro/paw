//! The chord reading of the song, kept from one edit to the next.
//!
//! The index keeps the parts of the song as it last read them (each an
//! `Arc` of the project), the notes that each clip plays, and the reading.
//! An edit makes a new `Arc` of each part that it changes, so an update
//! reads again only those parts, and of them only the clips whose notes,
//! length or stack changed. The notes that these clips no longer play and
//! the notes that they now play are the changes of the update: the reading
//! of the song (`song.rs`) reads again only the windows and bars where they
//! sound. When the notes that sound are the same (a fader, a device, a part
//! that only moved), the reading stays.

mod song;

use std::sync::Arc;

use paw_types::TempoMap;
use rustc_hash::{FxHashMap, FxHashSet};
use std::collections::BTreeMap;
use serde_json::Value;

use super::read::{Chord, Key, Tone};
use crate::model::modifiers::ChainKey;
use crate::model::{Clip, ClipContent, Id, Note, Part};
use crate::sync::Generations;
use song::{Changes, SongReading};

/// What a clip plays through its stacks, when an entry of them is on.
pub(crate) struct Played {
    /// The key of the result.
    pub key: ChainKey,
    /// True when an entry has not run yet, so that the same key gives
    /// other notes once its job ends.
    pub provisional: bool,
    pub notes: Vec<Note>,
}

/// The song as the index reads it. `P` gives the parts of the song in their
/// order, and a clone of it gives them again.
pub(crate) struct Song<'a, P> {
    pub parts: P,
    /// [`crate::sync::Results::generations`]: a stack can give another
    /// result for the same notes after one of these.
    pub stacks: Generations,
    /// The length of a window, in beats.
    pub step: f64,
    /// [`crate::model::Project::tempo_stamp`].
    pub tempo: u64,
    pub map: &'a TempoMap,
    /// The parts that a solo leaves audible, or `None` when no part is
    /// soloed.
    pub heard: Option<FxHashSet<Id>>,
}

impl<P> Song<'_, P> {
    /// True when the part `id` is not silenced by the solo of another part.
    fn hears(&self, id: Id) -> bool {
        self.heard.as_ref().is_none_or(|heard| heard.contains(&id))
    }
}

/// A note that sounds in a clip: in the beats of the clip, cut at its end.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Sounds {
    tone: Tone,
    velocity: u8,
}

/// What a clip plays, by what makes it.
#[derive(Clone, Copy, PartialEq)]
struct ClipKey {
    stamp: u64,
    length: u64,
    /// The bits of the start and the length of the repeated stretch.
    repeat: Option<(u64, u64)>,
    chain: Option<ChainKey>,
}

/// How far the notes of a clip reach, in the beats of the clip.
#[derive(Clone, Copy, Debug, Default)]
struct Reach {
    /// Where the last of them ends.
    end: f64,
    /// The length of the longest of them.
    longest: f64,
}

impl Reach {
    fn of(notes: &[Sounds]) -> Self {
        notes.iter().fold(Self::default(), |r, n| Self { end: r.end.max(n.tone.start + n.tone.length), longest: r.longest.max(n.tone.length) })
    }
}

/// The notes that a clip plays, as the index read them last.
struct ClipNotes {
    key: ClipKey,
    notes: Arc<[Sounds]>,
    reach: Reach,
}

/// A clip that sounds where it is. Its notes are in the order of their
/// start, then pitch, then length.
struct Placed {
    clip: Id,
    start: f64,
    notes: Arc<[Sounds]>,
    reach: Reach,
}

/// A part as the index read it last: the clips of it that sound.
struct Kept {
    part: Arc<Part>,
    /// A solo did not leave it silent.
    heard: bool,
    /// A clip of it plays through its stacks.
    stacked: bool,
    /// A clip of it plays a provisional result of its stacks.
    provisional: bool,
    /// The clips that sound, in the order of their start.
    placed: Vec<Placed>,
    /// The longest reach of a clip of `placed`, in beats.
    reach: f64,
}

impl Kept {
    /// True when `part` sounds as this part did, after `then` and `now` of
    /// the stacks: the same `Arc`, the same answer of the solo, and no
    /// stack event that can change what it plays.
    fn holds(&self, part: &Arc<Part>, heard: bool, then: Generations, now: Generations) -> bool {
        Arc::ptr_eq(&self.part, part)
            && self.heard == heard
            && !(self.stacked && then.restacked != now.restacked)
            && !(self.provisional && then.finished != now.finished)
    }
}

/// What a reading is made from besides the notes.
#[derive(Clone, Copy, PartialEq)]
struct Made {
    step: u64,
    tempo: u64,
}

/// The chords and the keys of the song.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Reading {
    pub chords: Vec<Chord>,
    pub keys: Vec<Key>,
}

/// How much work the updates did, for the tests.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Counts {
    /// Parts whose clips were looked at again.
    pub parts: usize,
    /// Clips whose notes were read again.
    pub clips: usize,
    /// Readings of the chords and the keys of the song.
    pub readings: usize,
    /// Readings of the whole song, not made from changes.
    pub wholes: usize,
    /// Windows of the song whose notes were read again.
    pub windows: usize,
    /// Windows that took a changed note out of their weights or added it.
    pub weighed: usize,
    /// Notes that these windows were read from.
    pub notes: usize,
}

/// A note of the song, with its part and its clip.
#[derive(Debug, PartialEq, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "HarmonySongNote")]
pub(crate) struct SongNote {
    pub pitch: u8,
    /// In beats of the song.
    pub start: f64,
    pub length: f64,
    pub velocity: u8,
    pub part: Id,
    pub clip: Id,
}

/// Which notes of the song to give. Bounds left out are open.
#[derive(Debug, Default, serde::Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "HarmonyNoteRange")]
pub(crate) struct SongRange {
    /// Beats of the song: the notes that sound anywhere in `from` to `to`,
    /// and those that end at `from`.
    pub from: Option<f64>,
    pub to: Option<f64>,
    /// Pitches, both included.
    pub low: Option<u8>,
    pub high: Option<u8>,
    /// A clip to leave out.
    pub except: Option<Id>,
}

impl SongRange {
    /// An error that names `function` when a bound is not a number, or `from`
    /// is after `to`, or `low` is above `high`.
    pub(crate) fn check(&self, function: &str) -> anyhow::Result<()> {
        let beats = [("from", self.from), ("to", self.to)];
        if let Some((name, value)) = beats.into_iter().find_map(|(name, value)| value.filter(|v| !v.is_finite()).map(|v| (name, v))) {
            anyhow::bail!("{function}: `{name}` of the range is a finite number of beats, not {value}");
        }
        if let (Some(from), Some(to)) = (self.from, self.to)
            && from > to
        {
            anyhow::bail!("{function}: the range starts at {from}, after its end at {to}");
        }
        if let (Some(low), Some(high)) = (self.low, self.high)
            && low > high
        {
            anyhow::bail!("{function}: the lowest pitch of the range, {low}, is above its highest, {high}");
        }
        Ok(())
    }
}

/// The chord reading of the song, and what it was read from.
#[derive(Default)]
pub(crate) struct Harmony {
    parts: Vec<Kept>,
    /// The stacks as of the last update.
    stacks: Generations,
    clips: FxHashMap<Id, ClipNotes>,
    made: Option<Made>,
    song: Option<SongReading>,
    reading: Option<Reading>,
    revision: u64,
    counts: Counts,
}

/// True when the harmony leaves a part out: a drum part. It has a drum map
/// in its `meta` (the drums extension keeps one), a word of drums in its
/// name, or a device of the kind `drums`.
pub(crate) fn is_drums(part: &Part) -> bool {
    let mapped = part.meta.get("drums").is_some_and(|v| !matches!(v, Value::Null | Value::Bool(false)));
    let name = part.name.to_lowercase();
    let named = ["drum", "perc", "kit", "beat"].iter().any(|word| name.contains(word));
    mapped || named || part.devices().iter().any(|d| d.kind == "drums")
}

/// The most repeats of a looped clip that the reading plays: a clip with a
/// loop of a few ticks and a long length would otherwise give millions.
const MAX_REPEATS: usize = 1 << 16;
/// The most notes that one looped clip gives the reading.
const MAX_LOOPED_NOTES: usize = 1 << 22;

/// The notes of `notes` that sound in `clip`: those that start in it, in the
/// order of their start. A note of a plain clip is cut at the end of the
/// clip. A looped clip plays the notes of its repeated stretch in each
/// repeat, and cuts each at the end of its repeat, as the engine does
/// (`sync/clips.rs`). It plays at most [`MAX_REPEATS`] repeats and
/// [`MAX_LOOPED_NOTES`] notes.
fn sounding<'a>(notes: impl Iterator<Item = &'a Note>, clip: &Clip) -> Arc<[Sounds]> {
    let length = clip.length;
    let mut out: Vec<Sounds> = Vec::new();
    let push = |out: &mut Vec<Sounds>, n: &Note, start: f64, end: f64| {
        if start >= 0.0 && start < length {
            let tone = Tone { pitch: n.pitch, start, length: n.length.min(end - start) };
            out.push(Sounds { tone, velocity: n.velocity.0 });
        }
    };
    match clip.repeat() {
        None => notes.for_each(|n| push(&mut out, n, n.start, length)),
        Some((from, period)) => {
            let stretch: Vec<&Note> = notes.filter(|n| n.start >= from && n.start < from + period).collect();
            for (begin, end) in crate::model::repeats(from, period, length).take(MAX_REPEATS) {
                for n in &stretch {
                    push(&mut out, n, begin + n.start - from, end);
                }
                if out.len() >= MAX_LOOPED_NOTES {
                    break;
                }
            }
        }
    }
    out.sort_by(|a, b| song::by_tone(&a.tone, &b.tone));
    out.into()
}

impl Harmony {
    /// True when the reading agrees with `song`. It allocates nothing.
    pub(crate) fn is_fresh<'a, P: Iterator<Item = &'a Arc<Part>> + Clone>(&self, song: &Song<'a, P>) -> bool {
        self.made == Some(made_of(song))
            && song.parts.clone().count() == self.parts.len()
            && self.parts.iter().zip(song.parts.clone()).all(|(kept, part)| kept.holds(part, song.hears(part.id()), self.stacks, song.stacks))
    }

    /// The reading as it stands, if one was made.
    pub(crate) fn reading(&self) -> Option<&Reading> {
        self.reading.as_ref()
    }

    /// A number that goes up each time the reading changes.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    #[cfg(test)]
    pub(crate) fn counts(&self) -> Counts {
        self.counts
    }

    /// Bring the reading up to date with `song`. `played` gives what a clip
    /// plays through its stacks, when an entry of them is on.
    pub(crate) fn update<'a, P: Iterator<Item = &'a Arc<Part>> + Clone>(
        &mut self,
        song: &Song<'a, P>,
        played: impl Fn(&Part, &Clip) -> Option<Played>,
    ) {
        if self.is_fresh(song) {
            return;
        }
        let mut old: BTreeMap<Id, Kept> = self.parts.drain(..).map(|k| (k.part.id(), k)).collect();
        let mut parts = Vec::with_capacity(old.len());
        let mut changes = Changes::default();
        for part in song.parts.clone() {
            let kept = match old.remove(&part.id()) {
                Some(k) if k.holds(part, song.hears(part.id()), self.stacks, song.stacks) => k,
                before => {
                    self.counts.parts += 1;
                    let now = self.placements(part, song.hears(part.id()), &played);
                    changes.replace(before.as_ref().map_or(&[], |k| &k.placed), &now.placed);
                    now
                }
            };
            parts.push(kept);
        }
        for gone in old.values() {
            changes.replace(&gone.placed, &[]);
        }
        self.stacks = song.stacks;
        self.parts = parts;
        let used: FxHashSet<Id> = self.parts.iter().flat_map(|k| k.placed.iter().map(|p| p.clip)).collect();
        self.clips.retain(|id, _| used.contains(id));
        let made = made_of(song);
        match &mut self.song {
            Some(reading) if self.made == Some(made) && !changes.outweighs(&self.parts) => {
                if changes.is_empty() {
                    return;
                }
                reading.update(&self.parts, &changes, song.map, &mut self.counts);
            }
            _ => {
                self.counts.wholes += 1;
                self.song = Some(SongReading::whole(&self.parts, song.step, song.map, &mut self.counts));
            }
        }
        self.made = Some(made);
        self.publish();
    }

    /// Take the chords and the keys of the song reading, and count a new
    /// revision when they changed.
    fn publish(&mut self) {
        let Some(song) = &self.song else { return };
        self.counts.readings += 1;
        let reading = song.reading();
        if self.reading.as_ref() != Some(&reading) {
            self.revision += 1;
            self.reading = Some(reading);
        }
    }

    /// The clips of `part` that sound, in the order of their start. A
    /// provisional result of a stack is not kept for the next update.
    fn placements(&mut self, part: &Arc<Part>, heard: bool, played: &impl Fn(&Part, &Clip) -> Option<Played>) -> Kept {
        let mut kept = Kept { part: part.clone(), heard, stacked: false, provisional: false, placed: Vec::new(), reach: 0.0 };
        if !heard || part.is_muted() || is_drums(part) {
            return kept;
        }
        for clip in part.clips.iter() {
            let ClipContent::Midi { notes, .. } = &clip.content else { continue };
            if clip.muted || !part.plays(clip) {
                continue;
            }
            let result = played(part, clip);
            let provisional = result.as_ref().is_some_and(|r| r.provisional);
            kept.stacked |= result.is_some();
            kept.provisional |= provisional;
            let repeat = clip.repeat().map(|(from, period)| (from.to_bits(), period.to_bits()));
            let key = ClipKey { stamp: notes.stamp(), length: clip.length.to_bits(), repeat, chain: result.as_ref().map(|r| r.key) };
            let (notes, reach) = match self.clips.get(&clip.id).filter(|c| c.key == key && !provisional) {
                Some(cached) => (cached.notes.clone(), cached.reach),
                None => {
                    self.counts.clips += 1;
                    let read = match &result {
                        Some(played) => sounding(played.notes.iter(), clip),
                        None => sounding(notes.iter(), clip),
                    };
                    let reach = Reach::of(&read);
                    if provisional {
                        self.clips.remove(&clip.id);
                    } else {
                        self.clips.insert(clip.id, ClipNotes { key, notes: read.clone(), reach });
                    }
                    (read, reach)
                }
            };
            if !notes.is_empty() {
                kept.placed.push(Placed { clip: clip.id, start: clip.start, notes, reach });
            }
        }
        kept.placed.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.clip.cmp(&b.clip)));
        kept.reach = kept.placed.iter().fold(0.0, |most, p| f64::max(most, p.reach.end));
        kept
    }

    /// Each note of the range that sounds, part by part and clip by clip, as
    /// of the last update.
    pub(crate) fn notes_in(&self, range: &SongRange) -> Vec<SongNote> {
        let (from, to) = (range.from.unwrap_or(f64::NEG_INFINITY), range.to.unwrap_or(f64::INFINITY));
        let (low, high) = (range.low.unwrap_or(0), range.high.unwrap_or(u8::MAX));
        let mut out = Vec::new();
        for kept in &self.parts {
            for placed in kept.placed.iter().filter(|p| range.except != Some(p.clip)) {
                for n in placed.notes.iter() {
                    let start = placed.start + n.tone.start;
                    if start < to && start + n.tone.length >= from && (low..=high).contains(&n.tone.pitch) {
                        out.push(SongNote {
                            pitch: n.tone.pitch,
                            start,
                            length: n.tone.length,
                            velocity: n.velocity,
                            part: kept.part.id(),
                            clip: placed.clip,
                        });
                    }
                }
            }
        }
        out
    }

    /// Forget the reading: the next update reads the whole song.
    pub(crate) fn reset(&mut self) {
        let revision = self.revision;
        *self = Self { revision: revision + 1, ..Self::default() };
    }
}

fn made_of<P>(song: &Song<'_, P>) -> Made {
    Made { step: song.step.to_bits(), tempo: song.tempo }
}

#[cfg(test)]
mod props;
#[cfg(test)]
mod tests;
