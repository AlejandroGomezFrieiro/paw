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
mod native;

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

pub(crate) use actions::{Action, part_of};
pub(crate) use native::{Fed, Native, Typing};

use crate::view_state::{Cursor, SeatId};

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

/// What the kernel keeps of a binding.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, JsonSchema)]
pub(crate) struct Binding {
    /// The number of the mapping in Lua.
    pub id: BindingId,
    /// The keys as written: a key each, or `<leader>` or `<localleader>`.
    pub keys: Vec<String>,
    /// The command line that the binding runs, when it is a plain command
    /// with no key to wait for: the kernel runs it when it is a built-in
    /// action.
    #[serde(default)]
    pub command: Option<String>,
    /// The cursor goes on the jump list before the binding runs.
    #[serde(default)]
    pub jump: bool,
    /// The name of the undo step that the binding makes.
    #[serde(default)]
    pub desc: Option<String>,
    /// The line of the log for the key. A binding with no line (one that
    /// `.` does not repeat) leaves the name of the undo step as it is.
    #[serde(default)]
    pub log: Option<String>,
}

impl Binding {
    /// The built-in action that the binding runs, if any.
    pub(crate) fn action(&self) -> Option<Action> {
        self.command.as_deref().and_then(Action::named)
    }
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
    binding: Binding,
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
    pub exact: Option<&'a Binding>,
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

/// The bindings, the names of prefixes and what each seat typed.
#[derive(Debug, Default)]
pub(crate) struct Keymap {
    kept: HashMap<Place, Kept>,
    tables: HashMap<(Mode, String), Table>,
    leaders: Leaders,
    /// The names of prefixes by scope and keys as written.
    groups: HashMap<String, HashMap<Vec<String>, String>>,
    order: u64,
    native: HashMap<SeatId, Native>,
    typing: HashMap<SeatId, Typing>,
    /// The places that built-in actions jumped from, by seat, for the jump
    /// list in Lua.
    jumps: HashMap<SeatId, Vec<Cursor>>,
}

impl Keymap {
    /// Put `binding` at its place, in place of the binding there.
    pub(crate) fn put(&mut self, mode: Mode, scope: &str, origin: Origin, binding: Binding) {
        let place = Place { mode, scope: scope.to_owned(), written: binding.keys.concat(), origin };
        self.remove_place(&place);
        self.order += 1;
        self.index(&place, &binding.keys, self.order);
        self.kept.insert(place, Kept { binding, order: self.order });
    }

    /// Remove the binding of `origin` with the keys `keys` as written, if any.
    pub(crate) fn remove(&mut self, mode: Mode, scope: &str, origin: Origin, keys: &[String]) {
        let place = Place { mode, scope: scope.to_owned(), written: keys.concat(), origin };
        self.remove_place(&place);
    }

    fn remove_place(&mut self, place: &Place) {
        let Some(kept) = self.kept.remove(place) else { return };
        let (joined, prefixes) = self.joined(&kept.binding.keys);
        let Some(table) = self.tables.get_mut(&(place.mode, place.scope.clone())) else { return };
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
        let table = self.tables.entry((place.mode, place.scope.clone())).or_default();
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

    fn binding(&self, entry: &Entry) -> Option<&Binding> {
        self.kept.get(&entry.place).map(|kept| &kept.binding)
    }

    /// Find the binding of the typed keys `keys` (joined) in `mode`, in
    /// the scopes `scopes` from the most specific.
    pub(crate) fn lookup<S: AsRef<str>>(&self, mode: Mode, scopes: &[S], keys: &str) -> Found<'_> {
        let mut found = Found::default();
        for scope in scopes {
            let Some(table) = self.tables.get(&(mode, scope.as_ref().to_owned())) else { continue };
            if found.exact.is_none() {
                found.exact = table.winner(keys).and_then(|entry| self.binding(entry));
            }
            found.longer = found.longer || table.longer.contains_key(keys);
        }
        found
    }

    /// The binding that wins in one scope for the typed keys `keys`.
    pub(crate) fn get(&self, mode: Mode, scope: &str, keys: &str) -> Option<&Binding> {
        let table = self.tables.get(&(mode, scope.to_owned()))?;
        self.binding(table.winner(keys)?)
    }

    /// The bindings that win, in `mode` and `scope` when given, in no order.
    pub(crate) fn winners(&self, mode: Option<Mode>, scope: Option<&str>) -> Vec<&Binding> {
        self.tables
            .iter()
            .filter(|((m, s), _)| mode.is_none_or(|mode| mode == *m) && scope.is_none_or(|scope| scope == s))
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

    /// Lua says what the kernel can do with the keys of `seat` until the
    /// next turn of Lua: take them in a view (`native`), or none.
    pub(crate) fn set_native(&mut self, seat: SeatId, native: Option<Native>) {
        match native {
            Some(native) => self.native.insert(seat, native),
            None => self.native.remove(&seat),
        };
    }

    /// What Lua said the kernel can do with the keys of `seat`.
    pub(crate) fn native(&self, seat: SeatId) -> Option<&Native> {
        self.native.get(&seat)
    }

    /// The keys that `seat` typed and that wait in the kernel.
    pub(crate) fn typing(&self, seat: SeatId) -> Option<&Typing> {
        self.typing.get(&seat).filter(|typing| !typing.is_empty())
    }

    /// Take the keys that `seat` typed and that wait in the kernel: Lua
    /// goes on from them.
    pub(crate) fn take_typing(&mut self, seat: SeatId) -> Option<Typing> {
        self.typing.remove(&seat).filter(|typing| !typing.is_empty())
    }

    /// A built-in action of `seat` jumps from `from`: the place goes on the
    /// jump list of Lua at the end of the turn.
    pub(crate) fn jumped(&mut self, seat: SeatId, from: Cursor) {
        self.jumps.entry(seat).or_default().push(from);
    }

    /// Take the places that the built-in actions of `seat` jumped from, oldest first.
    pub(crate) fn take_jumps(&mut self, seat: SeatId) -> Vec<Cursor> {
        self.jumps.remove(&seat).unwrap_or_default()
    }

    /// Forget what a seat that closed typed and what Lua said of it.
    pub(crate) fn close(&mut self, seat: SeatId) {
        self.native.remove(&seat);
        self.typing.remove(&seat);
        self.jumps.remove(&seat);
    }
}
