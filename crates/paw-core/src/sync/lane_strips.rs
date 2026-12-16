//! The clips and the audio input of each lane strip: the clips of the
//! lanes that feed it, and the input of the first of them that is armed or
//! monitored (`Part::lane_strip_input`). A lane strip of a frozen or held
//! part plays nothing, as the devices of such a part play nothing.

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use paw_engine::{ClipSet, Msg, PartSlot};

use super::clips::build_clips;
use super::domains::{Domain, Turn};
use crate::model::freeze::Played;
use crate::model::ids::NodeId;
use crate::model::{Id, Part};

/// What the engine was last sent of one lane strip.
struct Sent {
    /// The part as its clips were built from it.
    part: Arc<Part>,
    played: Played,
    input: InputSent,
}

/// The audio input of a lane strip as last sent ([`Msg::SetInput`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct InputSent {
    first: usize,
    channels: usize,
    monitor: bool,
    armed: bool,
}

/// The domain of the lane strips.
#[derive(Default)]
pub(super) struct LaneStrips {
    sent: HashMap<NodeId, Sent>,
}

impl Domain for LaneStrips {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        for (node, _) in &turn.told.unslotted_strips {
            self.sent.remove(node);
        }
        let graph = turn.graph;
        let mut due: BTreeSet<Id> = graph.changed().iter().copied().collect();
        due.extend(turn.told.fresh_strips.iter().chain(self.sent.keys()).filter_map(|node| graph.part_of(*node)));
        for id in due {
            let strips: Vec<(NodeId, PartSlot)> =
                graph.other_slots(id).filter_map(|node| Some((node, *turn.map.slots.get(&node)?))).collect();
            for (node, slot) in strips {
                self.reconcile_strip(turn, id, node, slot);
            }
        }
    }
}

impl LaneStrips {
    /// Send the clips and the input of the lane strip `node` of part `id`,
    /// in `slot`, that differ from what the engine has.
    fn reconcile_strip(&mut self, turn: &mut Turn<'_, '_, '_>, id: Id, node: NodeId, slot: PartSlot) {
        let Some(part) = turn.shown.get(&id).map(|e| &e.part).or_else(|| turn.graph.part(id)).cloned() else { return };
        let played = turn.map.played.get(&id).cloned().unwrap_or(Played::Live);
        let fresh = turn.told.fresh_strips.contains(&node);
        let was = self.sent.get(&node);
        let same_clips = !fresh && was.is_some_and(|w| Arc::ptr_eq(&w.part, &part) && w.played == played);
        if !same_clips {
            let clips = match played {
                Played::Live => build_clips(&part, Some(node), turn.new.tempo_map(), turn.map, turn.ctx),
                Played::Frozen(_) | Played::Held => {
                    turn.map.pieces.remove(&node.get());
                    ClipSet::default()
                }
            };
            (turn.send)(Msg::SetClips { part: slot, clips: Box::new(clips) });
        }
        let heard = turn.graph.part(id).and_then(|p| p.lane_strip_input(node));
        let input = heard.map_or(InputSent::default(), |(channels, arm)| InputSent {
            first: usize::from(channels.first),
            channels: usize::from(channels.count),
            monitor: arm.heard(),
            armed: arm.armed,
        });
        if fresh || was.is_none_or(|w| w.input != input) {
            let InputSent { first, channels, monitor, armed } = input;
            (turn.send)(Msg::SetInput { part: slot, first, channels, monitor, armed });
        }
        self.sent.insert(node, Sent { part, played, input });
    }
}
