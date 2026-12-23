//! The prompts of the command line (ADR 0127, the order of the lookup):
//! the text of the prompt of each seat, the cursor in it, the history and
//! the list of completions. The kernel reads the keys that edit the text
//! (`Prompt::read`), and so does Lua for the keys that come through
//! `paw.keymap.feed` (`paw.api.cmdline_read`): one reader serves both.
//! The kernel completes the names of commands itself. It calls Lua after
//! a change only when Lua must hear it (`Prompt::settle`).
//!
//! Lua keeps the rest of a prompt (runtime/lua/paw/views/cmdline.tl):
//! what Enter runs, a key of the prompt's own, the drawing, and where the
//! prompt shows.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::ex::{self, Names};
use crate::closing::Closing;
use crate::keymap::has_alt;
use crate::view_state::SeatId;

#[cfg(test)]
mod tests;

/// Who finds what could finish the text of a prompt.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "PromptCompletion")]
pub(crate) enum Completion {
    /// The prompt has no completion.
    #[default]
    None,
    /// Lua completes after each change.
    Lua,
    /// A command line: the kernel completes the names of commands, Lua the
    /// rest (a range, a pattern, the arguments of a command that has a
    /// completer).
    Ex,
}

/// Who hears the text of a prompt as it changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "PromptPreview")]
pub(crate) enum Preview {
    /// Nobody.
    #[default]
    None,
    /// Lua hears each change.
    Each,
    /// A command line: Lua hears a line with a range, a pattern command
    /// (`:s`, `:g`, `:v`) or an error of its syntax, and the line after
    /// such a line, so that the views show what the line acts on.
    Ex,
}

/// What Lua gives when a prompt opens (`paw.api.cmdline_open`).
#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PromptOpen {
    /// What the prompt asks, before the text.
    pub prompt: String,
    /// The text that the prompt starts with.
    pub text: String,
    /// The start text is selected: the first key typed replaces it.
    pub selected: bool,
    /// The lines of the history of the prompt, the oldest first.
    pub history: Vec<String>,
    /// The kernel can read the keys of the prompt: it has no keys of its
    /// own in Lua.
    pub reads: bool,
    pub complete: Completion,
    pub preview: Preview,
    pub draws: Draws,
}

/// What a key that the kernel read in a prompt draws again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "PromptDraws")]
pub(crate) enum Draws {
    /// The whole screen: the prompt shows beside what it is about, or its
    /// preview changes the views.
    #[default]
    Whole,
    /// Only the line and the list of completions.
    Line,
}

/// A candidate of completion: the whole text it makes, the part shown,
/// and what it is.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize, JsonSchema)]
#[schemars(rename = "PromptMatch")]
pub(crate) struct Match {
    pub text: String,
    pub label: String,
    #[serde(default)]
    pub desc: Option<String>,
}

/// What a key did to a prompt.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
#[schemars(rename = "PromptRead")]
pub(crate) enum Read {
    /// The cursor moved: the line draws again.
    Moved,
    /// The text changed. With `refresh`, the list of completions is found
    /// again.
    Edited { refresh: bool },
    /// A candidate of the list went into the text.
    Chose,
    /// Enter: the prompt runs its text.
    Enter,
    /// Backspace with no text: the prompt closes.
    Closes,
}

/// What a prompt is, for Lua and the frontends (`paw.api.cmdline_state`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct PromptState {
    pub prompt: String,
    /// The text before the cursor, and after it.
    pub before: String,
    pub after: String,
    pub selected: bool,
    /// The candidates in view, `VISIBLE_MATCHES` at most, the first at the
    /// place `first` of the list. None when they are not found yet.
    pub matches: Option<Vec<Match>>,
    /// The place of the first candidate in view, from 1.
    pub first: usize,
    /// How many candidates there are.
    pub total: usize,
    /// The candidate chosen, from 1, or 0.
    pub chosen: usize,
    /// The few words that the preview of the text says, and "error" when
    /// they say what is wrong.
    pub note: Option<String>,
    pub level: Option<String>,
}

/// How many candidates a prompt shows at once, and so how many
/// `PromptState` gives.
pub(crate) const VISIBLE_MATCHES: usize = 10;

/// What the kernel must ask of Lua after a key that it read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[schemars(rename = "PromptHeard")]
pub(crate) struct Heard {
    /// Lua hears the change: it finds the completions when `refresh`, and
    /// runs the preview.
    pub lua: bool,
    pub refresh: bool,
}

/// The prompt of one seat.
#[derive(Clone, Debug, Default)]
pub(crate) struct Prompt {
    open: PromptOpen,
    chars: Vec<char>,
    /// The cursor, in characters from the start.
    pos: usize,
    selected: bool,
    /// The line of the history that shows, from 0; none for the line
    /// typed.
    index: Option<usize>,
    matches: Option<Vec<Match>>,
    chosen: usize,
    note: Option<(String, Option<String>)>,
    /// The last change of a command line went to the preview in Lua.
    lit: bool,
    /// The keys that the kernel read since Lua last took them.
    read_keys: Vec<String>,
}

/// A key that names no character: `<CR>`, `<C-w>`.
fn special(key: &str) -> bool {
    key.len() > 2 && key.starts_with('<') && key.ends_with('>')
}

/// A key that deletes text.
fn deletes(key: &str) -> bool {
    matches!(key, "<BS>" | "<Del>" | "<C-u>" | "<C-w>" | "<A-BS>")
}

impl Prompt {
    pub(crate) fn new(open: PromptOpen) -> Self {
        let mut prompt = Self { selected: open.selected, ..Self::default() };
        prompt.set_text(&open.text);
        prompt.open = open;
        prompt
    }

    pub(crate) fn reads(&self) -> bool {
        self.open.reads
    }

    pub(crate) fn text(&self) -> String {
        self.chars.iter().collect()
    }

    /// Put `text` in place of the text, with the cursor at its end.
    pub(crate) fn set_text(&mut self, text: &str) {
        self.chars = text.chars().collect();
        self.pos = self.chars.len();
    }

    pub(crate) fn state(&self) -> PromptState {
        let first = self.chosen.saturating_sub(VISIBLE_MATCHES - 1).max(1);
        let (note, level) = self.note.clone().map_or((None, None), |(text, level)| (Some(text), level));
        PromptState {
            prompt: self.open.prompt.clone(),
            before: self.chars[..self.pos].iter().collect(),
            after: self.chars[self.pos..].iter().collect(),
            selected: self.selected,
            matches: self.matches.as_ref().map(|list| list[first - 1..list.len().min(first - 1 + VISIBLE_MATCHES)].to_vec()),
            first,
            total: self.matches.as_ref().map_or(0, Vec::len),
            chosen: self.chosen,
            note,
            level,
        }
    }

    pub(crate) fn set_note(&mut self, note: Option<String>, level: Option<String>) {
        self.note = note.map(|note| (note, level));
    }

    fn set_matches(&mut self, matches: Option<Vec<Match>>) {
        self.matches = matches;
        self.chosen = 0;
    }

    /// The candidates found for the text, none chosen. One candidate that
    /// is the text already has nothing to offer.
    pub(crate) fn set_found(&mut self, mut found: Option<Vec<Match>>) {
        if let Some(list) = &mut found
            && list.len() == 1
            && list[0].text == self.text()
        {
            list.clear();
        }
        self.set_matches(found);
    }

    /// Keep a key that the kernel read, for Lua's record of the keys of
    /// the command (`.` types them again).
    pub(crate) fn keep_read_key(&mut self, key: &str) {
        self.read_keys.push(key.to_owned());
    }

    /// Take the keys that the kernel read.
    pub(crate) fn take_read_keys(&mut self) -> Vec<String> {
        std::mem::take(&mut self.read_keys)
    }

    fn chosen(&self) -> Option<&Match> {
        self.chosen.checked_sub(1).and_then(|i| self.matches.as_ref()?.get(i))
    }

    /// Read `key` as the kernel reads it: the selection first, then the
    /// edit. None when Lua takes the key.
    pub(crate) fn read(&mut self, key: &str, names: &Names) -> Option<Read> {
        self.unselect(key).or_else(|| self.edit(key, names))
    }

    /// The first key after a start text that is selected: a character or
    /// a key that deletes clears the text, a move to the start takes the
    /// selection off. Each key takes the selection off.
    pub(crate) fn unselect(&mut self, key: &str) -> Option<Read> {
        if !std::mem::take(&mut self.selected) {
            return None;
        }
        if deletes(key) {
            self.set_text("");
            return Some(Read::Edited { refresh: true });
        }
        if !special(key) || matches!(key, "<Space>" | "<lt>") {
            self.set_text("");
        } else if matches!(key, "<Left>" | "<Home>" | "<C-a>") {
            self.pos = 0;
            return Some(Read::Moved);
        }
        None
    }

    /// Paste `text` at the cursor: a new line is a space.
    pub(crate) fn paste(&mut self, text: &str) {
        if std::mem::take(&mut self.selected) {
            self.set_text("");
        }
        self.insert(&text.replace(['\r', '\n'], " "));
    }

    fn insert(&mut self, text: &str) {
        let before = self.chars.len();
        self.chars.splice(self.pos..self.pos, text.chars());
        self.pos += self.chars.len() - before;
    }

    /// Edit the text by `key`, after the selection. None when Lua takes
    /// the key: Enter on a folder chosen in the list, Escape, the window
    /// of the history, an Alt key but `<A-BS>`, and a completion that Lua finds.
    pub(crate) fn edit(&mut self, key: &str, names: &Names) -> Option<Read> {
        let edited = Read::Edited { refresh: true };
        let chosen = self.chosen().is_some();
        match key {
            "<CR>" if self.chosen().is_some_and(|m| m.label.ends_with('/')) => return None,
            "<CR>" => return Some(Read::Enter),
            "<Esc>" | "<C-c>" | "<C-f>" => return None,
            key if has_alt(key) && key != "<A-BS>" => return None,
            "<Tab>" | "<C-n>" => return self.choose(1, names),
            "<S-Tab>" | "<C-p>" => return self.choose(-1, names),
            "<Down>" if chosen => return self.choose(1, names),
            "<Up>" if chosen => return self.choose(-1, names),
            "<BS>" if self.chars.is_empty() => return Some(Read::Closes),
            "<BS>" if self.pos > 0 => {
                self.pos -= 1;
                self.chars.remove(self.pos);
            }
            "<Del>" if self.pos < self.chars.len() => {
                self.chars.remove(self.pos);
            }
            "<Left>" => self.pos = self.pos.saturating_sub(1),
            "<Right>" => self.pos = (self.pos + 1).min(self.chars.len()),
            "<Home>" | "<C-a>" => self.pos = 0,
            "<End>" | "<C-e>" => self.pos = self.chars.len(),
            "<C-u>" => self.set_text(""),
            "<C-w>" | "<A-BS>" => {
                let mut start = self.pos;
                while start > 0 && self.chars[start - 1] == ' ' {
                    start -= 1;
                }
                while start > 0 && self.chars[start - 1] != ' ' {
                    start -= 1;
                }
                self.chars.drain(start..self.pos);
                self.pos = start;
            }
            "<Up>" | "<Down>" => {
                let lines = self.open.history.len();
                let now = self.index.unwrap_or(lines);
                let next = if key == "<Up>" { now.saturating_sub(1) } else { (now + 1).min(lines) };
                self.index = Some(next);
                let line = self.open.history.get(next).cloned().unwrap_or_default();
                self.set_text(&line);
                return Some(self.changed(Read::Edited { refresh: false }));
            }
            "<Space>" => self.insert(" "),
            "<lt>" => self.insert("<"),
            key if !special(key) => self.insert(key),
            _ => {}
        }
        Some(self.changed(edited))
    }

    /// The list of completions goes after a change of the text, and is
    /// found again only for a text that is not empty.
    fn changed(&mut self, read: Read) -> Read {
        self.set_matches(None);
        match read {
            Read::Edited { refresh } => Read::Edited { refresh: refresh && !self.chars.is_empty() },
            other => other,
        }
    }

    /// Put the candidate `step` places on from the one chosen in the text.
    /// None when Lua must find the candidates first.
    pub(crate) fn choose(&mut self, step: isize, names: &Names) -> Option<Read> {
        if self.open.complete == Completion::None {
            return Some(Read::Chose);
        }
        if self.matches.is_none() {
            let found = self.complete(names)?;
            self.set_found(Some(found));
        }
        let matches = self.matches.as_ref()?;
        let n = isize::try_from(matches.len()).ok()?;
        if n == 0 {
            return Some(Read::Chose);
        }
        let now = isize::try_from(self.chosen).ok()?;
        let next = usize::try_from((now - 1 + step).rem_euclid(n) + 1).ok()?;
        let text = matches[next - 1].text.clone();
        self.set_text(&text);
        self.chosen = next;
        Some(Read::Chose)
    }

    /// The candidates that the kernel finds for the text. None when Lua
    /// finds them.
    pub(crate) fn complete(&self, names: &Names) -> Option<Vec<Match>> {
        if self.open.complete != Completion::Ex {
            return None;
        }
        complete_line(&self.text(), names)
    }

    /// After the kernel read a key: find the completions when it can, and
    /// say what Lua must hear.
    pub(crate) fn settle(&mut self, read: Read, names: &Names) -> Heard {
        let refresh = match read {
            Read::Edited { refresh } => refresh,
            Read::Moved | Read::Chose | Read::Enter | Read::Closes => false,
        };
        let mut heard = Heard::default();
        if refresh {
            match self.complete(names) {
                Some(found) => self.set_found(Some(found)),
                None => heard = Heard { lua: self.open.complete != Completion::None, refresh: true },
            }
        }
        if read == Read::Moved {
            return heard;
        }
        let previews = match self.open.preview {
            Preview::None => false,
            Preview::Each => true,
            Preview::Ex => {
                let now = lights(&self.text(), names);
                std::mem::replace(&mut self.lit, now) || now
            }
        };
        if previews {
            heard.lua = true;
        } else {
            self.note = None;
        }
        heard
    }

    /// A key that changes only the text draws only the line and the list.
    pub(crate) fn draws_line(&self) -> bool {
        self.open.draws == Draws::Line
    }
}

/// The preview of a command line shows something for `line`: a range, an
/// error of the syntax of the range, or a command that previews its
/// arguments (`ExName::previews`: `:s`, `:g`, `:v`).
fn lights(line: &str, names: &Names) -> bool {
    match ex::range(line, 1, true) {
        Ok(None) => ex::command(line, names).ok().flatten().and_then(|c| names.get(c.name.trim_end_matches('!')).map(|known| known.previews)).unwrap_or(false),
        Ok(Some(_)) | Err(_) => true,
    }
}

/// The candidates for a command line, as `paw.commands.complete` gives
/// them for a name of a command. None when Lua finds them: a mark or a
/// part being typed in a range, a field of a pattern, or the arguments of
/// a command that has a completer.
pub(crate) fn complete_line(line: &str, names: &Names) -> Option<Vec<Match>> {
    if in_range_or_pattern(line) {
        return None;
    }
    let split = match ex::range(line, 1, true) {
        Ok(Some(range)) if range.stop > 1 => line.floor_char_boundary(range.stop - 1),
        _ => 0,
    };
    let (head, rest) = line.split_at(split);
    if split > 0 && in_range_or_pattern(rest) {
        return None;
    }
    let mut found = complete_name(rest, names)?;
    if split > 0 {
        for entry in &mut found {
            entry.text.insert_str(0, head);
        }
    }
    Some(found)
}

/// The candidates for a line with no range: the names of commands, or
/// none, or None when a command completes its own arguments in Lua.
fn complete_name(line: &str, names: &Names) -> Option<Vec<Match>> {
    let Some(space) = line.find(|c: char| c.is_ascii_whitespace()).filter(|&at| at > 0) else {
        return Some(names.completing(line).map(|(name, desc)| Match { text: name.to_owned(), label: name.to_owned(), desc: Some(desc.to_owned()) }).collect());
    };
    match names.get(&line[..space]) {
        Some(entry) if entry.completes => None,
        _ => Some(Vec::new()),
    }
}

/// The line ends in a mark (`'a`), a part by its name (`t/Dr`) or a field
/// of a pattern (`:s/ve`): Lua completes them.
fn in_range_or_pattern(line: &str) -> bool {
    let bytes = line.as_bytes();
    let mark = match bytes {
        [before @ .., b'\''] => Some(before),
        [before @ .., b'\'', last] if last.is_ascii_alphabetic() => Some(before),
        _ => None,
    };
    if mark.is_some_and(|before| !before.iter().any(u8::is_ascii_whitespace)) {
        return true;
    }
    if line.trim_start_matches(|c: char| c.is_ascii_whitespace()).strip_prefix("t/").is_some_and(|stem| !stem.contains('/')) {
        return true;
    }
    let word = bytes.iter().rev().take_while(|b| b.is_ascii_alphabetic() || **b == b'_').count();
    let before = &bytes[..bytes.len() - word];
    word > 0 && before.last().is_some_and(|b| matches!(b, b'/' | b'|' | b'!') || b.is_ascii_whitespace()) && has_pattern_command(line)
}

/// `s/`, `g!/`, `v/` somewhere in the line.
fn has_pattern_command(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.iter().enumerate().any(|(i, b)| {
        matches!(b, b's' | b'g' | b'v') && (bytes.get(i + 1) == Some(&b'/') || (bytes.get(i + 1) == Some(&b'!') && bytes.get(i + 2) == Some(&b'/')))
    })
}

/// The prompt of each seat.
#[derive(Debug, Default)]
pub(crate) struct Prompts {
    open: HashMap<SeatId, Prompt>,
}

impl Closing for Prompts {
    fn close_seat(&mut self, seat: SeatId) {
        self.close(seat);
    }
}

impl Prompts {
    pub(crate) fn open(&mut self, seat: SeatId, open: PromptOpen, names: &Names) {
        let mut prompt = Prompt::new(open);
        if prompt.open.preview == Preview::Ex {
            prompt.lit = lights(&prompt.text(), names);
        }
        self.open.insert(seat, prompt);
    }

    pub(crate) fn close(&mut self, seat: SeatId) {
        self.open.remove(&seat);
    }

    pub(crate) fn get(&self, seat: SeatId) -> Option<&Prompt> {
        self.open.get(&seat)
    }

    pub(crate) fn get_mut(&mut self, seat: SeatId) -> Option<&mut Prompt> {
        self.open.get_mut(&seat)
    }
}
