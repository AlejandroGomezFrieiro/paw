//! The notice that keys wait. While the kernel thread is in one long turn
//! it draws nothing, and the keys that the user types wait on its channel.
//! The writer thread looks at the counts of the kernel
//! ([`paw_core::KeyCount`]) after each key and at the times that
//! [`Waiting::due`] gives. When a key waited a whole [`LOOK`] and the kernel
//! took none since, it writes "3 keys waiting" at the end of the bottom row,
//! over the frame that it showed last. The count follows the keys while the
//! notice shows. The notice goes when no key waits or a frame comes.

use std::time::Duration;

use paw_core::Keys;
use paw_core::grid::{Grid, REVERSE, Rect, Style};

/// How long a key waits, with no key taken, before the notice shows. Also
/// how often the writer thread looks again while the notice shows.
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

/// Since when keys wait with none taken, and the count that the screen
/// shows. Times are from the start of the writer thread.
#[derive(Debug, Default)]
pub(super) struct Waiting {
    /// The time of the first look that saw keys wait after the last take,
    /// and the count of taken keys then.
    since: Option<(Duration, u64)>,
    /// The time of the last look.
    looked: Duration,
    shown: Option<u64>,
}

impl Waiting {
    /// A look at `at`, with the counts `keys`.
    pub(super) fn look(&mut self, keys: Keys, at: Duration) -> Notice {
        self.looked = at;
        if keys.waiting() == 0 {
            self.since = None;
            return if self.shown.take().is_some() { Notice::Hide } else { Notice::Keep };
        }
        let since = match self.since {
            Some((since, taken)) if taken == keys.taken => since,
            _ => {
                self.since = Some((at, keys.taken));
                at
            }
        };
        let shows = self.shown.is_some() || at.saturating_sub(since) >= LOOK;
        if !shows || self.shown == Some(keys.waiting()) {
            return Notice::Keep;
        }
        self.shown = Some(keys.waiting());
        Notice::Show(keys.waiting())
    }

    /// When to look again, with no key and no frame before: when the keys
    /// that wait have waited a whole [`LOOK`], or a [`LOOK`] after the last
    /// look while the notice shows. None: only a key or a frame wakes the
    /// thread.
    pub(super) fn due(&self) -> Option<Duration> {
        if self.shown.is_some() {
            return Some(self.looked + LOOK);
        }
        self.since.map(|(since, _)| since + LOOK)
    }

    /// A frame came: the kernel works again. Gives whether the screen shows
    /// the notice, which the frame must write over.
    pub(super) fn framed(&mut self) -> bool {
        self.since = None;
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

    /// A look: its time in milliseconds and the counts then.
    type Look = (u64, Keys);

    fn ms(ms: u64) -> Duration {
        Duration::from_millis(ms)
    }

    /// The notice after looks at the times and counts of `looks`.
    fn after(looks: &[Look]) -> Option<Notice> {
        let mut waiting = Waiting::default();
        looks.iter().map(|(at, now)| waiting.look(*now, ms(*at))).last()
    }

    #[test]
    fn the_notice_shows_when_a_key_waited_a_whole_look_with_none_taken() {
        let rows: [(&str, &[Look], Notice); 7] = [
            ("no key waits", &[(0, keys(4, 4)), (300, keys(4, 4))], Notice::Keep),
            ("a key waits less than a look", &[(0, keys(5, 4)), (249, keys(5, 4))], Notice::Keep),
            ("a key waited a whole look", &[(0, keys(5, 4)), (250, keys(5, 4))], Notice::Show(1)),
            (
                "a key every 100 ms, none taken",
                &[(0, keys(5, 4)), (100, keys(6, 4)), (200, keys(7, 4)), (300, keys(8, 4))],
                Notice::Show(4),
            ),
            ("the kernel took a key before the look ended", &[(0, keys(5, 4)), (200, keys(6, 5)), (300, keys(6, 5))], Notice::Keep),
            ("all keys taken while it shows", &[(0, keys(5, 4)), (250, keys(5, 4)), (500, keys(5, 5))], Notice::Hide),
            (
                "one key taken while it shows, the others wait on",
                &[(0, keys(6, 4)), (250, keys(6, 4)), (500, keys(6, 5))],
                Notice::Show(1),
            ),
        ];
        for (what, looks, want) in rows {
            assert_eq!(after(looks), Some(want), "{what}");
        }
    }

    #[test]
    fn the_next_look_is_due_a_look_after_the_first_key_and_not_after_the_last() {
        let mut waiting = Waiting::default();
        assert_eq!(waiting.due(), None, "nothing waits");
        waiting.look(keys(1, 0), ms(0));
        waiting.look(keys(2, 0), ms(100));
        waiting.look(keys(3, 0), ms(200));
        assert_eq!(waiting.due(), Some(ms(250)), "a look after the first key");
        waiting.look(keys(3, 0), ms(250));
        assert_eq!(waiting.due(), Some(ms(500)), "while it shows, a look after the last look");
    }

    #[test]
    fn a_frame_writes_over_the_notice_and_the_keys_must_wait_a_whole_look_again() {
        let mut waiting = Waiting::default();
        waiting.look(keys(3, 1), ms(0));
        assert_eq!(waiting.look(keys(3, 1), ms(250)), Notice::Show(2), "shown");
        assert!(waiting.framed(), "the frame writes over the notice");
        assert_eq!(waiting.look(keys(3, 1), ms(300)), Notice::Keep, "less than a look after the frame");
        assert_eq!(waiting.look(keys(3, 1), ms(550)), Notice::Show(2), "a whole look after it");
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
