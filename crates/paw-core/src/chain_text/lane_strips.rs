//! The lane strips of a part and their wires as lines of the chain
//! language, version 2:
//!
//! ```chain
//! strip #l1 gain=-3dB
//! "Room" -> #l1
//! #l1 -> #28
//! ```
//!
//! The text of a part graph (`paw.api.part_graph_text`) and the
//! `devices.chain` of a part folder both write and read them here. A lane
//! is named by its name. A lane strip plays into the head of its part:
//! the text of a part graph prints that wire, and `devices.chain` leaves it
//! out.

use chain_syntax::{Arrow, Body, End, Field, GraphNode, Number, Role, Value, Wire};

use super::print::field;
use super::producers::LineMessage;
use super::values::{is_on, switch};
use crate::model::Part;
use crate::model::graph::{LaneStripRecord, Local, Made, Node, lane_strip_place, local_word, made_word};

/// The local id of the lane strip at `place`: `l1` for place 0.
fn word(place: usize) -> String {
    made_word(Made::LaneStrip(place))
}

/// The place of the lane strip that the local id `id` names.
fn place_of(id: &str) -> Option<usize> {
    match local_word(id)? {
        Local::Made(Made::LaneStrip(place)) => Some(place),
        _ => None,
    }
}

/// The node line of the lane strip `node`. `None` for a node that is not
/// a lane strip.
pub(crate) fn node_line(node: &Node) -> Option<GraphNode> {
    let place = lane_strip_place(node.id)?;
    let strip = node.body.strip()?;
    let mut fields = Vec::new();
    if strip.gain_db != 0.0 {
        fields.push(field("gain", Value::Number(Number::with(strip.gain_db, chain_syntax::Dimension::Gain))));
    }
    if strip.pan != 0.0 {
        fields.push(field("pan", Value::Number(Number::plain(strip.pan))));
    }
    fields.extend(node.mute.then(|| field("mute", switch(true))));
    fields.extend(strip.solo.then(|| field("solo", switch(true))));
    Some(GraphNode { role: Role::Strip, kind: None, id: Some(word(place)), name: None, fields, inserts: Body::default(), trivia: Default::default() })
}

/// The wire from each clip lane of `part` with a strip of its own into
/// that strip, in the order of the lanes.
pub(crate) fn wire_lines(part: &Part) -> Vec<Wire> {
    part.clip_lanes()
        .filter_map(|lane| {
            let place = lane_strip_place(part.lane_strip(lane.id)?)?;
            Some(Wire { from: End::Lane(lane.name.clone()), arrow: Arrow::Live, to: End::Node { id: word(place), port: None }, trivia: Default::default() })
        })
        .collect()
}

/// The wire from each lane strip of `part` into its head, whose local id is
/// `head`.
pub(crate) fn output_lines(part: &Part, head: &str) -> Vec<Wire> {
    part.lane_strips()
        .filter_map(|node| {
            let from = End::Node { id: word(lane_strip_place(node.id)?), port: None };
            Some(Wire { from, arrow: Arrow::Live, to: End::Node { id: head.to_owned(), port: None }, trivia: Default::default() })
        })
        .collect()
}

/// The lane strips of a text and the lanes that feed them, read line by
/// line, as records that name the lanes.
#[derive(Debug, Default)]
pub(crate) struct LaneStrips {
    records: Vec<(LaneStripRecord, u32)>,
    /// The wires from lanes, by the place of their strip, with their lines.
    feeds: Vec<(String, usize, u32)>,
}

impl LaneStrips {
    /// Read `node` when it is the line of a lane strip: true when it is.
    ///
    /// # Errors
    ///
    /// A lane strip with inserts or with a field that it does not take, or
    /// a second line with its id.
    pub(crate) fn node(&mut self, node: &GraphNode) -> Result<bool, LineMessage> {
        let Some(place) = node.id.as_deref().and_then(place_of).filter(|_| node.role == Role::Strip) else { return Ok(false) };
        let line = node.trivia.span.line;
        if self.records.iter().any(|(record, _)| record.place == place) {
            return Err((line, format!("a second line has the id `#{}`", word(place))));
        }
        if !node.inserts.is_empty() {
            return Err((line, format!("the lane strip `#{}` has no devices", word(place))));
        }
        let mut record = LaneStripRecord { place, lanes: Vec::new(), gain: 0.0, pan: 0.0, mute: false, solo: false };
        for Field { key, value, .. } in &node.fields {
            match (key.as_str(), value) {
                ("gain", Value::Number(n)) => record.gain = n.value,
                ("pan", Value::Number(n)) => record.pan = n.value,
                ("mute", value @ Value::Text(_)) => record.mute = is_on(value),
                ("solo", value @ Value::Text(_)) => record.solo = is_on(value),
                _ => return Err((line, format!("a lane strip takes gain, pan, mute and solo, not `{key}`"))),
            }
        }
        self.records.push((record, line));
        Ok(true)
    }

    /// Read `wire` when it ends at a lane strip, or leaves one for the head
    /// whose local id is `head` (`None` in a file, which has no such wire):
    /// true when it does.
    ///
    /// # Errors
    ///
    /// A wire from a lane strip to another node.
    pub(crate) fn wire(&mut self, wire: &Wire, head: Option<&str>) -> Result<bool, LineMessage> {
        let line = wire.trivia.span.line;
        match (&wire.from, &wire.to) {
            (End::Lane(name), End::Node { id, port: None }) if wire.arrow == Arrow::Live => match place_of(id) {
                Some(place) => {
                    self.feeds.push((name.clone(), place, line));
                    Ok(true)
                }
                None => Ok(false),
            },
            (End::Node { id, port: None }, to) if place_of(id).is_some() => match (to, head) {
                (End::Node { id: to, port: None }, Some(head)) if to == head => Ok(true),
                _ => Err((line, format!("the lane strip `#{id}` plays into the head of its part: keep the line `#{id} -> #{}`", head.unwrap_or("head")))),
            },
            _ => Ok(false),
        }
    }

    /// The lane strips that the text gives, each with the lanes that feed
    /// it.
    ///
    /// # Errors
    ///
    /// A wire into a lane strip that no line gives, a lane that feeds two
    /// strips, or a lane strip that no lane feeds.
    pub(crate) fn finish(self) -> Result<Vec<LaneStripRecord>, LineMessage> {
        let mut records = self.records;
        let mut fed: Vec<&str> = Vec::new();
        for (lane, place, line) in &self.feeds {
            if fed.contains(&lane.as_str()) {
                return Err((*line, format!("the lane \"{lane}\" plays into one strip: it has a wire already")));
            }
            fed.push(lane);
            let Some((record, _)) = records.iter_mut().find(|(record, _)| record.place == *place) else {
                return Err((*line, format!("no node line has the id `#{}`", word(*place))));
            };
            record.lanes.push(lane.clone());
        }
        if let Some((record, line)) = records.iter().find(|(record, _)| record.lanes.is_empty()) {
            return Err((*line, format!("no lane plays into the lane strip `#{}`: add a wire `\"Lane\" -> #{}`, or delete its line", word(record.place), word(record.place))));
        }
        let mut records: Vec<LaneStripRecord> = records.into_iter().map(|(record, _)| record).collect();
        records.sort_by_key(|record| record.place);
        Ok(records)
    }
}
