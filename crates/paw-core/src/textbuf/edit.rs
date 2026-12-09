//! The edits of a text buffer: the operators on a span, the small changes
//! of normal mode (`r`, `J`, `~`, `Ctrl-a`), the put of a register, undo,
//! and the keys of insert mode. The kernel runs them for a key, and Lua
//! runs them through `paw.api` (runtime/lua/paw/textbuf.tl), so each rule
//! is here once.
//!
//! Each change is one step of the text's own undo. An edit of a text that
//! cannot change gives the message of its kind and changes nothing.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::motion::{class, first_nonblank, is_space};
use super::{Cursor, Line, LineId, Lines, Text};
use crate::keymap::{Level, Said};

/// The shape of a span.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SpanKind {
    /// Whole rows `r0` to `r1`.
    Line,
    /// From (`r0`, `c0`) up to (`r1`, `c1`), the end left out.
    Char,
    /// The rows `r0` to `r1`, columns `c0` up to `c1`.
    Block,
}

/// A span of a text that an operator acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TextSpan")]
pub(crate) struct Span {
    pub kind: SpanKind,
    pub r0: usize,
    pub r1: usize,
    #[serde(default)]
    pub c0: usize,
    #[serde(default)]
    pub c1: usize,
}

/// An operator of the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "TextOperator")]
pub(crate) enum Operator {
    /// `d`: take the span out, into a register.
    Delete,
    /// `y`: copy the span into a register.
    Yank,
    /// `c`: take the span out, into a register, and type in its place.
    Change,
    /// `gu`.
    Lower,
    /// `gU`.
    Upper,
    /// `g~`.
    Swapcase,
}

/// A block insert: what is typed on the first row goes on the others.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TextBlock")]
pub(crate) struct Block {
    pub r0: usize,
    pub r1: usize,
    pub col: usize,
    /// The first row before the insert.
    pub before: String,
    /// `A`: a row shorter than the block is filled with spaces up to it.
    #[serde(default)]
    pub append: bool,
}

/// What an operator did: the register it filled, the message, and the
/// insert that `c` opens.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Operated {
    pub register: Option<Value>,
    pub said: Option<Said>,
    /// `c` goes on in insert mode, as one change with what is typed: on a
    /// block, what is typed goes on each of its rows.
    pub insert: Option<Option<Block>>,
}

fn info(text: String) -> Said {
    Said { text, level: Level::Info }
}

fn warn(text: impl Into<String>) -> Said {
    Said { text: text.into(), level: Level::Warn }
}

/// The text of `chars` from the column `from` up to `to`.
fn cut(text: &str, from: usize, to: usize) -> String {
    text.chars().skip(from).take(to.saturating_sub(from)).collect()
}

/// What `span` of `lines` holds, as a register holds it: rows with their
/// ids (and `source`, the buffer they came from), a block of rows, or text.
pub(crate) fn yanked(lines: &Lines, span: Span, source: &str) -> Value {
    match span.kind {
        SpanKind::Line => {
            let rows: Vec<Line> = (span.r0..=span.r1.min(lines.count()))
                .map(|row| Line { text: lines.line(row), id: lines.id(row).cloned() })
                .collect();
            json!({ "kind": "lines", "lines": rows, "source": source })
        }
        SpanKind::Block => {
            let rows: Vec<String> = (span.r0..=span.r1).map(|row| cut(&lines.line(row), span.c0, span.c1)).collect();
            json!({ "kind": "block", "rows": rows })
        }
        SpanKind::Char => json!({ "kind": "text", "text": lines.span((span.r0, span.c0), (span.r1, span.c1)) }),
    }
}

/// Take `span` out of `lines`.
fn delete_span(lines: &mut Lines, span: Span) {
    match span.kind {
        SpanKind::Line => {
            lines.delete_rows(span.r0, span.r1);
        }
        SpanKind::Block => {
            for row in span.r0..=span.r1.min(lines.count()) {
                lines.replace((row, span.c0), (row, span.c1), "");
            }
        }
        SpanKind::Char => {
            lines.replace((span.r0, span.c0), (span.r1, span.c1), "");
        }
    }
}

/// Put the cursor where `span` starts: the first character that is not a
/// space for rows.
fn to_start(lines: &Lines, cursor: &mut Cursor, span: Span) {
    cursor.row = span.r0;
    cursor.col = if span.kind == SpanKind::Line { first_nonblank(lines, span.r0) } else { span.c0 };
    cursor.clamp(lines, false);
    cursor.want_here();
}

/// ASCII letters in the other case, as Lua's `%a` reads them.
fn swapcase(text: &str) -> String {
    text.chars()
        .map(|ch| if ch.is_ascii_lowercase() { ch.to_ascii_uppercase() } else { ch.to_ascii_lowercase() })
        .collect()
}

impl Operator {
    /// The operator of the action `name` (`text.delete`), if any.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name.strip_prefix("text.")? {
            "delete" => Self::Delete,
            "yank" => Self::Yank,
            "change" => Self::Change,
            "lower" => Self::Lower,
            "upper" => Self::Upper,
            "swapcase" => Self::Swapcase,
            _ => return None,
        })
    }

    /// True for an operator that goes on in insert mode.
    pub(crate) const fn opens_insert(self) -> bool {
        matches!(self, Self::Change)
    }

    /// True for an operator that keeps the text as it is.
    pub(crate) const fn keeps_text(self) -> bool {
        matches!(self, Self::Yank)
    }

    fn case(self, text: &str) -> String {
        match self {
            Self::Lower => text.to_ascii_lowercase(),
            Self::Upper => text.to_ascii_uppercase(),
            _ => swapcase(text),
        }
    }
}

/// A text and the cursor of a window on it, to edit.
pub(crate) struct Editor<'a> {
    pub text: &'a mut Text,
    pub cursor: &'a mut Cursor,
}

impl Editor<'_> {
    /// The message of a text that cannot change, if it cannot.
    fn frozen(&self) -> Option<Said> {
        self.text.readonly().map(warn)
    }

    /// Run `change` as one step of undo, then keep the cursor on the text.
    fn step(&mut self, change: impl FnOnce(&mut Lines, &mut Cursor)) {
        self.text.begin(self.cursor.at());
        change(self.text.edit(), self.cursor);
        self.text.finish();
        self.cursor.clamp(self.text.lines(), false);
    }

    /// Run `operator` on `span`. `keys` are the keys of its motion: `cw`
    /// changes the word and leaves the spaces after it, as `ce` would.
    /// `source` is the name of the buffer, for the rows of a register.
    pub(crate) fn operate(&mut self, operator: Operator, mut span: Span, keys: &str, source: &str) -> Operated {
        let lines = self.text.lines();
        span.r0 = span.r0.clamp(1, lines.count());
        span.r1 = span.r1.clamp(span.r0, lines.count());
        if operator == Operator::Change && span.kind == SpanKind::Char && matches!(keys, "w" | "W") && span.r0 == span.r1 {
            let chars: Vec<char> = lines.chars_from(span.r0, 0).collect();
            while span.c1 > span.c0 + 1 && chars.get(span.c1 - 1).copied().is_some_and(is_space) {
                span.c1 -= 1;
            }
        }
        let register = matches!(operator, Operator::Delete | Operator::Yank | Operator::Change).then(|| yanked(lines, span, source));
        if operator.keeps_text() {
            let rows = register.as_ref().and_then(|value| value.get("lines")).and_then(Value::as_array).map_or(0, Vec::len);
            if span.kind != SpanKind::Line {
                to_start(self.text.lines(), self.cursor, span);
            }
            let said = (rows > 2).then(|| info(format!("{rows} lines yanked")));
            return Operated { register, said, insert: None };
        }
        if let Some(said) = self.frozen() {
            to_start(self.text.lines(), self.cursor, span);
            return Operated { register, said: Some(said), insert: None };
        }
        self.text.begin(self.cursor.at());
        let lines = self.text.edit();
        let insert = match operator {
            Operator::Delete => {
                delete_span(lines, span);
                to_start(lines, self.cursor, span);
                None
            }
            Operator::Change => Some(change(lines, self.cursor, span)),
            Operator::Lower | Operator::Upper | Operator::Swapcase => {
                case_span(lines, span, operator);
                to_start(lines, self.cursor, span);
                None
            }
            Operator::Yank => None,
        };
        if insert.is_none() {
            self.text.finish();
            self.cursor.clamp(self.text.lines(), false);
        }
        Operated { register, said: None, insert }
    }

    /// Add `by` to the numbers of `span`: in a block only those inside it,
    /// else from the start of the span on its first row.
    pub(crate) fn increment_span(&mut self, span: Span, by: i64) -> Option<Said> {
        if let Some(said) = self.frozen() {
            return Some(said);
        }
        self.step(|lines, cursor| {
            for row in span.r0..=span.r1.min(lines.count()) {
                let first = span.kind == SpanKind::Block || (span.kind == SpanKind::Char && row == span.r0);
                let from = if first { span.c0 } else { 0 };
                let limit = (span.kind == SpanKind::Block).then_some(span.c1);
                if let Some((text, _)) = add_number(&lines.line(row), from, by, limit) {
                    set_row(lines, row, &text);
                }
            }
            to_start(lines, cursor, span);
        });
        None
    }

    /// Put each character of `span` as `ch` (`r` in visual mode).
    pub(crate) fn replace_span(&mut self, span: Span, ch: char) -> Option<Said> {
        if let Some(said) = self.frozen() {
            return Some(said);
        }
        self.step(|lines, cursor| {
            for row in span.r0..=span.r1.min(lines.count()) {
                let whole = span.kind == SpanKind::Line;
                let a = if whole || (span.kind == SpanKind::Char && row > span.r0) { 0 } else { span.c0 };
                let b = if whole || (span.kind == SpanKind::Char && row < span.r1) { lines.len(row) } else { span.c1 };
                let b = b.min(lines.len(row));
                if b > a {
                    lines.replace((row, a), (row, b), &ch.to_string().repeat(b - a));
                }
            }
            to_start(lines, cursor, span);
        });
        None
    }

    /// `Ctrl-a` and `Ctrl-x`: add `by` to the number under or after the
    /// cursor. Nothing happens with no number there.
    pub(crate) fn increment(&mut self, by: i64) -> Option<Said> {
        let row = self.cursor.row;
        let (text, col) = add_number(&self.text.lines().line(row), self.cursor.col, by, None)?;
        if let Some(said) = self.frozen() {
            return Some(said);
        }
        self.step(|lines, cursor| {
            set_row(lines, row, &text);
            cursor.put((row, col));
        });
        None
    }

    /// `r`: the `times` characters from the cursor as `ch`. Nothing
    /// happens when the line is too short.
    pub(crate) fn replace(&mut self, ch: char, times: usize) -> Option<Said> {
        let (row, col) = self.cursor.at();
        if col + times > self.text.lines().len(row) {
            return None;
        }
        if let Some(said) = self.frozen() {
            return Some(said);
        }
        self.step(|lines, cursor| {
            lines.replace((row, col), (row, col + times), &ch.to_string().repeat(times));
            cursor.col = col + times - 1;
        });
        None
    }

    /// `J`: join the line below to this one, `times - 1` times (once for
    /// 1), with one space between when both have text.
    pub(crate) fn join(&mut self, times: usize) -> Option<Said> {
        if self.cursor.row >= self.text.lines().count() {
            return None;
        }
        if let Some(said) = self.frozen() {
            return Some(said);
        }
        self.step(|lines, cursor| {
            for _ in 0..times.saturating_sub(1).max(1) {
                if cursor.row >= lines.count() {
                    break;
                }
                let row = cursor.row;
                let head = lines.line(row);
                let head = head.trim_end_matches(is_space);
                let tail = lines.line(row + 1);
                let tail = tail.trim_start_matches(is_space);
                let between = if head.is_empty() || tail.is_empty() { "" } else { " " };
                let col = head.chars().count();
                set_row(lines, row, &format!("{head}{between}{tail}"));
                lines.delete_rows(row + 1, row + 1);
                cursor.col = col;
            }
        });
        None
    }

    /// `~`: the case of the `times` characters from the cursor swapped.
    pub(crate) fn tilde(&mut self, times: usize) -> Option<Said> {
        let (row, col) = self.cursor.at();
        let stop = self.text.lines().len(row).min(col + times);
        if stop <= col {
            return None;
        }
        if let Some(said) = self.frozen() {
            return Some(said);
        }
        self.step(|lines, cursor| {
            let swapped = swapcase(&lines.span((row, col), (row, stop)));
            lines.replace((row, col), (row, stop), &swapped);
            cursor.col = stop.min(lines.len(row).saturating_sub(1));
        });
        None
    }

    /// Put the register `value` after the cursor (before it with
    /// `before`), `times` times. `source` is the name of the buffer: the
    /// ids of rows yanked from it stay.
    pub(crate) fn put(&mut self, value: Option<&Value>, before: bool, times: usize, source: &str) -> Option<Said> {
        let Some(value) = value else { return Some(warn("nothing to put yet")) };
        let kind = value.get("kind").and_then(Value::as_str).unwrap_or("nil");
        let not_text = || warn(format!("that register holds {kind}, which is not text"));
        let put = match kind {
            "lines" | "parts" => {
                let rows = rows_of(value, source);
                if rows.is_empty() {
                    return Some(not_text());
                }
                Put::Rows(rows)
            }
            "text" => Put::Text(value.get("text").and_then(Value::as_str).unwrap_or_default().to_owned()),
            "block" => {
                let rows = value.get("rows").and_then(Value::as_array).map(|rows| rows.iter().filter_map(Value::as_str).map(str::to_owned).collect()).unwrap_or_default();
                Put::Block(rows)
            }
            _ => return Some(not_text()),
        };
        if let Some(said) = self.frozen() {
            return Some(said);
        }
        self.step(|lines, cursor| put_value(lines, cursor, put, before, times));
        self.cursor.want_here();
        None
    }

    /// Take back `times` changes of the text, or make them again with
    /// `redo`. Says so when there is none.
    pub(crate) fn undo(&mut self, redo: bool, times: usize) -> Option<Said> {
        let mut done = 0;
        for _ in 0..times.max(1) {
            let at = self.cursor.at();
            let back = if redo { self.text.redo(at) } else { self.text.undo(at) };
            let Some((row, col)) = back else { break };
            self.cursor.row = row;
            self.cursor.col = col;
            done += 1;
        }
        if done == 0 {
            let text = if redo { "already at the newest change" } else { "already at the oldest change: the project's own undo is `:undo`" };
            return Some(info(text.to_owned()));
        }
        self.cursor.clamp(self.text.lines(), false);
        None
    }

    /// Open insert mode as `how` says, its change begun: `i` before the
    /// cursor, `a` after it, `I` at the first character that is not a
    /// space, `A` at the end, `o` on a new line below, `O` above.
    pub(crate) fn start_insert(&mut self, how: Insert) -> Option<Said> {
        if let Some(said) = self.frozen() {
            return Some(said);
        }
        self.text.begin(self.cursor.at());
        let lines = self.text.edit();
        let cursor = &mut *self.cursor;
        match how {
            Insert::Before => {}
            Insert::After => cursor.col = (cursor.col + 1).min(lines.len(cursor.row)),
            Insert::End => cursor.col = lines.len(cursor.row),
            Insert::Nonblank => cursor.col = first_nonblank(lines, cursor.row),
            Insert::Below => {
                lines.insert_rows(cursor.row + 1, vec![Line::default()]);
                cursor.row = (cursor.row + 1).min(lines.count());
                cursor.col = 0;
            }
            Insert::Above => {
                lines.insert_rows(cursor.row, vec![Line::default()]);
                cursor.col = 0;
            }
        }
        None
    }

    /// A key typed in insert mode. Gives false for a key that is not an
    /// edit or a move of insert mode (`Esc`, `<C-o>`): Lua takes it.
    pub(crate) fn type_key(&mut self, key: &str) -> bool {
        let lines = self.text.edit();
        let cursor = &mut *self.cursor;
        let (row, col) = cursor.at();
        match key {
            "<CR>" | "<C-j>" | "<C-m>" => cursor.put_only(lines.replace((row, col), (row, col), "\n")),
            "<BS>" | "<C-h>" if col > 0 => {
                lines.replace((row, col - 1), (row, col), "");
                cursor.col = col - 1;
            }
            "<BS>" | "<C-h>" if row > 1 => {
                let len = lines.len(row - 1);
                lines.replace((row - 1, len), (row, 0), "");
                cursor.put_only((row - 1, len));
            }
            "<Del>" if col < lines.len(row) => {
                lines.replace((row, col), (row, col + 1), "");
            }
            "<Del>" if row < lines.count() => {
                lines.replace((row, col), (row + 1, 0), "");
            }
            "<BS>" | "<C-h>" | "<Del>" => {}
            "<C-w>" => {
                let chars: Vec<char> = lines.chars_from(row, 0).take(col).collect();
                let mut at = chars.len();
                while at > 0 && is_space(chars[at - 1]) {
                    at -= 1;
                }
                let word = if at > 0 { class(Some(chars[at - 1]), false) } else { 0 };
                while at > 0 && word != 0 && class(Some(chars[at - 1]), false) == word {
                    at -= 1;
                }
                lines.replace((row, at), (row, col), "");
                cursor.col = at;
            }
            "<C-u>" => {
                lines.replace((row, 0), (row, col), "");
                cursor.col = 0;
            }
            "<Left>" => cursor.col = col.saturating_sub(1),
            "<Right>" => cursor.col = (col + 1).min(lines.len(row)),
            "<Up>" | "<Down>" => {
                cursor.row = if key == "<Up>" { row.saturating_sub(1).max(1) } else { (row + 1).min(lines.count()) };
                cursor.col = col.min(lines.len(cursor.row));
            }
            "<Home>" => cursor.col = 0,
            "<End>" => cursor.col = lines.len(row),
            "<Tab>" => cursor.put_only(lines.replace((row, col), (row, col), "  ")),
            _ => {
                let Some(text) = typed_char(key) else { return false };
                cursor.put_only(lines.replace((row, col), (row, col), text));
            }
        }
        true
    }

    /// Text pasted in insert mode, at the cursor: `\r\n` and `\r` are new
    /// lines.
    pub(crate) fn paste(&mut self, text: &str) {
        let text = text.replace("\r\n", "\n").replace('\r', "\n");
        let at = self.cursor.at();
        let end = self.text.edit().replace(at, at, &text);
        self.cursor.put_only(end);
    }

    /// Leave insert mode: a block insert puts what was typed on its first
    /// row on its other rows, the change ends, and the cursor steps back
    /// onto the last character typed.
    pub(crate) fn finish_insert(&mut self, block: Option<&Block>) {
        if let Some(block) = block {
            let lines = self.text.edit();
            let now = lines.line(block.r0);
            if now != block.before {
                let typed: String = now.chars().skip(block.col).collect();
                let tail_len = block.before.chars().skip(block.col).map(char::len_utf8).sum::<usize>();
                let typed = typed.get(..typed.len().saturating_sub(tail_len)).unwrap_or_default();
                if !typed.is_empty() && !typed.contains('\n') {
                    for row in block.r0 + 1..=block.r1.min(lines.count()) {
                        let len = lines.len(row);
                        if len >= block.col || block.append {
                            if len < block.col {
                                lines.replace((row, len), (row, len), &" ".repeat(block.col - len));
                            }
                            lines.replace((row, block.col), (row, block.col), typed);
                        }
                    }
                }
            }
        }
        self.text.finish();
        self.cursor.col = self.cursor.col.saturating_sub(1);
        self.cursor.clamp(self.text.lines(), false);
        self.cursor.want_here();
    }
}

/// A built-in edit of a text buffer that a key runs in normal mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextKey {
    /// `x`: the characters under the cursor, as many as the count, into
    /// the register (`dl`).
    DeleteChar,
    /// `X`: the characters before the cursor (`dh`).
    DeleteBefore,
    /// `J`.
    Join,
    /// `~`.
    Tilde,
    /// `p`.
    Put,
    /// `P`.
    PutBefore,
    /// `u`.
    Undo,
    /// `Ctrl-r`.
    Redo,
    /// `Ctrl-a`.
    Increment,
    /// `Ctrl-x`.
    Decrement,
}

impl TextKey {
    /// The edit of the action `name` (`text.join`), if any.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name.strip_prefix("text.")? {
            "delete_char" => Self::DeleteChar,
            "delete_before" => Self::DeleteBefore,
            "join" => Self::Join,
            "tilde" => Self::Tilde,
            "put" => Self::Put,
            "put_before" => Self::PutBefore,
            "undo" => Self::Undo,
            "redo" => Self::Redo,
            "increment" => Self::Increment,
            "decrement" => Self::Decrement,
            _ => return None,
        })
    }

    /// The key changes the text: `.` does it again.
    pub(crate) const fn repeats(self) -> bool {
        !matches!(self, Self::Undo | Self::Redo)
    }
}

/// Where insert mode opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "TextInsert")]
pub(crate) enum Insert {
    /// `i`.
    Before,
    /// `a`.
    After,
    /// `I`.
    Nonblank,
    /// `A`.
    End,
    /// `o`.
    Below,
    /// `O`.
    Above,
}


/// The text that a key of insert mode types: its character, or the
/// character of `<Space>`, `<lt>`, `<Bar>` and `<Bslash>`. None for
/// another key in angle brackets.
pub(crate) fn typed_char(key: &str) -> Option<&str> {
    Some(match key {
        "<Space>" => " ",
        "<lt>" => "<",
        "<Bar>" => "|",
        "<Bslash>" => "\\",
        key if key.len() > 2 && key.starts_with('<') && key.ends_with('>') => return None,
        key => key,
    })
}

impl Cursor {
    /// Put the cursor at (`row`, `col`), the column wanted as it was.
    pub(crate) fn put_only(&mut self, (row, col): (usize, usize)) {
        self.row = row;
        self.col = col;
    }
}

/// What a put puts.
enum Put {
    Rows(Vec<Line>),
    Text(String),
    Block(Vec<String>),
}

/// The rows of a register of rows: an id stays only in the buffer
/// `source` that the rows came from.
fn rows_of(value: &Value, source: &str) -> Vec<Line> {
    let same = value.get("source").and_then(Value::as_str) == Some(source);
    let Some(rows) = value.get("lines").and_then(Value::as_array) else { return Vec::new() };
    rows.iter()
        .map(|row| {
            let text = row.get("text").and_then(Value::as_str).unwrap_or_default().to_owned();
            let id = if same { row.get("id").cloned().and_then(|id| serde_json::from_value::<LineId>(id).ok()) } else { None };
            Line { text, id }
        })
        .collect()
}

fn put_value(lines: &mut Lines, cursor: &mut Cursor, put: Put, before: bool, times: usize) {
    let after = |lines: &Lines, cursor: &Cursor| if before { cursor.col } else { (cursor.col + 1).min(lines.len(cursor.row)) };
    match put {
        Put::Rows(rows) => {
            let mut to = if before { cursor.row } else { cursor.row + 1 };
            if lines.count() == 1 && lines.len(1) == 0 && lines.id(1).is_none() {
                to = 1;
            }
            let all: Vec<Line> = std::iter::repeat_n(rows, times).flatten().collect();
            lines.insert_rows(to, all);
            cursor.row = to.min(lines.count());
            cursor.col = first_nonblank(lines, cursor.row);
        }
        Put::Text(text) => {
            let col = after(lines, cursor);
            let row = cursor.row;
            let end = lines.replace((row, col), (row, col), &text.repeat(times));
            if text.contains('\n') {
                cursor.col = col;
            } else {
                cursor.put_only((end.0, end.1.saturating_sub(1)));
            }
        }
        Put::Block(rows) => {
            let col = after(lines, cursor);
            let width = rows.iter().map(|row| row.chars().count()).max().unwrap_or(0);
            for (index, piece) in rows.iter().enumerate() {
                let row = cursor.row + index;
                if row > lines.count() {
                    lines.insert_rows(row, vec![Line::default()]);
                }
                let len = lines.len(row);
                if len < col {
                    lines.replace((row, len), (row, len), &" ".repeat(col - len));
                }
                let padded = format!("{piece}{}", " ".repeat(width - piece.chars().count()));
                lines.replace((row, col), (row, col), &padded.repeat(times));
            }
            cursor.col = col;
        }
    }
}

/// Put `text` in place of the text of `row`.
fn set_row(lines: &mut Lines, row: usize, text: &str) {
    let len = lines.len(row);
    lines.replace((row, 0), (row, len), text);
}

/// Add `by` to the number at or after the column `col` of `text`, up to
/// the column `limit`. A `-` before it counts. A number with decimals
/// keeps as many, and one with leading zeros keeps its width. Gives the
/// new text and the column of the last character of the number.
pub(crate) fn add_number(text: &str, col: usize, by: i64, limit: Option<usize>) -> Option<(String, usize)> {
    let chars: Vec<char> = text.chars().collect();
    let digit = |at: usize| chars.get(at).is_some_and(char::is_ascii_digit);
    let dot = |at: usize| chars.get(at) == Some(&'.');
    let mut at = col;
    if digit(at) || (dot(at) && digit(at + 1) && at > 0 && digit(at - 1)) {
        while at > 0 && (digit(at - 1) || (dot(at - 1) && at > 1 && digit(at - 2))) {
            at -= 1;
        }
    } else {
        while at < chars.len() && !digit(at) && limit.is_none_or(|limit| at < limit) {
            at += 1;
        }
        if !digit(at) || limit.is_some_and(|limit| at >= limit) {
            return None;
        }
    }
    let start = if at > 0 && chars[at - 1] == '-' { at - 1 } else { at };
    let mut end = at;
    while digit(end + 1) || (dot(end + 1) && digit(end + 2)) {
        end += 1;
    }
    let number: String = chars[start..=end].iter().collect();
    let out = match number.split_once('.') {
        Some((_, decimals)) => {
            let value: f64 = number.parse().ok()?;
            let by = f64::from(i32::try_from(by).ok()?);
            format!("{:.*}", decimals.len(), value + by)
        }
        None => {
            let value: i64 = number.parse().ok()?;
            let new = value.checked_add(by)?;
            let digits = number.trim_start_matches('-');
            if digits.len() > 1 && digits.starts_with('0') {
                let sign = if new < 0 { "-" } else { "" };
                format!("{sign}{:0width$}", new.unsigned_abs(), width = digits.len())
            } else {
                new.to_string()
            }
        }
    };
    let last = start + out.chars().count() - 1;
    let head: String = chars[..start].iter().collect();
    let tail: String = chars[end + 1..].iter().collect();
    Some((format!("{head}{out}{tail}"), last))
}

fn case_span(lines: &mut Lines, span: Span, operator: Operator) {
    match span.kind {
        SpanKind::Line => {
            for row in span.r0..=span.r1.min(lines.count()) {
                let text = operator.case(&lines.line(row));
                set_row(lines, row, &text);
            }
        }
        SpanKind::Block => {
            for row in span.r0..=span.r1.min(lines.count()) {
                let piece = operator.case(&lines.span((row, span.c0), (row, span.c1)));
                lines.replace((row, span.c0), (row, span.c1), &piece);
            }
        }
        SpanKind::Char => {
            let piece = operator.case(&lines.span((span.r0, span.c0), (span.r1, span.c1)));
            lines.replace((span.r0, span.c0), (span.r1, span.c1), &piece);
        }
    }
}

/// `c` on `span`: the rows go but the first, which keeps its spaces at
/// the start; else the span goes. Gives the block insert of a block.
fn change(lines: &mut Lines, cursor: &mut Cursor, span: Span) -> Option<Block> {
    if span.kind == SpanKind::Line {
        if span.r1 > span.r0 {
            lines.delete_rows(span.r0 + 1, span.r1);
        }
        let lead: String = lines.chars_from(span.r0, 0).take_while(|ch| is_space(*ch)).collect();
        set_row(lines, span.r0, &lead);
        cursor.put_only((span.r0, lead.chars().count()));
    } else {
        delete_span(lines, span);
        cursor.put_only((span.r0, span.c0));
    }
    (span.kind == SpanKind::Block).then(|| Block { r0: span.r0, r1: span.r1, col: span.c0, before: lines.line(span.r0), append: false })
}
