//! A look-up of the items of an earlier list by key, for the comparison
//! of two states of the project.

use std::sync::Arc;

use super::Id;

/// Finds the items of an earlier list by a key (an id), for a later list
/// walked in order. An edit changes a few places, so the two lists mostly
/// line up: it looks at the places after the last one found first, then
/// through the whole list, and makes a map only when many are not where
/// they were. Every edit compares states (for the undo history, the engine
/// and the change events), so this stays quick for a part of thousands of
/// clips.
pub(crate) struct ByKey<'a, T, K, F = fn(&T) -> K> {
    old: &'a [T],
    key: F,
    at: usize,
    misses: usize,
    map: Option<std::collections::HashMap<K, usize>>,
}

impl<'a, T, K: Eq + std::hash::Hash + Copy, F: Fn(&T) -> K> ByKey<'a, T, K, F> {
    pub(crate) fn new(old: &'a [T], key: F) -> Self {
        Self { old, key, at: 0, misses: 0, map: None }
    }

    /// Where the item with this key is in the earlier list.
    pub(crate) fn position(&mut self, key: K) -> Option<usize> {
        let of = &self.key;
        let near = self.at..(self.at + 4).min(self.old.len());
        let found = match near.clone().find(|&k| of(&self.old[k]) == key) {
            Some(k) => Some(k),
            None if self.map.is_none() && self.misses < 8 => {
                self.misses += 1;
                self.old.iter().position(|x| of(x) == key)
            }
            None => {
                let old = self.old;
                let map = self
                    .map
                    .get_or_insert_with(|| old.iter().enumerate().map(|(i, x)| (of(x), i)).collect());
                map.get(&key).copied()
            }
        };
        let k = found?;
        self.at = k + 1;
        Some(k)
    }

    /// The item with this key in the earlier list.
    pub(crate) fn find(&mut self, key: K) -> Option<&'a T> {
        let old = self.old;
        self.position(key).map(|k| &old[k])
    }
}

/// [`ByKey`] for lists of items with ids.
pub(crate) type ById<'a, T> = ByKey<'a, Arc<T>, Id>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_found_in_place_moved_added_and_removed() {
        let old: Vec<u64> = (1..=100).collect();
        // One removed (10), one added (500), one moved to the end (20).
        let mut new: Vec<u64> = old.iter().copied().filter(|&x| x != 10 && x != 20).collect();
        new.insert(50, 500);
        new.push(20);
        let mut by = ByKey::new(&old[..], |x: &u64| *x);
        let found: Vec<Option<usize>> = new.iter().map(|&x| by.position(x)).collect();
        for (x, at) in new.iter().zip(&found) {
            assert_eq!(*at, old.iter().position(|o| o == x), "{x}");
        }
        // Many out of place: a map is made, and still every one is found.
        let reversed: Vec<u64> = old.iter().rev().copied().collect();
        let mut by = ByKey::new(&old[..], |x: &u64| *x);
        assert!(reversed.iter().all(|&x| by.position(x) == Some(x as usize - 1)));
        assert!(by.map.is_some());
        assert_eq!(by.position(1000), None);
    }
}
