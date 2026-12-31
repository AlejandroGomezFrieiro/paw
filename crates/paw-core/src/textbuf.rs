//! The text of each text buffer and the cursor of each window that shows
//! one (ADR 0127: the text buffers are Rust, on a rope).
//!
//! runtime/lua/paw/textbuf.tl keeps what Lua must describe: the kinds of
//! buffer, how a kind reads and writes its lines, the plan of `:w`, the
//! drawing and the commands. The kernel keeps the lines, the line ids, the
//! undo of the text, the cursors, the motions ([`motion`]) and the edits
//! ([`edit`]), so that a key that moves or edits in a text buffer runs no
//! Lua.
//!
//! A position is a row from 1 and a column from 0, in characters. The
//! rope holds the lines joined by `\n`, with no `\n` after the last line,
//! so it always has one line at least.

pub(crate) mod edit;
pub(crate) mod motion;

#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;

use ropey::Rope;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::view_state::WindowId;

/// The number of a buffer of the layout of Lua.
pub(crate) type BufferId = u64;

/// How many changes of a text its undo keeps.
const UNDO_STEPS: usize = 500;

/// The id of what a line stands for, as the kind of the buffer gives it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(untagged)]
pub(crate) enum LineId {
    Number(i64),
    Name(String),
}

/// A line and the id of what it stands for. A line typed new has no id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TextLine")]
pub(crate) struct Line {
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<LineId>,
}

#[cfg(test)]
impl Line {
    pub(crate) fn new(text: impl Into<String>) -> Self {
        Self { text: text.into(), id: None }
    }
}

/// The lines of a text: the rope, and the id of each line. A clone
/// shares both, so an undo step costs little until the next edit.
#[derive(Clone, Debug)]
pub(crate) struct Lines {
    rope: Rope,
    ids: Rc<Vec<Option<LineId>>>,
    /// How many characters the motions read: a test counts the work.
    #[cfg(test)]
    reads: Cell<u64>,
}

impl Default for Lines {
    fn default() -> Self {
        Self { rope: Rope::new(), ids: Rc::new(vec![None]), #[cfg(test)] reads: Cell::new(0) }
    }
}

impl PartialEq for Lines {
    fn eq(&self, other: &Self) -> bool {
        (Rc::ptr_eq(&self.ids, &other.ids) || self.ids == other.ids) && self.rope == other.rope
    }
}

/// `lines` as one text each, with the id on the first line of a text
/// that holds `\n`: the lines after it are new.
fn split_lines(lines: Vec<Line>) -> (String, Vec<Option<LineId>>) {
    let mut text = String::new();
    let mut ids = Vec::with_capacity(lines.len());
    for (index, line) in lines.into_iter().enumerate() {
        if index > 0 {
            text.push('\n');
        }
        ids.push(line.id);
        ids.extend(line.text.matches('\n').map(|_| None));
        text.push_str(&line.text);
    }
    (text, ids)
}

impl Lines {
    /// Lines of `lines`; none gives one empty line.
    pub(crate) fn of(lines: Vec<Line>) -> Self {
        if lines.is_empty() {
            return Self::default();
        }
        let (text, ids) = split_lines(lines);
        Self { rope: Rope::from_str(&text), ids: Rc::new(ids), #[cfg(test)] reads: Cell::new(0) }
    }

    /// How many lines: 1 at least.
    pub(crate) fn count(&self) -> usize {
        self.rope.len_lines()
    }

    /// The first character of `row`, as an index of the rope.
    fn start(&self, row: usize) -> usize {
        self.rope.line_to_char(row.clamp(1, self.count()) - 1)
    }

    /// How many characters `row` has, without its `\n`. 0 past the last row.
    pub(crate) fn len(&self, row: usize) -> usize {
        if row == 0 || row > self.count() {
            return 0;
        }
        let line = self.rope.line(row - 1);
        let chars = line.len_chars();
        if row < self.count() { chars - 1 } else { chars }
    }

    /// The text of `row`, or "" past the last row.
    pub(crate) fn line(&self, row: usize) -> String {
        if row == 0 || row > self.count() {
            return String::new();
        }
        let start = self.start(row);
        self.rope.slice(start..start + self.len(row)).to_string()
    }

    /// The id of `row`.
    pub(crate) fn id(&self, row: usize) -> Option<&LineId> {
        self.ids.get(row.checked_sub(1)?)?.as_ref()
    }

    /// The index in the rope of (`row`, `col`), kept on the text.
    pub(crate) fn index(&self, row: usize, col: usize) -> usize {
        let row = row.clamp(1, self.count());
        self.start(row) + col.min(self.len(row))
    }

    /// The row and the column of the index `at` of the rope.
    pub(crate) fn place(&self, at: usize) -> (usize, usize) {
        let at = at.min(self.rope.len_chars());
        let row = self.rope.char_to_line(at) + 1;
        (row, at - self.start(row))
    }

    /// The character at the index `at`: `\n` at the end of a line that is
    /// not the last, none past the last character.
    pub(crate) fn char_at(&self, at: usize) -> Option<char> {
        #[cfg(test)]
        self.reads.set(self.reads.get() + 1);
        (at < self.rope.len_chars()).then(|| self.rope.char(at))
    }

    /// How many characters the motions read since the lines were made.
    #[cfg(test)]
    pub(crate) fn reads(&self) -> u64 {
        self.reads.get()
    }

    /// How many characters the rope has, with each `\n`.
    pub(crate) fn len_chars(&self) -> usize {
        self.rope.len_chars()
    }

    /// The characters of `row`, from the column `col`.
    pub(crate) fn chars_from(&self, row: usize, col: usize) -> impl Iterator<Item = char> + '_ {
        let start = self.index(row, col);
        let end = self.start(row.clamp(1, self.count())) + self.len(row);
        let chars = self.rope.slice(start..end.max(start)).chars();
        #[cfg(test)]
        let chars = chars.inspect(|_| self.reads.set(self.reads.get() + 1));
        chars
    }

    /// Each line with its id.
    pub(crate) fn to_vec(&self) -> Vec<Line> {
        (1..=self.count()).map(|row| Line { text: self.line(row), id: self.id(row).cloned() }).collect()
    }

    /// The text from (`r0`, `c0`) up to (`r1`, `c1`), the end left out.
    pub(crate) fn span(&self, (r0, c0): (usize, usize), (r1, c1): (usize, usize)) -> String {
        let a = self.index(r0, c0);
        let b = self.index(r1, c1).max(a);
        self.rope.slice(a..b).to_string()
    }

    /// Put `text` in place of the text from (`r0`, `c0`) up to (`r1`,
    /// `c1`). The first row keeps its id, the rows between go, and each
    /// line that `text` makes is new. Gives where `text` ends.
    pub(crate) fn replace(&mut self, (r0, c0): (usize, usize), (r1, c1): (usize, usize), text: &str) -> (usize, usize) {
        let r0 = r0.clamp(1, self.count());
        let r1 = r1.clamp(r0, self.count());
        let a = self.index(r0, c0);
        let b = self.index(r1, c1).max(a);
        self.rope.remove(a..b);
        self.rope.insert(a, text);
        let made = text.matches('\n').count();
        if r1 > r0 || made > 0 {
            let ids = Rc::make_mut(&mut self.ids);
            ids.splice(r0..r1, std::iter::repeat_n(None, made));
        }
        self.place(a + text.chars().count())
    }

    /// Take the rows `r0` to `r1` out. With no row left, the text is one
    /// empty line. Gives the rows taken.
    pub(crate) fn delete_rows(&mut self, r0: usize, r1: usize) -> Vec<Line> {
        let count = self.count();
        let r0 = r0.max(1);
        let r1 = r1.min(count);
        if r0 > r1 {
            return Vec::new();
        }
        let taken: Vec<Line> = (r0..=r1).map(|row| Line { text: self.line(row), id: self.id(row).cloned() }).collect();
        if r0 == 1 && r1 == count {
            *self = Self::default();
            return taken;
        }
        let (a, b) = if r1 < count {
            (self.start(r0), self.start(r1 + 1))
        } else {
            (self.start(r0) - 1, self.rope.len_chars())
        };
        self.rope.remove(a..b);
        Rc::make_mut(&mut self.ids).drain(r0 - 1..r1);
        taken
    }

    /// Put `lines` before row `at` (after the last with `count + 1`). Into
    /// one empty line with no id, they take its place.
    pub(crate) fn insert_rows(&mut self, at: usize, lines: Vec<Line>) {
        if lines.is_empty() {
            return;
        }
        if self.count() == 1 && self.len(1) == 0 && self.id(1).is_none() {
            *self = Self::of(lines);
            return;
        }
        let at = at.clamp(1, self.count() + 1);
        let (mut text, ids) = split_lines(lines);
        if at > self.count() {
            text.insert(0, '\n');
            let end = self.rope.len_chars();
            self.rope.insert(end, &text);
        } else {
            text.push('\n');
            let start = self.start(at);
            self.rope.insert(start, &text);
        }
        Rc::make_mut(&mut self.ids).splice(at - 1..at - 1, ids);
    }
}

/// A change that undo can take back: the lines before it, and where the
/// cursor was.
#[derive(Clone, Debug)]
struct Step {
    lines: Lines,
    at: (usize, usize),
}

/// The text of a buffer: its lines, the lines it was read from, and its
/// own undo.
#[derive(Debug, Default)]
pub(crate) struct Text {
    lines: Lines,
    /// The lines as the kind read them.
    base: Lines,
    /// How many lines the kind read: 0 for an empty listing, which shows
    /// as one empty line.
    read: usize,
    undos: VecDeque<Step>,
    redos: Vec<Step>,
    /// A change is open: the edits up to [`Text::finish`] are one step.
    open: bool,
    /// An edit came since the change opened.
    edited: bool,
    /// Goes up at each change, undo, redo and read.
    tick: u64,
    /// What to say when a change is tried, for a text that cannot change.
    readonly: Option<String>,
    /// The name of the buffer: the rows that a register takes from it keep
    /// their ids only when they are put back in it.
    name: String,
    modified: Cell<Option<bool>>,
}

impl Text {
    /// A text of `lines`, as a kind read them.
    pub(crate) fn of(lines: Vec<Line>) -> Self {
        let mut text = Self::default();
        text.reset(lines);
        text.tick = 0;
        text
    }

    pub(crate) const fn lines(&self) -> &Lines {
        &self.lines
    }

    /// The lines as the kind read them: none for an empty listing.
    pub(crate) fn base(&self) -> Vec<Line> {
        if self.read == 0 { Vec::new() } else { self.base.to_vec() }
    }

    pub(crate) const fn tick(&self) -> u64 {
        self.tick
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }

    pub(crate) fn set_name(&mut self, name: String) {
        self.name = name;
    }

    pub(crate) fn readonly(&self) -> Option<&str> {
        self.readonly.as_deref()
    }

    pub(crate) fn set_readonly(&mut self, readonly: Option<String>) {
        self.readonly = readonly;
    }

    /// The lines, to change. The caller opened a change ([`Text::begin`]).
    pub(crate) fn edit(&mut self) -> &mut Lines {
        self.edited = true;
        self.modified.set(None);
        &mut self.lines
    }

    /// True when the lines differ from the lines that the kind read.
    pub(crate) fn modified(&self) -> bool {
        if let Some(modified) = self.modified.get() {
            return modified;
        }
        let empty = self.read == 0 && self.lines.count() == 1 && self.lines.len(1) == 0;
        let modified = !empty && self.lines != self.base;
        self.modified.set(Some(modified));
        modified
    }

    /// Start a change at the cursor `at`: the lines as they are go on the
    /// undo list, once for the whole change.
    pub(crate) fn begin(&mut self, at: (usize, usize)) {
        if self.open {
            return;
        }
        self.open = true;
        self.edited = false;
        self.undos.push_back(Step { lines: self.lines.clone(), at });
        if self.undos.len() > UNDO_STEPS {
            self.undos.pop_front();
        }
        self.redos.clear();
    }

    /// End the change. A change that changed nothing leaves nothing to
    /// undo. Gives true when the text changed.
    pub(crate) fn finish(&mut self) -> bool {
        let was_open = std::mem::replace(&mut self.open, false);
        let same = !self.edited || self.undos.back().is_some_and(|step| step.lines == self.lines);
        if was_open && same {
            self.undos.pop_back();
        }
        self.edited = false;
        self.tick += 1;
        !same
    }

    /// True while a change is open.
    pub(crate) const fn is_open(&self) -> bool {
        self.open
    }

    /// How many changes an undo can take back, and how many a redo can
    /// make again.
    pub(crate) fn steps(&self) -> (usize, usize) {
        (self.undos.len(), self.redos.len())
    }

    /// Take back the last change. Gives where the cursor was before it,
    /// or none with nothing to undo.
    pub(crate) fn undo(&mut self, at: (usize, usize)) -> Option<(usize, usize)> {
        let step = self.undos.pop_back()?;
        self.redos.push(Step { lines: std::mem::replace(&mut self.lines, step.lines), at });
        self.changed_whole();
        Some(step.at)
    }

    /// Make the last change that undo took back again.
    pub(crate) fn redo(&mut self, at: (usize, usize)) -> Option<(usize, usize)> {
        let step = self.redos.pop()?;
        self.undos.push_back(Step { lines: std::mem::replace(&mut self.lines, step.lines), at });
        self.changed_whole();
        Some(step.at)
    }

    /// The lines as read again: the undo goes.
    pub(crate) fn reset(&mut self, lines: Vec<Line>) {
        self.read = lines.len();
        self.lines = Lines::of(lines);
        self.base = self.lines.clone();
        self.undos.clear();
        self.redos.clear();
        self.open = false;
        self.changed_whole();
    }

    fn changed_whole(&mut self) {
        self.modified.set(None);
        self.tick += 1;
    }
}

/// Where the cursor of a window that shows a text is, and what it shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "TextCursor")]
pub(crate) struct Cursor {
    /// The row, from 1.
    pub row: usize,
    /// The column, from 0, in characters.
    pub col: usize,
    /// The first row that the window shows.
    pub top: usize,
    /// The column that a move up or down wants; `u32::MAX` for the end
    /// of the line. A `u32`, so that Lua reads and writes it back as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub want: Option<u32>,
    /// How many rows the window shows, once it drew.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<usize>,
}

impl Default for Cursor {
    fn default() -> Self {
        Self { row: 1, col: 0, top: 1, want: None, height: None }
    }
}

impl Cursor {
    /// The row and the column.
    pub(crate) const fn at(&self) -> (usize, usize) {
        (self.row, self.col)
    }

    /// Keep the cursor on `lines`: on a row, and on a character of it, or
    /// just after the last with `past` (insert mode).
    pub(crate) fn clamp(&mut self, lines: &Lines, past: bool) {
        self.row = self.row.clamp(1, lines.count());
        let len = lines.len(self.row);
        let last = if past { len } else { len.saturating_sub(1) };
        self.col = self.col.min(last);
    }

    /// Put the cursor at (`row`, `col`), the column wanted too.
    pub(crate) fn put(&mut self, (row, col): (usize, usize)) {
        self.row = row;
        self.col = col;
        self.want_here();
    }

    /// The column that the cursor is at becomes the column it wants.
    pub(crate) fn want_here(&mut self) {
        self.want = Some(u32::try_from(self.col).unwrap_or(u32::MAX));
    }

    /// The column that a move up or down goes to.
    pub(crate) fn wanted(&self) -> usize {
        self.want.map_or(self.col, |want| usize::try_from(want).unwrap_or(usize::MAX))
    }
}

/// The texts of the buffers and the cursors of the windows that show them.
#[derive(Debug, Default)]
pub(crate) struct Texts {
    texts: HashMap<BufferId, Text>,
    cursors: HashMap<WindowId, Cursor>,
    /// The last `f`, `F`, `t` or `T`, for `;` and `,`.
    pub(crate) last_find: Option<motion::Find>,
}

impl Texts {
    pub(crate) fn get(&self, buffer: BufferId) -> Option<&Text> {
        self.texts.get(&buffer)
    }

    pub(crate) fn get_mut(&mut self, buffer: BufferId) -> Option<&mut Text> {
        self.texts.get_mut(&buffer)
    }

    /// Put `text` as the text of `buffer`, in place of the one it had.
    pub(crate) fn put(&mut self, buffer: BufferId, text: Text) {
        self.texts.insert(buffer, text);
    }

    /// Forget the text of `buffer`.
    pub(crate) fn remove(&mut self, buffer: BufferId) {
        self.texts.remove(&buffer);
    }

    /// The cursor of `window`: at the start until it moves.
    pub(crate) fn cursor(&self, window: WindowId) -> Cursor {
        self.cursors.get(&window).copied().unwrap_or_default()
    }

    pub(crate) fn set_cursor(&mut self, window: WindowId, cursor: Cursor) {
        self.cursors.insert(window, cursor);
    }

    /// The text of `buffer` and the cursor of `window`, to change both.
    pub(crate) fn both(&mut self, buffer: BufferId, window: WindowId) -> Option<(&mut Text, &mut Cursor)> {
        let text = self.texts.get_mut(&buffer)?;
        let cursor = self.cursors.entry(window).or_default();
        cursor.clamp(text.lines(), true);
        Some((text, cursor))
    }

    /// A new Lua state makes its buffers and windows again.
    pub(crate) fn clear(&mut self) {
        *self = Self::default();
    }
}
