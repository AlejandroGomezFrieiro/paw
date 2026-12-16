//! The fader, pan and mute of each slot, and whether a solo silences it:
//! from the mix of the composed graph, the parts that the session lets be
//! heard, and the parts that a frozen part holds.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use paw_engine::{Msg, PartSlot, db_to_gain};

use crate::model::project_graph as compose;
use super::domains::{Domain, Turn};
use crate::model::freeze::Played;
use crate::model::ids::NodeId;
use crate::model::Id;

/// A slot's fader as last sent ([`paw_engine::Msg::SetMix`]).
#[derive(Clone, Copy, Debug, PartialEq)]
struct MixSent {
    gain: f32,
    pan: f32,
    mute: bool,
    /// Silenced by a solo elsewhere, or by the session.
    quiet: bool,
    mono: bool,
}

/// The domain of the mix.
#[derive(Default)]
pub(super) struct Mix {
    sent: HashMap<NodeId, MixSent>,
    /// What the last reconcile read: no change of it, no work.
    seen: Option<Seen>,
}

/// What the mix of the slots is made from, beside the slots.
struct Seen {
    mix: Arc<BTreeMap<NodeId, compose::Mix>>,
    audible: Option<HashSet<Id>>,
    held: Vec<Id>,
}

impl Domain for Mix {
    fn reconcile(&mut self, turn: &mut Turn<'_, '_, '_>) {
        let graph = turn.graph;
        let told = &turn.told;
        let mut stale = !told.fresh.is_empty() || !told.unslotted.is_empty() || !told.fresh_strips.is_empty() || !told.unslotted_strips.is_empty();
        for node in told.unslotted.iter().map(|(_, node, _)| node).chain(told.unslotted_strips.iter().map(|(node, _)| node)) {
            self.sent.remove(node);
        }
        for part in std::mem::take(&mut turn.map.remix) {
            stale = true;
            if let Some(node) = graph.head_of(part) {
                self.sent.remove(&node);
            }
        }
        let mut held: Vec<Id> =
            turn.map.played.iter().filter(|(_, played)| **played == Played::Held).map(|(id, _)| *id).collect();
        held.sort_unstable();
        let audible = turn.asked.audible.cloned();
        let same = self
            .seen
            .as_ref()
            .is_some_and(|seen| Arc::ptr_eq(&seen.mix, graph.mix()) && seen.audible == audible && seen.held == held);
        if same && !stale {
            return;
        }
        let heard = audible.as_ref().map(|ids| graph.audible(&ids.iter().filter_map(|id| graph.slot_head(*id)).collect()));
        let held_nodes: HashSet<NodeId> = held.iter().filter_map(|id| graph.slot_head(*id)).collect();
        let song_master = graph.master_head();
        let quiet = |node: NodeId| {
            Some(node) != song_master && (heard.as_ref().is_some_and(|a| !a.contains(&node)) || held_nodes.contains(&node))
        };
        reconcile(&mut self.sent, graph.mix(), &turn.map.slots, quiet, turn.send);
        self.seen = Some(Seen { mix: graph.mix().clone(), audible, held });
    }
}

/// Send the fader of each slot of `mix` whose gain, pan, mute or
/// audibility differs from what `sent` says the engine has. `quiet` tells
/// the slots that the session silences beside a solo.
fn reconcile(
    sent: &mut HashMap<NodeId, MixSent>,
    mix: &BTreeMap<NodeId, compose::Mix>,
    slots: &HashMap<NodeId, PartSlot>,
    quiet: impl Fn(NodeId) -> bool,
    send: &mut dyn FnMut(Msg),
) {
    for (node, fader) in mix {
        let Some(&slot) = slots.get(node) else { continue };
        let now = MixSent {
            gain: db_to_gain(fader.gain_db),
            pan: fader.pan as f32,
            mute: fader.mute,
            quiet: fader.quiet || quiet(*node),
            mono: fader.mono,
        };
        if sent.get(node) != Some(&now) {
            sent.insert(*node, now);
            send(Msg::SetMix { slot, gain: now.gain, pan: now.pan, mute: now.mute, quiet: now.quiet, mono: now.mono });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fader(gain_db: f64) -> compose::Mix {
        compose::Mix { gain_db, pan: 0.0, mute: false, quiet: false, mono: false }
    }

    /// The slot and the `quiet` of each [`Msg::SetMix`] that one reconcile
    /// sends.
    fn check(sent: &mut HashMap<NodeId, MixSent>, mix: &BTreeMap<NodeId, compose::Mix>, quiet: impl Fn(NodeId) -> bool) -> Vec<(u32, bool)> {
        let slots: HashMap<NodeId, PartSlot> = (1..=3u32).map(|n| (NodeId::new(u64::from(n)), PartSlot(n))).collect();
        let mut got = Vec::new();
        reconcile(sent, mix, &slots, quiet, &mut |m| {
            if let Msg::SetMix { slot, quiet, .. } = m {
                got.push((slot.0, quiet));
            }
        });
        got.sort_unstable();
        got
    }

    #[test]
    fn only_the_slots_whose_fader_changed_are_sent() {
        let (a, b, c) = (NodeId::new(1), NodeId::new(2), NodeId::new(3));
        let mut sent = HashMap::new();
        let mut mix = BTreeMap::from([(a, fader(0.0)), (b, fader(-6.0)), (c, fader(-3.0))]);
        assert_eq!(check(&mut sent, &mix, |_| false), [(1, false), (2, false), (3, false)], "the first time, each slot");

        mix.insert(b, fader(-9.0));
        assert_eq!(check(&mut sent, &mix, |_| false), [(2, false)], "only the fader that moved");

        assert_eq!(check(&mut sent, &mix, |node| node == a), [(1, true)], "only the slot that the session silences");
        assert_eq!(check(&mut sent, &mix, |node| node == a), Vec::<(u32, bool)>::new(), "no change, no message");
    }

    #[test]
    fn a_node_with_no_slot_is_sent_nothing() {
        let mix = BTreeMap::from([(NodeId::new(9), fader(0.0))]);
        assert_eq!(check(&mut HashMap::new(), &mix, |_| false), Vec::<(u32, bool)>::new());
    }
}
