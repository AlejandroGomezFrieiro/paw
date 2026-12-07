use super::*;

/// A place of the arrange view at a beat, in the song.
fn at(beat: f64) -> JumpPlace {
    JumpPlace { beat: Some(beat), ..JumpPlace::default() }
}

#[derive(Clone, Copy)]
enum Op {
    /// The cursor jumps from the beat.
    Push(f64),
    /// `<C-o>` (steps back) or `<C-i>` (steps forward when negative) with
    /// the cursor at the beat.
    Walk(i64, f64),
    /// `''` with the cursor at the beat.
    Swap(f64),
}

/// Run `ops` on an empty list: the beat that each walk or swap goes to,
/// and the beats of the list at the end.
fn run(ops: &[Op]) -> (Vec<Option<f64>>, Vec<f64>) {
    let mut list = JumpList::default();
    let mut went = Vec::new();
    for &op in ops {
        match op {
            Op::Push(beat) => list.push(at(beat)),
            Op::Walk(steps, here) => {
                let here = at(here);
                went.push(list.plan(steps, &here).map(|walk| list.walk(walk, here)).and_then(|place| place.beat));
            }
            Op::Swap(here) => went.push(list.swap_last(at(here)).and_then(|place| place.beat)),
        }
    }
    (went, list.places().iter().filter_map(|place| place.beat).collect())
}

/// A row of a table: its name, the steps on a list, where each walk or
/// swap goes, and the beats of the list after them.
type Row = (&'static str, &'static [Op], &'static [Option<f64>], &'static [f64]);

/// Each row: the steps on a list, where each walk or swap goes, and the
/// list after them, as `<C-o>`, `<C-i>` and `''` of Vim give them.
#[test]
fn a_walk_of_the_jump_list_goes_where_vim_goes() {
    use Op::{Push, Swap, Walk};
    let rows: [Row; 10] = [
        ("an empty list goes nowhere", &[Walk(1, 9.0), Swap(9.0)], &[None, None], &[]),
        ("the first step back adds the cursor", &[Push(1.0), Push(2.0), Walk(1, 9.0)], &[Some(2.0)], &[1.0, 2.0, 9.0]),
        ("a count goes that many back", &[Push(1.0), Push(2.0), Walk(2, 9.0)], &[Some(1.0)], &[1.0, 2.0, 9.0]),
        ("a walk stops at the oldest place", &[Push(1.0), Push(2.0), Walk(5, 9.0)], &[Some(1.0)], &[1.0, 2.0, 9.0]),
        ("the cursor on the last place is not added", &[Push(1.0), Push(2.0), Walk(1, 2.0)], &[Some(1.0)], &[1.0, 2.0]),
        ("a step forward comes back", &[Push(1.0), Push(2.0), Walk(2, 9.0), Walk(-1, 1.0)], &[Some(1.0), Some(2.0)], &[1.0, 2.0, 9.0]),
        ("a jump in a walk drops the places after it", &[Push(1.0), Push(2.0), Walk(2, 9.0), Push(5.0)], &[Some(1.0)], &[1.0, 5.0]),
        ("the same place twice is kept once", &[Push(1.0), Push(1.0)], &[], &[1.0]),
        ("'' goes to the last place, which the cursor takes", &[Push(1.0), Push(2.0), Swap(9.0)], &[Some(2.0)], &[1.0, 9.0]),
        ("'' ends a walk", &[Push(1.0), Push(2.0), Walk(1, 9.0), Swap(4.0), Walk(1, 3.0)], &[Some(2.0), Some(9.0), Some(4.0)], &[1.0, 2.0, 4.0, 3.0]),
    ];
    for (name, ops, went, list) in rows {
        assert_eq!(run(ops), (went.to_vec(), list.to_vec()), "{name}");
    }
}

#[test]
fn a_list_keeps_the_newest_hundred_places() {
    let ops: Vec<Op> = (0..=100).map(|beat| Op::Push(f64::from(beat))).collect();
    let (_, list) = run(&ops);
    assert_eq!((list.len(), list.first().copied()), (100, Some(1.0)), "the oldest place went");
}
