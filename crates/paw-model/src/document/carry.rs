//! A note's own controllers go with the note.
//!
//! MIDI 2.0 gives a note controllers of its own: its pitch bend, its
//! pressure, its registered and assignable controllers. A clip keeps them
//! in its list of moves, each with the `key` of its note. A move belongs to
//! the note on its key that sounds at its start, and of two such notes to
//! the one that started last ([`owners`]). An edit of the notes keeps
//! that link: a note that moves in time or to another key takes its moves
//! with it, and a note that goes takes its moves away. Each edit of notes
//! calls [`carry`] with the notes before and after it, so every operator,
//! command and extension gets the rule.

use std::collections::{HashMap, HashSet};

pub(crate) use crate::model::owners;
use crate::model::{Control, Note, Notes};
use paw_types::tempo::EPS;

/// Whether no note changed its id, start or key, and none came or went.
fn same_places(before: &Notes, after: &Notes) -> bool {
    before.len() == after.len()
        && before
            .iter()
            .zip(after.iter())
            .all(|(a, b)| a.id == b.id && a.pitch == b.pitch && (a.start - b.start).abs() <= EPS)
}

/// The owner in `after` of each move of `controls` at one of `places`, by
/// its place in `controls`. Only these moves are looked at, so a change that
/// loses a note does not find the owners of all the moves again.
fn owners_at<'a>(after: &'a Notes, controls: &[Control], places: &HashSet<usize>) -> HashMap<usize, &'a Note> {
    let mut at: Vec<usize> = places.iter().copied().collect();
    at.sort_unstable();
    let picked: Vec<Control> = at.iter().map(|&place| controls[place].clone()).collect();
    owners(after, &picked).into_iter().map(|(i, note)| (at[i], note)).collect()
}

/// Give the moves of each note of `before` to the same note in `after`
/// (by its id): moved by the change of its start, on its new key. The
/// moves of a note that is not in `after` go, unless a note of `after`
/// owns them by the same rule (a list sent back without ids). Moves that
/// no note owned stay as they are. Returns whether `controls` changed.
pub(crate) fn carry(before: &Notes, after: &Notes, controls: &mut Vec<Control>) -> bool {
    if !controls.iter().any(|c| c.key.is_some()) || before.same_runs(after) || same_places(before, after) {
        return false;
    }
    let owners = owners(before, controls);
    if owners.is_empty() {
        return false;
    }
    let ids: HashSet<u64> = owners.values().map(|o| o.id).collect();
    let mut now: HashMap<u64, &Note> = HashMap::with_capacity(ids.len());
    for note in after.iter().filter(|n| ids.contains(&n.id)) {
        now.entry(note.id).or_insert(note);
    }
    let lost: HashSet<usize> = owners.iter().filter(|(_, o)| !now.contains_key(&o.id)).map(|(&place, _)| place).collect();
    let again = if lost.is_empty() { HashMap::new() } else { owners_at(after, controls, &lost) };
    let mut changed = false;
    let mut kept = Vec::with_capacity(controls.len());
    for (place, mut c) in controls.drain(..).enumerate() {
        let Some(owner) = owners.get(&place) else {
            kept.push(c);
            continue;
        };
        match now.get(&owner.id) {
            Some(note) => {
                if (note.start - owner.start).abs() > EPS || note.pitch != owner.pitch {
                    c.start += note.start - owner.start;
                    c.key = Some(note.pitch);
                    changed = true;
                }
                kept.push(c);
            }
            None if again.contains_key(&place) => kept.push(c),
            None => changed = true,
        }
    }
    if changed {
        kept.sort_by(|a, b| a.start.total_cmp(&b.start));
    }
    *controls = kept;
    changed
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn notes(list: serde_json::Value) -> Notes {
        let list: Vec<Note> = serde_json::from_value(list).unwrap();
        let mut notes = Notes::new();
        notes.assign(list);
        notes
    }

    fn bend(start: f64, key: u8, value: f64) -> Control {
        serde_json::from_value(json!({ "start": start, "type": "bend", "key": key, "value": value })).unwrap()
    }

    /// Each move as (start, key, value).
    fn moves(controls: &[Control]) -> Vec<(f64, Option<u8>, f64)> {
        controls.iter().map(|c| (c.start, c.key, c.value)).collect()
    }

    /// C4 at 0 for a beat (id 1) with a bend at 0.5, and E4 at 2 (id 2).
    fn before() -> (Notes, Vec<Control>) {
        let notes = notes(json!([
            { "start": 0.0, "length": 1.0, "pitch": 60, "id": 1 },
            { "start": 2.0, "length": 1.0, "pitch": 64, "id": 2 },
        ]));
        (notes, vec![bend(0.5, 60, 0.25)])
    }

    fn check(after: serde_json::Value, want: &[(f64, Option<u8>, f64)], what: &str) {
        let (before, mut controls) = before();
        carry(&before, &notes(after), &mut controls);
        assert_eq!(moves(&controls), want, "{what}");
    }

    #[test]
    fn a_note_takes_its_own_moves_where_it_goes() {
        check(
            json!([{ "start": 2.0, "length": 1.0, "pitch": 64, "id": 2 }, { "start": 3.0, "length": 1.0, "pitch": 62, "id": 1 }]),
            &[(3.5, Some(62), 0.25)],
            "C4 moved to D4 at beat 3",
        );
        check(
            json!([{ "start": 0.0, "length": 0.25, "pitch": 60, "id": 1 }, { "start": 2.0, "length": 1.0, "pitch": 64, "id": 2 }]),
            &[(0.5, Some(60), 0.25)],
            "a shorter note keeps its moves where they are",
        );
    }

    #[test]
    fn a_note_that_goes_takes_its_moves_away() {
        check(json!([{ "start": 2.0, "length": 1.0, "pitch": 64, "id": 2 }]), &[], "C4 removed");
        check(
            json!([{ "start": 0.0, "length": 1.0, "pitch": 60 }, { "start": 2.0, "length": 1.0, "pitch": 64, "id": 2 }]),
            &[(0.5, Some(60), 0.25)],
            "the same note sent back without its id keeps the moves",
        );
    }

    #[test]
    fn moves_of_no_note_and_of_the_channel_stay() {
        let (before, mut controls) = before();
        let channel: Control = serde_json::from_value(json!({ "start": 0.5, "type": "cc", "number": 1, "value": 0.5 })).unwrap();
        controls.push(channel);
        controls.push(bend(1.0, 60, 0.5));
        let after = notes(json!([{ "start": 2.0, "length": 1.0, "pitch": 64, "id": 2 }, { "start": 4.0, "length": 1.0, "pitch": 60, "id": 1 }]));
        assert!(carry(&before, &after, &mut controls));
        assert_eq!(
            moves(&controls),
            [(0.5, None, 0.5), (1.0, Some(60), 0.5), (4.5, Some(60), 0.25)],
            "the controller of the channel and the bend at the note's end stay; the note's own bend moves"
        );
    }

    #[test]
    fn of_two_notes_on_a_key_the_one_that_started_last_owns_the_move() {
        let before = notes(json!([
            { "start": 0.0, "length": 2.0, "pitch": 60, "id": 1 },
            { "start": 1.0, "length": 2.0, "pitch": 60, "id": 2 },
        ]));
        let moves = [bend(0.5, 60, 0.1), bend(1.5, 60, 0.2), bend(2.5, 60, 0.3)];
        let owned: Vec<(usize, u64)> = {
            let mut o: Vec<(usize, u64)> = owners(&before, &moves).into_iter().map(|(p, n)| (p, n.id)).collect();
            o.sort();
            o
        };
        assert_eq!(owned, [(0, 1), (1, 2), (2, 2)], "the move at 1.5 is the second note's, which started last");
    }

    #[test]
    fn the_owners_after_an_edit_are_found_for_the_moves_of_lost_notes_only() {
        let after = notes(json!([
            { "start": 0.0, "length": 2.0, "pitch": 60, "id": 1 },
            { "start": 1.0, "length": 2.0, "pitch": 60, "id": 2 },
        ]));
        let controls = [bend(0.5, 60, 0.1), bend(0.75, 60, 0.1), bend(1.5, 60, 0.2), bend(2.5, 60, 0.3)];
        let places: HashSet<usize> = [0, 3].into();
        let mut found: Vec<(usize, u64)> = owners_at(&after, &controls, &places).into_iter().map(|(p, n)| (p, n.id)).collect();
        found.sort();
        assert_eq!(found, [(0, 1), (3, 2)], "only the asked places, at their places in the whole list");
    }

    #[test]
    fn a_lost_note_hands_its_moves_to_the_note_that_owns_them_now() {
        let (before, mut controls) = before();
        controls.push(bend(0.75, 60, 0.5));
        let after = notes(json!([{ "start": 0.0, "length": 1.0, "pitch": 60 }, { "start": 2.0, "length": 1.0, "pitch": 64, "id": 2 }]));
        assert!(!carry(&before, &after, &mut controls), "the note came back without its id: nothing moves");
        assert_eq!(moves(&controls), [(0.5, Some(60), 0.25), (0.75, Some(60), 0.5)], "both moves stay");
    }
}
