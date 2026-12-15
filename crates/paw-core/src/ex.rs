//! The grammar of a command line (ADR 0127): what a line typed after `:`
//! says, as syntax. A line has a range of parts, a range of time and a
//! command with its arguments:
//!
//! ```text
//! :t2,t4 5,8d a      parts 2 to 4, bars 5 to 8, the command `d`, register a
//! :.,.+3>>           from the bar of the cursor, 4 bars, `>` two steps
//! :part.add Bass volume=-6
//! ```
//!
//! The parse reads no model: a bar, a mark or a part is a number or a
//! name here. Lua finds what each names (`runtime/lua/paw/ex.tl`), and
//! the errors of that step stay there. The errors of the syntax are here,
//! with the words that the Lua parser gave.
//!
//! Each place in the text is a byte from 1, as in Lua.

use schemars::JsonSchema;
use serde::Serialize;

#[cfg(test)]
mod tests;

/// A command as Lua keeps it (`paw.commands`), for the reading and the
/// completion of a line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ExName {
    pub name: String,
    /// What the command does, or `→ name` for another name of a command.
    pub desc: String,
    /// Lua completes its arguments.
    pub completes: bool,
    /// The command line tells Lua about a line of this command as it is
    /// typed, for a preview (`:s`, `:g`, `:v`).
    pub previews: bool,
}

/// A command with its name in lower case, which the completion reads.
#[derive(Debug)]
struct Known {
    command: ExName,
    lower: String,
}

/// The names of the commands, sorted. A command name decides where the
/// name of a command ends (`co16` is `co` with `16`). Lua changes one
/// name at each change of its registry of commands.
#[derive(Debug, Default)]
pub(crate) struct Names(std::collections::BTreeMap<String, Known>);

impl Names {
    /// Add the command, or replace the command of the same name.
    pub(crate) fn put(&mut self, command: ExName) {
        let lower = command.name.to_lowercase();
        self.0.insert(command.name.clone(), Known { command, lower });
    }

    pub(crate) fn remove(&mut self, name: &str) {
        self.0.remove(name);
    }

    pub(crate) fn has(&self, name: &str) -> bool {
        self.0.contains_key(name)
    }

    pub(crate) fn get(&self, name: &str) -> Option<&ExName> {
        self.0.get(name).map(|known| &known.command)
    }

    /// The rule of the completion of a name, for the command line and for
    /// `paw.commands.complete`: the names that start with `typed`, then
    /// those that hold it, case aside, each part sorted.
    pub(crate) fn completing<'a>(&'a self, typed: &str) -> impl Iterator<Item = (&'a str, &'a str)> + 'a {
        let lower = typed.to_lowercase();
        let (starts, holds): (Vec<&Known>, Vec<&Known>) = self
            .0
            .values()
            .filter(|known| known.lower.contains(&lower))
            .partition(|known| known.lower.starts_with(&lower));
        starts.into_iter().chain(holds).map(|known| (known.command.name.as_str(), known.command.desc.as_str()))
    }
}

impl FromIterator<ExName> for Names {
    fn from_iter<I: IntoIterator<Item = ExName>>(commands: I) -> Self {
        let mut names = Self::default();
        for command in commands {
            names.put(command);
        }
        names
    }
}

/// A move of an address or of a part, as typed: `+2`, `-`, `+`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct ExOffset {
    /// The bars, beats or parts, with the sign.
    pub by: i64,
    /// The byte from 1 where the address of this offset starts.
    pub from: usize,
    /// The byte from 1 where this offset ends. The text of the address up
    /// to this offset is the line from `from` to `to`.
    pub to: usize,
}

/// A place of time (`5`, `5.3`, `.`, `$`, `'a`, `'<`), with its offsets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schemars(rename = "ExAddress")]
pub(crate) enum ExAddress {
    /// A bar by its number, from 1. `song`: after `@`, a bar of the song
    /// whatever bar the scope shows there.
    Bar { bar: i64, song: bool, offsets: Vec<ExOffset> },
    /// A beat of a bar (`5.3`). `text` is the address without `@`.
    Beat { bar: i64, beat: i64, song: bool, text: String, offsets: Vec<ExOffset> },
    /// The bar of the cursor: `.`, or an offset with no place before it.
    Cursor { offsets: Vec<ExOffset> },
    /// The last bar: `$`.
    Last { offsets: Vec<ExOffset> },
    /// A mark: `'a`, or `'<` and `'>`, the ends of the last selection.
    Mark { name: String, offsets: Vec<ExOffset> },
}

/// A part by its place in the parts of the scope (`2`, `.`, `$`), with
/// its offsets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schemars(rename = "ExPart")]
pub(crate) enum ExPart {
    /// The part with this number, from 1.
    Number { number: i64, by: i64, text: String },
    /// The part of the cursor.
    Cursor { by: i64, text: String },
    /// The last part.
    Last { by: i64, text: String },
}

/// A range of parts, after `t`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schemars(rename = "ExParts")]
pub(crate) enum ExParts {
    /// `t*`: each part of the scope.
    All,
    /// `t/Drums/`: the parts whose name holds `name`.
    Named { name: String },
    /// `t'<,'>`: the parts of the last selection.
    Selection,
    /// `t2`, `t2,t4`, `t.,$`. `text` is the whole range, with `t`.
    Span { first: ExPart, last: Option<ExPart>, text: String },
}

/// A range of time.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case")]
#[schemars(rename = "ExTime")]
pub(crate) enum ExTime {
    /// `%`: the time of the scope, or the whole song.
    Whole,
    /// `'<,'>`: the last selection.
    Selection,
    /// One place, or two with `,` or `;` between them. `text` is the
    /// range as typed.
    Span { first: ExAddress, second: Option<ExAddress>, text: String },
}

/// The range at the start of a line: parts, time or both.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct ExRange {
    pub parts: Option<ExParts>,
    pub time: Option<ExTime>,
    /// Where the range of parts ends, before the spaces after it.
    pub parts_stop: usize,
    /// Where the range ends: after its time, else after its parts.
    pub stop: usize,
    /// One plain number and no parts (`:5`): a count to a command that
    /// takes no range.
    pub count: Option<i64>,
}

/// The command of a line: its name and the text after it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct ExCommand {
    /// The name as typed, with its `!`: `d!`, `quantize`, `>`, `&&`.
    pub name: String,
    /// The name ends with `!`.
    pub bang: bool,
    /// The text after the name.
    pub args: String,
    /// How many times `>` or `<` was typed.
    pub steps: Option<usize>,
    /// The text after the name is one name of a register (`:5,8y a`).
    pub register: Option<String>,
}

/// A word of the arguments: `Bass`, `volume=-6`, `"Lead Guitar"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, JsonSchema)]
pub(crate) struct ExWord {
    /// The value, without its quotes and without `key=`.
    pub value: String,
    /// The word had quotes: its value is text, never a number.
    pub quoted: bool,
    /// The name before `=`, for a named argument.
    pub key: Option<String>,
}

/// A whole line: its range and its command.
#[cfg(test)]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ExLine {
    pub range: Option<ExRange>,
    pub command: Option<ExCommand>,
    /// What is wrong with the syntax of the line. The other fields are
    /// empty then.
    pub error: Option<String>,
}

/// An error of the syntax: the words that the user sees.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub(crate) struct ExError(pub String);

type Read<T> = Result<T, ExError>;

fn fail<T>(text: String) -> Read<T> {
    Err(ExError(text))
}

/// The bytes of a line, read from a place.
struct Scan<'a> {
    text: &'a str,
}

impl<'a> Scan<'a> {
    fn byte(&self, at: usize) -> Option<u8> {
        self.text.as_bytes().get(at).copied()
    }

    /// The text from `from` to `to`, both bytes from 0, `to` left out.
    fn slice(&self, from: usize, to: usize) -> &'a str {
        self.text.get(from..to.min(self.text.len())).unwrap_or("")
    }

    fn skip_spaces(&self, mut at: usize) -> usize {
        while self.byte(at).is_some_and(is_space) {
            at += 1;
        }
        at
    }

    fn digits(&self, at: usize) -> usize {
        let mut end = at;
        while self.byte(end).is_some_and(|b| b.is_ascii_digit()) {
            end += 1;
        }
        end
    }

    /// The number of the digits from `at` to `end`.
    fn number(&self, at: usize, end: usize) -> Read<i64> {
        let digits = self.slice(at, end);
        digits.parse().or_else(|_| fail(format!("`{digits}`: the number is too large")))
    }

    /// `'<,'>` with any spaces around the comma, at `at`: where it ends.
    fn selection(&self, at: usize) -> Option<usize> {
        if self.slice(at, at + 2) != "'<" {
            return None;
        }
        let comma = self.skip_spaces(at + 2);
        if self.byte(comma) != Some(b',') {
            return None;
        }
        let close = self.skip_spaces(comma + 1);
        (self.slice(close, close + 2) == "'>").then_some(close + 2)
    }

    /// The offsets (`+`, `-3`) at `at`: each with the place where the
    /// address starts (`start`) and where the offset ends, and where they
    /// all end.
    fn offsets(&self, start: usize, mut at: usize) -> Read<(Vec<ExOffset>, usize)> {
        let mut out = Vec::new();
        while let Some(sign @ (b'+' | b'-')) = self.byte(at) {
            let end = self.digits(at + 1);
            let n = if end == at + 1 { 1 } else { self.number(at + 1, end)? };
            let by = if sign == b'-' { -n } else { n };
            out.push(ExOffset { by, from: start + 1, to: end });
            at = end;
        }
        Ok((out, at))
    }

    /// One place of time at `at`, and where it ends. None when no place
    /// starts there.
    fn address(&self, at: usize) -> Read<Option<(ExAddress, usize)>> {
        let song = self.byte(at) == Some(b'@');
        let start = if song { at + 1 } else { at };
        let end = self.digits(start);
        if song && end == start {
            return fail("`@` names a bar of the song: `@19`".to_owned());
        }
        if end > start {
            return self.numbered(start, end, song).map(Some);
        }
        let (place, after): (fn(Vec<ExOffset>) -> ExAddress, usize) = match self.byte(at) {
            Some(b'.') => (|offsets| ExAddress::Cursor { offsets }, at + 1),
            Some(b'$') => (|offsets| ExAddress::Last { offsets }, at + 1),
            Some(b'+' | b'-') => (|offsets| ExAddress::Cursor { offsets }, at),
            Some(b'\'') if self.byte(at + 1).is_some_and(|b| b.is_ascii_alphabetic() || b == b'<' || b == b'>') => {
                let name = self.slice(at + 1, at + 2).to_owned();
                let (offsets, stop) = self.offsets(at, at + 2)?;
                return Ok(Some((ExAddress::Mark { name, offsets }, stop)));
            }
            _ => return Ok(None),
        };
        let (offsets, stop) = self.offsets(at, after)?;
        Ok(Some((place(offsets), stop)))
    }

    /// A bar or a beat whose digits go from `start` to `end`, and where it
    /// ends with its offsets.
    fn numbered(&self, start: usize, end: usize, song: bool) -> Read<(ExAddress, usize)> {
        let bar = self.number(start, end)?;
        let beat_end = if self.byte(end) == Some(b'.') { self.digits(end + 1) } else { end };
        if beat_end > end + 1 {
            let beat = self.number(end + 1, beat_end)?;
            let text = self.slice(start, beat_end).to_owned();
            let (offsets, stop) = self.offsets(start, beat_end)?;
            return Ok((ExAddress::Beat { bar, beat, song, text, offsets }, stop));
        }
        if bar < 1 {
            return fail(format!("`{}`: bars count from 1", self.slice(start, end)));
        }
        let (offsets, stop) = self.offsets(start, end)?;
        Ok((ExAddress::Bar { bar, song, offsets }, stop))
    }

    /// A range of time at `at`, and where it ends.
    fn time(&self, at: usize) -> Read<Option<(ExTime, usize)>> {
        if self.byte(at) == Some(b'%') {
            return Ok(Some((ExTime::Whole, at + 1)));
        }
        if let Some(end) = self.selection(at) {
            return Ok(Some((ExTime::Selection, end)));
        }
        let Some((first, mut end)) = self.address(at)? else { return Ok(None) };
        let mut second = None;
        if let Some(b',' | b';') = self.byte(end) {
            let Some((place, stop)) = self.address(end + 1)? else {
                return fail(format!("`{}`: a range needs a second place: `5,8`", self.slice(at, end + 1)));
            };
            second = Some(place);
            end = stop;
        }
        let text = self.slice(at, end).to_owned();
        Ok(Some((ExTime::Span { first, second, text }, end)))
    }

    /// A part by its place at `at`, and where it ends. None when no part
    /// starts there.
    fn part(&self, at: usize) -> Read<Option<(ExPart, usize)>> {
        let end = self.digits(at);
        let after = if end > at { end } else { at + 1 };
        let number = if end > at { Some(self.number(at, end)?) } else { None };
        let base = self.byte(at);
        if number.is_none() && !matches!(base, Some(b'.' | b'$')) {
            return Ok(None);
        }
        let (by, stop) = self.part_offsets(after)?;
        let text = self.slice(at, stop).to_owned();
        let part = match (number, base) {
            (Some(number), _) => ExPart::Number { number, by, text },
            (None, Some(b'.')) => ExPart::Cursor { by, text },
            (None, _) => ExPart::Last { by, text },
        };
        Ok(Some((part, stop)))
    }

    /// The sum of the offsets of a part at `at`, and where they end.
    fn part_offsets(&self, at: usize) -> Read<(i64, usize)> {
        let (offsets, stop) = self.offsets(at, at)?;
        Ok((offsets.iter().fold(0_i64, |sum, offset| sum.saturating_add(offset.by)), stop))
    }

    /// A range of parts at `at` (`t2`, `t2,t4`, `t*`, `t/Drums/`,
    /// `t'<,'>`), and where it ends.
    fn parts(&self, at: usize) -> Read<Option<(ExParts, usize)>> {
        if self.byte(at) != Some(b't') {
            return Ok(None);
        }
        let next = at + 1;
        match self.byte(next) {
            Some(b'*') => return Ok(Some((ExParts::All, next + 1))),
            Some(b'/') => {
                let rest = self.slice(next + 1, self.text.len());
                let (name, stop) = match rest.find('/') {
                    Some(close) => (&rest[..close], next + 1 + close + 1),
                    None => (rest, self.text.len()),
                };
                return Ok(Some((ExParts::Named { name: name.to_owned() }, stop)));
            }
            _ => {}
        }
        if let Some(end) = self.selection(next) {
            return Ok(Some((ExParts::Selection, end)));
        }
        if !self.byte(next).is_some_and(|b| b.is_ascii_digit() || b == b'.' || b == b'$') {
            return Ok(None);
        }
        let Some((first, mut end)) = self.part(next)? else { return Ok(None) };
        let mut last = None;
        if self.byte(end) == Some(b',') {
            let more = if self.byte(end + 1) == Some(b't') { end + 2 } else { end + 1 };
            let Some((part, stop)) = self.part(more)? else {
                return fail(format!("`{}`: a range of parts needs a second part: `t2,t4`", self.slice(at, more)));
            };
            last = Some(part);
            end = stop;
        }
        let text = self.slice(at, end).to_owned();
        Ok(Some((ExParts::Span { first, last, text }, end)))
    }
}

/// Lua's `%s`: a space, a tab, a new line, a vertical tab, a form feed or
/// a carriage return.
fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\x0b' | b'\x0c' | b'\r')
}

/// The range at the byte `from` (from 1) of `line`, after the spaces
/// there. With `parts` false, it reads no range of parts: a view read its
/// own addresses there. None when no range starts there.
pub(crate) fn range(line: &str, from: usize, parts: bool) -> Read<Option<ExRange>> {
    let scan = Scan { text: line };
    let start = scan.skip_spaces(from.saturating_sub(1));
    let found_parts = if parts { scan.parts(start)? } else { None };
    let parts_stop = found_parts.as_ref().map_or(start, |(_, stop)| *stop);
    let time_at = scan.skip_spaces(parts_stop);
    let found_time = scan.time(time_at)?;
    if found_parts.is_none() && found_time.is_none() {
        return Ok(None);
    }
    let stop = found_time.as_ref().map_or(parts_stop, |(_, stop)| *stop);
    let count = match (&found_parts, &found_time) {
        (None, Some((ExTime::Span { first: ExAddress::Bar { bar, song: false, offsets }, second: None, .. }, _))) if offsets.is_empty() => {
            Some(*bar)
        }
        _ => None,
    };
    Ok(Some(ExRange {
        parts: found_parts.map(|(parts, _)| parts),
        time: found_time.map(|(time, _)| time),
        parts_stop: parts_stop + 1,
        stop: stop + 1,
        count,
    }))
}

/// The command at the start of `rest` (the line after its range). None
/// when no name starts there. `names` decides where a name ends: `co16`
/// is the command `co` when `co16` is not a command.
pub(crate) fn command(rest: &str, names: &Names) -> Read<Option<ExCommand>> {
    let scan = Scan { text: rest };
    let start = scan.skip_spaces(0);
    let mut end = start;
    while let Some(b'<' | b'>') = scan.byte(end) {
        end += 1;
    }
    if end > start {
        let symbols = scan.slice(start, end);
        if symbols.contains('<') && symbols.contains('>') {
            return fail(format!("`{symbols}`: `>` or `<`, not both"));
        }
        let name = symbols[..1].to_owned();
        return Ok(Some(ExCommand::new(name, scan.slice(end, rest.len()), Some(end - start))));
    }
    if scan.byte(start) == Some(b'&') {
        let end = if scan.byte(start + 1) == Some(b'&') { start + 2 } else { start + 1 };
        let name = scan.slice(start, end).to_owned();
        return Ok(Some(ExCommand::new(name, scan.slice(end, rest.len()), None)));
    }
    if !scan.byte(start).is_some_and(|b| b.is_ascii_alphabetic() || b == b'_') {
        return Ok(None);
    }
    let mut end = start + 1;
    while scan.byte(end).is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-')) {
        end += 1;
    }
    if scan.byte(end) == Some(b'!') {
        end += 1;
    }
    let named = |end: usize| ExCommand::new(scan.slice(start, end).to_owned(), scan.slice(end, rest.len()), None);
    if names.has(scan.slice(start, end)) {
        return Ok(Some(named(end)));
    }
    let mut word = start;
    while scan.byte(word).is_some_and(|b| b.is_ascii_alphabetic()) {
        word += 1;
    }
    let with_bang = if scan.byte(word) == Some(b'!') { word + 1 } else { word };
    if names.has(scan.slice(start, with_bang)) {
        return Ok(Some(named(with_bang)));
    }
    Ok(Some(named(end)))
}

impl ExCommand {
    fn new(name: String, args: &str, steps: Option<usize>) -> Self {
        Self { bang: name.ends_with('!'), name, args: args.to_owned(), steps, register: register(args) }
    }
}

/// The words of `text`: split at spaces, a quoted stretch kept whole and
/// its quotes taken off, and `key=value` read as a named word.
pub(crate) fn words(text: &str) -> Vec<ExWord> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    loop {
        while bytes.get(at).copied().is_some_and(is_space) {
            at += 1;
        }
        if at >= bytes.len() {
            return out;
        }
        let (mut value, mut quoted, mut head) = (String::new(), false, None::<&str>);
        while let Some(&byte) = bytes.get(at).filter(|&&b| !is_space(b)) {
            if byte == b'"' || byte == b'\'' {
                let close = text[at + 1..].find(char::from(byte)).map_or(text.len(), |close| at + 1 + close);
                value.push_str(&text[at + 1..close]);
                at = close + 1;
                quoted = true;
                head.get_or_insert("");
            } else {
                let mut end = at;
                while bytes.get(end).is_some_and(|&b| !is_space(b) && b != b'"' && b != b'\'') {
                    end += 1;
                }
                value.push_str(&text[at..end]);
                head.get_or_insert(&text[at..end]);
                at = end;
            }
        }
        let key = head.and_then(key_of);
        if let Some(key) = &key {
            value.drain(..=key.len());
        }
        out.push(ExWord { value, quoted, key });
    }
}

/// The name of `key=` at the start of `head`.
fn key_of(head: &str) -> Option<String> {
    let bytes = head.as_bytes();
    let first = *bytes.first()?;
    if !(first.is_ascii_alphabetic() || first == b'_') {
        return None;
    }
    let end = bytes.iter().position(|&b| !(b.is_ascii_alphanumeric() || b == b'_'))?;
    (bytes[end] == b'=').then(|| head[..end].to_owned())
}

/// The name of a register, when `args` is one: a letter, a digit, `"`,
/// `_` or `-`, with spaces around it.
fn register(args: &str) -> Option<String> {
    let name = args.trim_matches(is_space_char);
    let mut chars = name.chars();
    let first = chars.next()?;
    (chars.next().is_none() && (first.is_ascii_alphanumeric() || matches!(first, '"' | '_' | '-'))).then(|| name.to_owned())
}

fn is_space_char(c: char) -> bool {
    u8::try_from(c).is_ok_and(is_space)
}

/// Read a whole line, as typed after `:`.
#[cfg(test)]
pub(crate) fn line(line: &str, names: &Names) -> ExLine {
    read_line(line, names).unwrap_or_else(|error| ExLine { error: Some(error.0), ..ExLine::default() })
}

#[cfg(test)]
fn read_line(text: &str, names: &Names) -> Read<ExLine> {
    let range = range(text, 1, true)?;
    let rest = range.as_ref().map_or(text, |range| text.get(range.stop - 1..).unwrap_or(""));
    if rest.bytes().all(is_space) {
        return Ok(ExLine { range, ..ExLine::default() });
    }
    let Some(command) = command(rest, names)? else {
        return fail(format!("`{}`: not a command", rest.trim_matches(is_space_char)));
    };
    Ok(ExLine { range, command: Some(command), error: None })
}
