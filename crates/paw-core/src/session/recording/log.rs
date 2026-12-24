//! A list that only grows, and whose clone is cheap.

use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// How many items a clone copies at most.
pub(super) const CHUNK: usize = 256;

/// A list that only grows. A clone shares each full chunk with it, so the
/// clone of a long list copies fewer than [`CHUNK`] items.
#[derive(Clone, Debug)]
pub(super) struct Log<T> {
    full: Arc<Vec<Arc<[T]>>>,
    last: Vec<T>,
}

impl<T> Default for Log<T> {
    fn default() -> Self {
        Self { full: Arc::default(), last: Vec::new() }
    }
}

impl<T> Log<T> {
    pub(super) fn push(&mut self, item: T) {
        self.last.push(item);
        if self.last.len() == CHUNK {
            Arc::make_mut(&mut self.full).push(std::mem::take(&mut self.last).into());
        }
    }

    pub(super) fn len(&self) -> usize {
        self.full.len() * CHUNK + self.last.len()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = &T> {
        self.full.iter().flat_map(|chunk| chunk.iter()).chain(&self.last)
    }
}

impl<T> FromIterator<T> for Log<T> {
    fn from_iter<I: IntoIterator<Item = T>>(items: I) -> Self {
        let mut log = Self::default();
        items.into_iter().for_each(|item| log.push(item));
        log
    }
}

impl<T: Serialize> Serialize for Log<T> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.iter())
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Log<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        Vec::deserialize(deserializer).map(Self::from_iter)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    #[derive(Debug)]
    struct Counted {
        value: usize,
        copies: Rc<Cell<usize>>,
    }

    impl Clone for Counted {
        fn clone(&self) -> Self {
            self.copies.set(self.copies.get() + 1);
            Self { value: self.value, copies: self.copies.clone() }
        }
    }

    #[test]
    fn a_clone_of_a_long_log_copies_less_than_a_chunk() {
        let copies = Rc::new(Cell::new(0));
        let mut log = Log::default();
        let mut most = 0;
        for value in 0..20 * CHUNK {
            log.push(Counted { value, copies: copies.clone() });
            copies.set(0);
            let kept = log.clone();
            most = most.max(copies.get());
            assert_eq!(kept.len(), value + 1);
        }
        assert_eq!(most, CHUNK - 1);
    }

    #[test]
    fn a_clone_keeps_what_the_log_held_while_the_log_grows() {
        let mut log: Log<usize> = (0..CHUNK + 3).collect();
        let kept = log.clone();
        (0..2 * CHUNK).for_each(|item| log.push(item));
        assert!(kept.iter().copied().eq(0..CHUNK + 3), "{kept:?}");
        assert_eq!(log.len(), 3 * CHUNK + 3);
    }
}
