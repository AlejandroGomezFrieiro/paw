//! The part graph of a part folder as its `devices.chain`: a text of
//! version 2 of the chain language (ADR 0054, ADR 0077).
//!
//! ```chain
//! chain 2 "Bass"
//! strip #11 gain=-2dB chain.root=90 chain.branch=91
//!   synth #74 cutoff=1800
//!   compressor #84 ratio=8 key=@"Kit" state="2-compressor.state"
//! send #s1 level=-9dB
//! #11 -> #s1
//! @"Rhythm" -> #11.gain
//! ```
//!
//! The file holds the nodes of the part and each wire that ends in the
//! part. The head line holds the fields of the mix, and the inserts of the
//! head follow it. A send node is `#s<place>` and the MIDI output `#midi`.
//! A node of another part is a path: `@"Name"` names the head of the part
//! with that name, `@"Name#s1"` a node of it. When two parts have one
//! name, the path holds the id: `@"Name#12"`. A device names the part of its
//! side-chain with `key=@"Kit"`, a node of its own chain with `key=@7` or
//! `key=@in`, and the part of a further output pair with `out2=@"Hats"`.
//!
//! A value keeps the unit of the model: a parameter of a device is the
//! number that the device keeps. A value that the language has no word
//! for is a JSON text in a field whose key ends in `.json`.

mod read;
mod write;
#[cfg(test)]
mod tests;

use std::collections::HashMap;

use chain_syntax::{Field, Number, Spanned, Value};
use serde_json::Value as Json;

use crate::model::graph::{Made, Wire, made_of, midi_out_id, owner_of, send_id};
use crate::model::ids::NodeId;
use crate::model::{Id, Part, Project};

pub(super) use read::{Links, Read, read, settle};
pub(super) use write::{DeviceFiles, write};

/// The name of the file in a part folder.
pub(super) const FILE: &str = "devices.chain";

/// The key of a field whose value is a JSON text.
const JSON: &str = ".json";

/// The local id of the MIDI output node of a part.
const MIDI_OUT: &str = "midi";

/// How the file of a part names the parts of the project: by name when no
/// other part has the name, else by name and id.
#[derive(Debug, Default)]
pub(super) struct Paths {
    names: HashMap<Id, String>,
    counts: HashMap<String, usize>,
    /// The wires into a part whose folder is outside the project, by the
    /// part that they come from: the file of that part keeps them, as
    /// paw writes no file of a part from outside.
    outgoing: HashMap<Id, Vec<Wire>>,
}

impl Paths {
    pub(super) fn of(project: &Project) -> Self {
        let mut paths = Self::from_names(project.all_parts().map(|part| (part.id(), part.name.clone())));
        for part in project.all_parts().filter(|part| part.source.is_some()) {
            for wire in &part.graph.wires {
                let from = owner_of(wire.from.end.node());
                if from != part.id() {
                    paths.outgoing.entry(from).or_default().push(wire.clone());
                }
            }
        }
        paths
    }

    /// The wires into parts from outside that the file of part `id` keeps.
    fn outgoing(&self, id: Id) -> &[Wire] {
        self.outgoing.get(&id).map_or(&[], Vec::as_slice)
    }

    fn from_names(names: impl IntoIterator<Item = (Id, String)>) -> Self {
        let mut paths = Self::default();
        for (id, name) in names {
            *paths.counts.entry(name.clone()).or_default() += 1;
            paths.names.insert(id, name);
        }
        paths
    }

    /// A number that changes when a path that the file of `part` writes
    /// changes, for the cache of the files of a part: the name of each part
    /// that the file names, whether that name is the name of one part, and
    /// the wires that it keeps for parts from outside.
    pub(super) fn stamp(&self, part: &Part) -> u64 {
        use std::hash::{Hash, Hasher};
        let wires = part.graph.wires.iter().flat_map(|wire| [wire.from.end.node(), wire.to.end.node()]).map(owner_of);
        let devices = part.devices().iter().flat_map(|d| d.sidechain.iter().chain(d.outputs.values()).copied());
        let outgoing = self.outgoing(part.id());
        let named = wires.chain(devices).chain(outgoing.iter().map(|wire| owner_of(wire.to.end.node())));
        let mut owners: Vec<Id> = named.filter(|owner| *owner != part.id()).collect();
        owners.sort_unstable();
        owners.dedup();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for owner in owners {
            let name = self.names.get(&owner);
            (owner, name, name.is_some_and(|name| self.names_alone(name))).hash(&mut hasher);
        }
        format!("{outgoing:?}").hash(&mut hasher);
        hasher.finish()
    }

    /// Node `node` is a node of a part of the project.
    fn knows(&self, node: NodeId) -> bool {
        self.names.contains_key(&owner_of(node))
    }

    /// The name of part `id` alone names it in a path.
    fn names_alone(&self, name: &str) -> bool {
        self.counts.get(name) == Some(&1) && !name.contains('#')
    }

    /// The path of node `node` of another part.
    fn path(&self, node: NodeId) -> String {
        let owner = owner_of(node);
        match self.names.get(&owner) {
            Some(name) if node.get() == owner && self.names_alone(name) => name.clone(),
            _ => self.path_with_id(node),
        }
    }

    /// The path of node `node` of another part with a local id, which a
    /// port can follow: `Name#s1`, `Name#12`.
    fn path_with_id(&self, node: NodeId) -> String {
        let owner = owner_of(node);
        let Some(name) = self.names.get(&owner) else {
            return format!("#{}", node.get());
        };
        match made_of(node) {
            Some(made) if self.names_alone(name) => format!("{name}#{}", made_word(made)),
            _ => format!("{name}#{}", node.get()),
        }
    }

    /// The node that path `path` names: the head of a part, a node that a
    /// part makes, or a node by its id. `None` for a path that names no
    /// part, or two.
    fn node(&self, path: &str) -> Option<(NodeId, Option<String>)> {
        let (path, port) = match path.rsplit_once('#') {
            Some((name, local)) => match local.split_once('.') {
                Some((local, port)) => (format!("{name}#{local}"), Some(port.to_owned())),
                None => (path.to_owned(), None),
            },
            None => (path.to_owned(), None),
        };
        self.node_of(&path).map(|node| (node, port))
    }

    fn node_of(&self, path: &str) -> Option<NodeId> {
        let (name, local) = match path.rsplit_once('#') {
            Some((name, local)) if local_word(local).is_some() => (name, Some(local)),
            _ => (path, None),
        };
        if let Some(number) = local.and_then(|local| local.parse::<u64>().ok()) {
            return Some(NodeId::new(number));
        }
        let mut owners = self.names.iter().filter(|(_, n)| n.as_str() == name).map(|(id, _)| *id);
        let owner = owners.next()?;
        if owners.next().is_some() {
            return None;
        }
        Some(match local.and_then(local_word) {
            Some(Local::Made(Made::Send(index))) => send_id(owner, index),
            Some(Local::Made(Made::MidiOut)) => midi_out_id(owner),
            _ => NodeId::new(owner),
        })
    }
}

/// What a local id of a file names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Local {
    Made(Made),
    Number(u64),
}

/// The local id of a made node: `s1` for the first send, `midi`.
fn made_word(made: Made) -> String {
    match made {
        Made::Send(index) => format!("s{}", index + 1),
        Made::MidiOut => MIDI_OUT.to_owned(),
    }
}

/// What the local id `word` names.
fn local_word(word: &str) -> Option<Local> {
    if word == MIDI_OUT {
        return Some(Local::Made(Made::MidiOut));
    }
    if let Some(place) = word.strip_prefix('s') {
        let place: usize = place.parse().ok()?;
        return place.checked_sub(1).map(|index| Local::Made(Made::Send(index)));
    }
    word.parse().ok().map(Local::Number)
}

fn field(key: &str, value: Value) -> Field {
    Field { key: key.to_owned(), value, span: Spanned::default() }
}

fn switch(on: bool) -> Value {
    Value::Text(if on { "on" } else { "off" }.into())
}

fn json_text(key: &str, json: &Json) -> Field {
    field(&format!("{key}{JSON}"), Value::Text(json.to_string()))
}

/// A JSON value of a split or a modulator as a field. A value that the
/// field cannot give back as the same JSON is a JSON text.
fn json_field(key: &str, json: &Json) -> Field {
    let integer = |n: &serde_json::Number| n.is_i64() || n.is_u64();
    let fraction = |n: &serde_json::Number| n.as_f64().is_some_and(|v| v.fract() != 0.0);
    let value = match json {
        Json::Number(n) if integer(n) || fraction(n) => n.as_f64().map(|v| Value::Number(Number::plain(v))),
        Json::Bool(on) => Some(switch(*on)),
        Json::String(text) if text != "on" && text != "off" => Some(Value::Text(text.clone())),
        Json::Array(items) if items.len() > 1 && items.iter().all(|item| item.as_number().is_some_and(serde_json::Number::is_f64)) => {
            Some(Value::List(items.iter().filter_map(Json::as_f64).map(|v| Value::Number(Number::plain(v))).collect()))
        }
        _ => None,
    };
    match value {
        Some(value) => field(key, value),
        None => json_text(key, json),
    }
}

/// A field that [`json_field`] wrote, as its key and its JSON value.
fn field_json(field: &Field) -> Option<(String, Json)> {
    if let Some(key) = field.key.strip_suffix(JSON) {
        let Value::Text(text) = &field.value else { return None };
        return serde_json::from_str(text).ok().map(|json| (key.to_owned(), json));
    }
    let json = match &field.value {
        Value::Number(number) => number_json(number.value),
        Value::Text(word) if word == "on" || word == "off" => Json::Bool(word == "on"),
        Value::Text(text) => Json::String(text.clone()),
        Value::List(items) => Json::Array(
            items
                .iter()
                .map(|item| match item {
                    Value::Number(number) => Some(Json::from(number.value)),
                    _ => None,
                })
                .collect::<Option<_>>()?,
        ),
        Value::Note(note) => Json::String(note.to_string()),
        Value::Reference(_) => return None,
    };
    Some((field.key.clone(), json))
}

/// A number of the text as JSON: a whole number as an integer, which
/// [`json_field`] writes for an integer only.
#[expect(clippy::cast_possible_truncation, reason = "a whole number in the range of i64")]
fn number_json(value: f64) -> Json {
    if value.fract() == 0.0 && value.abs() < 9e15 {
        Json::from(value as i64)
    } else {
        Json::from(value)
    }
}
