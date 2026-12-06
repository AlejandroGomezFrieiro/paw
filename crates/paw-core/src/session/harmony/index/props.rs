use std::sync::Arc;

use paw_types::TempoMap;
use proptest::prelude::*;
use serde_json::Map;

use super::*;
use crate::model::{Clip, ClipContent, Note, Notes, Part, Velocity};

/// One edit of the song, or a step in its history. Each index is taken
/// modulo the count of what it picks.
#[derive(Clone, Debug)]
enum Op {
    AddNote { part: usize, clip: usize, pitch: u8, thirds: u8, quarters: u8 },
    RemoveNote { part: usize, clip: usize, note: usize },
    MoveClip { part: usize, clip: usize, halves: i8 },
    Loop { part: usize, clip: usize, halves: Option<u8> },
    Resize { part: usize, clip: usize, quarters: u8 },
    AddClip { part: usize, halves: u8 },
    Mute { part: usize },
    Drums { part: usize },
    DeletePart { part: usize },
    AddPart,
    Signature { beats: u32 },
    Undo,
    Redo,
}

fn op() -> impl Strategy<Value = Op> {
    let at = || (0..8usize, 0..8usize);
    prop_oneof![
        4 => (at(), 36..84u8, 0..48u8, 1..16u8).prop_map(|((part, clip), pitch, thirds, quarters)| Op::AddNote { part, clip, pitch, thirds, quarters }),
        3 => (at(), 0..32usize).prop_map(|((part, clip), note)| Op::RemoveNote { part, clip, note }),
        2 => (at(), -8..8i8).prop_map(|((part, clip), halves)| Op::MoveClip { part, clip, halves }),
        1 => (at(), proptest::option::of(1..8u8)).prop_map(|((part, clip), halves)| Op::Loop { part, clip, halves }),
        1 => (at(), 1..32u8).prop_map(|((part, clip), quarters)| Op::Resize { part, clip, quarters }),
        1 => (0..8usize, 0..48u8).prop_map(|(part, halves)| Op::AddClip { part, halves }),
        1 => (0..8usize).prop_map(|part| Op::Mute { part }),
        1 => (0..8usize).prop_map(|part| Op::Drums { part }),
        1 => (0..8usize).prop_map(|part| Op::DeletePart { part }),
        1 => Just(Op::AddPart),
        1 => (3..6u32).prop_map(|beats| Op::Signature { beats }),
        2 => Just(Op::Undo),
        2 => Just(Op::Redo),
    ]
}

/// The song of the edits: its parts and its bars, and its history.
#[derive(Clone)]
struct State {
    parts: Vec<Arc<Part>>,
    beats: u32,
}

struct Song {
    now: State,
    past: Vec<State>,
    future: Vec<State>,
    next_id: Id,
}

fn note(pitch: u8, start: f64, length: f64) -> Note {
    Note { start, length, pitch, velocity: Velocity(90), meta: Map::new(), lyric: None, id: 0, attr: None }
}

fn notes_of(clip: &Clip) -> Vec<Note> {
    match &clip.content {
        ClipContent::Midi { notes, .. } => notes.iter().cloned().collect(),
        _ => Vec::new(),
    }
}

fn with_notes(clip: &Clip, notes: Vec<Note>) -> Clip {
    Clip { content: ClipContent::Midi { notes: Notes::from(notes), controls: Vec::new() }, ..clip.clone() }
}

impl Song {
    fn new() -> Self {
        let mut song = Self { now: State { parts: Vec::new(), beats: 4 }, past: Vec::new(), future: Vec::new(), next_id: 1 };
        for (name, chords) in [("Keys", [48u8, 53]), ("Pad", [60, 57])] {
            song.add_part(name);
            for (i, root) in chords.into_iter().enumerate() {
                let notes = [0, 4, 7].iter().map(|s| note(root + s, 0.0, 4.0)).collect();
                song.add_clip(song.now.parts.len() - 1, i as f64 * 4.0, notes);
            }
        }
        song
    }

    fn id(&mut self) -> Id {
        self.next_id += 1;
        self.next_id
    }

    fn add_part(&mut self, name: &str) {
        let mut part = Part::new(self.id());
        part.name = name.into();
        self.now.parts.push(Arc::new(part));
    }

    fn add_clip(&mut self, part: usize, start: f64, notes: Vec<Note>) {
        let id = self.id();
        let content = ClipContent::Midi { notes: Notes::from(notes), controls: Vec::new() };
        let clip = Clip { start, length: 4.0, ..Clip::new(id, content) };
        Arc::make_mut(&mut self.now.parts[part]).clips.push(Arc::new(clip));
    }

    /// Change the clip `clip` of the part `part` with `edit`, when the part
    /// has a clip.
    fn edit_clip(&mut self, part: usize, clip: usize, edit: impl FnOnce(&Clip) -> Clip) {
        let Some(part) = pick(self.now.parts.len(), part) else { return };
        let Some(clip) = pick(self.now.parts[part].clips.len(), clip) else { return };
        let part = Arc::make_mut(&mut self.now.parts[part]);
        let changed = edit(&part.clips[clip]);
        part.clips[clip] = Arc::new(changed);
    }

    fn edit_part(&mut self, part: usize, edit: impl FnOnce(&mut Part)) {
        if let Some(part) = pick(self.now.parts.len(), part) {
            edit(Arc::make_mut(&mut self.now.parts[part]));
        }
    }

    fn apply(&mut self, op: &Op) {
        match *op {
            Op::Undo => {
                if let Some(state) = self.past.pop() {
                    self.future.push(std::mem::replace(&mut self.now, state));
                }
                return;
            }
            Op::Redo => {
                if let Some(state) = self.future.pop() {
                    self.past.push(std::mem::replace(&mut self.now, state));
                }
                return;
            }
            _ => {}
        }
        self.past.push(self.now.clone());
        self.future.clear();
        match *op {
            Op::AddNote { part, clip, pitch, thirds, quarters } => self.edit_clip(part, clip, |c| {
                let mut notes = notes_of(c);
                notes.push(note(pitch, f64::from(thirds) / 3.0, f64::from(quarters) / 4.0));
                with_notes(c, notes)
            }),
            Op::RemoveNote { part, clip, note } => self.edit_clip(part, clip, |c| {
                let mut notes = notes_of(c);
                if let Some(i) = pick(notes.len(), note) {
                    notes.remove(i);
                }
                with_notes(c, notes)
            }),
            Op::MoveClip { part, clip, halves } => {
                self.edit_clip(part, clip, |c| Clip { start: (c.start + f64::from(halves) / 2.0).max(0.0), ..c.clone() });
            }
            Op::Loop { part, clip, halves } => self.edit_clip(part, clip, |c| Clip {
                looped: halves.is_some(),
                loop_length: halves.map(|h| f64::from(h) / 2.0),
                ..c.clone()
            }),
            Op::Resize { part, clip, quarters } => self.edit_clip(part, clip, |c| Clip { length: f64::from(quarters) / 4.0, ..c.clone() }),
            Op::AddClip { part, halves } => {
                if let Some(part) = pick(self.now.parts.len(), part) {
                    self.add_clip(part, f64::from(halves) / 2.0, vec![note(62, 0.5, 1.0), note(65, 1.0 / 3.0, 2.0)]);
                }
            }
            Op::Mute { part } => self.edit_part(part, |p| {
                let muted = p.is_muted();
                p.set_mute(!muted);
            }),
            Op::Drums { part } => self.edit_part(part, |p| {
                p.name = if p.name.starts_with("Drum ") { p.name["Drum ".len()..].to_string() } else { format!("Drum {}", p.name) };
            }),
            Op::DeletePart { part } => {
                if let Some(part) = pick(self.now.parts.len(), part) {
                    self.now.parts.remove(part);
                }
            }
            Op::AddPart => self.add_part("Lead"),
            Op::Signature { beats } => self.now.beats = beats,
            Op::Undo | Op::Redo => unreachable!("handled above"),
        }
    }
}

fn pick(count: usize, index: usize) -> Option<usize> {
    (count > 0).then(|| index % count)
}

/// Bring `index` up to date with `state` in windows of `step` beats, and
/// give its reading.
fn read(index: &mut Harmony, state: &State, step: f64) -> Reading {
    let map = TempoMap::constant(120.0, state.beats, 4);
    let song = super::Song { parts: state.parts.iter(), stacks: Generations::default(), step, tempo: u64::from(state.beats), map: &map, heard: None };
    index.update(&song, |_, _| None);
    let reading = index.reading().expect("a reading after an update");
    Reading { chords: reading.chords.clone(), keys: reading.keys.clone() }
}

proptest! {
    #![proptest_config(crate::props::config())]

    #[test]
    fn the_reading_after_edits_undo_and_redo_is_the_reading_of_the_whole_song(
        ops in proptest::collection::vec(op(), 1..24),
        step in prop_oneof![Just(0.25), Just(0.5), Just(1.0), Just(2.0)],
    ) {
        let mut song = Song::new();
        let mut index = Harmony::default();
        read(&mut index, &song.now, step);
        for op in &ops {
            song.apply(op);
            let kept = read(&mut index, &song.now, step);
            let whole = read(&mut Harmony::default(), &song.now, step);
            prop_assert_eq!(kept, whole, "after {:?}", op);
        }
    }
}
