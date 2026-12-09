//! What the piano roll shows of the modifier stacks of the clips that it
//! edits (`paw/views/pianoroll_stack.tl`): the notes that play where they
//! differ from the ink, the ink notes that the stacks drop, and the notes
//! that play at another start or velocity, for the ticks of the velocity
//! lane. Also the own pitch bend of each note, which the roll shows at its
//! end (`paw.roll_draw.bend_of`).

use anyhow::Result;
use rustc_hash::{FxHashMap, FxHashSet};
use schemars::JsonSchema;
use serde::Deserialize;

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
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Plays {
    /// The notes of what plays that the look shows, in beats of the clip.
    pub ghosts: Vec<Note>,
    /// The ids of the ink notes that play no note.
    pub dropped: FxHashSet<u64>,
    /// The notes that play at another start or velocity than their ink
    /// note, or that an entry made.
    pub velocities: Vec<Note>,
}

impl Plays {
    /// The velocity that the ink note `note` plays at its own start, when
    /// the stacks change it there.
    pub(crate) fn velocity_of(&self, note: &Note) -> Option<u8> {
        self.velocities.iter().find(|n| n.id == note.id && (n.start - note.start).abs() < EPS).map(|n| n.velocity.0)
    }
}

impl Session {
    /// What the MIDI clip `id` plays from the beat `from` to the beat `to`
    /// of the clip beside its ink, the notes through the first `ink`
    /// entries of its stack, as the look `look` shows it.
    pub(crate) fn roll_plays(&self, id: Id, ink: usize, (from, to): (f64, f64), look: StackLook) -> Result<Plays> {
        let range = NoteRange { from: Some(from), to: Some(to), low: None, high: None };
        let played = self.clip_played(id, &range, ink)?;
        let own: FxHashMap<u64, &Note> = self.doc.clip_notes_in(id, &range)?.into_iter().map(|(_, note)| (note.id, note)).collect();
        let shows = |i: usize| look == StackLook::Played || played.moved[i] || played.made[i];
        let ghosts = played.notes.iter().enumerate().filter(|&(i, _)| shows(i)).map(|(_, note)| note.clone()).collect();
        let velocities = played
            .notes
            .iter()
            .enumerate()
            .filter(|&(i, note)| {
                let ink = (!played.made[i]).then(|| own.get(&note.id)).flatten();
                !ink.is_some_and(|ink| (ink.start - note.start).abs() < EPS && ink.velocity == note.velocity)
            })
            .map(|(_, note)| note.clone())
            .collect();
        Ok(Plays { ghosts, dropped: played.dropped.into_iter().collect(), velocities })
    }
}

/// The own pitch bend of each note of `notes` that has one: whether it
/// ends up (true) or down. A note owns the bends with its key that start
/// in it and that `owners` (the id of the note of each move of
/// `controls`) gives to it. The last of them gives the end of the bend,
/// and a bend that ends at 0 shows nothing.
pub(crate) fn bends(notes: &[Note], controls: &[Control], owners: &[u64]) -> FxHashMap<u64, bool> {
    let own: Vec<(&Control, u64)> = controls.iter().zip(owners.iter().copied()).filter(|(control, owner)| control.what == ControlKind::Bend && control.key.is_some() && *owner != 0).collect();
    if own.is_empty() {
        return FxHashMap::default();
    }
    let end_of = |note: &Note| {
        let finish = note.start + note.length - EPS;
        let mut mine = own.iter().filter(|(control, owner)| *owner == note.id && control.key == Some(note.pitch) && control.start >= note.start - EPS && control.start < finish);
        mine.next_back().map(|(control, _)| control.value).filter(|last| last.abs() > EPS)
    };
    notes.iter().filter_map(|note| Some((note.id, end_of(note)? > 0.0))).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::session::played::tests::with_notes;
    use super::*;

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
        let starts = |list: &[Note]| list.iter().map(|n| (n.id, n.start, n.velocity.0)).collect::<Vec<_>>();
        let both = session.roll_plays(id, 0, (0.0, 4.0), StackLook::NotesAndPlayed).expect("what plays");
        assert_eq!(starts(&both.ghosts), [(2, 1.0, 120)], "the notes and what plays: only the note that moved");
        assert_eq!(both.dropped, [3].into_iter().collect(), "the range drops the note over 80");
        assert_eq!(starts(&both.velocities), [(1, 0.0, 120), (2, 1.0, 120)], "each note plays at another velocity");
        let ink = session.doc.clip_notes_in(id, &NoteRange::default()).expect("the notes");
        assert_eq!((both.velocity_of(ink[0].1), both.velocity_of(ink[1].1)), (Some(120), None), "the velocity at the start of the note");
        let played = session.roll_plays(id, 0, (0.0, 4.0), StackLook::Played).expect("what plays");
        assert_eq!(starts(&played.ghosts), [(1, 0.0, 120), (2, 1.0, 120)], "only what plays: each note that plays");
        let Err(error) = session.roll_plays(id + 99, 0, (0.0, 4.0), StackLook::Played) else { panic!("a clip that is not there plays") };
        assert!(error.to_string().starts_with("no clip"), "{error}");
    }

    fn note(id: u64, start: f64, pitch: u8) -> Note {
        serde_json::from_value(serde_json::json!({ "id": id, "start": start, "length": 1.0, "pitch": pitch })).expect("a note")
    }

    fn bend(start: f64, value: f64, key: u8) -> Control {
        Control { start, what: ControlKind::Bend, value, key: Some(key) }
    }

    #[test]
    fn a_note_shows_the_end_of_its_own_bend() {
        let notes = [note(1, 0.0, 60), note(2, 1.0, 62), note(3, 2.0, 64), note(4, 3.0, 65)];
        let controls = [
            bend(0.0, 0.0, 60),
            bend(0.5, 0.5, 60),
            bend(0.75, -0.5, 60),
            bend(1.0, -0.25, 62),
            bend(2.0, 0.5, 64),
            bend(2.5, 0.0, 64),
            bend(3.0, 0.5, 65),
            Control { start: 3.5, what: ControlKind::Bend, value: 0.5, key: None },
        ];
        let owners = [1, 1, 9, 2, 3, 3, 0, 0];
        let got = bends(&notes, &controls, &owners);
        let want: FxHashMap<u64, bool> = [(1, true), (2, false)].into_iter().collect();
        assert_eq!(got, want, "up past a bend of another note, down, back at 0, and a bend that no note owns");
    }
}
