//! The drawing of a picker: the query line, the list and the line of keys,
//! as operations on cells. Lua draws the preview pane beside the list.

use schemars::JsonSchema;
use serde::Deserialize;

use super::Picker;
use super::matcher::{self, Mode};

/// Where a picker draws, as Lua gives it: the area of the float inside its
/// box and the part of the screen that it may draw on.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PickArea")]
pub(crate) struct DrawArea {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    pub cx: i32,
    pub cy: i32,
    pub cw: i32,
    pub ch: i32,
    /// The columns of the list: the preview pane takes the rest.
    pub list_width: i32,
    /// The line heard now, from 1: its row shows `♪` in place of `▶`.
    #[serde(default)]
    pub heard: Option<usize>,
    /// Why the regular expression typed does not read.
    #[serde(default)]
    pub error: Option<String>,
    /// The character at the end of a line that is cut.
    pub ellipsis: String,
    /// The character of the rule under the query line.
    pub rule: String,
}

/// One operation on the cells of the screen, at a place in the area.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Op {
    /// Text in a highlight group, or in the colours already there.
    Text { x: i32, y: i32, text: String, style: Option<&'static str> },
    /// Restyle cells, and write `ch` in each when it is given.
    Fill { x: i32, y: i32, w: i32, h: i32, ch: Option<char>, style: &'static str },
    /// The cursor of the terminal.
    Cursor { x: i32, y: i32 },
}

/// The highlight groups of a picker.
mod style {
    pub(super) const NORMAL: &str = "Normal";
    pub(super) const PROMPT: &str = "PickPrompt";
    pub(super) const COUNT: &str = "PickCount";
    pub(super) const BORDER: &str = "Border";
    pub(super) const DIM: &str = "Dim";
    pub(super) const WARN: &str = "Warn";
    pub(super) const SELECTED: &str = "PickSelected";
    pub(super) const CARET: &str = "PickCaret";
    pub(super) const MARKED: &str = "PickMarked";
    pub(super) const MATCH: &str = "PickMatch";
}

fn width_of(text: &str) -> i32 {
    paw_scene::cells::text_width(text)
}

/// `n` cells as a column of the screen.
fn cells(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// `n` columns as a count: none when `n` is not above 0.
fn count_of(n: i32) -> usize {
    usize::try_from(n).unwrap_or(0)
}

fn char_width(ch: char) -> i32 {
    let mut buf = [0; 4];
    width_of(ch.encode_utf8(&mut buf))
}

/// `text` cut or filled with spaces to `width` columns. A text that is too
/// wide ends in `ellipsis`.
pub(crate) fn fit(text: &str, width: i32, ellipsis: &str) -> String {
    let have = width_of(text);
    if have <= width {
        return format!("{text}{}", " ".repeat(count_of(width - have)));
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let w = char_width(ch);
        if used + w > width - 1 {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push_str(ellipsis);
    out.push_str(&" ".repeat(count_of(width - used - 1)));
    out
}

/// The last bytes of `text` that fit `room - 1` bytes, after `…`: the end
/// of a query too long for its line.
fn tail(text: &str, room: i32) -> String {
    let keep = usize::try_from(room - 1).unwrap_or(0);
    let mut from = text.len().saturating_sub(keep);
    while !text.is_char_boundary(from) {
        from += 1;
    }
    format!("…{}", &text[from..])
}

impl Picker {
    /// The count at the right of the query line: how many lines match of
    /// how many, after the note, the mode and the number marked.
    fn count(&self) -> String {
        let mut count = format!("{}/{}", self.matches.len(), self.lines.len());
        if let Some(note) = &self.note {
            count = format!("{note}  {count}");
        }
        if self.mode != Mode::Fuzzy {
            let mode = match self.mode {
                Mode::Exact => "exact",
                Mode::Regex => "regex",
                Mode::Fuzzy => "fuzzy",
            };
            count = format!("{mode}  {count}");
        }
        if self.multi && !self.marked.is_empty() {
            count = format!("({}) {count}", self.marked.len());
        }
        count
    }

    /// The bytes of the match `at` that matched the query, from 0.
    fn positions(&self, at: usize) -> Vec<usize> {
        if self.query.trim().is_empty() {
            return Vec::new();
        }
        if self.mode == Mode::Regex {
            return match self.spans.get(at).copied().flatten() {
                Some((from, to)) if from >= 1 => (from - 1..to.max(from)).collect(),
                _ => Vec::new(),
            };
        }
        let text = &self.lines[self.matches[at].index].text;
        matcher::match_text(&self.query, text, self.mode).map(|(_, positions)| positions).unwrap_or_default()
    }

    /// Draw the picker into `area`: the query line, the rule, the list and
    /// the line of keys. Keeps the rows of the list, and scrolls it to the
    /// selection. The places of the operations are in the area.
    pub(crate) fn draw(&mut self, area: &DrawArea) -> Vec<Op> {
        let (w, h) = (area.w, area.h);
        let mut ops = vec![Op::Fill { x: 0, y: 0, w, h, ch: Some(' '), style: style::NORMAL }];
        let count = self.count();
        let used = width_of(&self.prompt);
        ops.push(Op::Text { x: 0, y: 0, text: self.prompt.clone(), style: Some(style::PROMPT) });
        let count_width = width_of(&count);
        let room = (w - used - count_width - 2).max(1);
        let shown = if width_of(&self.query) > room { tail(&self.query, room) } else { self.query.clone() };
        let typed = width_of(&shown);
        ops.push(Op::Text { x: used, y: 0, text: shown, style: Some(style::NORMAL) });
        ops.push(Op::Text { x: w - count_width, y: 0, text: count, style: Some(style::COUNT) });
        ops.push(Op::Cursor { x: used + typed, y: 0 });
        ops.push(Op::Text { x: 0, y: 1, text: area.rule.repeat(count_of(w)), style: Some(style::BORDER) });

        let list_w = area.list_width;
        let rows = count_of(h - 2 - i32::from(self.footer.is_some()));
        self.rows = Some(rows);
        self.scroll_to_selection(rows);

        if self.lines.is_empty() {
            let empty = self.empty.clone().unwrap_or_else(|| "Nothing to choose from.".into());
            ops.push(Op::Text { x: 2, y: 2, text: empty, style: Some(style::DIM) });
        } else if self.matches.is_empty() {
            let (text, look) = match &area.error {
                Some(error) => (fit(error, list_w - 3, &area.ellipsis), style::WARN),
                None => ("Nothing matches.".into(), style::DIM),
            };
            ops.push(Op::Text { x: 2, y: 2, text, style: Some(look) });
        }
        let mark_room = if self.marks_column || !self.marked.is_empty() { 2 } else { 0 };
        for row in 0..rows {
            let at = self.top + row;
            let Some(found) = self.matches.get(at) else { break };
            let y = 2 + cells(row);
            let selected = at == self.selected;
            if selected {
                ops.push(Op::Fill { x: 0, y, w: list_w, h: 1, ch: None, style: style::SELECTED });
            }
            let heard = selected && area.heard == Some(found.index + 1);
            let caret = if heard { "♪" } else if selected { "▶" } else { " " };
            ops.push(Op::Text { x: 0, y, text: caret.into(), style: selected.then_some(style::CARET) });
            if mark_room > 0 {
                let mark = if self.marked.contains(&found.index) { "+" } else { " " };
                ops.push(Op::Text { x: 2, y, text: mark.into(), style: Some(style::MARKED) });
            }
            let text = &self.lines[found.index].text;
            let positions = self.positions(at);
            matched(&mut ops, 2 + mark_room, y, text, &positions, list_w - 3 - mark_room, &area.ellipsis);
        }
        if let Some(footer) = &self.footer {
            ops.push(Op::Text { x: 0, y: h - 1, text: fit(footer, w, &area.ellipsis), style: Some(style::DIM) });
        }
        ops
    }

    /// Keep the selection in the rows shown, and the list as full as it
    /// can be.
    fn scroll_to_selection(&mut self, rows: usize) {
        if self.selected < self.top {
            self.top = self.selected;
        }
        if rows > 0 && self.selected >= self.top + rows {
            self.top = self.selected + 1 - rows;
        }
        let last_top = (self.matches.len() + 1).saturating_sub(rows.max(1)).max(1) - 1;
        self.top = self.top.min(last_top);
    }
}

/// Draw `text` cut to `width` columns, with the characters at the bytes
/// `positions` (sorted, from 0) in the highlight group of a match.
fn matched(ops: &mut Vec<Op>, x: i32, y: i32, text: &str, positions: &[usize], width: i32, ellipsis: &str) {
    ops.push(Op::Text { x, y, text: fit(text, width, ellipsis), style: None });
    if positions.is_empty() {
        return;
    }
    let limit = if width_of(text) > width { width - 1 } else { width };
    let mut col = 0;
    let mut next = positions.iter().peekable();
    for (at, ch) in text.char_indices() {
        let w = char_width(ch);
        if col + w > limit {
            break;
        }
        let stop = at + ch.len_utf8();
        while next.next_if(|&&p| p < at).is_some() {}
        let Some(&&p) = next.peek() else { break };
        if p < stop {
            ops.push(Op::Fill { x: x + col, y, w, h: 1, ch: None, style: style::MATCH });
        }
        col += w;
    }
}
