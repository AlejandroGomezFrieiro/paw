//! Casts between the counts of Rust (`usize`) and the columns and lines
//! of the screen (`i32`). A count past the range of a column saturates,
//! and a column under 0 is a count of 0.

/// `count` as a column or a line of the screen.
pub(crate) fn column(count: usize) -> i32 {
    i32::try_from(count).unwrap_or(i32::MAX)
}

/// The column or the line `column` as a count: 0 when it is under 0.
pub(crate) fn count(column: i32) -> usize {
    usize::try_from(column).unwrap_or(0)
}
