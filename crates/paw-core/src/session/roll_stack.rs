//! What the piano roll shows of the modifier stacks of the clips that it
//! edits (`paw/views/pianoroll_stack.tl`): the notes that play where they
//! differ from the ink, the ink notes that the stacks drop, and the notes
//! that play at another start or velocity, for the ticks of the velocity
//! lane. Also the own pitch bend of each note, which the roll shows at its
//! end (`paw.roll_draw.bend_of`).

use std::hash::{Hash, Hasher};

use anyhow::Result;
use rustc_hash::{FxHashMap, FxHasher};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::notes::NoteRange;
use super::{EPS, Session};
use crate::model::{Control, ControlKind, Id, Note};

/// How a window of the roll shows the stacks of its clips, when it shows
/// what plays: the notes and what plays behind them, or only what plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Deserialize, JsonSchema)]
#[schemars(rename = "RollStackLook")]
pub(crate) enum StackLook {
    #[serde(rename = "notes+played")]
    NotesAndPlayed,
    #[serde(rename = "played")]
    Played,
}

/// What one clip plays in the beats that a window shows, beside its ink.
#[derive(Debug, Default, PartialEq, Serialize, JsonSchema)]
#[schemars(rename = "RollPlays")]
pub(crate) struct Plays {
    /// The notes of what plays that the look shows, in beats of the clip.
    pub ghosts: Vec<Ghost>,
    /// The ids of the ink notes that play no note.
    pub dropped: Vec<u64>,
    /// The notes that play at another start or velocity than their ink
    /// note, or that an entry made.
    pub velocities: Vec<Change>,
}

/// A note of what plays that the roll shows behind the ink.
#[derive(Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(rename = "RollGhost")]
pub(crate) struct Ghost {
    pub note: Note,
    /// True when an entry made the note, as a second note of an ink note.
    pub made: bool,
    /// True when the note plays at another place than its ink note.
    pub moved: bool,
}

/// A note that plays at another start or velocity than its ink note, or
/// that an entry made.
#[derive(Debug, PartialEq, Serialize, JsonSchema)]
#[schemars(rename = "RollChange")]
pub(crate) struct Change {
    pub note: Note,
    /// True when an entry made the note.
    pub made: bool,
    /// True when the note is what the ink note plays at its own start.
    /// Then `note.velocity` is the velocity that the ink note plays.
    pub at_ink: bool,
}

impl Plays {
    /// The velocity that the ink note `id` plays at its own start, when the
    /// stacks change it there.
    pub(crate) fn velocity_of(&self, id: u64) -> Option<u8> {
        self.velocities.iter().find(|change| change.at_ink && change.note.id == id).map(|change| change.note.velocity.0)
    }
}

/// What a window asks of the plays of a clip: the beats from `from` to
/// `to` of the clip, the first `ink` entries of its stack that the roll
/// edits, and the look.
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[schemars(rename = "RollPlaysAsk")]
pub(crate) struct PlaysAsk {
    pub from: f64,
    pub to: f64,
    #[serde(default)]
    pub ink: usize,
    pub look: StackLook,
}

impl Session {
    /// A number that stays the same while what the MIDI clip `id` plays in
    /// the beats of `ask` stays the same: a window keeps the plays by it.
    pub(crate) fn plays_key(&self, id: Id, ask: PlaysAsk) -> Result<u64> {
        let mut hash = FxHasher::default();
        let generations = self.engine.mirror.map().stacks().generations();
        (generations.finished, generations.restacked, ask.from.to_bits(), ask.to.to_bits(), ask.ink, ask.look).hash(&mut hash);
        self.played_key(id)?.hash(&mut hash);
        Ok(hash.finish())
    }

    /// What the MIDI clip `id` plays in the beats of `ask` beside its ink,
    /// as the look of `ask` shows it.
    pub(crate) fn roll_plays(&self, id: Id, ask: PlaysAsk) -> Result<Plays> {
        let range = NoteRange { from: Some(ask.from), to: Some(ask.to), low: None, high: None };
        let played = self.clip_played(id, &range, ask.ink)?;
        let own: FxHashMap<u64, &Note> = self.doc.clip_notes_in(id, &range)?.into_iter().map(|(_, note)| (note.id, note)).collect();
        let mut plays = Plays { dropped: played.dropped, ..Plays::default() };
        for (at, note) in played.notes.into_iter().enumerate() {
            let (made, moved) = (played.made[at], played.moved[at]);
            let ink = (!made).then(|| own.get(&note.id)).flatten();
            let same_start = ink.is_some_and(|ink| (ink.start - note.start).abs() < EPS);
            if !ink.is_some_and(|ink| same_start && ink.velocity == note.velocity) {
                plays.velocities.push(Change { note: note.clone(), made, at_ink: same_start });
            }
            if ask.look == StackLook::Played || moved || made {
                plays.ghosts.push(Ghost { note, made, moved });
            }
        }
        Ok(plays)
    }
}

/// The own pitch bend of each note of `notes` that has one: whether it
/// ends up (true) or down. A note owns the bends with its key that start
/// in it and that `owners` (the id of the note of each move of
/// `controls`) gives to it. The last of them gives the end of the bend,
/// and a bend that ends at 0 shows nothing.
pub(crate) fn bends(notes: &[Note], controls: &[Control], owners: &[u64]) -> FxHashMap<u64, bool> {
    let mut own: FxHashMap<u64, Vec<&Control>> = FxHashMap::default();
    for (control, owner) in controls.iter().zip(owners.iter().copied()) {
        if control.what == ControlKind::Bend && control.key.is_some() && owner != 0 {
            own.entry(owner).or_default().push(control);
        }
    }
    let end_of = |note: &Note| {
        let finish = note.start + note.length - EPS;
        let mine = own.get(&note.id)?;
        let mut mine = mine.iter().filter(|control| control.key == Some(note.pitch) && control.start >= note.start - EPS && control.start < finish);
        mine.next_back().map(|control| control.value).filter(|last| last.abs() > EPS)
    };
    notes.iter().filter_map(|note| Some((note.id, end_of(note)? > 0.0))).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::session::played::tests::with_notes;
    use super::*;

    fn ask(look: StackLook) -> PlaysAsk {
        PlaysAsk { from: 0.0, to: 4.0, ink: 0, look }
    }

    #[test]
    fn a_window_shows_what_plays_where_it_differs_from_the_ink() {
        let notes = json!([
            { "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 100, "id": 1 },
            { "start": 1.2, "length": 1.0, "pitch": 64, "velocity": 100, "id": 2 },
            { "start": 2.0, "length": 1.0, "pitch": 90, "velocity": 100, "id": 3 },
        ]);
        let stack = json!([
            { "kind": "quantize", "params": { "grid": 1.0, "strength": 1 } },
            { "kind": "velocity", "params": { "add": 20 } },
            { "kind": "range", "params": { "low": 0, "high": 80, "mode": "drop" } },
        ]);
        let (session, id) = with_notes(notes, stack);
        let ghosts = |plays: &Plays| plays.ghosts.iter().map(|g| (g.note.id, g.note.start, g.note.velocity.0, g.moved)).collect::<Vec<_>>();
        let changes = |plays: &Plays| plays.velocities.iter().map(|c| (c.note.id, c.note.start, c.note.velocity.0, c.at_ink)).collect::<Vec<_>>();
        let both = session.roll_plays(id, ask(StackLook::NotesAndPlayed)).expect("what plays");
        assert_eq!(ghosts(&both), [(2, 1.0, 120, true)], "the notes and what plays: only the note that moved");
        assert_eq!(both.dropped, [3], "the range drops the note over 80");
        assert_eq!(changes(&both), [(1, 0.0, 120, true), (2, 1.0, 120, false)], "each note plays at another velocity, the second at another start");
        assert_eq!((both.velocity_of(1), both.velocity_of(2)), (Some(120), None), "the velocity at the start of the note");
        let played = session.roll_plays(id, ask(StackLook::Played)).expect("what plays");
        assert_eq!(ghosts(&played), [(1, 0.0, 120, false), (2, 1.0, 120, true)], "only what plays: each note that plays");
        let Err(error) = session.roll_plays(id + 99, ask(StackLook::Played)) else { panic!("a clip that is not there plays") };
        assert!(error.to_string().starts_with("no clip"), "{error}");
    }

    #[test]
    fn notes_that_an_entry_makes_are_ghosts_and_changes_that_belong_to_no_ink_note() {
        let chord = json!([
            { "start": 0.0, "length": 0.5, "pitch": 60, "velocity": 100, "id": 1 },
            { "start": 0.0, "length": 0.5, "pitch": 64, "velocity": 100, "id": 2 },
        ]);
        let stack = json!([{ "kind": "velocity", "params": { "add": -10 } }, { "kind": "arpeggiate", "params": { "step": 0.125, "mode": "up" } }]);
        let (session, id) = with_notes(chord, stack);
        let plays = session.roll_plays(id, ask(StackLook::NotesAndPlayed)).expect("what plays");
        let ghosts: Vec<_> = plays.ghosts.iter().map(|g| (g.note.id, g.note.start, g.made)).collect();
        assert_eq!(ghosts, [(1, 0.0, false), (2, 0.125, false), (1, 0.25, true), (2, 0.375, true)]);
        let changes: Vec<_> = plays.velocities.iter().map(|c| (c.note.id, c.note.start, c.made, c.at_ink)).collect();
        assert_eq!(changes, [(1, 0.0, false, true), (2, 0.125, false, false), (1, 0.25, true, false), (2, 0.375, true, false)]);
        assert_eq!(plays.velocity_of(1), Some(90), "the first note of an id is what the ink note plays");
    }

    #[test]
    fn a_note_that_moves_at_its_own_velocity_is_a_change_that_is_not_at_its_ink_start() {
        let (session, id) = with_notes(json!([{ "start": 1.2, "length": 1.0, "pitch": 64, "velocity": 100, "id": 2 }]), json!([{ "kind": "quantize", "params": { "grid": 1.0, "strength": 1 } }]));
        let plays = session.roll_plays(id, ask(StackLook::NotesAndPlayed)).expect("what plays");
        let changes: Vec<_> = plays.velocities.iter().map(|c| (c.note.id, c.note.start, c.made, c.at_ink)).collect();
        assert_eq!(changes, [(2, 1.0, false, false)], "a tick in the column where it plays");
        assert_eq!(plays.velocity_of(2), None);
    }

    #[test]
    fn a_made_note_at_the_start_of_its_ink_note_gives_its_velocity_to_no_ink_note() {
        let change = |velocity: u8, made: bool, at_ink: bool| Change { note: Note { velocity: crate::model::Velocity(velocity), ..note(1, 0.0, 60) }, made, at_ink };
        let plays = Plays { velocities: vec![change(40, true, false), change(90, false, true)], ..Plays::default() };
        assert_eq!(plays.velocity_of(1), Some(90), "the made note comes first and does not count");
        let only_made = Plays { velocities: vec![change(40, true, false)], ..Plays::default() };
        assert_eq!(only_made.velocity_of(1), None, "an ink note that plays as it is has no tick");
    }

    fn note(id: u64, start: f64, pitch: u8) -> Note {
        serde_json::from_value(serde_json::json!({ "id": id, "start": start, "length": 1.0, "pitch": pitch })).expect("a note")
    }

    fn bend(start: f64, value: f64, key: u8) -> Control {
        Control { start, what: ControlKind::Bend, value, key: Some(key) }
    }

    #[test]
    fn a_note_shows_the_end_of_its_own_bend() {
        let notes = [note(1, 0.0, 60), note(2, 1.0, 62), note(3, 2.0, 64), note(4, 3.0, 65), note(5, 5.0, 67), note(6, 7.0, 69)];
        let controls = [
            bend(0.0, 0.0, 60),
            bend(0.5, 0.5, 60),
            bend(0.75, -0.5, 60),
            bend(1.0, -0.25, 62),
            bend(2.0, 0.5, 64),
            bend(2.5, 0.0, 64),
            bend(3.0, 0.5, 65),
            Control { start: 3.5, what: ControlKind::Bend, value: 0.5, key: None },
            bend(5.0 + 1.0 - EPS, 0.5, 67),
            bend(7.0 + 1.0, 0.5, 69),
        ];
        let owners = [1, 1, 9, 2, 3, 3, 0, 0, 5, 6];
        let got = bends(&notes, &controls, &owners);
        let want: FxHashMap<u64, bool> = [(1, true), (2, false)].into_iter().collect();
        assert_eq!(got, want, "up past a bend of another note, down, back at 0, a bend that no note owns, and bends at the end of a note");
    }
}
