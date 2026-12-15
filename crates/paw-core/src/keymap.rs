//! The keymap of the kernel: the bindings of each mode and scope, the order
//! in which a key finds its binding, and the keys that the kernel takes
//! with no call into Lua (ADR 0127, part 4).
//!
//! Lua keeps what a binding runs (`paw.keymap.set` in
//! runtime/lua/paw/keymap.tl) and gives each binding a number. The kernel
//! keeps the keys of each binding, its scope, its mode and its origin, and
//! finds the binding of typed keys:
//!
//! 1. The scopes, from the most specific: the part of the view at the
//!    cursor, the view, then the global bindings. The first scope with an
//!    exact binding wins.
//! 2. The origins in a scope: the binding of the user, then of an
//!    extension, then the default. In one origin, the binding put last
//!    wins.
//! 3. A longer binding in any scope makes the keys wait for more keys.
//!
//! `<leader>` and `<localleader>` stay as written in a binding. The kernel
//! writes them as the keys that the options name, and a change of an
//! option moves every binding on it.

mod actions;
mod boxes;
mod operators;
mod registers;
mod roll;
mod row_scope;
mod seats;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::rc::Rc;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) use actions::{Action, MixerMotion, Over, off_master, part_of, set_part, set_tick};
pub(crate) use boxes::{BoxAction, only as box_only};
pub(crate) use operators::{CursorPlace, Done, Edit, Level, Object, Operator, Region, RegionKind, Said, Target, TimeCell, settle};
pub(crate) use registers::{Change, Registers};
pub(crate) use roll::{Aimed, NoteGrid, RollMotion, RollNative, RollStep, RollTarget, aim, pitch_moved, roll_bounds, roll_cursor_at};
pub(crate) use row_scope::{HeadScope, HeadScopes, RowAt};
pub(crate) use seats::{Fed, Native, Seats, Typed, Typing};

/// The number that Lua gives a binding: the mapping that it runs.
pub(crate) type BindingId = u32;

/// A mode of the keymap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
pub(crate) enum Mode {
    /// Normal mode.
    #[serde(rename = "n")]
    Normal,
    /// Visual mode: a selection is open.
    #[serde(rename = "x", alias = "v")]
    Visual,
    /// An operator waits for a motion.
    #[serde(rename = "o")]
    Operator,
    /// Insert mode.
    #[serde(rename = "i")]
    Insert,
    /// A prompt has the keyboard.
    #[serde(rename = "c")]
    Prompt,
}

/// Who made a binding. A binding of a higher origin wins over a binding
/// of a lower origin with the same keys, mode and scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Origin {
    /// The built-in keys of paw.
    Default,
    /// A key of an extension.
    Extension,
    /// A key of the user: the configuration, a command, a script.
    User,
}

/// What a binding is in the grammar of keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Grammar {
    /// A key that runs at once.
    #[default]
    Key,
    /// A motion: alone it moves the cursor, after an operator it gives the
    /// region from the cursor to where it moves.
    Motion,
    /// An operator: it waits for a motion or a text object, then acts on
    /// the region.
    Operator,
    /// A text object: it names a region.
    Object,
}

/// How a command joins the dot repeat. The kernel and `.` read it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Repeat {
    /// A command that changes the project becomes the change that `.`
    /// does again.
    #[default]
    Atom,
    /// `.` keeps the change before the command (`.` itself, `@a`, `u`).
    Ignore,
}

/// How a command joins the undo steps.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Undo {
    /// The command names the undo step that it makes with its description.
    #[default]
    Own,
    /// The step takes the names of the keys that the command runs (`.`,
    /// `@a`).
    Inherit,
}

/// How a binding joins the dot repeat and the undo steps. Lua declares it
/// for each binding; the kernel and a test read it from the binding.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub(crate) struct Joins {
    #[serde(default)]
    pub repeats: Repeat,
    #[serde(default)]
    pub undo: Undo,
}

/// What the kernel keeps of a binding.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
pub(crate) struct Binding {
    /// The number of the mapping in Lua.
    pub id: BindingId,
    /// The keys as written: a key each, or `<leader>` or `<localleader>`.
    pub keys: Vec<String>,
    /// The command line that the binding runs, when it is a plain command
    /// with no key to wait for, or the name of the built-in action of an
    /// operator: the kernel runs it when it is a built-in action.
    #[serde(default)]
    pub command: Option<String>,
    /// What the binding is in the grammar of keys.
    #[serde(default)]
    pub grammar: Grammar,
    /// A motion over whole rows: after an operator, its region is the rows.
    #[serde(default)]
    pub linewise: bool,
    /// A motion that lands on the last cell of what it names.
    #[serde(default)]
    pub inclusive: bool,
    /// How the binding joins the dot repeat and the undo steps.
    #[serde(default)]
    pub joins: Joins,
    /// The cursor goes on the jump list before the binding runs.
    #[serde(default)]
    pub jump: bool,
    /// The name of the undo step that the binding makes.
    #[serde(default)]
    pub desc: Option<String>,
    /// The line of the log for the key, or none for a key that runs other
    /// keys (`Undo::Inherit`).
    #[serde(default)]
    pub log: Option<String>,
}

impl Binding {
    /// The built-in action that the binding runs, if any.
    pub(crate) fn action(&self) -> Option<Action> {
        self.command.as_deref().and_then(Action::named)
    }

    /// The built-in operator of an operator binding, if the kernel has it.
    pub(crate) fn operator(&self) -> Option<Operator> {
        (self.grammar == Grammar::Operator).then_some(())?;
        self.command.as_deref().and_then(Operator::named)
    }

    /// The operator of a text buffer of an operator binding, if the kernel
    /// has it.
    pub(crate) fn text_operator(&self) -> Option<crate::textbuf::edit::Operator> {
        (self.grammar == Grammar::Operator).then_some(())?;
        self.command.as_deref().and_then(crate::textbuf::edit::Operator::named)
    }

    /// The built-in text object of an object binding, if the kernel has it.
    pub(crate) fn object(&self) -> Option<Object> {
        (self.grammar == Grammar::Object).then_some(())?;
        self.command.as_deref().and_then(Object::named)
    }

    /// The built-in edit that the binding runs, if the kernel has it.
    pub(crate) fn edit(&self) -> Option<Edit> {
        self.command.as_deref().and_then(Edit::named)
    }

    /// The command of the registers that the binding runs, if any.
    pub(crate) fn register_command(&self) -> Option<RegisterCommand> {
        self.command.as_deref().and_then(RegisterCommand::named)
    }
}

/// A built-in command that records keys into a register or types keys
/// again, by the name of its action.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RegisterCommand {
    /// `macro.record` (`q`): record the keys into the register that the
    /// next key names, or end the recording.
    Record,
    /// `macro.play` (`@`): type the keys of the register that the next key
    /// names.
    Play,
    /// `change.repeat` (`.`): type the keys of the last change again.
    Repeat,
}

impl RegisterCommand {
    /// The command of the action `name`, if the kernel has it.
    pub(crate) fn named(name: &str) -> Option<Self> {
        Some(match name {
            "macro.record" => Self::Record,
            "macro.play" => Self::Play,
            "change.repeat" => Self::Repeat,
            _ => return None,
        })
    }

    /// The command waits for the key that names its register.
    pub(crate) const fn takes_name(self) -> bool {
        matches!(self, Self::Record | Self::Play)
    }
}

/// The length of the key in angle brackets at the start of `text`, as
/// `paw.keymap.parse` reads it: a name (`<Esc>`, `<C-x>`) or modifiers and
/// a mark of punctuation (`<C-]>`).
fn bracketed(text: &str) -> Option<usize> {
    let inner = text.strip_prefix('<')?;
    let body = &inner[..inner.find('>')?];
    let bytes = body.as_bytes();
    let named = !body.is_empty() && bytes.iter().all(|&b| b.is_ascii_alphanumeric() || b == b'-');
    let punctuated = match bytes {
        [head @ .., letter, b'-', mark] => {
            letter.is_ascii_alphabetic()
                && !mark.is_ascii_alphanumeric()
                && !mark.is_ascii_whitespace()
                && head.iter().all(|&b| b.is_ascii_alphabetic() || b == b'-')
        }
        _ => false,
    };
    (named || punctuated).then_some(body.len() + 2)
}

/// The keys of `text` in the notation of `paw.keymap.parse`: `jj<C-x>`
/// gives `j`, `j` and `<C-x>`, and a space is `<Space>`.
pub(crate) fn split_keys(text: &str) -> Vec<String> {
    let mut keys = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let len = bracketed(rest).unwrap_or_else(|| first.len_utf8());
        let key = &rest[..len];
        keys.push(if key == " " { "<Space>".to_owned() } else { key.to_owned() });
        rest = &rest[len..];
    }
    keys
}

/// The place of a binding: its mode, its scope, its keys as written and
/// its origin. One binding at most has each place.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct Place {
    mode: Mode,
    scope: String,
    written: String,
    origin: Origin,
}

/// A binding at its place, and the order in which it came.
#[derive(Debug)]
struct Kept {
    binding: Rc<Binding>,
    order: u64,
}

/// A binding as the lookup finds it: its order, its origin and where it is
/// kept.
#[derive(Clone, Debug)]
struct Entry {
    origin: Origin,
    order: u64,
    place: Place,
}

/// The bindings of one mode and one scope, by their keys written as the
/// keys that the leaders are now.
#[derive(Debug, Default)]
struct Table {
    exact: HashMap<String, Vec<Entry>>,
    /// A prefix of keys, and how many bindings are longer and start with it.
    longer: HashMap<String, u32>,
}

impl Table {
    fn winner(&self, keys: &str) -> Option<&Entry> {
        self.exact.get(keys)?.iter().max_by_key(|entry| (entry.origin, entry.order))
    }
}

/// What the lookup of typed keys found.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Found<'a> {
    /// The binding of exactly the keys, in the first scope that has one.
    pub exact: Option<&'a Rc<Binding>>,
    /// A longer binding in a scope starts with the keys.
    pub longer: bool,
}

/// The keys that the leader options name.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Leaders {
    leader: Vec<String>,
    local: Vec<String>,
}

impl Default for Leaders {
    fn default() -> Self {
        Self { leader: vec!["<Space>".into()], local: vec!["\\".into()] }
    }
}

impl Leaders {
    /// The keys of `written`, with each leader written as its keys.
    fn expand<'a>(&'a self, written: &'a [String]) -> impl Iterator<Item = &'a str> {
        written.iter().flat_map(move |key| {
            let keys: &[String] = if key.eq_ignore_ascii_case("<leader>") {
                &self.leader
            } else if key.eq_ignore_ascii_case("<localleader>") {
                &self.local
            } else {
                std::slice::from_ref(key)
            };
            keys.iter().map(String::as_str)
        })
    }
}

/// The keymap of the kernel: the bindings, which all seats share, and
/// what each seat typed.
#[derive(Debug, Default)]
pub(crate) struct Keymap {
    pub(crate) bindings: Bindings,
    pub(crate) seats: Seats,
    /// The scopes of the keys of the heads of the arrange view.
    pub(crate) heads: HeadScopes,
}

impl Keymap {
    /// Take the key `typed` of `seat`, or give it to Lua. In the arrange
    /// view the scope of the cursor's row `row` comes first.
    pub(crate) fn feed(&mut self, seat: crate::view_state::SeatId, typed: Typed<'_>, row: Option<RowAt>) -> Fed {
        self.seats.feed(&self.bindings, &self.heads, seat, typed, row)
    }
}

/// The bindings and the names of prefixes.
#[derive(Debug, Default)]
pub(crate) struct Bindings {
    kept: HashMap<Place, Kept>,
    tables: HashMap<Mode, HashMap<String, Table>>,
    leaders: Leaders,
    /// The names of prefixes by scope and keys as written.
    groups: HashMap<String, HashMap<Vec<String>, String>>,
    order: u64,
}

impl Bindings {
    /// Put `binding` at its place, in place of the binding there.
    pub(crate) fn put(&mut self, mode: Mode, scope: &str, origin: Origin, binding: Binding) {
        let place = Place { mode, scope: scope.to_owned(), written: binding.keys.concat(), origin };
        self.remove_place(&place);
        self.order += 1;
        self.index(&place, &binding.keys, self.order);
        self.kept.insert(place, Kept { binding: Rc::new(binding), order: self.order });
    }

    /// Remove the binding of `origin` with the keys `keys` as written, if any.
    pub(crate) fn remove(&mut self, mode: Mode, scope: &str, origin: Origin, keys: &[String]) {
        let place = Place { mode, scope: scope.to_owned(), written: keys.concat(), origin };
        self.remove_place(&place);
    }

    fn remove_place(&mut self, place: &Place) {
        let Some(kept) = self.kept.remove(place) else { return };
        let (joined, prefixes) = self.joined(&kept.binding.keys);
        let Some(table) = self.tables.get_mut(&place.mode).and_then(|scopes| scopes.get_mut(&place.scope)) else {
            return;
        };
        if let Some(entries) = table.exact.get_mut(&joined) {
            entries.retain(|entry| entry.order != kept.order);
            if entries.is_empty() {
                table.exact.remove(&joined);
            }
        }
        for prefix in prefixes {
            if let Some(count) = table.longer.get_mut(&prefix) {
                *count -= 1;
                if *count == 0 {
                    table.longer.remove(&prefix);
                }
            }
        }
    }

    fn index(&mut self, place: &Place, written: &[String], order: u64) {
        let (joined, prefixes) = self.joined(written);
        let table = self.tables.entry(place.mode).or_default().entry(place.scope.clone()).or_default();
        table.exact.entry(joined).or_default().push(Entry { origin: place.origin, order, place: place.clone() });
        for prefix in prefixes {
            *table.longer.entry(prefix).or_default() += 1;
        }
    }

    /// The keys of `written` joined, with the leaders written as keys, and
    /// each prefix of them at the edges of keys.
    fn joined(&self, written: &[String]) -> (String, Vec<String>) {
        let keys: Vec<&str> = self.leaders.expand(written).collect();
        let prefixes = (1..keys.len()).map(|n| keys[..n].concat()).collect();
        (keys.concat(), prefixes)
    }

    /// Write the leaders as the keys `leader` and `local`, and move each
    /// binding on them.
    pub(crate) fn set_leaders(&mut self, leader: Vec<String>, local: Vec<String>) {
        let leaders = Leaders { leader, local };
        if leaders == self.leaders {
            return;
        }
        self.leaders = leaders;
        self.tables.clear();
        let all: Vec<(Place, Vec<String>, u64)> =
            self.kept.iter().map(|(place, kept)| (place.clone(), kept.binding.keys.clone(), kept.order)).collect();
        for (place, written, order) in all {
            self.index(&place, &written, order);
        }
    }

    fn binding(&self, entry: &Entry) -> Option<&Rc<Binding>> {
        self.kept.get(&entry.place).map(|kept| &kept.binding)
    }

    fn table(&self, mode: Mode, scope: &str) -> Option<&Table> {
        self.tables.get(&mode)?.get(scope)
    }

    /// Find the binding of the typed keys `keys` (joined) in `mode`, in
    /// the scopes `scopes` from the most specific.
    pub(crate) fn lookup<S: AsRef<str>>(&self, mode: Mode, scopes: &[S], keys: &str) -> Found<'_> {
        let mut found = Found::default();
        for scope in scopes {
            let Some(table) = self.table(mode, scope.as_ref()) else { continue };
            if found.exact.is_none() {
                found.exact = table.winner(keys).and_then(|entry| self.binding(entry));
            }
            found.longer = found.longer || table.longer.contains_key(keys);
        }
        found
    }

    /// True when a scope of `scopes` more specific than the view maps `key`
    /// in `mode`. `scopes` is the list that the lookup reads: the part of
    /// the view first, then the view, then `global`. A key that holds keys
    /// for a while (a suggestion that shows) takes the key before visual or
    /// insert mode stops.
    pub(crate) fn held<S: AsRef<str>>(&self, mode: Mode, scopes: &[S], key: &str) -> bool {
        let inner = scopes.len().saturating_sub(2);
        self.lookup(mode, &scopes[..inner], key).exact.is_some()
    }

    /// The binding that wins in one scope for the typed keys `keys`.
    pub(crate) fn get(&self, mode: Mode, scope: &str, keys: &str) -> Option<&Rc<Binding>> {
        self.binding(self.table(mode, scope)?.winner(keys)?)
    }

    /// The bindings that win, in `mode` and `scope` when given, in no order.
    pub(crate) fn winners(&self, mode: Option<Mode>, scope: Option<&str>) -> Vec<&Rc<Binding>> {
        self.tables
            .iter()
            .filter(|(m, _)| mode.is_none_or(|mode| mode == **m))
            .flat_map(|(_, scopes)| scopes.iter())
            .filter(|(s, _)| scope.is_none_or(|scope| scope == s.as_str()))
            .flat_map(|(_, table)| table.exact.keys().filter_map(|keys| table.winner(keys)))
            .filter_map(|entry| self.binding(entry))
            .collect()
    }

    /// Name the prefix `keys` (as written) in `scope`, or remove its name.
    pub(crate) fn set_group(&mut self, scope: &str, keys: Vec<String>, name: Option<String>) {
        let names = self.groups.entry(scope.to_owned()).or_default();
        match name {
            Some(name) => {
                names.insert(keys, name);
            }
            None => {
                names.remove(&keys);
            }
        }
    }

    /// The keys of `text` as `paw.keymap.parse` gives them: each
    /// `<leader>` and `<localleader>` is the keys of its option.
    pub(crate) fn parse(&self, text: &str) -> Vec<String> {
        let written = split_keys(text);
        self.leaders.expand(&written).map(str::to_owned).collect()
    }

    /// The names of prefixes by scope, each by its keys joined as typed.
    pub(crate) fn groups(&self) -> HashMap<&str, HashMap<String, &str>> {
        self.groups
            .iter()
            .map(|(scope, names)| {
                let names = names.iter().map(|(keys, name)| (self.leaders.expand(keys).collect(), name.as_str())).collect();
                (scope.as_str(), names)
            })
            .collect()
    }
}
