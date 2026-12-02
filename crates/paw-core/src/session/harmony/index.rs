//! The chord reading of the song, kept from one edit to the next.
//!
//! The index keeps the parts of the song as it last read them (each an
//! `Arc` of the project), the notes that each clip plays, and the reading.
//! An edit makes a new `Arc` of each part that it changes, so an update
//! reads again only those parts, and of them only the clips whose notes,
//! length or stack changed. When the notes that sound are the same (a
//! fader, a device, a part that only moved), the reading stays. Else the
//! chords and the keys are read again over the whole song, which is quick
//! in Rust.

use std::sync::Arc;

use paw_types::TempoMap;
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

use super::read::{self, Chord, Key, Tone};
use crate::model::modifiers::ChainKey;
use crate::model::{Clip, ClipContent, Id, Note, Part};

/// What a clip plays and the key of the result of its stacks, when an
/// entry of its stacks is on.
pub(crate) type Played = Option<(ChainKey, Vec<Note>)>;

/// The song as the index reads it.
pub(crate) struct Song<'a> {
    /// The parts of the song, in their order.
    pub parts: Vec<&'a Arc<Part>>,
    /// [`crate::sync::Results::generation`]: a stack can give another
    /// result for the same notes when it moves.
    pub stacks: u64,
    /// The length of a window, in beats.
    pub step: f64,
    /// [`crate::model::Project::tempo_stamp`].
    pub tempo: u64,
    pub map: &'a TempoMap,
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
    chain: Option<ChainKey>,
}

/// The notes that a clip plays, as the index read them last.
struct ClipNotes {
    key: ClipKey,
    notes: Arc<[Sounds]>,
}

/// A clip that sounds where it is.
#[derive(Clone)]
struct Placed {
    clip: Id,
    start: f64,
    notes: Arc<[Sounds]>,
}

impl PartialEq for Placed {
    fn eq(&self, other: &Self) -> bool {
        self.clip == other.clip && self.start.to_bits() == other.start.to_bits() && Arc::ptr_eq(&self.notes, &other.notes)
    }
}

/// A part as the index read it last: the clips of it that sound.
struct Kept {
    part: Arc<Part>,
    stacks: u64,
    placed: Vec<Placed>,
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
    pub parts: u64,
    /// Clips whose notes were read again.
    pub clips: u64,
    /// Readings of the chords and the keys of the song.
    pub readings: u64,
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

/// The chord reading of the song, and what it was read from.
#[derive(Default)]
pub(crate) struct Harmony {
    parts: Vec<Kept>,
    clips: FxHashMap<Id, ClipNotes>,
    made: Option<Made>,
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

/// The notes of `notes` that sound in a clip `length` beats long: those that
/// start in it, cut at its end, in the order of their start.
fn sounding<'a>(notes: impl Iterator<Item = &'a Note>, length: f64) -> Arc<[Sounds]> {
    let mut out: Vec<Sounds> = notes
        .filter(|n| n.start >= 0.0 && n.start < length)
        .map(|n| Sounds {
            tone: Tone { pitch: n.pitch, start: n.start, length: n.length.min(length - n.start) },
            velocity: n.velocity.0,
        })
        .collect();
    out.sort_by(|a, b| a.tone.start.total_cmp(&b.tone.start).then(a.tone.pitch.cmp(&b.tone.pitch)));
    out.into()
}

impl Harmony {
    /// True when the reading agrees with `song`.
    pub(crate) fn is_fresh(&self, song: &Song<'_>) -> bool {
        self.made == Some(made_of(song))
            && self.parts.len() == song.parts.len()
            && self.parts.iter().zip(&song.parts).all(|(kept, part)| Arc::ptr_eq(&kept.part, part) && kept.stacks == song.stacks)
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
    pub(crate) fn update(&mut self, song: &Song<'_>, played: impl Fn(&Part, &Clip) -> Played) {
        if self.is_fresh(song) {
            return;
        }
        let before = placed_by_clip(&self.parts);
        let mut old: FxHashMap<Id, Kept> = self.parts.drain(..).map(|k| (k.part.id(), k)).collect();
        let mut parts = Vec::with_capacity(song.parts.len());
        for &part in &song.parts {
            let kept = match old.remove(&part.id()) {
                Some(k) if Arc::ptr_eq(&k.part, part) && k.stacks == song.stacks => k,
                _ => {
                    self.counts.parts += 1;
                    Kept { part: part.clone(), stacks: song.stacks, placed: self.placements(part, &played) }
                }
            };
            parts.push(kept);
        }
        let changed = before != placed_by_clip(&parts);
        self.parts = parts;
        let used: FxHashSet<Id> = self.parts.iter().flat_map(|k| k.placed.iter().map(|p| p.clip)).collect();
        self.clips.retain(|id, _| used.contains(id));
        let made = made_of(song);
        if changed || self.made != Some(made) || self.reading.is_none() {
            self.read_song(song);
        }
        self.made = Some(made);
    }

    /// The clips of `part` that sound, in the order of their start.
    fn placements(&mut self, part: &Part, played: &impl Fn(&Part, &Clip) -> Played) -> Vec<Placed> {
        if part.is_muted() || is_drums(part) {
            return Vec::new();
        }
        let mut placed = Vec::new();
        for clip in part.clips.iter() {
            let ClipContent::Midi { notes, .. } = &clip.content else { continue };
            if clip.muted {
                continue;
            }
            let result = played(part, clip);
            let key = ClipKey { stamp: notes.stamp(), length: clip.length.to_bits(), chain: result.as_ref().map(|r| r.0) };
            let notes = match self.clips.get(&clip.id).filter(|c| c.key == key) {
                Some(kept) => kept.notes.clone(),
                None => {
                    self.counts.clips += 1;
                    let read = match &result {
                        Some((_, played)) => sounding(played.iter(), clip.length),
                        None => sounding(notes.iter(), clip.length),
                    };
                    self.clips.insert(clip.id, ClipNotes { key, notes: read.clone() });
                    read
                }
            };
            if !notes.is_empty() {
                placed.push(Placed { clip: clip.id, start: clip.start, notes });
            }
        }
        placed.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.clip.cmp(&b.clip)));
        placed
    }

    /// Read the chords and the keys of the song again.
    fn read_song(&mut self, song: &Song<'_>) {
        self.counts.readings += 1;
        let notes = self.tones();
        let bar = song.map.bar_length(0.0);
        let chords = read::song_chords(&notes, song.step, bar);
        let bars = bar_starts(song.map, read::song_end(&notes));
        let times: Vec<read::ChordTime> = chords.iter().map(read::ChordTime::from).collect();
        let keys = read::keys(&notes, &bars, &times);
        let reading = Reading { chords, keys };
        if self.reading.as_ref() != Some(&reading) {
            self.revision += 1;
            self.reading = Some(reading);
        }
    }

    /// Each note that sounds, in beats of the song, in the order of its start.
    fn tones(&self) -> Vec<Tone> {
        let mut notes: Vec<Tone> = self
            .parts
            .iter()
            .flat_map(|k| &k.placed)
            .flat_map(|p| p.notes.iter().map(move |n| Tone { start: p.start + n.tone.start, ..n.tone }))
            .collect();
        notes.sort_by(|a, b| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)).then(a.length.total_cmp(&b.length)));
        notes
    }

    /// Each note that sounds, part by part and clip by clip, as of the last
    /// update.
    pub(crate) fn song_notes(&self) -> Vec<SongNote> {
        self.parts
            .iter()
            .flat_map(|k| k.placed.iter().map(move |p| (k.part.id(), p)))
            .flat_map(|(part, p)| {
                p.notes.iter().map(move |n| SongNote {
                    pitch: n.tone.pitch,
                    start: p.start + n.tone.start,
                    length: n.tone.length,
                    velocity: n.velocity,
                    part,
                    clip: p.clip,
                })
            })
            .collect()
    }

    /// Forget the reading: the next update reads the whole song.
    pub(crate) fn reset(&mut self) {
        let revision = self.revision;
        *self = Self { revision: revision + 1, ..Self::default() };
    }
}

fn made_of(song: &Song<'_>) -> Made {
    Made { step: song.step.to_bits(), tempo: song.tempo }
}

/// The clips that sound in `parts`, by their id: two lists that are the
/// same sound the same notes.
fn placed_by_clip(parts: &[Kept]) -> Vec<Placed> {
    let mut placed: Vec<Placed> = parts.iter().flat_map(|k| k.placed.iter().cloned()).collect();
    placed.sort_by_key(|p| p.clip);
    placed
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

#[cfg(test)]
mod tests;
