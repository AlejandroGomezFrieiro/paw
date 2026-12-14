//! What a seat keeps between its commands: the registers, the macro that
//! records, the macro that `@@` plays and the change that `.` does again.
//!
//! The kernel is the one owner of this state. The commands that the kernel
//! runs (`q`, `@`, `.`, `d`, `y`) read and write it with no call into Lua,
//! and `paw.keymap` reads and writes it through `paw.api` (`register_get`,
//! `macro_record`, `change_set`). A register holds data: Lua gets a new
//! table of it at each read.

use std::collections::HashMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use super::BindingId;

/// The unnamed register: each yank and delete fills it.
const UNNAMED: &str = "\"";
/// The register of the last yank, which a delete does not change.
const YANKED: &str = "0";
/// The register that discards what goes in it.
const BLACK_HOLE: &str = "_";
/// The kind of a register that holds a macro: the keys typed while it
/// was recorded.
const MACRO: &str = "keys";
/// The name that `@@` gives to the last macro that played.
const LAST_MACRO: &str = "@";

/// The change that `.` does again.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Change {
    /// The keys that made it: `.` types them again.
    Keys { keys: Vec<String> },
    /// A key of visual mode on a set: `.` runs its binding again on the set
    /// that the cursor gives, in Lua.
    Set {
        /// The number of the binding.
        binding: BindingId,
        #[serde(default)]
        count: Option<u32>,
        #[serde(default)]
        op_count: Option<u32>,
        #[serde(default)]
        register: Option<String>,
        /// The set that the key acted on, as `paw.selection` gives it.
        #[schemars(extend("x-teal" = "Meta"))]
        set: Value,
    },
}

/// The keys typed into a register since `q` and its name.
#[derive(Clone, Debug, PartialEq)]
struct Recording {
    name: String,
    keys: Vec<String>,
    /// `qA`: the keys go after the macro that the register holds.
    append: bool,
}

/// The registers of one seat, its macro that records, its last macro and
/// its last change.
#[derive(Debug, Default)]
pub(crate) struct Registers {
    /// The registers by name. A value is a table with a `kind`.
    values: HashMap<String, Value>,
    recording: Option<Recording>,
    /// The register that `@@` plays.
    last_macro: Option<String>,
    change: Option<Change>,
    /// The change that an operator of Lua named for the command that runs.
    offered: Option<Change>,
    /// How many runs of `.` that the kernel started are not over: the
    /// commands of a run do not replace the change that it does again.
    repeating: u32,
}

/// The name of a register as a command names it: the unnamed register
/// when none is given, and a letter in lower case.
fn name_of(name: Option<&str>) -> String {
    name.map_or_else(|| UNNAMED.to_owned(), str::to_lowercase)
}

/// True for the name of a register that a macro records into: one letter.
fn is_letter(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic()) && chars.next().is_none()
}

/// True for a name that adds to its register (`"A`, `qA`): one letter in
/// upper case.
fn appends(name: &str) -> bool {
    is_letter(name) && name.bytes().all(|byte| byte.is_ascii_uppercase())
}

/// `added` after `old`, as `"A` adds to `a`. Two values of one kind join
/// field by field: lists and texts go one after the other, and another
/// field takes the new value. A value of another kind takes the place of
/// the old one.
fn joined(old: Option<&Value>, added: Value) -> Value {
    let (Some(Value::Object(old)), Value::Object(new)) = (old, &added) else { return added };
    if old.get("kind") != new.get("kind") {
        return added;
    }
    let mut out = old.clone();
    for (field, value) in new {
        let next = match (out.get(field), value) {
            (Some(Value::Array(before)), Value::Array(after)) => Value::Array(before.iter().chain(after).cloned().collect()),
            (Some(Value::String(before)), Value::String(after)) if field != "kind" => Value::String(format!("{before}{after}")),
            _ => value.clone(),
        };
        out.insert(field.clone(), next);
    }
    Value::Object(out)
}

impl Registers {
    /// Put `value` in the unnamed register, and in `name` when it is given.
    /// A letter in upper case adds `value` to the register of the letter
    /// in lower case, and the unnamed register gets the sum. A yank with
    /// no name also fills `0`, which a delete never changes. `_` discards
    /// the value.
    pub(crate) fn set(&mut self, value: Value, name: Option<&str>, yank: bool) {
        if name == Some(BLACK_HOLE) {
            return;
        }
        let mut value = value;
        if let Some(name) = name.filter(|&name| name != UNNAMED) {
            let lower = name.to_lowercase();
            if appends(name) {
                value = joined(self.values.get(&lower), value);
            }
            self.store(lower, value.clone());
        }
        if yank && name.is_none() {
            self.store(YANKED.to_owned(), value.clone());
        }
        self.store(UNNAMED.to_owned(), value);
    }

    /// Put `value` in the register `name`: null empties it.
    fn store(&mut self, name: String, value: Value) {
        if value.is_null() {
            self.values.remove(&name);
        } else {
            self.values.insert(name, value);
        }
    }

    /// What the register `name` holds (the unnamed register for none).
    pub(crate) fn get(&self, name: Option<&str>) -> Option<&Value> {
        self.values.get(&name_of(name))
    }

    /// Put `value` in the register `name` exactly as named, or empty it.
    pub(crate) fn put(&mut self, name: String, value: Option<Value>) {
        self.store(name, value.unwrap_or(Value::Null));
    }

    /// Each register that holds a value, by name.
    pub(crate) const fn all(&self) -> &HashMap<String, Value> {
        &self.values
    }

    /// Start to record the keys typed into the register `name`. A letter
    /// in upper case adds them to the macro of the letter in lower case.
    /// False when `name` is not one letter.
    pub(crate) fn record(&mut self, name: &str) -> bool {
        if !is_letter(name) {
            return false;
        }
        self.recording = Some(Recording { name: name.to_lowercase(), keys: Vec::new(), append: appends(name) });
        true
    }

    /// The register that a macro records into, if one records.
    pub(crate) fn recording(&self) -> Option<&str> {
        self.recording.as_ref().map(|recording| recording.name.as_str())
    }

    /// Add a key that the seat typed to the macro that records, if any.
    pub(crate) fn typed(&mut self, key: &str) {
        if let Some(recording) = &mut self.recording {
            recording.keys.push(key.to_owned());
        }
    }

    /// End the macro that records: its register holds the keys. Gives the
    /// name of the register, or none when no macro records.
    pub(crate) fn stop(&mut self) -> Option<String> {
        let Recording { name, keys, append } = self.recording.take()?;
        let value = json!({ "kind": MACRO, "keys": keys.concat() });
        let value = if append { joined(self.values.get(&name), value) } else { value };
        self.values.insert(name.clone(), value);
        Some(name)
    }

    /// The keys of the macro in the register `name` (`@` for the last one
    /// that played) and the name of its register, which becomes the last
    /// macro. None when the register holds no macro.
    pub(crate) fn macro_keys(&mut self, name: &str) -> Option<(String, String)> {
        let name = if name == LAST_MACRO { self.last_macro.clone()? } else { name.to_lowercase() };
        let value = self.values.get(&name).filter(|value| value["kind"] == MACRO)?;
        let keys = value["keys"].as_str()?.to_owned();
        self.last_macro = Some(name.clone());
        Some((keys, name))
    }

    /// The change that `.` does again.
    pub(crate) const fn change(&self) -> Option<&Change> {
        self.change.as_ref()
    }

    /// `change` is the change that `.` does again, unless a run of `.`
    /// that the kernel started makes it.
    pub(crate) fn set_change(&mut self, change: Change) {
        if self.repeating == 0 {
            self.change = Some(change);
        }
    }

    /// Name `change` as the change to keep when the command that runs
    /// changes the project.
    pub(crate) fn offer_change(&mut self, change: Change) {
        self.offered = Some(change);
    }

    /// The offered change is the change that `.` does again.
    pub(crate) fn keep_offered_change(&mut self) {
        if let Some(change) = self.offered.take() {
            self.set_change(change);
        }
    }

    /// Forget the change that `.` does again.
    pub(crate) fn clear_change(&mut self) {
        self.change = None;
    }

    /// The keys that `.` types again for a change of keys, with `count` in
    /// place of the count typed first. None for a change of a set, and
    /// with no change.
    pub(crate) fn repeat_keys(&self, count: Option<u32>) -> Option<Vec<String>> {
        let Some(Change::Keys { keys }) = &self.change else { return None };
        let mut keys = keys.clone();
        if let Some(count) = count {
            let at = if keys.first().is_some_and(|key| key == UNNAMED) { 2 } else { 0 };
            let digits = keys.iter().skip(at).take_while(|key| is_digit(key)).count();
            let typed = count.to_string().chars().map(String::from).collect::<Vec<_>>();
            keys.splice(at.min(keys.len())..(at + digits).min(keys.len()), typed);
        }
        Some(keys)
    }

    /// A run of `.` starts (true) or ends (false).
    pub(crate) fn repeating(&mut self, running: bool) {
        if running {
            self.repeating += 1;
        } else {
            self.repeating = self.repeating.saturating_sub(1);
        }
    }
}

/// True for a key that is one digit.
fn is_digit(key: &str) -> bool {
    key.len() == 1 && key.bytes().all(|byte| byte.is_ascii_digit())
}
