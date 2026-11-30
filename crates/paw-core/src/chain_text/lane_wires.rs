//! The wires of the curve and state lanes of a part in the text of its
//! part graph: the name of the lane, then the node of the part and its
//! parameter, or `state` (`"Volume" -> #28.gain`). `devices.chain` and the
//! text of `:graph` write them the same way.

use chain_syntax::{Arrow, End, Wire};

use crate::model::graph::LaneWire;
use crate::model::{Part, end_text};

/// The line of the wire of each curve and state lane of `part`, in the
/// order of the wires.
pub(crate) fn lines(part: &Part) -> Vec<Wire> {
    part.graph.lane_wires.iter().filter_map(|wire| line(part, wire)).collect()
}

fn line(part: &Part, wire: &LaneWire) -> Option<Wire> {
    let lane = part.curve_lane(wire.lane)?;
    let (word, key) = end_text(&wire.to).split_once('.').map(|(w, k)| (w.to_owned(), k.to_owned()))?;
    let to = End::Node { id: word, port: Some(key) };
    Some(Wire { from: End::Lane(lane.name.clone()), arrow: Arrow::Live, to, trivia: Default::default() })
}

/// What a text says of the wire of a curve or state lane of `part`.
pub(crate) enum Asked {
    /// The wire does not start at a curve or state lane of the part.
    NotALane,
    /// The wire is the one that the part keeps.
    Kept,
    /// The wire goes elsewhere: the line that the part keeps.
    Moved(String),
}

/// What `wire` of a text is to `part`.
pub(crate) fn asked(part: &Part, wire: &Wire) -> Asked {
    let End::Lane(name) = &wire.from else { return Asked::NotALane };
    let Some(lane) = part.curve_lanes().find(|lane| &lane.name == name) else { return Asked::NotALane };
    let kept = part.graph.lane_wires.iter().find(|kept| kept.lane == lane.id).and_then(|kept| line(part, kept));
    match kept {
        Some(kept) if kept.to == wire.to && wire.arrow == Arrow::Live => Asked::Kept,
        Some(kept) => Asked::Moved(format!("\"{name}\" -> {}", end_word(&kept.to))),
        None => Asked::Moved(format!("no line from \"{name}\"")),
    }
}

fn end_word(end: &End) -> String {
    match end {
        End::Node { id, port: Some(port) } => format!("#{id}.{port}"),
        End::Node { id, port: None } => format!("#{id}"),
        End::Lane(name) => format!("\"{name}\""),
        End::Outside(path) => format!("@\"{path}\""),
    }
}
