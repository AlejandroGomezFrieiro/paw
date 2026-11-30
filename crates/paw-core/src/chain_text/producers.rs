//! A producer node and its wires to the lanes of its part as lines of the
//! chain language, version 2:
//!
//! ```chain
//! producer drop2 #p1 spread=2 seed=7
//! "Notes" -> #p1
//! #p1 => "Voicing"
//! ```
//!
//! The text of a part graph (`paw.api.part_graph_text`) and the
//! `devices.chain` of a part folder both write and read them here. A lane
//! is named by its name. The field `seed` is the seed of the producer, and
//! each other field is a value that it reads.

use chain_syntax::{Arrow, Body, End, Field, GraphNode, Role, Wire};
use serde_json::{Map, Value as Json};

use crate::model::graph::{LaneName, Local, Made, ProducerNode, ProducerRecord, local_word, made_word, producer_place};
use crate::model::ids::NodeId;
use crate::model::{LaneId, Part};

use crate::session::folder::chain_file::{field_json, json_field};

/// The field of the seed.
const SEED: &str = "seed";

/// The node line of producer `id` of `part`. `None` for a node that is
/// not a producer of the part.
pub(crate) fn node_line(id: NodeId, producer: &ProducerNode) -> Option<GraphNode> {
    let place = producer_place(id)?;
    let mut fields: Vec<Field> = producer.params.iter().map(|(key, json)| json_field(key, json)).collect();
    fields.extend(producer.seed.map(|seed| json_field(SEED, &Json::from(seed))));
    Some(GraphNode {
        role: Role::Producer,
        kind: Some(producer.kind.to_string()),
        id: Some(made_word(Made::Producer(place))),
        name: None,
        fields,
        inserts: Body::default(),
        trivia: Default::default(),
    })
}

/// The wires of producer `id` of `part`: one from each lane that it reads,
/// then its store wire. A wire to a lane that the part no longer has is
/// left out.
pub(crate) fn wire_lines(part: &Part, id: NodeId, producer: &ProducerNode) -> Vec<Wire> {
    let Some(place) = producer_place(id) else { return Vec::new() };
    let word = made_word(Made::Producer(place));
    let lane = |lane: LaneId| part.clip_lane(lane).map(|lane| End::Lane(lane.name.clone()));
    let node = |port: &Option<String>| End::Node { id: word.clone(), port: port.clone() };
    let mut out: Vec<Wire> = producer
        .reads
        .iter()
        .filter_map(|end| Some(Wire { from: lane(end.lane)?, arrow: Arrow::Live, to: node(&end.port), trivia: Default::default() }))
        .collect();
    if let Some(end) = &producer.store
        && let Some(to) = lane(end.lane)
    {
        out.push(Wire { from: node(&end.port), arrow: Arrow::Store, to, trivia: Default::default() });
    }
    out
}

/// The producer nodes of a text and their wires to lanes, read line by
/// line, as records that name the lanes.
#[derive(Debug, Default)]
pub(crate) struct Producers {
    records: Vec<ProducerRecord>,
}

/// An error of one line: its number and the message.
pub(crate) type LineMessage = (u32, String);

impl Producers {
    /// Read the node line `node` of a producer.
    ///
    /// # Errors
    ///
    /// An id other than `#p1`, `#p2` and so on, an id that a line before
    /// gave, a kind that is not a word of a kind, or a seed that is not a
    /// whole number.
    pub(crate) fn node(&mut self, node: &GraphNode) -> Result<(), LineMessage> {
        let line = node.trivia.span.line;
        let id = node.id.as_deref().unwrap_or_default();
        let Some(Local::Made(Made::Producer(place))) = local_word(id) else {
            return Err((line, format!("a producer of a part graph is `#p1`, `#p2`, ..., not `#{id}`")));
        };
        if self.records.iter().any(|r| r.place == place) {
            return Err((line, format!("a line before gives the producer `#{id}`")));
        }
        let word = node.kind.as_deref().unwrap_or_default();
        let kind = word.parse().map_err(|error| (line, format!("the kind `{word}` of a producer: {error}")))?;
        let mut params = Map::new();
        let mut seed = None;
        for field in &node.fields {
            let Some((key, json)) = field_json(field) else {
                return Err((line, format!("the field `{}` of a producer is a number, a word or a JSON text", field.key)));
            };
            if key == SEED {
                seed = Some(json.as_u64().ok_or((line, "the seed of a producer is a whole number from 0".to_owned()))?);
            } else {
                params.insert(key, json);
            }
        }
        self.records.push(ProducerRecord { place, kind, params, seed, reads: Vec::new(), store: None });
        Ok(())
    }

    /// Read `wire` when it joins a producer of the text and a lane: `true`.
    /// `false` for another wire, which the caller reads.
    ///
    /// # Errors
    ///
    /// A live wire from a producer, a store wire into a node, a producer
    /// with two store wires, or an id that no line of a producer gives.
    pub(crate) fn wire(&mut self, wire: &Wire) -> Result<bool, LineMessage> {
        let line = wire.trivia.span.line;
        let producer = |id: &str| match local_word(id) {
            Some(Local::Made(Made::Producer(place))) => Some(place),
            _ => None,
        };
        let (place, lane, store) = match (&wire.from, &wire.to) {
            (End::Lane(lane), End::Node { id, port }) | (End::Node { id, port }, End::Lane(lane)) => {
                let Some(place) = producer(id) else { return Ok(false) };
                (place, LaneName { lane: lane.clone(), port: port.clone() }, matches!(wire.from, End::Node { .. }))
            }
            (End::Node { id, .. }, _) | (_, End::Node { id, .. }) if producer(id).is_some() => {
                return Err((line, format!("a producer joins only lanes of its part yet: `#{id}` takes `\"Lane\" -> #{id}` and gives `#{id} => \"Lane\"`")));
            }
            _ => return Ok(false),
        };
        if store != (wire.arrow == Arrow::Store) {
            let message = if store { "a lane keeps the result of a producer through a store wire `=>`" } else { "a lane feeds a producer through a live wire `->`" };
            return Err((line, message.to_owned()));
        }
        let Some(record) = self.records.iter_mut().find(|r| r.place == place) else {
            return Err((line, format!("no node line has the id `#{}`", made_word(Made::Producer(place)))));
        };
        if store {
            if record.store.is_some() {
                return Err((line, format!("the producer `#p{}` keeps its result in one lane: it has a store wire already", place + 1)));
            }
            record.store = Some(lane);
        } else {
            record.reads.push(lane);
        }
        Ok(true)
    }

    /// The records that the text gives, in the order of their places.
    pub(crate) fn finish(mut self) -> Vec<ProducerRecord> {
        self.records.sort_by_key(|r| r.place);
        self.records
    }
}
