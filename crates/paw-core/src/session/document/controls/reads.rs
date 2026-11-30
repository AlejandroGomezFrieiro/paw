//! The moves of a clip as Lua last read them, so that the next read gives
//! only what changed.
//!
//! A view keeps the moves of a long clip and the owner of each move. After
//! an edit, a read of all of them again costs more than a frame has. The
//! kernel keeps a copy of what it gave for each clip, with a token. A read
//! with that token gives the changes since then: the moves from the first
//! one that changed to the last one that changed, and the moves outside
//! them that have a new owner. The copy compares the moves themselves, so
//! the changes are correct after any edit: an undo, a redo, a take step,
//! an edit of another view or of an extension.

use std::collections::HashMap;

use serde::Serialize;

use crate::model::{Control, Id};

/// The clips that keep a copy. A read of a clip with no copy gives all its
/// moves, so the oldest copy can go.
const KEPT: usize = 16;

/// What Lua last read of the moves of one clip.
struct Given {
    token: u64,
    controls: Vec<Control>,
    owners: Vec<u64>,
}

/// The copies of what each clip gave, for [`Reads::read`].
#[derive(Default)]
pub(crate) struct Reads {
    last: u64,
    given: HashMap<Id, Given>,
}

/// The changes since a read: in the list of that read, the `removed` moves
/// from the place `from` (from 1) are now the moves `added`. `owners` gives
/// the id of the note that owns each move of `added` (0 for none), and
/// `places` and `ids` the new owner of each other move whose owner changed,
/// by its place in the new list. With `full`, the read gives all the moves:
/// `added` is the list.
#[derive(Debug, PartialEq, Serialize)]
pub(crate) struct ControlChanges<'a> {
    pub token: u64,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub full: bool,
    pub from: usize,
    pub removed: usize,
    pub added: &'a [Control],
    pub owners: &'a [u64],
    pub places: Vec<usize>,
    pub ids: Vec<u64>,
}

/// The places of the old and the new list that are not the same: the
/// moves before `first` are the same in both, and so are the moves after
/// `old_end` in the old list and after `new_end` in the new list.
#[derive(Debug, PartialEq)]
struct Span {
    first: usize,
    old_end: usize,
    new_end: usize,
}

fn span(old: &[Control], new: &[Control]) -> Span {
    let first = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let same_at_end = old[first..].iter().rev().zip(new[first..].iter().rev()).take_while(|(a, b)| a == b).count();
    Span { first, old_end: old.len() - same_at_end, new_end: new.len() - same_at_end }
}

impl Reads {
    /// The changes of the moves `controls` of the clip `id`, with the owner
    /// of each in `owners`, since the read that gave `token`. All the moves
    /// when `token` is not the token of the last read of the clip.
    pub(crate) fn read<'a>(&mut self, id: Id, token: Option<u64>, controls: &'a [Control], owners: &'a [u64]) -> ControlChanges<'a> {
        self.last += 1;
        let given = Given { token: self.last, controls: controls.to_vec(), owners: owners.to_vec() };
        let before = self.given.insert(id, given).filter(|old| Some(old.token) == token);
        self.forget_the_oldest();
        let Some(old) = before else {
            return ControlChanges {
                token: self.last,
                full: true,
                from: 1,
                removed: 0,
                added: controls,
                owners,
                places: Vec::new(),
                ids: Vec::new(),
            };
        };
        let span = span(&old.controls, controls);
        let (mut places, mut ids) = (Vec::new(), Vec::new());
        let outside = (0..span.first).map(|place| (place, place)).chain((span.new_end..controls.len()).map(|place| (place, place - span.new_end + span.old_end)));
        for (new, was) in outside {
            if owners[new] != old.owners[was] {
                places.push(new + 1);
                ids.push(owners[new]);
            }
        }
        ControlChanges {
            token: self.last,
            full: false,
            from: span.first + 1,
            removed: span.old_end - span.first,
            added: &controls[span.first..span.new_end],
            owners: &owners[span.first..span.new_end],
            places,
            ids,
        }
    }

    fn forget_the_oldest(&mut self) {
        if self.given.len() > KEPT
            && let Some(oldest) = self.given.iter().min_by_key(|(_, g)| g.token).map(|(id, _)| *id)
        {
            self.given.remove(&oldest);
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn moves(values: &[f64]) -> Vec<Control> {
        values
            .iter()
            .enumerate()
            .map(|(i, v)| serde_json::from_value(json!({ "start": i as f64, "type": "cc", "number": 1, "value": v })).unwrap())
            .collect()
    }

    /// The list that Lua keeps, patched with `changes` as Lua does it.
    fn patched(mut list: Vec<Control>, mut owners: Vec<u64>, changes: &ControlChanges) -> (Vec<Control>, Vec<u64>) {
        if changes.full {
            return (changes.added.to_vec(), changes.owners.to_vec());
        }
        let from = changes.from - 1;
        list.splice(from..from + changes.removed, changes.added.iter().cloned());
        owners.splice(from..from + changes.removed, changes.owners.iter().copied());
        for (place, id) in changes.places.iter().zip(&changes.ids) {
            owners[place - 1] = *id;
        }
        (list, owners)
    }

    #[test]
    fn a_first_read_gives_every_move() {
        let mut reads = Reads::default();
        let all = moves(&[0.1, 0.2]);
        let changes = reads.read(4, None, &all, &[0, 7]);
        assert!(changes.full, "no read before");
        assert_eq!((changes.added, changes.owners), (all.as_slice(), [0, 7].as_slice()), "every move and owner");
    }

    #[test]
    fn a_read_after_a_change_gives_only_the_moves_between_the_first_and_the_last_change() {
        let mut reads = Reads::default();
        let old = moves(&[0.1, 0.2, 0.3, 0.4, 0.5]);
        let token = reads.read(4, None, &old, &[1, 1, 2, 2, 3]).token;
        let new = moves(&[0.1, 0.9, 0.8, 0.4, 0.5, 0.6]);
        let owners = [1, 1, 2, 5, 3, 3];
        let changes = reads.read(4, Some(token), &new, &owners);
        assert_eq!((changes.full, changes.from, changes.removed), (false, 2, 4), "places 2 to 5 of the old list");
        assert_eq!(changes.added, &new[1..6], "the moves from place 2 to the end");
        assert_eq!((changes.places.as_slice(), changes.ids.as_slice()), ([].as_slice(), [].as_slice()), "no owner outside");
        assert_eq!(patched(old, vec![1, 1, 2, 2, 3], &changes), (new, owners.to_vec()), "the patched list is the new list");
    }

    #[test]
    fn a_new_owner_of_a_move_that_did_not_change_is_given_by_its_place() {
        let mut reads = Reads::default();
        let all = moves(&[0.1, 0.2, 0.3]);
        let token = reads.read(4, None, &all, &[1, 2, 2]).token;
        let changes = reads.read(4, Some(token), &all, &[1, 3, 2]);
        assert_eq!((changes.from, changes.removed, changes.added.len()), (4, 0, 0), "no move changed");
        assert_eq!((changes.places, changes.ids), (vec![2], vec![3]), "the move at place 2 has the note 3 now");
    }

    #[test]
    fn a_token_that_is_not_the_last_read_of_the_clip_gives_every_move() {
        let mut reads = Reads::default();
        let all = moves(&[0.1]);
        let first = reads.read(4, None, &all, &[0]).token;
        reads.read(4, None, &all, &[0]);
        assert!(reads.read(4, Some(first), &all, &[0]).full, "another read came between");
        let other = reads.read(5, None, &all, &[0]).token;
        assert!(reads.read(4, Some(other), &all, &[0]).full, "the token of another clip");
    }

    #[test]
    fn the_oldest_copy_goes_when_too_many_clips_keep_one() {
        let mut reads = Reads::default();
        let all = moves(&[0.1]);
        let first = reads.read(0, None, &all, &[0]).token;
        for id in 1..=KEPT as Id {
            reads.read(id, None, &all, &[0]);
        }
        assert!(reads.read(0, Some(first), &all, &[0]).full, "the copy of the first clip went");
        assert_eq!(reads.given.len(), KEPT, "at most this many copies");
    }
}
