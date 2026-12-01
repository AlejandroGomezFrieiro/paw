//! The devices of a part as the engine compiler reads them: the slot, the
//! latency, the parameters and the project's values of each device. The
//! engine compiles the part's chain itself (`paw_engine::plan::compile`).

use std::collections::HashMap;
use std::sync::Arc;

use paw_engine::plan::{self, Compiled, Layout};
use paw_engine::{DeviceSlot, ParamInfo};

use crate::model::chain::{RackLink, SplitKinds};
use crate::model::ids::DeviceId;
use crate::model::{DeviceInst, Id, Part};

use super::devices::param_value;

/// The parameters that a device numbers, by its id.
pub(super) type Params<'a> = dyn Fn(Id) -> Option<Arc<Vec<ParamInfo>>> + 'a;

/// What the plan of a part is compiled with.
pub(super) struct Slots<'a> {
    /// The engine slot of each device that the engine runs.
    pub devices: &'a HashMap<Id, DeviceSlot>,
    /// The frames by which a device's output is behind its input.
    pub latency: &'a dyn Fn(&DeviceInst) -> u32,
    pub kinds: &'a SplitKinds,
    /// The parameters of each device, for the links of the chain.
    pub params: &'a Params<'a>,
}

/// The chain of `part` compiled: a part with no chain plays its devices in
/// series.
pub(super) fn compile(part: &Part, slots: &Slots) -> Compiled {
    let devices = PartDevices { slots, devices: part.devices().iter().map(|d| (d.id, &**d)).collect() };
    match part.chain() {
        Some(chain) => plan::compile(Layout::Chain(&**chain), &devices, slots.kinds),
        None => {
            let ids: Vec<DeviceId> = part.devices().iter().map(|d| DeviceId::new(d.id)).collect();
            plan::compile(Layout::<RackLink>::Serial(&ids), &devices, slots.kinds)
        }
    }
}

/// The devices of one part, by their ids.
struct PartDevices<'a> {
    slots: &'a Slots<'a>,
    devices: HashMap<Id, &'a DeviceInst>,
}

impl plan::Devices for PartDevices<'_> {
    fn slot(&self, device: DeviceId) -> Option<DeviceSlot> {
        self.slots.devices.get(&device.get()).copied()
    }

    fn latency(&self, device: DeviceId) -> u32 {
        self.devices.get(&device.get()).map_or(0, |d| (self.slots.latency)(d))
    }

    fn params(&self, device: DeviceId) -> Option<Arc<Vec<ParamInfo>>> {
        (self.slots.params)(device.get())
    }

    fn base(&self, device: DeviceId, param: &ParamInfo) -> f64 {
        let set = self.devices.get(&device.get()).and_then(|d| d.params.get(param.key.as_str())).copied();
        param_value(param, set.unwrap_or(f64::from(param.default)))
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::plan::modulation::ModTarget;
    use paw_types::chain::kinds::PAW;
    use paw_types::chain::{BuiltinSplit, ChainError, Fields, KindSpec, Sound, SplitImpl};
    use serde_json::{Map, Value, json};

    use super::*;

    /// Part 1 with the synth 2 and the delay 3 (its `time` at 300), and a
    /// chain whose split 52 of `kind` has the delay in its first branch and
    /// an empty second.
    fn part(kind: &str) -> Part {
        let mut part: Part = serde_json::from_value(json!({
            "id": 1, "name": "Keys", "volume": 0.0, "pan": 0.0, "mute": false, "solo": false,
            "armed": false, "output": null, "sends": [], "color": null, "clips": [],
            "devices": [
                { "id": 2, "kind": "synth", "bypass": false, "params": {} },
                { "id": 3, "kind": "delay", "bypass": false, "params": { "time": 300.0 } },
            ],
        }))
        .expect("a part");
        let chain = json!({ "root": { "id": 50, "kind": "chain",
            "macros": [{ "id": 60, "name": "Time", "value": 0.5 }],
            "links": [{ "source": 60, "device": 3, "param": "time", "depth": 0.5 }],
            "branches": [{ "id": 51, "nodes": [
                { "device": 2 },
                { "split": { "id": 52, "kind": kind, "values": { "spread": 0.5 }, "branches": [
                    { "id": 53, "nodes": [{ "device": 3 }] },
                    { "id": 54, "nodes": [] },
                ] } },
            ] }] } });
        *part.chain_mut().expect("a part of its own") = Some(Arc::new(serde_json::from_value(chain).expect("a chain")));
        part
    }

    fn compiled(part: &Part, kinds: &SplitKinds) -> Compiled {
        let devices = HashMap::from([(2, DeviceSlot(7)), (3, DeviceSlot(8))]);
        let params = |id: Id| (id == 3).then(|| Arc::new(vec![ParamInfo::new("time").range(0.0, 1000.0)]));
        compile(part, &Slots { devices: &devices, latency: &|_| 0, kinds, params: &params })
    }

    #[test]
    fn a_link_moves_a_parameter_from_the_value_that_the_project_keeps() {
        let compiled = compiled(&part("layer"), &SplitKinds::builtin());
        assert_eq!(compiled.targets[&DeviceSlot(8)], [ModTarget::new(0, 300.0, 0.0, 1000.0)]);
    }

    fn spread_values(_: usize) -> Map<String, Value> {
        Map::from_iter([("spread".to_owned(), json!(0.5))])
    }

    fn check_spread(values: &Map<String, Value>, _: usize) -> Result<(), ChainError> {
        match values.get("spread").and_then(Value::as_f64) {
            Some(spread) if (0.0..=1.0).contains(&spread) => Ok(()),
            _ => Err(ChainError::Value { key: "spread", want: "a share from 0 to 1" }),
        }
    }

    /// A kind of split that only this test defines: one row of the table.
    static SPREAD: BuiltinSplit = BuiltinSplit {
        word: "spread",
        text: "fan",
        title: "Spread",
        spec: KindSpec { min: 2, max: 4, first: 2 },
        sound: Some(Sound::Layer),
        fields: Fields::Plain,
        first_values: spread_values,
        check: check_spread,
    };

    #[test]
    fn a_kind_of_one_row_has_its_rules_its_schema_and_its_sound() {
        let mut kinds = SplitKinds::builtin();
        kinds.put(SPREAD.kind(), SplitImpl::Builtin(&SPREAD), PAW);
        let (kind, values) = kinds.new_split_kind("spread", 2).expect("the kind is defined");
        assert_eq!(values.get("spread"), Some(&json!(0.5)), "a new split has the first values of the row");
        let mut ids = 100..;
        let mut split = crate::model::chain::Split::new(kind, values, 4, &mut || ids.next().unwrap().into());
        assert_eq!(kinds.check(&split), Ok(()));
        split.values.insert("spread".into(), json!(2.0));
        assert_eq!(kinds.check(&split), Err(ChainError::Value { key: "spread", want: "a share from 0 to 1" }));
        split.branches.push(crate::model::chain::Branch::new(110.into()));
        assert!(matches!(kinds.check(&split), Err(ChainError::Branches { count: 5, .. })), "the row takes 2 to 4 branches");
        let schema = crate::chain_schema::schema([], &kinds, &[]);
        let spread = schema.splits.iter().find(|s| s.kind == "fan").expect("the schema has the kind");
        assert_eq!((spread.name.as_str(), spread.branches.min, spread.branches.max), ("Spread", 2, 4));
        let spread_part = part("spread");
        let devices = spread_part.devices().to_vec();
        let chain = spread_part.chain().expect("a chain");
        let printed = crate::chain_text::print::document("Keys", Some(&chain.root), &devices, &schema, &kinds);
        let text = chain_syntax::print(&printed);
        assert!(text.contains("fan #52"), "the text names the kind by the text of its row: {text}");
        assert!(!text.contains("spread #52"), "{text}");
        let parsed = chain_syntax::parse(&text);
        assert!(!parsed.has_errors(), "{:?}", parsed.diagnostics);
        let inputs =
            crate::chain_text::apply::Inputs { now: chain, devices: &devices, schema: &schema, kinds: &kinds, plugin_name: &|_| None, fresh: false, racks: None };
        let plan = crate::chain_text::apply::plan(&parsed.document, &inputs, &mut || 900.into()).expect("the text applies");
        assert_eq!(plan.changes, Vec::<String>::new(), "the text is the chain");
        assert_eq!(plan.chain.root.split(52.into()).map(|split| split.kind.as_str()), Some("spread"), "the text of the row reads as its kind");
        let played = compiled(&part("spread"), &kinds);
        assert_eq!(played.unplayed, [], "the engine plays the kind");
        assert_eq!(played.program, compiled(&part("layer"), &kinds).program, "as a layer");
    }
}
