//! The producer nodes of a part graph (ADR 0025): each makes a stream from
//! the lanes that it reads, and its store wire gives the result to a lane
//! of the part, a derived lane.
//!
//! A file names the lanes of a producer by name, and the model by id: a
//! [`ProducerRecord`] is the form of a file, and [`Part::set_producers`]
//! and [`Part::producer_records`] convert between the two forms.

use std::collections::BTreeMap;

use paw_types::kinds::{KindId, ProducerFamily};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use super::{Body, LaneEnd, Node, ProducerNode, producer_id};
use crate::model::ids::NodeId;
use crate::model::{LaneId, Part};

/// A producer node as a file keeps it: its place among the producers of
/// the part, and its lanes by name.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProducerRecord {
    /// The place of the node, from 0: the node `#p1` is at place 0.
    pub place: usize,
    pub kind: KindId<ProducerFamily>,
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub params: Map<String, Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reads: Vec<LaneName>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub store: Option<LaneName>,
}

/// A lane of a wire of a producer by its name, and the port of the
/// producer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LaneName {
    pub lane: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub port: Option<String>,
}

impl Part {
    /// The producer nodes of the part as a file keeps them. A wire to a
    /// lane that the part no longer has is left out.
    pub(crate) fn producer_records(&self) -> Vec<ProducerRecord> {
        let name = |end: &LaneEnd| {
            self.clip_lane(end.lane).map(|lane| LaneName { lane: lane.name.clone(), port: end.port.clone() })
        };
        self.graph
            .producers()
            .filter_map(|(id, producer)| {
                let place = producer_place(id)?;
                Some(ProducerRecord {
                    place,
                    kind: producer.kind.clone(),
                    params: producer.params.clone(),
                    seed: producer.seed,
                    reads: producer.reads.iter().filter_map(name).collect(),
                    store: producer.store.as_ref().and_then(name),
                })
            })
            .collect()
    }

    /// Put `records` in place of the producer nodes of the part. A lane is
    /// found by its name among the lanes of the part, and a wire to a name
    /// that no lane has is left out: each such name is in the list that
    /// this gives back.
    pub(crate) fn set_producers(&mut self, records: Vec<ProducerRecord>) -> Vec<String> {
        let lanes: BTreeMap<&str, LaneId> = self.clip_lanes.iter().rev().map(|lane| (lane.name.as_str(), lane.id)).collect();
        let mut missing = Vec::new();
        let mut find = |name: LaneName| match lanes.get(name.lane.as_str()) {
            Some(&lane) => Some(LaneEnd { lane, port: name.port }),
            None => {
                missing.push(name.lane);
                None
            }
        };
        let mut nodes = Vec::with_capacity(records.len());
        for record in records {
            let reads = record.reads.into_iter().filter_map(&mut find).collect();
            let store = record.store.and_then(&mut find);
            let body = Body::Producer(ProducerNode { kind: record.kind, params: record.params, seed: record.seed, reads, store });
            nodes.push(Node { id: producer_id(self.id(), record.place), name: String::new(), mute: false, body });
        }
        self.put_producers(nodes);
        missing
    }

    /// Put the nodes `nodes` in place of the producer nodes of the part.
    pub(crate) fn put_producers(&mut self, nodes: Vec<Node>) {
        let graph = std::sync::Arc::make_mut(&mut self.graph);
        graph.nodes.retain(|_, node| !matches!(node.body, Body::Producer(_)));
        graph.nodes.extend(nodes.into_iter().map(|node| (node.id, node)));
    }
}

/// The place of the producer node `id` among the producers of its part.
pub(crate) fn producer_place(id: NodeId) -> Option<usize> {
    match super::made_of(id)? {
        super::Made::Producer(place) => Some(place),
        _ => None,
    }
}
