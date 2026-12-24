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
//! part. A part from outside has no file here: [`OutsideLinks`] tells where
//! its links are. The head line holds the fields of the mix, and the inserts of the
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

mod loops;
mod outside;
mod read;
mod write;
#[cfg(test)]
mod tests;

use std::collections::{BTreeSet, HashMap};

use chain_syntax::{Field, Number, Value};
use serde_json::Value as Json;

use crate::chain_text::print::field;
use crate::chain_text::values::switch;
use super::kept::{FarPart, KeptEnds, KeptLaneWire, KeptSend, node_in_text};
use super::left_out::LeftOutParts;
use crate::model::graph::{End, PartPaths, PortRef, Wire, owner_of, send_id};
use crate::model::ids::{DefId, NodeId};
use crate::model::{Id, NotesDef, Part, Project};

pub(super) use loops::{LeftOutLink, LinkKind, PartLink};
pub(super) use outside::{OutsideLinks, OutsideSend, SendWord};
pub(super) use read::{LANE_STRIPS, LANE_WIRES, Links, Missing, Read, is_into_send, read, settle};
use write::head_wire;
pub(super) use write::{DeviceFiles, write};

/// The key of a field whose value is a JSON text.
const JSON: &str = ".json";

/// How the file of a part names the parts of the project ([`PartPaths`]),
/// and the wires that it keeps for parts from outside.
#[derive(Debug, Default)]
pub(super) struct Paths {
    parts: PartPaths,
    /// The wires into a part whose folder is outside the project, by the
    /// part that they come from: the file of that part keeps them, as
    /// paw writes no file of a part from outside.
    outgoing: HashMap<Id, Vec<Wire>>,
    /// The parts of `parts` that an open left out.
    absent: PartPaths,
    /// The ends in those parts that the files keep.
    kept: KeptEnds,
    /// The heads and the sends that feed the head of a part by a wire that
    /// only its file keeps, by the part that they feed.
    feeds: HashMap<Id, Vec<NodeId>>,
    /// The wires of `kept` into a part whose folder is outside the project,
    /// by the part that they come from, as `outgoing`.
    kept_outgoing: HashMap<Id, Vec<Wire>>,
    /// The name of the file of each definition of linked notes, when it is
    /// not the name of the definition.
    link_files: HashMap<DefId<NotesDef>, String>,
}

impl Paths {
    pub(super) fn of(project: &Project, left_out: &LeftOutParts) -> Self {
        let absent: Vec<_> = left_out.kept.absent().iter().filter(|(id, _)| project.part(*id).is_none()).map(|(id, name)| (*id, name.clone(), None)).collect();
        let there = project.all_parts().map(|part| (part.id(), part.name.clone(), part.parent));
        let mut paths = Self {
            parts: PartPaths::from_parts(there.chain(absent.iter().cloned())),
            absent: PartPaths::from_parts(absent),
            ..Self::default()
        };
        if !left_out.is_empty() {
            paths.kept = left_out.kept.for_save(project);
            paths.link_files = left_out.kept.link_files(project);
            for (id, links) in &paths.kept.parts {
                let outputs = links.output.or(links.loop_output).map(|to| (NodeId::new(*id), to));
                let sends = links.sends.iter().filter_map(|send| Some((send_id(*id, send.index), send.to?)));
                for (from, to) in outputs.into_iter().chain(sends) {
                    if project.part(to).is_some_and(|part| part.source.is_some()) {
                        paths.kept_outgoing.entry(*id).or_default().push(head_wire(from, NodeId::new(to)));
                    } else {
                        paths.feeds.entry(to).or_default().push(from);
                    }
                }
            }
        }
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

    /// The group that the file of part `id` names and the project does not
    /// have.
    pub(super) fn parent(&self, id: Id) -> Option<Id> {
        self.kept.parts.get(&id)?.parent
    }

    /// The sends of part `id` that its file has and the project has not.
    fn sends(&self, id: Id) -> &[KeptSend] {
        self.kept.parts.get(&id).map_or(&[], |links| &links.sends)
    }

    /// The lines of the file of part `id` that name parts left out.
    fn wires(&self, id: Id) -> impl Iterator<Item = &str> {
        let links = self.kept.parts.get(&id);
        links.into_iter().flat_map(|links| links.wires.iter().chain(&links.outside_output)).map(String::as_str)
    }

    /// What the files that a save writes have and the project does not.
    pub(super) fn kept(&self) -> &KeptEnds {
        &self.kept
    }

    fn lane_wires(&self, id: Id) -> &[KeptLaneWire] {
        self.kept.parts.get(&id).map_or(&[], |links| &links.lane_wires)
    }

    /// The path of the part left out that is the side-chain of a device.
    fn key(&self, device: Id) -> Option<String> {
        self.kept.keys.get(&device).map(|far| self.far(far))
    }

    /// The output pairs of a device into parts left out, each with the path
    /// of the part.
    fn outs(&self, device: Id) -> impl Iterator<Item = (u32, String)> + '_ {
        self.kept.outs.range((device, 0)..=(device, u32::MAX)).map(|((_, pair), far)| (*pair, self.far(far)))
    }

    fn far(&self, far: &FarPart) -> String {
        match far.id.filter(|id| self.parts.name(*id).is_some()) {
            Some(id) => self.parts.path(NodeId::new(id)),
            None => far.path.clone(),
        }
    }

    /// The node of a part left out that `path` names, by the names that the
    /// files had at the open: a new part can have taken the name since.
    fn absent_node(&self, path: &str) -> Option<NodeId> {
        self.absent.node(path).ok().filter(|(_, port)| port.is_none()).map(|(node, _)| node)
    }

    /// The name of the file of the definition `def`.
    pub(super) fn link_file<'a>(&'a self, def: &'a NotesDef) -> &'a str {
        self.link_files.get(&def.id).map_or(&def.name, String::as_str)
    }

    /// `end` with the place that a send has in the texts.
    fn in_text(&self, end: &PortRef) -> PortRef {
        let end_of = match &end.end {
            End::Node(id) => End::Node(node_in_text(*id, &self.kept.parts)),
            End::Param(id, key) => End::Param(node_in_text(*id, &self.kept.parts), key.clone()),
        };
        PortRef { end: end_of, port: end.port }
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
        let kept_outgoing = self.kept_outgoing.get(&part.id()).into_iter().flatten();
        let named = wires.chain(devices).chain(outgoing.iter().chain(kept_outgoing).map(|wire| owner_of(wire.to.end.node())));
        let feeds = self.feeds.get(&part.id());
        let mut owners: Vec<Id> = feeds.into_iter().flatten().map(|from| owner_of(*from)).chain(named).filter(|owner| *owner != part.id()).collect();
        owners.sort_unstable();
        owners.dedup();
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        for owner in owners {
            let name = self.parts.name(owner);
            (owner, name, name.is_some_and(|name| self.parts.names_alone(name))).hash(&mut hasher);
            format!("{:?}", self.sends(owner)).hash(&mut hasher);
        }
        feeds.hash(&mut hasher);
        format!("{:?}", self.kept.parts.get(&part.id())).hash(&mut hasher);
        for device in part.devices().iter() {
            self.key(device.id).hash(&mut hasher);
            self.outs(device.id).collect::<Vec<_>>().hash(&mut hasher);
        }
        if self.wires(part.id()).next().is_some() {
            let names: BTreeSet<String> = self.absent.ids().map(|id| self.parts.path(NodeId::new(id))).collect();
            names.hash(&mut hasher);
        }
        for link in part.clips.iter().chain(&part.cues).filter_map(|clip| clip.link.as_ref()).filter(|_| !self.link_files.is_empty()) {
            self.link_files.get(&link.of).hash(&mut hasher);
        }
        format!("{outgoing:?}").hash(&mut hasher);
        hasher.finish()
    }
}

fn json_text(key: &str, json: &Json) -> Field {
    field(&format!("{key}{JSON}"), Value::Text(json.to_string()))
}

/// A JSON value of a split or a modulator as a field. A value that the
/// field cannot give back as the same JSON is a JSON text.
pub(crate) fn json_field(key: &str, json: &Json) -> Field {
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
pub(crate) fn field_json(field: &Field) -> Option<(String, Json)> {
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
