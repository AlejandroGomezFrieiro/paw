//! A list in runs acts as a `Vec` under any sequence of edits, and
//! [`Runs::changed`] covers each place where two states of it differ.

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;

use super::Runs;

/// Runs of 4 so that a few dozen items fill many runs, split and empty them.
type List = Runs<u32, 4>;

#[derive(Clone, Debug)]
enum Edit {
    Insert(Index, u32),
    Remove(Index),
    Push(u32),
    Extend(Vec<u32>),
    Set(Index, u32),
    Retain(u32),
    Assign(Index, Vec<u32>),
    Map,
}

fn edit() -> impl Strategy<Value = Edit> {
    prop_oneof![
        4 => (any::<Index>(), any::<u32>()).prop_map(|(at, v)| Edit::Insert(at, v)),
        3 => any::<Index>().prop_map(Edit::Remove),
        2 => any::<u32>().prop_map(Edit::Push),
        1 => vec(any::<u32>(), 0..20).prop_map(Edit::Extend),
        2 => (any::<Index>(), any::<u32>()).prop_map(|(at, v)| Edit::Set(at, v)),
        1 => (2u32..5).prop_map(Edit::Retain),
        1 => (any::<Index>(), vec(any::<u32>(), 0..6)).prop_map(|(at, v)| Edit::Assign(at, v)),
        1 => Just(Edit::Map),
    ]
}

fn apply(list: &mut List, plain: &mut Vec<u32>, edit: &Edit) {
    match edit {
        Edit::Insert(at, v) => {
            let at = at.index(plain.len() + 1);
            list.insert(at, *v);
            plain.insert(at, *v);
        }
        Edit::Remove(at) if !plain.is_empty() => {
            let at = at.index(plain.len());
            assert_eq!(list.remove(at), plain.remove(at));
        }
        Edit::Push(v) => {
            list.push(*v);
            plain.push(*v);
        }
        Edit::Extend(more) => {
            list.extend(more.iter().copied());
            plain.extend(more);
        }
        Edit::Set(at, v) if !plain.is_empty() => {
            let at = at.index(plain.len());
            list[at] = *v;
            plain[at] = *v;
        }
        Edit::Retain(by) => {
            list.retain(|v| v % by != 0);
            plain.retain(|v| v % by != 0);
        }
        Edit::Assign(at, new) => {
            let at = at.index(plain.len() + 1);
            plain.splice(at..at, new.iter().copied());
            list.assign(plain.clone(), |v| *v);
        }
        Edit::Map => {
            *list = list.map_runs(|run| run.iter().map(|v| v.wrapping_add(1)).collect());
            plain.iter_mut().for_each(|v| *v = v.wrapping_add(1));
        }
        Edit::Remove(_) | Edit::Set(..) => {}
    }
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn a_list_in_runs_acts_as_a_vec(start in vec(any::<u32>(), 0..40), edits in vec(edit(), 0..60)) {
        let mut list: List = start.iter().copied().collect();
        let mut plain = start;
        for edit in &edits {
            apply(&mut list, &mut plain, edit);
            prop_assert_eq!(list.to_vec(), plain.clone(), "after {:?}", edit);
            prop_assert_eq!(list.len(), plain.len());
            prop_assert!(list.runs().iter().all(|r| !r.is_empty() && r.len() <= 8), "runs of 1 to 8 after {:?}", edit);
        }
        prop_assert_eq!(list.iter().rev().copied().collect::<Vec<_>>(), plain.iter().rev().copied().collect::<Vec<_>>());
    }

    #[test]
    fn changed_covers_each_place_that_differs(start in vec(any::<u32>(), 0..80), edit in edit()) {
        let before: List = start.iter().copied().collect();
        let mut after = before.clone();
        let mut plain = start;
        apply(&mut after, &mut plain, &edit);
        let (old, new) = after.changed(&before);
        prop_assert_eq!(old.start, new.start);
        prop_assert!(before.range(0..old.start).eq(after.range(0..new.start)));
        prop_assert_eq!(before.len() - old.end, after.len() - new.end);
        prop_assert!(before.range(old.end..before.len()).eq(after.range(new.end..after.len())));
    }
}
