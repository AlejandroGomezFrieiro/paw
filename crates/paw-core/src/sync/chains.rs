//! The chain of each part as a tree of engine slots, which the engine
//! compiles into the plan its processor runs.
//!
//! A part with no chain plays its devices in series. A part with one
//! plays its splits: the kind of each split is looked up in the registry of
//! split kinds. A kind that the engine does not play (one that no loaded
//! extension defines, one that an extension defines but the engine has no
//! sound for yet, or `outs`) plays its first branch in series, and the
//! sync says so in a warning.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::float_cmp, reason = "debt: pay down"))]

use std::collections::HashMap;

use paw_engine::plan::{self, Splitter, Tree};
use paw_engine::{DeviceSlot, db_to_gain};

use crate::model::chain::{self, BuiltinSplit, SplitImpl, SplitKinds, default_crossovers};
use crate::model::ids::NodeId;
use crate::model::{DeviceInst, Id, Part};

use super::modulation::{Modulations, Params};

/// What a tree of a part is built from.
pub(super) struct Slots<'a> {
    /// The engine slot of each device that the engine runs.
    pub devices: &'a HashMap<Id, DeviceSlot>,
    /// The frames by which a device's output is behind its input.
    pub latency: &'a dyn Fn(&DeviceInst) -> u32,
    pub kinds: &'a SplitKinds,
    /// The parameters of each device, for the links of the chain.
    pub params: &'a Params<'a>,
}

/// What the engine plays for a part: its tree, the warnings of the splits
/// that do not play as their kind says, the parameters of each device that
/// links move, and the devices whose key a tap of the tree fills.
pub(super) struct Built {
    pub tree: Tree,
    pub notes: Vec<String>,
    pub targets: HashMap<DeviceSlot, Vec<paw_engine::plan::modulation::ModTarget>>,
    /// The devices that hear a tap in the tree. A tap from a node that does
    /// not play (in a branch that a `select` does not choose) is not here.
    pub tapped: Vec<Id>,
}

/// The tree of `part`, with its warnings, the parameters that links move
/// and the devices that its taps fill.
pub(super) fn tree_of(part: &Part, slots: &Slots) -> Built {
    let devices: HashMap<Id, &DeviceInst> = part.devices().iter().map(|d| (d.id, &**d)).collect();
    let mut listeners: HashMap<Option<NodeId>, Vec<Id>> = HashMap::new();
    for tap in part.chain().iter().flat_map(|c| &c.taps) {
        listeners.entry(tap.from).or_default().push(tap.device.get());
    }
    let mut walk = Walk { slots, devices, notes: Vec::new(), modulation: Modulations::default(), listeners, tapped: Vec::new() };
    let nodes = match &part.chain() {
        None => part.devices().iter().filter_map(|d| walk.device(d.id)).collect(),
        Some(chain) => {
            let mut nodes = Vec::new();
            walk.taps(None, &mut nodes);
            nodes.push(walk.split(&chain.root));
            nodes
        }
    };
    let Modulations { mods, links, targets } = walk.modulation;
    Built { tree: Tree { nodes, mods, links }, notes: walk.notes, targets, tapped: walk.tapped }
}

struct Walk<'a> {
    slots: &'a Slots<'a>,
    devices: HashMap<Id, &'a DeviceInst>,
    notes: Vec<String>,
    modulation: Modulations,
    /// The devices that listen to each node, or (`None`) to the input.
    listeners: HashMap<Option<NodeId>, Vec<Id>>,
    tapped: Vec<Id>,
}

impl Walk<'_> {
    /// A device the engine runs; `None` for one it does not (offline).
    fn device(&self, id: Id) -> Option<plan::Node> {
        let slot = *self.slots.devices.get(&id)?;
        let latency = self.devices.get(&id).map_or(0, |d| (self.slots.latency)(d));
        Some(plan::Node::Device { slot, latency })
    }

    /// Put the taps of the devices that listen to `from` into `nodes`. An
    /// offline listener has no slot, so it gets no tap.
    fn taps(&mut self, from: Option<NodeId>, nodes: &mut Vec<plan::Node>) {
        for listener in self.listeners.remove(&from).unwrap_or_default() {
            if let Some(&key) = self.slots.devices.get(&listener) {
                nodes.push(plan::Node::Tap { key });
                self.tapped.push(listener);
            }
        }
    }

    fn nodes(&mut self, nodes: &[chain::Node]) -> Vec<plan::Node> {
        let mut out = Vec::with_capacity(nodes.len());
        for node in nodes {
            match node {
                chain::Node::Device(id) => {
                    out.extend(self.device(id.get()));
                    self.taps(Some((*id).into()), &mut out);
                }
                chain::Node::Split(split) => {
                    out.push(self.split(split));
                    self.taps(Some(split.id), &mut out);
                }
            }
        }
        out
    }

    fn branch(&mut self, branch: &chain::Branch) -> plan::Branch {
        plan::Branch {
            tag: branch.id.get(),
            nodes: self.nodes(&branch.nodes),
            gain: db_to_gain(branch.gain),
            pan: branch.pan as f32,
            mute: branch.mute,
            solo: branch.solo,
            zone: branch.zone.map(|z| (z.low, z.high)),
        }
    }

    fn split(&mut self, split: &chain::Split) -> plan::Node {
        self.modulation.add(split, self.slots.devices, &self.devices, self.slots.params);
        let all = |walk: &mut Self, splitter| (splitter, split.branches.iter().map(|b| walk.branch(b)).collect());
        let (splitter, branches) = match self.slots.kinds.get(&split.kind) {
            Some(SplitImpl::Builtin(builtin)) => match builtin {
                BuiltinSplit::Chain | BuiltinSplit::Layer => all(self, Splitter::Layer),
                BuiltinSplit::Band => all(self, Splitter::Band(crossovers(split))),
                BuiltinSplit::Ms => all(self, Splitter::MidSide),
                BuiltinSplit::Lr => all(self, Splitter::LeftRight),
                BuiltinSplit::Key => all(self, Splitter::Keys),
                BuiltinSplit::Vel => all(self, Splitter::Velocities),
                // The branch that the index chooses plays; the others rest.
                BuiltinSplit::Select => {
                    let index = split.values.get("index").and_then(|v| v.as_u64()).unwrap_or(0) as usize;
                    let chosen = split.branches.get(index).or(split.branches.first());
                    (Splitter::Layer, chosen.map(|b| self.branch(b)).into_iter().collect())
                }
                BuiltinSplit::Outs => {
                    self.note(split.id, &format!("the engine does not play the kind `{}` yet", split.kind));
                    return self.first_branch(split);
                }
            },
            Some(SplitImpl::Declared(_)) => {
                self.note(split.id, &format!("the engine does not play the kind `{}` yet", split.kind));
                return self.first_branch(split);
            }
            None => {
                self.note(split.id, &format!("no loaded extension defines its kind `{}`", split.kind));
                return self.first_branch(split);
            }
        };
        plan::Node::Split(Box::new(plan::Split {
            tag: split.id.get(),
            splitter,
            branches,
            mix: split.mix.0 as f32,
            gain: db_to_gain(split.gain),
        }))
    }

    /// The first branch of `split` in series, as a rack at unity.
    fn first_branch(&mut self, split: &chain::Split) -> plan::Node {
        let branch = split.branches.first().map(|b| plan::Branch {
            tag: b.id.get(),
            nodes: self.nodes(&b.nodes),
            gain: 1.0,
            pan: 0.0,
            mute: false,
            solo: false,
            zone: None,
        });
        plan::Node::Split(Box::new(plan::Split {
            tag: split.id.get(),
            splitter: Splitter::Layer,
            branches: branch.into_iter().collect(),
            mix: 1.0,
            gain: 1.0,
        }))
    }

    fn note(&mut self, split: NodeId, why: &str) {
        self.notes.push(format!("split {split} plays its first branch: {why}"));
    }
}

/// The crossovers of a band split in Hz, or ones spread over the range of
/// music when it has none that fit.
fn crossovers(split: &chain::Split) -> Vec<f32> {
    let bands = split.branches.len();
    let given: Option<Vec<f64>> = split.values.get("xover").and_then(|v| serde_json::from_value(v.clone()).ok());
    given
        .filter(|x| x.len() + 1 == bands)
        .unwrap_or_else(|| default_crossovers(bands))
        .into_iter()
        .map(|f| f as f32)
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use crate::model::chain::SplitRegistry as _;

    use serde_json::json;

    use super::*;

    /// Part 1 with devices 2 and 3, and a chain whose split 52 is of
    /// `kind`, with device 3 in its first branch (at -6 dB) and an empty
    /// second.
    fn part(kind: &str) -> Part {
        let mut part: Part = serde_json::from_value(json!({
            "id": 1, "name": "Keys", "volume": 0.0, "pan": 0.0, "mute": false, "solo": false,
            "armed": false, "output": null, "sends": [], "color": null, "clips": [],
            "devices": [
                { "id": 2, "kind": "synth", "bypass": false, "params": {} },
                { "id": 3, "kind": "delay", "bypass": false, "params": {} },
            ],
        }))
        .unwrap();
        let chain = json!({ "root": { "id": 50, "kind": "chain", "branches": [{ "id": 51, "nodes": [
            { "device": 2 },
            { "split": { "id": 52, "kind": kind, "branches": [
                { "id": 53, "gain": -6.0, "nodes": [{ "device": 3 }] },
                { "id": 54, "nodes": [] },
            ] } },
        ] }] } });
        *part.chain_mut().unwrap() = Some(Arc::new(serde_json::from_value(chain).unwrap()));
        part
    }

    fn built(part: &Part) -> Built {
        let devices = HashMap::from([(2, DeviceSlot(7)), (3, DeviceSlot(8))]);
        let slots = Slots { devices: &devices, latency: &|_| 0, kinds: &SplitKinds::builtin(), params: &|_| None };
        tree_of(part, &slots)
    }

    fn tree(kind: &str) -> (Tree, Vec<String>) {
        let Built { tree, notes, .. } = built(&part(kind));
        (tree, notes)
    }

    /// The split in the root's branch, after the synth.
    fn inner(tree: &Tree) -> &plan::Split {
        let [plan::Node::Split(root)] = tree.nodes.as_slice() else { panic!("the root is a split: {tree:?}") };
        let [synth, plan::Node::Split(split)] = root.branches[0].nodes.as_slice() else { panic!("{tree:?}") };
        assert_eq!(*synth, plan::Node::Device { slot: DeviceSlot(7), latency: 0 });
        split
    }

    #[test]
    fn a_link_goes_to_the_engine_in_the_units_of_its_parameter_and_a_source_with_no_link_does_not() {
        use paw_engine::ParamInfo;
        use paw_engine::plan::modulation::{ModLink, ModTarget, Source};
        let mut part = part("layer");
        let mut chain: chain::Chain = (**part.chain().unwrap()).clone();
        let split = chain.root.split_mut(52.into()).unwrap();
        split.macros.push(chain::Macro { id: 60.into(), name: "Drive".into(), value: 0.5 });
        split.modulators.push(chain::Modulator {
            id: 61.into(),
            kind: "lfo".parse().unwrap(),
            name: String::new(),
            values: serde_json::Map::new(),
        });
        split.links.push(chain::Link { source: 60.into(), device: 3.into(), param: "time".into(), depth: 0.5 });
        *part.chain_mut().unwrap() = Some(Arc::new(chain));
        Arc::make_mut(&mut part.devices_mut().unwrap()[1]).params.insert("time".into(), 300.0);
        let devices = HashMap::from([(2, DeviceSlot(7)), (3, DeviceSlot(8))]);
        let params = |id: Id| (id == 3).then(|| Arc::new(vec![ParamInfo::new("time").range(0.0, 1000.0)]));
        let slots = Slots { devices: &devices, latency: &|_| 0, kinds: &SplitKinds::builtin(), params: &params };
        let built = tree_of(&part, &slots);
        let tags: Vec<(u64, Source)> = built.tree.mods.iter().map(|m| (m.tag, m.source.clone())).collect();
        assert_eq!(tags, [(60, Source::Macro { value: 0.5 })], "only the macro that a link reads, not the LFO");
        assert_eq!(built.tree.links, [ModLink { source: 0, device: DeviceSlot(8), param: 0, depth: 500.0 }], "half of 0 to 1000");
        assert_eq!(built.targets[&DeviceSlot(8)], [ModTarget::new(0, 300.0, 0.0, 1000.0)], "the base is the value of the project");
    }

    #[test]
    fn a_split_of_an_absent_kind_plays_its_first_branch_and_says_so() {
        let (tree, notes) = tree("drums.transient");
        let split = inner(&tree);
        assert_eq!(split.splitter, Splitter::Layer);
        let branches = &split.branches[..];
        assert_eq!(branches.len(), 1, "only the first branch");
        assert_eq!(branches[0].nodes, [plan::Node::Device { slot: DeviceSlot(8), latency: 0 }]);
        assert_eq!(branches[0].gain, 1.0, "in series, at unity");
        assert_eq!(notes, ["split 52 plays its first branch: no loaded extension defines its kind `drums.transient`"]);
    }

    /// Part 1 with `chain` of its devices 2 and 3.
    fn with_chain(chain: serde_json::Value) -> Part {
        let mut part = part("layer");
        *part.chain_mut().unwrap() = Some(Arc::new(serde_json::from_value(chain).unwrap()));
        part
    }

    /// The nodes of the root's branch.
    fn root_nodes(tree: &Tree) -> &[plan::Node] {
        let Some(plan::Node::Split(root)) = tree.nodes.last() else { panic!("the root is a split: {tree:?}") };
        &root.branches[0].nodes
    }

    const SYNTH: plan::Node = plan::Node::Device { slot: DeviceSlot(7), latency: 0 };
    const DELAY: plan::Node = plan::Node::Device { slot: DeviceSlot(8), latency: 0 };
    const TAP_OF_DELAY: plan::Node = plan::Node::Tap { key: DeviceSlot(8) };

    #[test]
    fn a_tap_goes_after_the_node_it_hears_and_a_tap_of_the_input_first() {
        let serial = |from: Option<u64>| {
            with_chain(json!({ "root": { "id": 50, "kind": "chain", "branches": [{ "id": 51, "nodes": [
                { "device": 2 }, { "device": 3 },
            ] }] }, "taps": [{ "device": 3, "from": from }] }))
        };
        let input = built(&serial(None));
        assert_eq!(input.tree.nodes[0], TAP_OF_DELAY, "the tap of the input comes before the root");
        assert_eq!(root_nodes(&input.tree), [SYNTH, DELAY]);
        assert_eq!(input.tapped, [3]);
        let after = built(&serial(Some(2)));
        assert_eq!(root_nodes(&after.tree), [SYNTH, TAP_OF_DELAY, DELAY], "the tap comes right after the synth");
        assert_eq!(after.tapped, [3]);
    }

    #[test]
    fn a_tap_of_a_branch_that_a_select_does_not_choose_fills_no_key() {
        let part = with_chain(json!({ "root": { "id": 50, "kind": "chain", "branches": [{ "id": 51, "nodes": [
            { "split": { "id": 52, "kind": "select", "values": { "index": 0 }, "branches": [
                { "id": 53, "nodes": [] },
                { "id": 54, "nodes": [{ "device": 3 }] },
            ] } },
            { "device": 2 },
        ] }] }, "taps": [{ "device": 2, "from": 3 }] }));
        let built = built(&part);
        assert_eq!(built.tapped, Vec::<Id>::new(), "the delay does not play, so the synth hears no tap");
        let [plan::Node::Split(select), synth] = root_nodes(&built.tree) else { panic!("{:?}", built.tree) };
        assert_eq!(*synth, SYNTH, "no tap before the synth");
        assert_eq!(select.branches.len(), 1, "only the chosen branch plays");
    }
}
