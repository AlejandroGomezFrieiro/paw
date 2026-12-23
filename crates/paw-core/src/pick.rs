//! The pickers: the list, the query and the matcher of the picker of each
//! seat (ADR 0127). Lua gives the lines of a picker when it opens
//! (`paw.pick`), and keeps its items, its preview and its actions. The
//! kernel keeps what is typed, filters and ranks the lines, moves the
//! selection, marks lines and draws the list. While a picker has the keys,
//! the kernel reads the keys of the query and of the list itself
//! ([`Picker::read`]), with no call into Lua.

pub(crate) mod draw;
pub(crate) mod matcher;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap, HashSet};

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use matcher::{Line, Mode, Scored};

use crate::closing::Closing;
use crate::view_state::SeatId;

/// The view of a picker: a key goes to the picker of the seat while this
/// view has the keys ([`Pickers::reading`]).
pub(crate) const VIEW: &str = "pick";

/// The reader of the prompt of the command line: a key goes to the prompt
/// of the seat while it has the keys ([`Pickers::prompt_reads`]).
pub(crate) const PROMPT: &str = "cmdline";

/// A line of a picker as Lua gives it.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PickLine {
    /// The text shown and matched.
    pub text: String,
    /// The part of the line that counts first.
    #[serde(default)]
    pub primary: Option<String>,
    /// The whole text that a query matches, when the line shows a part.
    #[serde(default)]
    pub search: Option<String>,
    /// What the picker adds to the score of the line when it matches.
    #[serde(default)]
    pub boost: Option<f64>,
}

impl From<PickLine> for Line {
    fn from(line: PickLine) -> Self {
        Self::new(line.text, line.primary, line.search, line.boost.unwrap_or(0.0))
    }
}

/// Who ranks the lines of a picker.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "PickRanker")]
pub(crate) enum Ranker {
    /// The matcher of the kernel, except for a regular expression.
    #[default]
    Kernel,
    /// The picker's own `rank` in Lua.
    Lua,
}

/// A picker as Lua opens it.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PickOpen {
    pub prompt: String,
    /// What is typed already.
    #[serde(default)]
    pub query: String,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub ranker: Ranker,
    /// Tab marks lines.
    #[serde(default)]
    pub multi: bool,
    /// The column of marks shows when no line is marked too.
    #[serde(default)]
    pub marks_column: bool,
    /// Lua hears the moves of the selection (`paw._kernel.pick_moved`).
    #[serde(default)]
    pub follows: bool,
    /// What the list says when the picker has no lines.
    #[serde(default)]
    pub empty: Option<String>,
    /// The line of keys along the bottom.
    #[serde(default)]
    pub footer: Option<String>,
    /// A note before the count, such as how far a picker read.
    #[serde(default)]
    pub note: Option<String>,
    /// The keys that Lua takes: the actions of the picker and the keys
    /// of every picker that apply to it. The kernel does not read them.
    #[serde(default)]
    pub lua_keys: Vec<String>,
    pub lines: Vec<PickLine>,
}

/// What Lua changes of an open picker. A field that is nil stays.
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub(crate) struct PickSet {
    pub query: Option<String>,
    pub mode: Option<Mode>,
    /// The match to select, from 1.
    pub selected: Option<usize>,
    /// The line to select, from 1, when it matches: the list shows it
    /// with three lines above it.
    pub line: Option<usize>,
    /// The lines marked, from 1, in place of those marked before.
    pub marked: Option<Vec<usize>>,
}

/// A match that Lua found, when Lua filters (a regular expression, or a
/// picker that ranks its lines).
#[derive(Clone, Copy, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "PickMatch")]
pub(crate) struct LuaMatch {
    /// The line, from 1.
    pub line: usize,
    #[serde(default)]
    pub score: f64,
    /// The first and the last byte of the line that matched, from 1.
    #[serde(default)]
    pub span: Option<(usize, usize)>,
}

/// An open picker as Lua reads it.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub(crate) struct PickState {
    pub query: String,
    pub mode: Mode,
    /// The match selected, from 1 (1 when nothing matches).
    pub selected: usize,
    /// The line under the selection, from 1, or nil.
    pub current: Option<usize>,
    /// The first match shown, from 1.
    pub top: usize,
    /// The rows of the list when it was drawn last.
    pub rows: Option<usize>,
    /// How many lines match, of how many.
    pub matched: usize,
    pub lines: usize,
    /// The lines marked, from 1, in order.
    pub marked: Vec<usize>,
}

/// What a key changed in a picker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "PickChanged")]
pub(crate) enum Changed {
    /// The key changed nothing (Backspace with nothing typed).
    Nothing,
    /// The selection moved, or the marks changed.
    List,
    /// What is typed changed: when Lua filters, it filters again.
    Query,
}

/// A key that the picker takes itself.
#[derive(Clone, Debug, PartialEq, Eq)]
enum PickKey {
    /// Move the selection by a number of matches, around the ends.
    Move(isize),
    PageDown,
    PageUp,
    Home,
    End,
    /// Mark or unmark the line selected, then move.
    Mark(isize),
    /// Mark each match, or none when each is marked.
    MarkAll,
    Clear,
    DeleteWord,
    DeleteChar,
    Type(String),
}

impl PickKey {
    /// The key `key` of a picker that marks lines when `multi`.
    fn of(key: &str, multi: bool) -> Option<Self> {
        Some(match key {
            "<C-n>" | "<Down>" | "<C-j>" => Self::Move(1),
            "<C-p>" | "<Up>" | "<C-k>" => Self::Move(-1),
            "<PageDown>" | "<C-d>" => Self::PageDown,
            "<PageUp>" => Self::PageUp,
            "<Home>" => Self::Home,
            "<End>" => Self::End,
            "<Tab>" if multi => Self::Mark(1),
            "<S-Tab>" if multi => Self::Mark(-1),
            "<C-a>" if multi => Self::MarkAll,
            "<C-u>" => Self::Clear,
            "<C-w>" | "<A-BS>" => Self::DeleteWord,
            "<BS>" | "<C-h>" => Self::DeleteChar,
            "<Space>" => Self::Type(" ".into()),
            "<lt>" => Self::Type("<".into()),
            "" => return None,
            key if key.len() > 2 && key.starts_with('<') && key.ends_with('>') => return None,
            key => Self::Type(key.into()),
        })
    }

    const fn edits_query(&self) -> bool {
        matches!(self, Self::Clear | Self::DeleteWord | Self::DeleteChar | Self::Type(_))
    }
}

/// The rows that a page moves before the list is drawn.
const PAGE: usize = 10;

/// The picker of a seat.
#[derive(Debug, Default)]
pub(crate) struct Picker {
    lines: Vec<Line>,
    query: String,
    mode: Mode,
    ranker: Ranker,
    lua_keys: HashSet<String>,
    /// The lines that match, best first.
    matches: Vec<Scored>,
    /// For each match, the bytes that matched, when Lua filters.
    spans: Vec<Option<(usize, usize)>>,
    /// The query and the mode of the last filter.
    filtered: (String, Mode),
    /// The match selected and the first match shown, from 0.
    selected: usize,
    top: usize,
    rows: Option<usize>,
    marked: BTreeSet<usize>,
    multi: bool,
    marks_column: bool,
    follows: bool,
    prompt: String,
    empty: Option<String>,
    footer: Option<String>,
    note: Option<String>,
}

impl Picker {
    pub(crate) fn open(open: PickOpen) -> Self {
        let lines: Vec<Line> = open.lines.into_iter().map(Line::from).collect();
        let matches = (0..lines.len()).map(|index| Scored { index, score: 0.0, finish: 0 }).collect();
        let mut picker = Self {
            lines,
            matches,
            query: open.query,
            mode: open.mode,
            ranker: open.ranker,
            lua_keys: open.lua_keys.into_iter().collect(),
            multi: open.multi,
            marks_column: open.marks_column,
            follows: open.follows,
            prompt: open.prompt,
            empty: open.empty,
            footer: open.footer,
            note: open.note,
            ..Self::default()
        };
        if !picker.query.is_empty() {
            picker.refilter();
        }
        picker
    }

    /// The kernel filters the lines: Lua filters a regular expression, and
    /// the lines of a picker that ranks them.
    fn kernel_filters(&self) -> bool {
        self.ranker == Ranker::Kernel && self.mode != Mode::Regex
    }

    /// Filter the lines again for what is typed. A query typed on from the
    /// last one only narrows its matches, so it starts from them. When Lua
    /// filters, only the selection goes back to the top: Lua gives the
    /// matches (`set_matches`).
    fn refilter(&mut self) {
        if self.kernel_filters() {
            let (before, mode) = &self.filtered;
            let narrows = *mode == self.mode && matcher::narrows(before, &self.query, self.mode);
            let base: Vec<usize> = if narrows {
                self.matches.iter().map(|m| m.index).collect()
            } else {
                (0..self.lines.len()).collect()
            };
            self.matches = matcher::filter(&self.query, &self.lines, base.into_iter(), self.mode);
            self.spans.clear();
            self.filtered = (self.query.clone(), self.mode);
        }
        self.selected = 0;
        self.top = 0;
    }

    /// Filter each line again, as after the picker read more lines.
    pub(crate) fn refilter_all(&mut self) {
        self.filtered = (String::new(), self.mode);
        self.refilter();
    }

    /// The matches that Lua found, best first when `sorted` is false and
    /// in the order of the score when it is true.
    pub(crate) fn set_matches(&mut self, found: &[LuaMatch], sort: bool) {
        let mut pairs: Vec<(Scored, Option<(usize, usize)>)> = found
            .iter()
            .filter(|m| m.line >= 1 && m.line <= self.lines.len())
            .map(|m| (Scored { index: m.line - 1, score: m.score, finish: 0 }, m.span))
            .collect();
        if sort {
            let order = matcher::by_score(&self.lines);
            pairs.sort_by(|a, b| order(&a.0, &b.0));
        }
        (self.matches, self.spans) = pairs.into_iter().unzip();
        self.filtered = (self.query.clone(), self.mode);
        self.selected = 0;
        self.top = 0;
    }

    pub(crate) fn add(&mut self, lines: Vec<PickLine>) {
        self.lines.extend(lines.into_iter().map(Line::from));
    }

    /// Give the line `line` (from 1) other texts, after an action changed
    /// its item. The list keeps its order and its selection.
    pub(crate) fn set_line(&mut self, line: usize, given: PickLine) {
        if let Some(slot) = line.checked_sub(1).and_then(|at| self.lines.get_mut(at)) {
            *slot = given.into();
        }
    }

    pub(crate) fn set_note(&mut self, note: Option<String>) {
        self.note = note;
    }

    pub(crate) fn set(&mut self, set: PickSet) {
        let mut again = false;
        if let Some(mode) = set.mode {
            again |= mode != self.mode;
            self.mode = mode;
        }
        if let Some(query) = set.query {
            again |= query != self.query;
            self.query = query;
        }
        if again {
            self.refilter();
        }
        if let Some(selected) = set.selected {
            self.selected = selected.clamp(1, self.matches.len().max(1)) - 1;
        }
        if let Some(line) = set.line
            && let Some(at) = self.matches.iter().position(|m| m.index + 1 == line)
        {
            self.selected = at;
            self.top = at.saturating_sub(3);
        }
        if let Some(marked) = set.marked {
            self.marked = marked.into_iter().filter(|&l| l >= 1 && l <= self.lines.len()).map(|l| l - 1).collect();
        }
    }

    /// The line under the selection, from 0.
    fn current(&self) -> Option<usize> {
        self.matches.get(self.selected).map(|m| m.index)
    }

    pub(crate) fn state(&self) -> PickState {
        PickState {
            query: self.query.clone(),
            mode: self.mode,
            selected: self.selected + 1,
            current: self.current().map(|line| line + 1),
            top: self.top + 1,
            rows: self.rows,
            matched: self.matches.len(),
            lines: self.lines.len(),
            marked: self.marked.iter().map(|line| line + 1).collect(),
        }
    }

    /// The lines that match, from 1, best first.
    pub(crate) fn matches(&self) -> Vec<usize> {
        self.matches.iter().map(|m| m.index + 1).collect()
    }

    /// Take the key `key`, as Lua gives it. None when it is not a key of
    /// the picker.
    pub(crate) fn key(&mut self, key: &str) -> Option<Changed> {
        PickKey::of(key, self.multi).map(|key| self.apply(key))
    }

    /// Take the key `key` in the kernel, while the picker has the keys.
    /// None when Lua takes it: a key that Lua named at the open (an
    /// action of the picker, a key of every picker), a key that is not a
    /// move, a mark or an edit of the query (Enter, Escape), or a key that
    /// changes the query while Lua filters. Some with true when Lua hears
    /// the moves and the line selected changed.
    pub(crate) fn read(&mut self, key: &str) -> Option<bool> {
        if self.lua_keys.contains(key) {
            return None;
        }
        let key = PickKey::of(key, self.multi)?;
        if key.edits_query() && !self.kernel_filters() {
            return None;
        }
        let before = self.current();
        self.apply(key);
        Some(self.follows && self.current() != before)
    }

    fn apply(&mut self, key: PickKey) -> Changed {
        match key {
            PickKey::Move(by) => self.step(by),
            PickKey::PageDown => {
                self.selected = (self.selected + self.page()).min(self.matches.len().saturating_sub(1));
            }
            PickKey::PageUp => self.selected = self.selected.saturating_sub(self.page()),
            PickKey::Home => self.selected = 0,
            PickKey::End => self.selected = self.matches.len().saturating_sub(1),
            PickKey::Mark(by) => {
                if let Some(line) = self.current()
                    && !self.marked.remove(&line)
                {
                    self.marked.insert(line);
                }
                self.step(by);
            }
            PickKey::MarkAll => {
                let all = !self.matches.is_empty() && self.matches.iter().all(|m| self.marked.contains(&m.index));
                for m in &self.matches {
                    if all {
                        self.marked.remove(&m.index);
                    } else {
                        self.marked.insert(m.index);
                    }
                }
            }
            PickKey::Clear => return self.typed(String::new()),
            PickKey::DeleteWord => {
                let kept = self.query.trim_end_matches(' ');
                let kept = kept.trim_end_matches(|c| c != ' ');
                return self.typed(kept.to_string());
            }
            PickKey::DeleteChar => {
                let mut query = self.query.clone();
                if query.pop().is_none() {
                    return Changed::Nothing;
                }
                return self.typed(query);
            }
            PickKey::Type(text) => {
                let query = format!("{}{text}", self.query);
                return self.typed(query);
            }
        }
        Changed::List
    }

    fn typed(&mut self, query: String) -> Changed {
        self.query = query;
        self.refilter();
        Changed::Query
    }

    fn page(&self) -> usize {
        self.rows.unwrap_or(PAGE)
    }

    /// Move the selection by `by` matches, around the ends.
    fn step(&mut self, by: isize) {
        let n = self.matches.len();
        if n == 0 {
            return;
        }
        let back = by.unsigned_abs() % n;
        let ahead = if by < 0 { n - back } else { back };
        self.selected = (self.selected + ahead) % n;
    }
}

/// The pickers of the seats, and which view has the keys in each seat.
#[derive(Debug, Default)]
pub(crate) struct Pickers {
    open: HashMap<u64, Picker>,
    /// The modal view that takes the next key of each seat, as Lua's keymap
    /// routes it, when no prompt, macro or waiting key comes first.
    readers: HashMap<u64, String>,
}

impl Pickers {
    pub(crate) fn open(&mut self, seat: u64, open: PickOpen) {
        self.open.insert(seat, Picker::open(open));
    }

    pub(crate) fn close(&mut self, seat: u64) {
        self.open.remove(&seat);
    }

    pub(crate) fn get(&self, seat: u64) -> Option<&Picker> {
        self.open.get(&seat)
    }

    pub(crate) fn get_mut(&mut self, seat: u64) -> Option<&mut Picker> {
        self.open.get_mut(&seat)
    }

    pub(crate) fn set_reader(&mut self, seat: u64, view: Option<String>) {
        match view {
            Some(view) => self.readers.insert(seat, view),
            None => self.readers.remove(&seat),
        };
    }

    /// An input of `seat` went to Lua: Lua can close the picker or move
    /// the focus, so the kernel reads no key of the seat until Lua names
    /// the reader again at the close of the turn.
    pub(crate) fn give_to_lua(&mut self, seat: u64) {
        self.readers.remove(&seat);
    }

    /// The prompt of the command line of the seat has the keys.
    pub(crate) fn prompt_reads(&self, seat: u64) -> bool {
        self.readers.get(&seat).is_some_and(|view| view == PROMPT)
    }

    /// The picker of the seat while it has the keys.
    pub(crate) fn reading(&mut self, seat: u64) -> Option<&mut Picker> {
        if self.readers.get(&seat).is_some_and(|view| view == VIEW) { self.open.get_mut(&seat) } else { None }
    }
}

impl Closing for Pickers {
    fn close_seat(&mut self, seat: SeatId) {
        self.open.remove(&seat);
        self.readers.remove(&seat);
    }
}
