//! The combining marks of a cell: the marks of no width that a terminal
//! draws over the character of the cell (Thai vowels and tones, the virama
//! of Devanagari, a second accent in Vietnamese).
//!
//! A cell keeps the marks as a number in one table of the process. The
//! table keeps each sequence of marks once, and it does not keep the
//! character under them, so it holds only the few sequences that the
//! labels of a project use. Two cells have the same marks when they have
//! the same number. Thus a cell stays a small value that a frame copies and
//! compares, and its size does not change.

use std::collections::HashMap;
use std::sync::{LazyLock, PoisonError, RwLock};

use unicode_normalization::char::is_combining_mark;

/// The sequences of marks that cells hold. The entry 0 is no mark.
#[derive(Default)]
struct Table {
    sequences: Vec<Box<str>>,
    numbers: HashMap<Box<str>, u16>,
}

static TABLE: LazyLock<RwLock<Table>> = LazyLock::new(RwLock::default);

/// The combining marks over the character of a cell, as a number in the
/// table of the process. [`Combining::NONE`] is no mark.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Combining(u16);

impl Combining {
    pub const NONE: Combining = Combining(0);

    /// Whether `ch` is a mark that a cell keeps over its character: a
    /// combining mark that is not a variation selector. A variation selector
    /// can change the width that a terminal gives an emoji, so a cell does
    /// not keep it.
    pub fn keeps(ch: char) -> bool {
        is_combining_mark(ch) && !matches!(ch, '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}')
    }

    pub fn is_none(self) -> bool {
        self == Combining::NONE
    }

    /// These marks, then `mark`. When the table is full, the marks stay as
    /// they are, and the cell shows its character without `mark`.
    pub fn with(self, mark: char) -> Combining {
        let mut sequence = String::new();
        self.push_to(&mut sequence);
        sequence.push(mark);
        let read = TABLE.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(&number) = read.numbers.get(sequence.as_str()) {
            return Combining(number);
        }
        drop(read);
        let mut table = TABLE.write().unwrap_or_else(PoisonError::into_inner);
        if let Some(&number) = table.numbers.get(sequence.as_str()) {
            return Combining(number);
        }
        if table.sequences.is_empty() {
            table.sequences.push("".into());
        }
        let Ok(number) = u16::try_from(table.sequences.len()) else { return self };
        let sequence: Box<str> = sequence.into();
        table.sequences.push(sequence.clone());
        table.numbers.insert(sequence, number);
        Combining(number)
    }

    /// Add the marks to `out`.
    pub fn push_to(self, out: &mut String) {
        if self.is_none() {
            return;
        }
        let table = TABLE.read().unwrap_or_else(PoisonError::into_inner);
        if let Some(sequence) = table.sequences.get(usize::from(self.0)) {
            out.push_str(sequence);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_marks_have_the_same_number_and_keep_their_order() {
        let thai = Combining::NONE.with('\u{e35}').with('\u{e48}');
        assert_eq!(thai, Combining::NONE.with('\u{e35}').with('\u{e48}'), "the same sequence");
        assert_ne!(thai, Combining::NONE.with('\u{e48}').with('\u{e35}'), "another order is another sequence");
        let mut text = String::new();
        thai.push_to(&mut text);
        assert_eq!(text, "\u{e35}\u{e48}");
    }
}
