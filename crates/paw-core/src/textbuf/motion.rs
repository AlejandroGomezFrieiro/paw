//! The motions of a text buffer: each moves the cursor of a window over
//! the lines of its text, as Vim's do. The kernel runs them for a key,
//! and Lua runs them by name through `paw.api.textbuf_move` (the commands
//! `text.*` of runtime/lua/paw/textbuf.tl), so each rule is here once.
//!
//! The word motions walk the rope one character at a time from the
//! cursor: their work grows with the characters that they pass, not with
//! the length of the line.

use super::{Cursor, Lines};

/// The rows that `<C-d>` and `<C-u>` move before the window drew.
const HALF_PAGE: usize = 10;

/// What a word motion finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum WordTo {
    /// `w`: the start of the next word.
    Next,
    /// `b`: the start of this word or the one before.
    Back,
    /// `e`: the end of this word or the next.
    End,
}

/// How `f`, `F`, `t` and `T` look for a character on the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum FindHow {
    /// `f`: onto the next one.
    To,
    /// `F`: onto the one before.
    BackTo,
    /// `t`: just before the next one.
    Till,
    /// `T`: just after the one before.
    BackTill,
}

impl FindHow {
    /// The way of a key: `f`, `F`, `t` or `T`.
    pub(crate) fn of(key: &str) -> Option<Self> {
        Some(match key {
            "f" => Self::To,
            "F" => Self::BackTo,
            "t" => Self::Till,
            "T" => Self::BackTill,
            _ => return None,
        })
    }

    const fn forward(self) -> bool {
        matches!(self, Self::To | Self::Till)
    }

    const fn other_way(self) -> Self {
        match self {
            Self::To => Self::BackTo,
            Self::BackTo => Self::To,
            Self::Till => Self::BackTill,
            Self::BackTill => Self::Till,
        }
    }
}

/// The last `f`, `F`, `t` or `T`, which `;` and `,` do again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Find {
    pub how: FindHow,
    pub ch: char,
}

/// A motion of a text buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Motion {
    /// `h`.
    Left,
    /// `l`.
    Right,
    /// `j`.
    Down,
    /// `k`.
    Up,
    /// `gg`: the first line, or line N.
    First,
    /// `G`: the last line, or line N.
    Last,
    /// `0`.
    Home,
    /// `^`: the first character that is not a space.
    Nonblank,
    /// `$`: the end of the line, or of the line N - 1 below.
    LineEnd,
    /// `w`, `b`, `e`, and with `big` `W`, `B`, `E`.
    Word { to: WordTo, big: bool },
    /// `<C-d>` and `<C-u>`: half the rows that the window shows.
    Half { down: bool },
    /// `f`, `F`, `t`, `T` and the character typed.
    Find(Find),
    /// `;`, and `,` the other way: the last find again.
    Again { other_way: bool },
}

impl Motion {
    /// The motion of the command `name` (`text.down`), if any. The finds
    /// take a character, so they have no name.
    pub(crate) fn named(name: &str) -> Option<Self> {
        let word = |to, big| Self::Word { to, big };
        Some(match name.strip_prefix("text.")? {
            "left" => Self::Left,
            "right" => Self::Right,
            "down" => Self::Down,
            "up" => Self::Up,
            "first" => Self::First,
            "last" => Self::Last,
            "home" => Self::Home,
            "nonblank" => Self::Nonblank,
            "line_end" => Self::LineEnd,
            "word_next" => word(WordTo::Next, false),
            "word_back" => word(WordTo::Back, false),
            "word_end" => word(WordTo::End, false),
            "big_word_next" => word(WordTo::Next, true),
            "big_word_back" => word(WordTo::Back, true),
            "big_word_end" => word(WordTo::End, true),
            "half_down" => Self::Half { down: true },
            "half_up" => Self::Half { down: false },
            "find_again" => Self::Again { other_way: false },
            "find_back_again" => Self::Again { other_way: true },
            _ => return None,
        })
    }
}

/// What a motion runs with: the count typed, and whether an operator
/// waits for it (the mode `o`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Moving {
    pub count: Option<u32>,
    pub operator: bool,
}

impl Moving {
    fn times(self) -> usize {
        usize::try_from(self.count.unwrap_or(1).max(1)).unwrap_or(usize::MAX)
    }
}

/// True for a space as Lua's `%s` reads one.
pub(crate) const fn is_space(ch: char) -> bool {
    matches!(ch, ' ' | '\t' | '\n' | '\x0b' | '\x0c' | '\r')
}

/// The class of a character for the word motions: 0 a space, the end of
/// a line or past the text; 1 a letter, a digit, `_` or any character
/// that is not ASCII; 2 punctuation. With `big`, all but a space is 1.
pub(crate) fn class(ch: Option<char>, big: bool) -> u8 {
    match ch {
        None => 0,
        Some(ch) if is_space(ch) => 0,
        Some(_) if big => 1,
        Some(ch) if ch.is_ascii_alphanumeric() || ch == '_' || !ch.is_ascii() => 1,
        Some(_) => 2,
    }
}

/// The column of the first character of `row` that is not a space, or 0
/// for a row of spaces.
pub(crate) fn first_nonblank(lines: &Lines, row: usize) -> usize {
    lines.chars_from(row, 0).take(lines.len(row)).position(|ch| !is_space(ch)).unwrap_or(0)
}

/// The start of the next word from the index `from`, `big` for WORDs.
/// With no word after it, the end of the text. An empty line is a word.
fn word_next(lines: &Lines, from: usize, big: bool) -> usize {
    let end = lines.len_chars();
    let mut at = from;
    let class_here = class(lines.char_at(at), big);
    if class_here != 0 {
        loop {
            if at >= end {
                return end;
            }
            at += 1;
            if class(lines.char_at(at), big) != class_here {
                break;
            }
        }
    }
    let mut crossed = false;
    loop {
        let ch = lines.char_at(at);
        if class(ch, big) != 0 {
            return at;
        }
        let line_start = at == 0 || lines.char_at(at - 1) == Some('\n');
        let line_empty = line_start && matches!(ch, None | Some('\n'));
        if line_empty && crossed {
            return at;
        }
        if at >= end {
            return end;
        }
        crossed |= ch == Some('\n');
        at += 1;
    }
}

/// The end of this word or of the next from the index `from`.
fn word_end(lines: &Lines, from: usize, big: bool) -> usize {
    let end = lines.len_chars();
    if from >= end {
        return from;
    }
    let mut at = from + 1;
    while class(lines.char_at(at), big) == 0 {
        if at >= end {
            return at;
        }
        at += 1;
    }
    let class_here = class(lines.char_at(at), big);
    while at < end && class(lines.char_at(at + 1), big) == class_here {
        at += 1;
    }
    at
}

/// The start of this word or of the one before from the index `from`.
fn word_back(lines: &Lines, from: usize, big: bool) -> usize {
    if from == 0 {
        return 0;
    }
    let mut at = from - 1;
    loop {
        let ch = lines.char_at(at);
        if class(ch, big) != 0 {
            break;
        }
        let line_start = at == 0 || lines.char_at(at - 1) == Some('\n');
        if line_start && matches!(ch, None | Some('\n')) {
            return at;
        }
        if at == 0 {
            return 0;
        }
        at -= 1;
    }
    let class_here = class(lines.char_at(at), big);
    while at > 0 {
        let before = lines.char_at(at - 1);
        if before == Some('\n') || class(before, big) != class_here {
            break;
        }
        at -= 1;
    }
    at
}

/// The column that a find takes the cursor to from `col` on `row`,
/// `times` times; `again` (for `;`) passes over the character that `t`
/// stopped before. None when the line has too few of the character.
fn find_char(lines: &Lines, (row, col): (usize, usize), find: Find, times: usize, again: bool) -> Option<usize> {
    let chars: Vec<char> = lines.chars_from(row, 0).collect();
    let mut at = match (again, find.how) {
        (true, FindHow::Till) => col + 1,
        (true, FindHow::BackTill) => col.checked_sub(1)?,
        _ => col,
    };
    for _ in 0..times {
        at = if find.how.forward() {
            chars.iter().enumerate().skip(at + 1).find(|(_, ch)| **ch == find.ch)?.0
        } else {
            chars[..at.min(chars.len())].iter().rposition(|ch| *ch == find.ch)?
        };
    }
    Some(match find.how {
        FindHow::Till => at - 1,
        FindHow::BackTill => at + 1,
        FindHow::To | FindHow::BackTo => at,
    })
}

/// Move `cursor` `rows` down (up when negative), to the column it wants.
fn vertical(lines: &Lines, cursor: &mut Cursor, rows: isize) {
    let row = cursor.row.saturating_add_signed(rows).clamp(1, lines.count());
    cursor.row = row;
    cursor.col = cursor.wanted().min(lines.len(row).saturating_sub(1));
}

impl Motion {
    /// Move `cursor` over `lines`. A find keeps itself in `last_find` for
    /// `;` and `,`.
    pub(crate) fn run(self, lines: &Lines, cursor: &mut Cursor, moving: Moving, last_find: &mut Option<Find>) {
        let times = moving.times();
        let signed = isize::try_from(times).unwrap_or(isize::MAX);
        let room = |row: usize| lines.len(row).saturating_sub(usize::from(!moving.operator));
        match self {
            Self::Left => cursor.put((cursor.row, cursor.col.saturating_sub(times))),
            Self::Right => cursor.put((cursor.row, cursor.col.saturating_add(times).min(room(cursor.row)))),
            Self::Down => vertical(lines, cursor, signed),
            Self::Up => vertical(lines, cursor, -signed),
            Self::First | Self::Last => {
                let default = if self == Self::First { 1 } else { lines.count() };
                let row = moving.count.map_or(default, |n| usize::try_from(n).unwrap_or(usize::MAX).clamp(1, lines.count()));
                cursor.row = row;
                cursor.col = first_nonblank(lines, row);
                cursor.want = None;
            }
            Self::Home => cursor.put((cursor.row, 0)),
            Self::Nonblank => cursor.put((cursor.row, first_nonblank(lines, cursor.row))),
            Self::LineEnd => {
                cursor.row = (cursor.row + times - 1).min(lines.count());
                cursor.col = room(cursor.row);
                cursor.want = Some(u32::MAX);
            }
            Self::Word { to, big } => words(lines, cursor, to, big, moving),
            Self::Half { down } => {
                let rows = cursor.height.unwrap_or(2 * HALF_PAGE) / 2;
                let rows = isize::try_from(times.saturating_mul(rows.max(1))).unwrap_or(isize::MAX);
                vertical(lines, cursor, if down { rows } else { -rows });
            }
            Self::Find(find) => {
                *last_find = Some(find);
                if let Some(col) = find_char(lines, cursor.at(), find, times, false) {
                    cursor.put((cursor.row, col));
                }
            }
            Self::Again { other_way } => {
                let Some(last) = *last_find else { return };
                let how = if other_way { last.how.other_way() } else { last.how };
                if let Some(col) = find_char(lines, cursor.at(), Find { how, ch: last.ch }, times, true) {
                    cursor.put((cursor.row, col));
                }
            }
        }
    }
}

/// A word motion `moving.count` times. After an operator, `w` stops at
/// the end of its line, as in Vim.
fn words(lines: &Lines, cursor: &mut Cursor, to: WordTo, big: bool, moving: Moving) {
    for _ in 0..moving.times() {
        let from = lines.index(cursor.row, cursor.col);
        let at = match to {
            WordTo::Next => word_next(lines, from, big),
            WordTo::Back => word_back(lines, from, big),
            WordTo::End => word_end(lines, from, big),
        };
        let (row, col) = lines.place(at);
        if moving.operator && to == WordTo::Next && row > cursor.row {
            cursor.col = lines.len(cursor.row);
            break;
        }
        cursor.row = row;
        cursor.col = col;
        if at == from {
            break;
        }
    }
    cursor.want_here();
}

/// The word under `cursor` (`iw`, `iW`), with `around` the spaces after
/// it, or before it when none follow (`aw`, `aW`): its first column and
/// the column after its end. None on an empty row.
pub(crate) fn word_object(lines: &Lines, cursor: &Cursor, around: bool, big: bool) -> Option<(usize, usize)> {
    let chars: Vec<char> = lines.chars_from(cursor.row, 0).take(lines.len(cursor.row)).collect();
    let class_at = |at: usize| class(chars.get(at).copied(), big);
    let at = cursor.col.min(chars.len().checked_sub(1)?);
    let word = class_at(at);
    let mut start = at;
    while start > 0 && class_at(start - 1) == word {
        start -= 1;
    }
    let mut end = at + 1;
    while end < chars.len() && class_at(end) == word {
        end += 1;
    }
    if around {
        if end < chars.len() && class_at(end) == 0 {
            while end < chars.len() && class_at(end) == 0 {
                end += 1;
            }
        } else {
            while start > 0 && class_at(start - 1) == 0 {
                start -= 1;
            }
        }
    }
    Some((start, end))
}
