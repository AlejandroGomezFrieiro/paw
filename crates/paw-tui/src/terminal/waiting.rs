//! The notice that keys wait. While the kernel thread is in one long turn
//! it draws nothing, and the keys that the user types wait on its channel.
//! The writer thread looks at the counts of the kernel
//! ([`paw_core::KeyCount`]) at each [`LOOK`] with no new frame. When a whole
//! look passed with keys that wait and none taken, it writes "3 keys
//! waiting" at the end of the bottom row, over the frame that it showed
//! last. The notice goes when the kernel takes a key or sends a frame.

use std::time::Duration;

use paw_core::Keys;
use paw_core::grid::{Grid, REVERSE, Rect, Style};

/// How often the writer thread looks at the counts while no frame comes.
pub(super) const LOOK: Duration = Duration::from_millis(250);

/// What the writer thread does with the notice after a look.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Notice {
    /// Write the notice with this count of keys.
    Show(u64),
    /// Write the bottom row of the last frame again, over the notice.
    Hide,
    /// The screen stays as it is.
    Keep,
}

/// The counts at the last look, and the count that the screen shows.
#[derive(Debug, Default)]
pub(super) struct Waiting {
    last: Option<Keys>,
    shown: Option<u64>,
}

impl Waiting {
    /// A look with no new frame since the look before, at the counts `now`.
    pub(super) fn look(&mut self, now: Keys) -> Notice {
        let stuck = now.waiting() > 0 && self.last.is_some_and(|last| last.taken == now.taken && last.waiting() > 0);
        self.last = Some(now);
        match (stuck, self.shown) {
            (true, shown) if shown != Some(now.waiting()) => {
                self.shown = Some(now.waiting());
                Notice::Show(now.waiting())
            }
            (false, Some(_)) => {
                self.shown = None;
                Notice::Hide
            }
            _ => Notice::Keep,
        }
    }

    /// Whether the screen shows the notice.
    pub(super) fn showing(&self) -> bool {
        self.shown.is_some()
    }

    /// A frame came: the kernel works again. Gives whether the screen shows
    /// the notice, which the frame must write over.
    pub(super) fn framed(&mut self) -> bool {
        self.last = None;
        self.shown.take().is_some()
    }
}

/// The words of the notice.
fn words(count: u64) -> String {
    match count {
        1 => " 1 key waiting ".to_owned(),
        _ => format!(" {count} keys waiting "),
    }
}

/// `frame` with the notice of `count` keys at the end of its bottom row.
pub(super) fn noticed(frame: &Grid, count: u64) -> Grid {
    let mut grid = frame.clone();
    let text = words(count);
    let row = i32::from(grid.height) - 1;
    let width = i32::from(grid.width);
    let columns = i32::try_from(text.chars().count()).unwrap_or(width);
    let clip = Rect { x: 0, y: row, w: width, h: 1 };
    grid.text(clip, (width - columns).max(0), row, &text, Style { on: REVERSE, ..Style::default() });
    grid
}

/// Flags for the rows of a frame of `height` rows: only the bottom row,
/// where the notice is.
pub(super) fn bottom_row(height: u16) -> Vec<bool> {
    let mut rows = vec![false; usize::from(height)];
    if let Some(last) = rows.last_mut() {
        *last = true;
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(sent: u64, taken: u64) -> Keys {
        Keys { sent, taken }
    }

    #[test]
    fn the_notice_shows_after_a_whole_look_with_keys_that_wait_and_none_taken() {
        let rows: [(&str, &[Keys], Notice); 6] = [
            ("no key waits", &[keys(4, 4), keys(4, 4)], Notice::Keep),
            ("a key came since the last look", &[keys(4, 4), keys(5, 4)], Notice::Keep),
            ("a key waited a whole look", &[keys(5, 4), keys(5, 4)], Notice::Show(1)),
            ("more keys came, none taken", &[keys(5, 4), keys(5, 4), keys(8, 4)], Notice::Show(4)),
            ("the kernel took one of them", &[keys(5, 4), keys(5, 4), keys(5, 5)], Notice::Hide),
            ("the kernel takes them slowly", &[keys(8, 4), keys(8, 5)], Notice::Keep),
        ];
        for (what, looks, want) in rows {
            let mut waiting = Waiting::default();
            let got = looks.iter().map(|now| waiting.look(*now)).last();
            assert_eq!(got, Some(want), "{what}");
        }
    }

    #[test]
    fn a_frame_writes_over_the_notice_and_the_next_needs_a_whole_look_again() {
        let mut waiting = Waiting::default();
        waiting.look(keys(3, 1));
        assert_eq!(waiting.look(keys(3, 1)), Notice::Show(2), "shown");
        assert!(waiting.framed(), "the frame writes over the notice");
        assert_eq!(waiting.look(keys(3, 1)), Notice::Keep, "one look after a frame is not a whole look");
        assert_eq!(waiting.look(keys(3, 1)), Notice::Show(2), "two are");
    }

    #[test]
    fn the_notice_is_at_the_end_of_the_bottom_row_in_reverse() {
        let frame = Grid::new(24, 2);
        let grid = noticed(&frame, 3);
        let bottom: String = grid.cells[24..].iter().map(|cell| cell.ch).collect();
        let reversed: Vec<bool> = grid.cells[24..].iter().map(|cell| cell.attrs & REVERSE != 0).collect();
        assert_eq!(bottom, "         3 keys waiting ", "the words at the end of the row");
        assert_eq!(reversed.iter().position(|on| *on), Some(8), "the notice starts in reverse at column 8");
        assert!(reversed[8..].iter().all(|on| *on), "and stays in reverse to the end");
        assert!(grid.cells[..24].iter().all(|cell| cell.ch == ' '), "the row above stays as it was");
    }
}
