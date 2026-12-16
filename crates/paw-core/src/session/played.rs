//! What a MIDI clip plays, as its readers read it: the result of its
//! modifier stack and then of the stack of its lane (`sync/stacks.rs`),
//! compared with its ink. The ink is the notes of the clip through the
//! first entries of its stack that a caller shows and edits as the notes
//! (the piano roll gives the reversible top, `paw.modifiers.prefix`). The
//! piano roll draws the result as ghosts, and the exports, the harmony
//! reading and the language servers read it (`paw.api.clip_played`).
//!
//! A note of the result keeps the id of the note that it comes from, so a
//! reader finds its note in the clip by the id.

use anyhow::{Context, Result, bail};
use rustc_hash::FxHashMap;
use serde::Serialize;

use super::Session;
use super::notes::NoteRange;
use crate::model::modifiers::{ChainKey, Midi, Modifier};
use crate::model::{Clip, ClipContent, Control, Id, Note, Notes, Part};
use crate::sync::Reading;

/// What a clip plays in a range, beside its ink.
#[derive(Debug, Default, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "Played")]
pub(crate) struct Played {
    /// The notes that play in the range, in the order of their start, each
    /// with the id of the note of the clip that it comes from.
    pub notes: Vec<Note>,
    /// For each of `notes`: true when it starts, ends or sounds at another
    /// place than its ink note, or has no ink note.
    pub moved: Vec<bool>,
    /// For each of `notes`: true when an entry made it, as a second note
    /// from one ink note.
    pub made: Vec<bool>,
    /// The ids of the ink notes in the range that play no note.
    pub dropped: Vec<u64>,
    /// The controller moves that play and start in the range.
    pub controls: Vec<Control>,
    /// Each entry that passes its notes through, in words, as
    /// "modifier 2: `arp` has not run yet".
    pub waits: Vec<String>,
    /// A text that changes when what the clip plays changes.
    pub key: String,
    /// True when an entry of the stacks is on, so the clip plays a result,
    /// not its notes.
    pub changes: bool,
}

/// One entry that changed what one note of a clip plays.
#[derive(Debug, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PlayedStep")]
pub(crate) struct Step {
    /// The place of the entry, from 1, in the stack of the clip, or in the
    /// stack of its lane when `lane` is true.
    pub entry: usize,
    pub lane: bool,
    pub kind: String,
    /// What the note plays after the entry: none when the entry drops it,
    /// two or more when the entry makes notes from it.
    pub notes: Vec<Note>,
}

/// What one note of a clip plays, entry by entry after the ink.
#[derive(Debug, Default, PartialEq, Serialize, schemars::JsonSchema)]
#[schemars(rename = "PlayedTrace")]
pub(crate) struct Trace {
    /// The note as the ink shows it; none when the ink drops it.
    pub ink: Option<Note>,
    /// Each entry that changed what the note plays, in order.
    pub steps: Vec<Step>,
}

/// The stacks of a MIDI clip and its notes, as the sync plays them.
struct Stacks {
    entries: Vec<Modifier>,
    /// How many of `entries` are the stack of the clip; the rest are the
    /// stack of its lane.
    own: usize,
    source: Midi,
}

impl Stacks {
    fn changes(&self) -> bool {
        self.entries.iter().any(Modifier::is_on)
    }

    /// The words of the entry at `at` in a message, by its stack.
    fn name(&self, at: usize) -> String {
        match at.checked_sub(self.own) {
            Some(on_lane) => format!("lane modifier {}", on_lane + 1),
            None => format!("modifier {}", at + 1),
        }
    }
}

/// True when two notes sound at the same place: the same start, length
/// and pitch.
fn same_place(a: &Note, b: &Note) -> bool {
    const EPS: f64 = 1e-9;
    a.pitch == b.pitch && (a.start - b.start).abs() < EPS && (a.length - b.length).abs() < EPS
}

/// For each id of `result`, the place of the note that continues its ink
/// note: the note at the place of the ink note, else the first to start.
/// The other notes of the id are made by an entry.
fn continuations(result: &Notes, ink: &FxHashMap<u64, &Note>) -> FxHashMap<u64, usize> {
    let at_ink = |n: &Note| ink.get(&n.id).is_some_and(|i| same_place(i, n));
    let mut first: FxHashMap<u64, usize> = FxHashMap::default();
    for (i, n) in result.iter().enumerate() {
        first
            .entry(n.id)
            .and_modify(|best| {
                let b = &result[*best];
                let better = (at_ink(n), b.start) > (at_ink(b), n.start);
                if better {
                    *best = i;
                }
            })
            .or_insert(i);
    }
    first
}

/// True when the note `n` sounds in `range`.
fn sounds_in(range: &NoteRange, n: &Note) -> bool {
    let (from, to) = (range.from.unwrap_or(f64::NEG_INFINITY), range.to.unwrap_or(f64::INFINITY));
    n.start < to && n.start + n.length > from && range.low.is_none_or(|low| n.pitch >= low) && range.high.is_none_or(|high| n.pitch <= high)
}

/// The notes of `notes` that sound in `range`, each with its place, by
/// their start and then their pitch.
fn sounding<'a>(notes: &'a Notes, range: &NoteRange) -> Vec<(usize, &'a Note)> {
    let mut shown: Vec<(usize, &Note)> = notes.iter().enumerate().filter(|(_, n)| sounds_in(range, n)).collect();
    shown.sort_by(|(_, a), (_, b)| a.start.total_cmp(&b.start).then(a.pitch.cmp(&b.pitch)));
    shown
}

impl Session {
    fn stacks_of(&self, id: Id) -> Result<Stacks> {
        let project = &self.doc.project;
        let clip = project.clip(id).with_context(|| format!("no clip {id}"))?;
        let part = project.find_clip(id).and_then(|(part, _)| project.part(part));
        Self::stacks_in(part.map(AsRef::as_ref), clip)
    }

    /// The stacks of the MIDI clip `clip` of the part `part`.
    fn stacks_in(part: Option<&Part>, clip: &Clip) -> Result<Stacks> {
        let Some(ClipContent::Midi { notes, controls }) = clip.playable() else {
            bail!("{} is not a MIDI clip: it plays no notes", clip.name);
        };
        let lane = part.map(|part| part.lane_stack(clip));
        let mut entries = clip.stack.0.clone();
        entries.extend(lane.into_iter().flat_map(|stack| stack.0.iter().cloned()));
        let source = Midi { notes: notes.clone(), controls: controls.as_slice().into() };
        Ok(Stacks { entries, own: clip.stack.0.len(), source })
    }

    /// The ink of `stacks`: its notes through its first `ink` entries.
    fn ink_of(&self, stacks: &Stacks, ink: usize) -> Midi {
        let count = ink.min(stacks.own);
        if !stacks.entries[..count].iter().any(Modifier::is_on) {
            return stacks.source.clone();
        }
        self.engine.mirror.map.stacks().read(&self.doc.kinds.modifiers, &stacks.entries, count, stacks.source.clone()).result
    }

    /// What all the entries of `stacks` make of its notes.
    fn read_all(&self, stacks: &Stacks) -> Reading {
        self.engine.mirror.map.stacks().read(
            &self.doc.kinds.modifiers,
            &stacks.entries,
            stacks.entries.len(),
            stacks.source.clone(),
        )
    }

    /// A key that changes when what the MIDI clip `id` plays changes: its
    /// notes, its controller moves and each entry of its stacks that is
    /// on. A result that waits for an extension can change under the same
    /// key ([`crate::sync::Generations::finished`]).
    pub(crate) fn played_key(&self, id: Id) -> Result<ChainKey> {
        Ok(self.key_of(&self.stacks_of(id)?))
    }

    /// [`Session::played_key`] of the MIDI clip `clip` of the part `part`.
    pub(crate) fn played_key_in(&self, part: &Part, clip: &Clip) -> Result<ChainKey> {
        Ok(self.key_of(&Self::stacks_in(Some(part), clip)?))
    }

    fn key_of(&self, stacks: &Stacks) -> ChainKey {
        let kinds = &self.doc.kinds.modifiers;
        let source = stacks.source.source_key();
        stacks.entries.iter().filter(|entry| entry.is_on()).fold(source, |key, entry| key.then(entry, kinds))
    }

    /// The notes that the MIDI clip `clip` of the part `part` plays and
    /// that sound in `range`, in the order of their start.
    pub(crate) fn played_in(&self, part: &Part, clip: &Clip, range: &NoteRange) -> Result<Vec<Note>> {
        let stacks = Self::stacks_in(Some(part), clip)?;
        let notes = |result: &Notes| sounding(result, range).into_iter().map(|(_, note)| note.clone()).collect();
        if !stacks.changes() {
            return Ok(notes(&stacks.source.notes));
        }
        Ok(notes(&self.read_all(&stacks).result.notes))
    }

    /// What the MIDI clip `id` plays in `range`, beside its ink: its notes
    /// through the first `ink` entries of its stack.
    pub(crate) fn clip_played(&self, id: Id, range: &NoteRange, ink: usize) -> Result<Played> {
        let stacks = self.stacks_of(id)?;
        let ink = self.ink_of(&stacks, ink);
        let reading = self.read_all(&stacks);
        let result = &reading.result.notes;
        let (from, to) = (range.from.unwrap_or(f64::NEG_INFINITY), range.to.unwrap_or(f64::INFINITY));
        let shown = sounding(result, range);
        let ink_shown: Vec<&Note> = ink.notes.iter().filter(|n| sounds_in(range, n)).collect();
        let (mut moved, mut made, mut dropped) = (Vec::new(), Vec::new(), Vec::new());
        if !shown.is_empty() || !ink_shown.is_empty() {
            let ink_by_id: FxHashMap<u64, &Note> = ink.notes.iter().map(|n| (n.id, n)).collect();
            let first = continuations(result, &ink_by_id);
            moved = shown.iter().map(|&(_, n)| ink_by_id.get(&n.id).is_none_or(|ink| !same_place(ink, n))).collect();
            made = shown.iter().map(|&(i, n)| first.get(&n.id) != Some(&i)).collect();
            dropped = ink_shown.iter().filter(|n| !first.contains_key(&n.id)).map(|n| n.id).collect();
        }
        let controls =
            reading.result.controls.iter().filter(|c| c.start >= from && c.start < to).cloned().collect();
        let waits = reading.passed.iter().map(|(at, why)| format!("{}: {why}", stacks.name(*at))).collect();
        Ok(Played {
            notes: shown.into_iter().map(|(_, n)| n.clone()).collect(),
            moved,
            made,
            dropped,
            controls,
            waits,
            key: format!("{:?}", reading.key),
            changes: stacks.changes(),
        })
    }

    /// What the note `note` (an id) of the MIDI clip `id` plays, entry by
    /// entry after the first `ink` entries of the stack of the clip.
    pub(crate) fn clip_played_note(&self, id: Id, note: u64, ink: usize) -> Result<Trace> {
        let stacks = self.stacks_of(id)?;
        if !stacks.source.notes.iter().any(|n| n.id == note) {
            bail!("clip {id} has no note {note}");
        }
        let of_note = |midi: &Midi| -> Vec<Note> { midi.notes.iter().filter(|n| n.id == note).cloned().collect() };
        let start = ink.min(stacks.own);
        let ink = of_note(&self.ink_of(&stacks, start));
        let results = self.engine.mirror.map.stacks();
        let mut before = ink.clone();
        let mut steps = Vec::new();
        for (at, entry) in stacks.entries.iter().enumerate().skip(start).filter(|(_, m)| m.is_on()) {
            let after =
                of_note(&results.read(&self.doc.kinds.modifiers, &stacks.entries, at + 1, stacks.source.clone()).result);
            if after != before {
                let lane = at >= stacks.own;
                let entry_place = if lane { at - stacks.own } else { at } + 1;
                steps.push(Step { entry: entry_place, lane, kind: entry.kind.to_string(), notes: after.clone() });
            }
            before = after;
        }
        Ok(Trace { ink: ink.into_iter().next(), steps })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;
    use serde_json::{Value, json};

    use super::*;
    use crate::session::ClipOpts;
    use crate::session::document::PartOpts;

    /// A synced session on the null backend with one clip `riff`: C4 at 0
    /// (id 1), E4 at 1.1 (id 2) and G9 at 2 (id 3), with `modifiers`.
    fn with_clip(modifiers: Value) -> (Session, Id) {
        let notes = json!([
            { "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 100, "id": 1 },
            { "start": 1.1, "length": 0.5, "pitch": 64, "velocity": 100, "id": 2 },
            { "start": 2.0, "length": 1.0, "pitch": 125, "velocity": 100, "id": 3 },
        ]);
        with_notes(notes, modifiers)
    }

    /// A synced session on the null backend with one clip `riff` of
    /// `notes`, with `modifiers`, and the extension kind `octaver`.
    pub(crate) fn with_notes(notes: Value, modifiers: Value) -> (Session, Id) {
        let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
        session.doc.kinds.put("modifier", "octaver", Some(json!({ "title": "Octaver" })), Some("octaves".into())).unwrap();
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        let opts: ClipOpts = serde_json::from_value(json!({
            "name": "riff",
            "length": 4.0,
            "notes": notes,
            "modifiers": modifiers,
        }))
        .unwrap();
        let id = session.doc.clip_add(part, opts, None, |_| Ok(0.0)).unwrap();
        session.flush();
        (session, id)
    }

    fn all() -> NoteRange {
        NoteRange::default()
    }

    /// Each note as (id, start, pitch, velocity).
    fn rows(notes: &[Note]) -> Vec<(u64, f64, u8, u8)> {
        notes.iter().map(|n| (n.id, n.start, n.pitch, n.velocity.0)).collect()
    }

    #[test]
    fn a_clip_with_no_stack_plays_its_notes_and_nothing_is_moved_made_or_dropped() {
        let (session, id) = with_clip(json!([]));
        let played = session.clip_played(id, &all(), 0).unwrap();
        assert!(!played.changes);
        assert_eq!(rows(&played.notes), [(1, 0.0, 60, 100), (2, 1.1, 64, 100), (3, 2.0, 125, 100)]);
        assert_eq!((played.moved, played.made, played.dropped), (vec![false; 3], vec![false; 3], vec![]));
    }

    #[test]
    fn a_quantize_moves_the_note_off_the_grid_and_a_transpose_in_the_ink_moves_nothing() {
        let (session, id) = with_clip(json!([
            { "kind": "transpose", "params": { "semitones": 3 } },
            { "kind": "quantize", "params": { "grid": 1.0 } },
        ]));
        let played = session.clip_played(id, &all(), 1).unwrap();
        assert_eq!(rows(&played.notes), [(1, 0.0, 63, 100), (2, 1.0, 67, 100)], "125 + 3 does not play");
        assert_eq!(played.moved, [false, true], "only the E4 off the grid moved");
        assert_eq!(played.dropped, [] as [u64; 0], "the ink drops G9 too, so the stack does not");

        let source = session.clip_played(id, &all(), 0).unwrap();
        assert_eq!(source.moved, [true, true], "against the notes, the transpose moves each note");
        assert_eq!(source.dropped, [3], "the transpose drops G9");
    }

    #[test]
    fn a_chance_of_none_drops_each_note_and_a_range_keeps_the_dropped_notes_that_sound_in_it() {
        let (session, id) = with_clip(json!([{ "kind": "chance", "params": { "percent": 0 } }]));
        let played = session.clip_played(id, &all(), 0).unwrap();
        assert!(played.notes.is_empty(), "a chance of 0 plays no note");
        assert_eq!(played.dropped, [1, 2, 3]);
        let range = NoteRange { from: Some(1.0), to: Some(1.5), ..NoteRange::default() };
        assert_eq!(session.clip_played(id, &range, 0).unwrap().dropped, [2], "only E4 sounds from 1 to 1.5");
    }

    #[test]
    fn an_arpeggio_makes_notes_with_the_id_of_their_note_and_the_trace_names_the_entry() {
        let chord = json!([
            { "start": 0.0, "length": 0.5, "pitch": 60, "velocity": 100, "id": 1 },
            { "start": 0.0, "length": 0.5, "pitch": 64, "velocity": 100, "id": 2 },
        ]);
        let (session, id) = with_notes(chord, json!([
            { "kind": "velocity", "params": { "add": -10 } },
            { "kind": "arpeggiate", "params": { "step": 0.125, "mode": "up" } },
        ]));
        let played = session.clip_played(id, &all(), 1).unwrap();
        assert_eq!(rows(&played.notes), [(1, 0.0, 60, 90), (2, 0.125, 64, 90), (1, 0.25, 60, 90), (2, 0.375, 64, 90)]);
        assert_eq!(played.made, [false, false, true, true], "the first note of each id continues its ink note");
        assert_eq!(played.moved, [true, true, true, true], "each is shorter than its ink note, and E4 starts later");

        let trace = session.clip_played_note(id, 1, 1).unwrap();
        assert_eq!(trace.ink.as_ref().map(|n| n.velocity.0), Some(90), "the ink has the velocity change");
        assert_eq!(
            trace.steps.iter().map(|s| (s.entry, s.lane, s.kind.as_str())).collect::<Vec<_>>(),
            [(2, false, "arpeggiate")]
        );
        assert_eq!(session.clip_played_note(id, 9, 0).unwrap_err().to_string(), format!("clip {id} has no note 9"));
    }

    #[test]
    fn an_entry_of_an_extension_that_has_not_run_passes_its_notes_through_and_says_so() {
        let (session, id) = with_clip(json!([{ "kind": "octaver" }, { "kind": "waits.for" }]));
        let played = session.clip_played(id, &all(), 0).unwrap();
        assert_eq!(rows(&played.notes), [(1, 0.0, 60, 100), (2, 1.1, 64, 100), (3, 2.0, 125, 100)]);
        assert_eq!(
            played.waits,
            ["modifier 1: `octaver` has not run yet", "modifier 2: `waits.for` waits: no extension that is loaded defines it"]
        );
    }

    #[test]
    fn an_entry_that_cannot_run_is_named_also_after_the_sync_kept_the_result_past_it() {
        let (session, id) = with_clip(json!([{ "kind": "waits.for" }, { "kind": "transpose", "params": { "semitones": 1 } }]));
        let played = session.clip_played(id, &all(), 0).unwrap();
        assert_eq!(rows(&played.notes)[0], (1, 0.0, 61, 100));
        assert_eq!(played.waits, ["modifier 1: `waits.for` waits: no extension that is loaded defines it"]);
    }

    #[test]
    fn a_change_of_the_stack_changes_the_key() {
        let (mut session, id) = with_clip(json!([{ "kind": "transpose", "params": { "semitones": 1 } }]));
        let before = session.clip_played(id, &all(), 0).unwrap().key;
        let patch: crate::session::ClipPatch =
            serde_json::from_value(json!({ "modifiers": [{ "kind": "transpose", "params": { "semitones": 2 } }] })).unwrap();
        session.clip_patch(id, patch).unwrap();
        session.flush();
        assert_ne!(session.clip_played(id, &all(), 0).unwrap().key, before);
    }
}
