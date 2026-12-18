//! A MIDI clip's notes, kept in runs that copies of the clip share.
//!
//! The undo history keeps the project as it was after every step, and a
//! step that changed a clip keeps a copy of that clip. Kept as one list, a
//! clip of 200,000 notes would cost a copy of all of them for each note
//! changed. Here the notes are kept in runs of a few hundred behind `Arc`: a
//! copy of the clip shares every run, and a change copies only the run it
//! lands in, so a step costs about what it changed.
//!
//! The notes read as one list: [`Notes::iter`], [`Notes::get`] and indexing
//! count across the runs. Changes that touch the whole list
//! ([`Notes::retain`], [`Notes::sort_by`], [`Notes::assign`]) leave alone
//! the runs they did not change.
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]

use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::mem::size_of;
use std::ops::{Deref, Index, IndexMut};
use std::sync::OnceLock;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use paw_types::tempo::EPS;

use super::runs::Runs;
use super::{Control, Note};

/// How many notes a run is made with.
const RUN: usize = 256;

/// The notes in their runs. Every change goes through a `&mut self` method
/// of [`Notes`], which forgets the stamp: reads go to the runs through
/// `Deref`, and no `DerefMut` lets a change past the stamp.
#[derive(Clone, Default)]
pub struct Notes {
    runs: Runs<Note, RUN>,
    /// [`Notes::stamp`], made when first asked and forgotten by each change.
    stamp: OnceLock<u64>,
}

impl Deref for Notes {
    type Target = Runs<Note, RUN>;
    fn deref(&self) -> &Self::Target {
        &self.runs
    }
}

/// What tells two notes apart well enough to find a run that moved.
fn note_key(note: &Note) -> (u64, u8, u64) {
    (note.start.to_bits(), note.pitch, note.id)
}

impl Notes {
    pub fn new() -> Self {
        Self::default()
    }

    fn of(runs: Runs<Note, RUN>) -> Self {
        Self { runs, stamp: OnceLock::new() }
    }

    /// The runs to change: the stamp is forgotten first.
    fn change(&mut self) -> &mut Runs<Note, RUN> {
        self.stamp.take();
        &mut self.runs
    }

    /// A number that changes whenever the notes do, so that whoever draws
    /// them knows when to ask for them again: a hash of every note, with
    /// what extensions keep on it (a lyric, a spelling) and its id, that Lua
    /// holds exactly. Made once for each change, not for each time it is
    /// asked.
    pub fn stamp(&self) -> u64 {
        *self.stamp.get_or_init(|| {
            let mut hash = std::collections::hash_map::DefaultHasher::new();
            for note in self {
                (note.start.to_bits(), note.length.to_bits()).hash(&mut hash);
                (note.pitch, note.velocity, note.attr, note.id).hash(&mut hash);
                note.lyric.hash(&mut hash);
                if !note.meta.is_empty() {
                    serde_json::Value::Object(note.meta.clone()).to_string().hash(&mut hash);
                }
            }
            hash.finish() >> 11
        })
    }

    /// Whether `other` is a copy of these notes that no edit has changed.
    pub fn same_runs(&self, other: &Notes) -> bool {
        self.runs.same_runs(&other.runs)
    }

    /// A note to change, copying its run if a copy of the clip shares it.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut Note> {
        self.change().get_mut(index)
    }

    /// Every note to change: this copies every run a copy of the clip
    /// shares, so changes to a few notes go through [`Notes::get_mut`].
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut Note> {
        self.change().iter_mut()
    }

    /// Put a note at `index`, moving those from there on along.
    ///
    /// # Panics
    ///
    /// When `index` is past the end, as `Vec::insert` does.
    pub fn insert(&mut self, index: usize, note: Note) {
        self.change().insert(index, note);
    }

    pub fn push(&mut self, note: Note) {
        self.change().push(note);
    }

    /// Take out the note at `index`.
    ///
    /// # Panics
    ///
    /// When there is no such note, as `Vec::remove` does.
    pub fn remove(&mut self, index: usize) -> Note {
        self.change().remove(index)
    }

    pub fn extend(&mut self, notes: impl IntoIterator<Item = Note>) {
        self.change().extend(notes);
    }

    /// Keep the notes `keep` says to, asking it of each note once, in order.
    pub fn retain(&mut self, keep: impl FnMut(&Note) -> bool) {
        self.change().retain(keep);
    }

    /// Sort, stably, if the notes are not in order already.
    pub fn sort_by(&mut self, mut order: impl FnMut(&Note, &Note) -> Ordering) {
        if self.iter().is_sorted_by(|a, b| order(a, b) != Ordering::Greater) {
            return;
        }
        let mut all = self.to_vec();
        all.sort_by(order);
        self.assign(all);
    }

    /// Make the notes `notes`, keeping every run of the list before that
    /// `notes` holds whole ([`Runs::assign`]).
    pub fn assign(&mut self, notes: Vec<Note>) {
        self.change().assign(notes, note_key);
    }

    /// The notes that `change` makes of each run, in runs of their own
    /// ([`Runs::map_runs`]): a change that keeps each note's start (a
    /// transpose, a velocity) gives notes in order.
    pub fn map_runs(&self, change: impl FnMut(&[Note]) -> Vec<Note>) -> Notes {
        Self::of(self.runs.map_runs(change))
    }

    /// The places of the notes that have no id, or the id of a note before
    /// them: the ones [`super::name_notes`] names. Asked of every clip an
    /// edit changed, so it is quick for the many notes that are named.
    pub fn unnamed(&self) -> Vec<usize> {
        let mut out = Vec::new();
        let highest = self.iter().map(|n| n.id).max().unwrap_or(0);
        if highest <= 8 * self.len() as u64 + 4096 {
            let mut seen = vec![0u64; (highest >> 6) as usize + 1];
            for (i, n) in self.iter().enumerate() {
                let (word, bit) = ((n.id >> 6) as usize, 1 << (n.id & 63));
                if n.id == 0 || seen[word] & bit != 0 {
                    out.push(i);
                }
                seen[word] |= bit;
            }
        } else {
            let mut seen = HashSet::with_capacity(self.len());
            out.extend(
                self.iter()
                    .enumerate()
                    .filter(|(_, n)| n.id == 0 || !seen.insert(n.id))
                    .map(|(i, _)| i),
            );
        }
        out
    }

    /// About how many bytes these notes hold that `before` does not share
    /// with them: the runs that are not also `before`'s, and the list of runs.
    pub fn weight_over(&self, before: Option<&Notes>) -> usize {
        let fresh: usize = self
            .runs
            .fresh_runs(before.map(|b| &b.runs))
            .map(|r| {
                2 * size_of::<usize>()
                    + size_of::<Vec<Note>>()
                    + r.capacity() * size_of::<Note>()
                    + r.iter().map(|n| n.meta.len() * 64 + n.lyric.as_ref().map_or(0, String::capacity)).sum::<usize>()
            })
            .sum();
        self.runs.list_weight() + fresh
    }
}

impl From<Vec<Note>> for Notes {
    fn from(notes: Vec<Note>) -> Self {
        Self::of(Runs::from(notes))
    }
}

impl FromIterator<Note> for Notes {
    fn from_iter<I: IntoIterator<Item = Note>>(iter: I) -> Self {
        Self::of(iter.into_iter().collect())
    }
}

impl Index<usize> for Notes {
    type Output = Note;
    fn index(&self, index: usize) -> &Note {
        &self.runs[index]
    }
}

impl IndexMut<usize> for Notes {
    fn index_mut(&mut self, index: usize) -> &mut Note {
        &mut self.change()[index]
    }
}

impl PartialEq for Notes {
    fn eq(&self, other: &Self) -> bool {
        self.runs == other.runs
    }
}

impl std::fmt::Debug for Notes {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.runs.fmt(f)
    }
}

impl Serialize for Notes {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        self.runs.serialize(s)
    }
}

impl<'de> Deserialize<'de> for Notes {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Runs::deserialize(d).map(Self::of)
    }
}

impl<'a> IntoIterator for &'a Notes {
    type Item = &'a Note;
    type IntoIter = super::runs::Iter<'a, Note>;
    fn into_iter(self) -> Self::IntoIter {
        self.runs.iter()
    }
}

/// A move at the start of a note is the note's. A move at its end is not.
fn sounds_at(note: &Note, beat: f64) -> bool {
    note.start - EPS <= beat && beat < note.start + note.length - EPS
}

/// The notes of one key in the order of their start, the next one that has
/// not started yet, and the ones that have started and may still sound.
#[derive(Default)]
struct Key<'a> {
    notes: Vec<&'a Note>,
    next: usize,
    started: Vec<&'a Note>,
}

impl<'a> Key<'a> {
    /// The note that owns a move at `beat`: of the notes that sound there,
    /// the one that started last. `beat` never goes back between calls.
    fn owner_at(&mut self, beat: f64) -> Option<&'a Note> {
        while let Some(&note) = self.notes.get(self.next) {
            if note.start - EPS > beat {
                break;
            }
            self.started.push(note);
            self.next += 1;
        }
        self.started.retain(|n| n.start + n.length - EPS > beat);
        self.started.iter().rev().find(|n| sounds_at(n, beat)).copied()
    }
}

/// The owner of each move with a key, by its place in `controls`, which
/// is in the order of the starts. One pass over the notes and the moves.
pub fn owners<'a>(notes: &'a Notes, controls: &[Control]) -> HashMap<usize, &'a Note> {
    let keys: HashSet<u8> = controls.iter().filter_map(|c| c.key).collect();
    let mut by_key: HashMap<u8, Key<'a>> = HashMap::with_capacity(keys.len());
    for note in notes.iter().filter(|n| keys.contains(&n.pitch)) {
        by_key.entry(note.pitch).or_default().notes.push(note);
    }
    controls
        .iter()
        .enumerate()
        .filter_map(|(place, c)| Some((place, by_key.get_mut(&c.key?)?.owner_at(c.start)?)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(start: f64) -> Note {
        Note {
            start,
            length: 0.25,
            pitch: 60,
            velocity: crate::model::Velocity(100),
            meta: Default::default(),
            lyric: None,
            id: 0,
            attr: None,
        }
    }

    fn many(count: usize) -> Notes {
        (0..count).map(|i| note(i as f64)).collect()
    }

    #[test]
    fn stamp_follows_each_change_and_equal_notes_share_it() {
        let mut notes = many(600);
        let first = notes.stamp();
        let copy = notes.clone();
        notes[300].pitch = 61;
        assert_ne!(notes.stamp(), first, "a note changed in place");
        notes[300].pitch = 60;
        assert_eq!(notes.stamp(), first, "the same notes again");
        notes.push(note(700.0));
        assert_ne!(notes.stamp(), first, "a note added");
        notes.retain(|n| n.start < 700.0);
        assert_eq!(notes.stamp(), first, "and taken out");
        assert_eq!(copy.stamp(), first, "a copy made before keeps its own");
    }

    #[test]
    fn a_sort_of_notes_in_order_copies_nothing() {
        let before = many(1000);
        let mut after = before.clone();
        after.sort_by(|a, b| a.start.total_cmp(&b.start));
        assert!(after.same_runs(&before));
        after[300].start = 302.5;
        after.sort_by(|a, b| a.start.total_cmp(&b.start));
        assert_eq!((after[301].start, after[302].start), (302.0, 302.5));
    }

    #[test]
    fn unnamed_notes_are_found_with_ids_dense_or_sparse() {
        let mut notes = many(1000);
        assert_eq!(notes.unnamed().len(), 1000, "none has an id");
        for (i, n) in notes.iter_mut().enumerate() {
            n.id = i as u64 + 1;
        }
        assert!(notes.unnamed().is_empty());
        notes[500].id = 3;
        notes[700].id = 0;
        assert_eq!(notes.unnamed(), [500, 700]);
        for (i, n) in notes.iter_mut().enumerate() {
            n.id = (i as u64 + 1) << 40;
        }
        assert!(notes.unnamed().is_empty());
        notes[900].id = notes[10].id;
        assert_eq!(notes.unnamed(), [900]);
    }
}
