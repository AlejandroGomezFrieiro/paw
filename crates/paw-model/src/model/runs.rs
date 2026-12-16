//! A list kept in runs that copies of the list share.
//!
//! Every edit copies what it changes, because the undo history keeps the
//! project as it was after each step. A list kept as one `Vec` would copy
//! each of its items for each item changed. Here the items are kept in runs
//! behind `Arc`. A copy of the list copies one pointer for each run, and a
//! change copies only the run it lands in. Two states of a list compare by
//! their runs first ([`Runs::changed`]), so what an edit costs depends on
//! what it changed, not on the size of the list.
//!
//! The items read as one list: [`Runs::iter`], [`Runs::get`] and indexing
//! count across the runs. `RUN` is how many items a run is made with. A run
//! grows to twice `RUN` before it is split in two. A part's clips and a MIDI
//! clip's notes use it, each with its own `RUN`.

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::mem::size_of;
use std::ops::{Index, IndexMut, Range};
use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

type Run<T> = Arc<Vec<T>>;

pub struct Runs<T, const RUN: usize> {
    runs: Vec<Run<T>>,
    /// Where each run ends: how many items come before it and in it.
    ends: Vec<usize>,
}

impl<T, const RUN: usize> Default for Runs<T, RUN> {
    fn default() -> Self {
        Self {
            runs: Vec::new(),
            ends: Vec::new(),
        }
    }
}

impl<T, const RUN: usize> Clone for Runs<T, RUN> {
    fn clone(&self) -> Self {
        Self {
            runs: self.runs.clone(),
            ends: self.ends.clone(),
        }
    }
}

/// Whether two lists of `Arc` hold the very same values in the same order.
pub(crate) fn same_shared<'a, T: 'a>(
    mut a: impl Iterator<Item = &'a Arc<T>>,
    mut b: impl Iterator<Item = &'a Arc<T>>,
) -> bool {
    loop {
        match (a.next(), b.next()) {
            (None, None) => return true,
            (Some(x), Some(y)) if Arc::ptr_eq(x, y) => {}
            _ => return false,
        }
    }
}

impl<T, const RUN: usize> Runs<T, RUN> {
    pub fn new() -> Self {
        Self::default()
    }

    fn from_runs(runs: Vec<Run<T>>) -> Self {
        let mut list = Self {
            ends: vec![0; runs.len()],
            runs,
        };
        list.reindex(0);
        list
    }

    pub fn len(&self) -> usize {
        self.ends.last().copied().unwrap_or(0)
    }

    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// The runs the items are kept in, in order: a run that two copies of
    /// the list share is the very same `Arc`.
    pub fn runs(&self) -> &[Run<T>] {
        &self.runs
    }

    /// Whether `other` is a copy of this list that no edit has changed: it
    /// holds the very same runs. Lists that are only equal are not.
    pub fn same_runs(&self, other: &Self) -> bool {
        same_shared(self.runs.iter(), other.runs.iter())
    }

    /// Count the ends again from run `from` on.
    fn reindex(&mut self, from: usize) {
        let mut end = self.start(from);
        for (run, slot) in self.runs[from..].iter().zip(&mut self.ends[from..]) {
            end += run.len();
            *slot = end;
        }
    }

    /// How many items come before run `run`.
    fn start(&self, run: usize) -> usize {
        if run == 0 { 0 } else { self.ends[run - 1] }
    }

    /// The run an item is in, and its place there.
    fn locate(&self, index: usize) -> Option<(usize, usize)> {
        let run = self.ends.partition_point(|&end| end <= index);
        (run < self.runs.len()).then(|| (run, index - self.start(run)))
    }

    pub fn get(&self, index: usize) -> Option<&T> {
        let (run, at) = self.locate(index)?;
        self.runs[run].get(at)
    }

    pub fn first(&self) -> Option<&T> {
        self.runs.first().and_then(|r| r.first())
    }

    pub fn last(&self) -> Option<&T> {
        self.runs.last().and_then(|r| r.last())
    }

    pub fn iter(&self) -> Iter<'_, T> {
        Iter {
            runs: self.runs.iter(),
            front: [].iter(),
            back: [].iter(),
            left: self.len(),
        }
    }

    /// The items in `range` of places, in order.
    pub fn range(&self, range: Range<usize>) -> std::iter::Take<Iter<'_, T>> {
        let count = range.end.min(self.len()).saturating_sub(range.start);
        let mut iter = self.iter();
        if range.start > 0 && count > 0 {
            iter.nth(range.start - 1);
        }
        iter.take(count)
    }

    /// The place of the first item `pred` is true of.
    pub fn position(&self, pred: impl FnMut(&T) -> bool) -> Option<usize> {
        self.iter().position(pred)
    }

    /// The index of the first item `pred` is false of, when it is true of
    /// every item before that and of none after, as `slice::partition_point`.
    pub fn partition_point(&self, mut pred: impl FnMut(&T) -> bool) -> usize {
        let run = self.runs.partition_point(|r| r.last().is_some_and(&mut pred));
        match self.runs.get(run) {
            Some(list) => self.start(run) + list.partition_point(pred),
            None => self.len(),
        }
    }

    /// How many runs at the start and at the end this list and `before`
    /// share, in step: found by pointer, a step for each run.
    fn shared_ends(&self, before: &Self) -> (usize, usize) {
        let (a, b) = (&before.runs, &self.runs);
        let head = a.iter().zip(b).take_while(|(x, y)| Arc::ptr_eq(x, y)).count();
        let room = a.len().min(b.len()) - head;
        let tail = a
            .iter()
            .rev()
            .zip(b.iter().rev())
            .take(room)
            .take_while(|(x, y)| Arc::ptr_eq(x, y))
            .count();
        (head, tail)
    }

    /// The places where this list and `before` (the same list in another
    /// state) may differ: every item before `.0.start`/`.1.start` is the
    /// very same in both, and so is every item from `.0.end` in `before`
    /// and `.1.end` in this list on. Found by the runs the two share, so it
    /// costs a step for each run and nothing for each item.
    pub fn changed(&self, before: &Self) -> (Range<usize>, Range<usize>) {
        let (head, tail) = self.shared_ends(before);
        let from = before.start(head);
        let old_end = before.start(before.runs.len() - tail);
        let new_end = self.start(self.runs.len() - tail);
        (from..old_end, from..new_end)
    }

    /// The runs of this list that `before` does not hold.
    pub(super) fn fresh_runs<'a>(&'a self, before: Option<&Self>) -> impl Iterator<Item = &'a Run<T>> {
        let (head, tail, shared) = match before {
            Some(before) => {
                let (head, tail) = self.shared_ends(before);
                let between = &before.runs[head..before.runs.len() - tail];
                (head, tail, between.iter().map(Arc::as_ptr).collect())
            }
            None => (0, 0, HashSet::new()),
        };
        self.runs[head..self.runs.len() - tail]
            .iter()
            .filter(move |r| !shared.contains(&Arc::as_ptr(r)))
    }

    /// About how many bytes the list of runs itself holds.
    pub(super) fn list_weight(&self) -> usize {
        self.runs.capacity() * size_of::<Run<T>>() + self.ends.capacity() * size_of::<usize>()
    }
}

impl<T, const RUN: usize> Runs<Arc<T>, RUN> {
    /// Whether the two lists hold the very same values in the same places.
    pub fn same(&self, other: &Self) -> bool {
        let (old, new) = self.changed(other);
        old.len() == new.len() && same_shared(other.range(old), self.range(new))
    }
}

/// Runs of about `run` items each, none of them empty.
fn runs_of<T>(items: Vec<T>, run: usize) -> Vec<Run<T>> {
    let count = items.len().div_ceil(run);
    let mut left = items.len();
    let mut items = items.into_iter();
    (0..count)
        .map(|i| {
            let take = left / (count - i);
            left -= take;
            Arc::new(items.by_ref().take(take).collect())
        })
        .collect()
}

/// Add `new` after `runs`: into the last run while it has room, then in
/// runs of their own. Items added a few at a time so fill runs.
fn append<T: Clone, const RUN: usize>(runs: &mut Vec<Run<T>>, mut new: Vec<T>) {
    if let Some(last) = runs.last_mut()
        && last.len() < 2 * RUN
        && !new.is_empty()
    {
        let room = (2 * RUN - last.len()).min(new.len());
        Arc::make_mut(last).extend(new.drain(..room));
    }
    runs.extend(runs_of(new, RUN));
}

impl<T: Clone, const RUN: usize> Runs<T, RUN> {
    /// An item to change, copying its run if a copy of the list shares it.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        let (run, at) = self.locate(index)?;
        Arc::make_mut(&mut self.runs[run]).get_mut(at)
    }

    /// Every item to change: this copies every run a copy of the list
    /// shares, so changes to a few items go through [`Runs::get_mut`].
    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.runs.iter_mut().flat_map(|r| Arc::make_mut(r).iter_mut())
    }

    pub fn to_vec(&self) -> Vec<T> {
        let mut out = Vec::with_capacity(self.len());
        for run in &self.runs {
            out.extend_from_slice(run);
        }
        out
    }

    /// Put an item at `index`, moving those from there on along.
    ///
    /// # Panics
    ///
    /// When `index` is past the end, as `Vec::insert` does.
    pub fn insert(&mut self, index: usize, item: T) {
        assert!(index <= self.len(), "item {index} is past the end of {}", self.len());
        if self.runs.is_empty() {
            self.runs.push(Arc::new(vec![item]));
            self.ends.push(1);
            return;
        }
        let (run, at) = self
            .locate(index)
            .unwrap_or((self.runs.len() - 1, self.runs[self.runs.len() - 1].len()));
        let list = Arc::make_mut(&mut self.runs[run]);
        list.insert(at, item);
        if list.len() > 2 * RUN {
            let half = list.split_off(list.len() / 2);
            self.runs.insert(run + 1, Arc::new(half));
            self.ends.insert(run + 1, 0);
        }
        self.reindex(run);
    }

    pub fn push(&mut self, item: T) {
        self.insert(self.len(), item);
    }

    /// Take out the item at `index`.
    ///
    /// # Panics
    ///
    /// When there is no such item, as `Vec::remove` does.
    pub fn remove(&mut self, index: usize) -> T {
        let len = self.len();
        let (run, at) = self
            .locate(index)
            .unwrap_or_else(|| panic!("no item {index} in {len}"));
        let list = Arc::make_mut(&mut self.runs[run]);
        let item = list.remove(at);
        if list.is_empty() {
            self.runs.remove(run);
            self.ends.remove(run);
        }
        if run < self.runs.len() {
            self.reindex(run);
        }
        item
    }

    pub fn extend(&mut self, items: impl IntoIterator<Item = T>) {
        let items: Vec<T> = items.into_iter().collect();
        if items.is_empty() {
            return;
        }
        let from = self.runs.len().saturating_sub(1);
        append::<T, RUN>(&mut self.runs, items);
        self.ends.resize(self.runs.len(), 0);
        self.reindex(from);
    }

    /// Keep the items `keep` says to, asking it of each item once, in
    /// order. Runs it keeps whole stay shared.
    pub fn retain(&mut self, mut keep: impl FnMut(&T) -> bool) {
        let mut changed = false;
        for run in &mut self.runs {
            let kept: Vec<bool> = run.iter().map(&mut keep).collect();
            if kept.iter().all(|k| *k) {
                continue;
            }
            changed = true;
            let mut kept = kept.into_iter();
            Arc::make_mut(run).retain(|_| kept.next().unwrap_or(true));
        }
        if changed {
            self.runs.retain(|r| !r.is_empty());
            self.ends.truncate(self.runs.len());
            self.reindex(0);
        }
    }

    /// The items that `change` makes of each run, in runs of their own.
    /// `change` keeps the order of the items in its run, and the runs stay
    /// in order. A run that `change` empties goes.
    pub fn map_runs(&self, mut change: impl FnMut(&[T]) -> Vec<T>) -> Self {
        let runs = self.runs.iter().map(|run| change(run)).filter(|run| !run.is_empty()).map(Arc::new).collect();
        Self::from_runs(runs)
    }
}

impl<T: Clone + PartialEq, const RUN: usize> Runs<T, RUN> {
    /// Make the list `items`, keeping every run of the list before that
    /// `items` holds whole, in its order: a list sent back whole with a few
    /// items changed, added or taken out shares the runs it did not change.
    /// The items between the runs kept are made into runs of their own.
    /// Each run is looked for a little past where the run before it ended
    /// (an item added or taken out moves the rest along), and else by the
    /// `key` of its first item: `key` tells two items apart well enough to
    /// find a run that moved far.
    pub fn assign<K: Hash + Eq>(&mut self, items: Vec<T>, key: impl Fn(&T) -> K) {
        let old = std::mem::take(&mut self.runs);
        let holds = |at: usize, run: &Run<T>| items.get(at..at + run.len()) == Some(&run[..]);
        let mut kept: Vec<(usize, &Run<T>)> = Vec::new();
        let mut at = 0;
        let mut index: Option<HashMap<K, usize>> = None;
        for run in &old {
            let first = &run[0];
            let found = (at..items.len().min(at + 2 * RUN + 1))
                .find(|&i| items[i] == *first && holds(i, run))
                .or_else(|| {
                    let index = index.get_or_insert_with(|| {
                        let mut index = HashMap::with_capacity(items.len());
                        for (i, item) in items.iter().enumerate().rev() {
                            index.insert(key(item), i);
                        }
                        index
                    });
                    index.get(&key(first)).copied().filter(|&i| i >= at && holds(i, run))
                });
            if let Some(i) = found {
                kept.push((i, run));
                at = i + run.len();
            }
        }
        let mut runs: Vec<Run<T>> = Vec::with_capacity(old.len() + 2);
        let mut items = items.into_iter();
        let mut done = 0;
        for (i, run) in kept {
            append::<T, RUN>(&mut runs, items.by_ref().take(i - done).collect());
            items.by_ref().take(run.len()).for_each(drop);
            runs.push(run.clone());
            done = i + run.len();
        }
        append::<T, RUN>(&mut runs, items.collect());
        *self = Self::from_runs(runs);
    }
}

impl<T, const RUN: usize> From<Vec<T>> for Runs<T, RUN> {
    fn from(items: Vec<T>) -> Self {
        Self::from_runs(runs_of(items, RUN))
    }
}

impl<T, const RUN: usize> FromIterator<T> for Runs<T, RUN> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        Self::from(iter.into_iter().collect::<Vec<_>>())
    }
}

impl<T, const RUN: usize> Index<usize> for Runs<T, RUN> {
    type Output = T;
    fn index(&self, index: usize) -> &T {
        let len = self.len();
        self.get(index)
            .unwrap_or_else(|| panic!("no item {index} in {len}"))
    }
}

impl<T: Clone, const RUN: usize> IndexMut<usize> for Runs<T, RUN> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        let len = self.len();
        self.get_mut(index)
            .unwrap_or_else(|| panic!("no item {index} in {len}"))
    }
}

impl<T: PartialEq, const RUN: usize> PartialEq for Runs<T, RUN> {
    fn eq(&self, other: &Self) -> bool {
        self.len() == other.len() && self.iter().eq(other.iter())
    }
}

impl<T: std::fmt::Debug, const RUN: usize> std::fmt::Debug for Runs<T, RUN> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl<T: Serialize, const RUN: usize> Serialize for Runs<T, RUN> {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter())
    }
}

impl<'de, T: Deserialize<'de>, const RUN: usize> Deserialize<'de> for Runs<T, RUN> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Vec::<T>::deserialize(d).map(Self::from)
    }
}

impl<'a, T, const RUN: usize> IntoIterator for &'a Runs<T, RUN> {
    type Item = &'a T;
    type IntoIter = Iter<'a, T>;
    fn into_iter(self) -> Iter<'a, T> {
        self.iter()
    }
}

impl<'a, T: Clone, const RUN: usize> IntoIterator for &'a mut Runs<T, RUN> {
    type Item = &'a mut T;
    type IntoIter = std::iter::FlatMap<
        std::slice::IterMut<'a, Run<T>>,
        std::slice::IterMut<'a, T>,
        fn(&'a mut Run<T>) -> std::slice::IterMut<'a, T>,
    >;
    /// Every item to change, as [`Runs::iter_mut`].
    fn into_iter(self) -> Self::IntoIter {
        self.runs.iter_mut().flat_map(|r| Arc::make_mut(r).iter_mut())
    }
}

/// The items in order, across the runs.
pub struct Iter<'a, T> {
    runs: std::slice::Iter<'a, Run<T>>,
    front: std::slice::Iter<'a, T>,
    back: std::slice::Iter<'a, T>,
    left: usize,
}

impl<T> Clone for Iter<'_, T> {
    fn clone(&self) -> Self {
        Self {
            runs: self.runs.clone(),
            front: self.front.clone(),
            back: self.back.clone(),
            left: self.left,
        }
    }
}

impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<&'a T> {
        loop {
            if let Some(item) = self.front.next() {
                self.left -= 1;
                return Some(item);
            }
            match self.runs.next() {
                Some(run) => self.front = run.iter(),
                None => {
                    let item = self.back.next()?;
                    self.left -= 1;
                    return Some(item);
                }
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }

    /// Steps over whole runs without a visit to their items.
    fn nth(&mut self, mut n: usize) -> Option<&'a T> {
        while n >= self.front.len() {
            n -= self.front.len();
            self.left -= self.front.len();
            self.front = [].iter();
            match self.runs.next() {
                Some(run) => self.front = run.iter(),
                None => {
                    let skip = n.min(self.back.len());
                    self.left -= skip;
                    return self.back.nth(n).inspect(|_| self.left -= 1);
                }
            }
        }
        self.left -= n + 1;
        self.front.nth(n)
    }
}

impl<T> DoubleEndedIterator for Iter<'_, T> {
    fn next_back(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(item) = self.back.next_back() {
                self.left -= 1;
                return Some(item);
            }
            match self.runs.next_back() {
                Some(run) => self.back = run.iter(),
                None => {
                    let item = self.front.next_back()?;
                    self.left -= 1;
                    return Some(item);
                }
            }
        }
    }
}

impl<T> ExactSizeIterator for Iter<'_, T> {}

#[cfg(test)]
mod props;
#[cfg(test)]
mod tests {
    use super::*;

    type List = Runs<u32, 4>;

    fn many(count: u32) -> List {
        (0..count).collect()
    }

    /// How many runs of `a` are the very same runs as some of `b`'s.
    fn shared<T>(a: &Runs<T, 4>, b: &Runs<T, 4>) -> usize {
        a.runs.iter().filter(|r| b.runs.iter().any(|o| Arc::ptr_eq(r, o))).count()
    }

    /// An edit: what it is, the edit, and how many runs it may copy.
    type Case = (&'static str, fn(&mut List), usize);

    fn assign_with(list: &mut List, change: impl FnOnce(&mut Vec<u32>)) {
        let mut plain = list.to_vec();
        change(&mut plain);
        list.assign(plain, |v| *v);
    }

    #[test]
    fn the_runs_read_as_one_list() {
        let list = many(400);
        for at in [0u32, 3, 4, 199, 399] {
            let place = at as usize;
            assert_eq!((list.get(place), list.iter().nth(place)), (Some(&at), Some(&at)), "place {at}");
        }
        assert_eq!((list.get(400), list.iter().nth(400)), (None, None));
        let mut iter = list.iter();
        iter.nth(100);
        assert_eq!((iter.len(), iter.next_back()), (299, Some(&399)));
        assert_eq!(list.range(198..203).copied().collect::<Vec<_>>(), [198, 199, 200, 201, 202]);
        assert_eq!(list.range(398..500).count(), 2);
        assert_eq!(list.partition_point(|v| *v < 250), 250);
        assert_eq!(list.position(|v| *v == 77), Some(77));
    }

    #[test]
    fn an_edit_copies_at_most_the_runs_it_lands_in() {
        let before = many(400);
        let runs = before.runs().len();
        let cases: [Case; 8] = [
            ("a copy", |_| {}, 0),
            ("a change", |l| l[200] = 0, 1),
            ("an insert", |l| l.insert(200, 0), 1),
            ("a remove", |l| _ = l.remove(17), 1),
            ("a push", |l| l.push(0), 1),
            ("a retain", |l| l.retain(|v| *v != 300), 1),
            ("an assign of one more", |l| assign_with(l, |v| v.insert(250, 0)), 2),
            ("an assign of many in one place", |l| assign_with(l, |v| _ = v.splice(200..200, 1000..1100)), 2),
        ];
        for (what, edit, copied) in cases {
            let mut after = before.clone();
            edit(&mut after);
            assert!(shared(&after, &before) >= runs - copied, "{what}: {} of {runs} runs shared", shared(&after, &before));
        }
    }

    #[test]
    fn same_is_true_only_of_the_very_same_values() {
        let before: Runs<Arc<u32>, 4> = (0..100).map(Arc::new).collect();
        assert!(before.clone().same(&before));
        let mut after = before.clone();
        after[50] = Arc::new(50);
        assert!(!after.same(&before), "an equal value in another Arc");
    }

    #[test]
    fn items_added_one_at_a_time_through_the_whole_list_fill_runs() {
        let mut list = List::new();
        for i in 0..200 {
            assign_with(&mut list, |v| v.push(i));
        }
        assert_eq!(list.to_vec(), (0..200).collect::<Vec<_>>());
        assert!(list.runs().len() <= 200 / 4 + 1, "{} runs", list.runs().len());
    }

    #[test]
    fn a_list_is_written_and_read_as_a_plain_list() {
        let text = serde_json::to_string(&many(10)).unwrap();
        assert_eq!(text, "[0,1,2,3,4,5,6,7,8,9]");
        let back: List = serde_json::from_str(&text).unwrap();
        assert_eq!(back, many(10));
    }
}
