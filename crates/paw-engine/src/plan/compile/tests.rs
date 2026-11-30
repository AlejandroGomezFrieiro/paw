use paw_types::chain::NoLink;
use serde_json::{Value, json};

use super::*;
use crate::plan::modulation::{LfoShape, Source as ModSource};

/// The devices of a test: device `n` in slot `n + 10`, with the latency
/// of `latency`, and the parameters of `params`. An id of `offline` has no
/// slot.
#[derive(Default)]
struct Rack {
    latency: HashMap<u64, u32>,
    params: HashMap<u64, Arc<Vec<ParamInfo>>>,
    offline: Vec<u64>,
}

impl Devices for Rack {
    fn slot(&self, device: DeviceId) -> Option<DeviceSlot> {
        let id = device.get();
        (!self.offline.contains(&id)).then(|| DeviceSlot(u32::try_from(id).unwrap() + 10))
    }

    fn latency(&self, device: DeviceId) -> u32 {
        self.latency.get(&device.get()).copied().unwrap_or(0)
    }

    fn params(&self, device: DeviceId) -> Option<Arc<Vec<ParamInfo>>> {
        self.params.get(&device.get()).cloned()
    }

    fn base(&self, _: DeviceId, _: &ParamInfo) -> f64 {
        300.0
    }
}

fn slot(device: u32) -> DeviceSlot {
    DeviceSlot(device + 10)
}

fn chain(value: Value) -> Chain<NoLink> {
    serde_json::from_value(value).expect("a chain")
}

/// A chain whose root holds `nodes`.
fn root(nodes: Value) -> Chain<NoLink> {
    chain(json!({ "root": { "id": 50, "kind": "chain", "branches": [{ "id": 51, "nodes": nodes }] } }))
}

fn compiled(chain: &Chain<NoLink>, rack: &Rack) -> Compiled {
    compile(Layout::Chain(chain), rack, &SplitKinds::builtin())
}

fn ops(chain: &Chain<NoLink>) -> Vec<Op> {
    compiled(chain, &Rack::default()).program.ops
}

/// The devices that the plan runs and taps, in order.
fn runs(ops: &[Op]) -> Vec<(char, u32)> {
    ops.iter()
        .filter_map(|op| match op {
            Op::Run { device, .. } => Some(('r', device.0 - 10)),
            Op::Tap { key, .. } => Some(('t', key.0 - 10)),
            _ => None,
        })
        .collect()
}

/// A split `id` of `kind` with `values` and one branch for each list of nodes.
fn split(id: u64, kind: &str, values: Value, branches: &[Value]) -> Value {
    let branches: Vec<Value> =
        branches.iter().enumerate().map(|(i, nodes)| json!({ "id": id * 10 + i as u64, "nodes": nodes })).collect();
    json!({ "split": { "id": id, "kind": kind, "values": values, "branches": branches } })
}

#[test]
fn devices_in_series_run_on_the_slot_buffer_and_an_offline_device_does_not_run() {
    let rack = Rack { offline: vec![2], latency: HashMap::from([(1, 64), (2, 32)]), ..Rack::default() };
    let ids = [DeviceId::new(3), DeviceId::new(2), DeviceId::new(1)];
    let program = compile(Layout::<NoLink>::Serial(&ids), &rack, &SplitKinds::builtin()).program;
    let ev = Ev(0);
    assert_eq!(
        program.ops,
        [
            Op::Meter { buf: Buf::SLOT, meter: 0 },
            Op::Run { device: slot(3), buf: Buf::SLOT, events: ev },
            Op::Run { device: slot(1), buf: Buf::SLOT, events: ev },
            Op::Meter { buf: Buf::SLOT, meter: 1 },
        ]
    );
    assert_eq!(program.meters, [INPUT_TAG, OUTPUT_TAG], "the input and the output are measured");
    assert_eq!(program.latency(), 64, "the offline device adds no latency");
    let plan = program.plan(48000.0);
    assert_eq!(plan.buffers(), 0, "no buffer besides the slot's");
    assert!(plan.arena.is_empty(), "nothing allocated for buffers");
}

#[test]
fn splits_side_by_side_share_their_buffers_and_nested_ones_take_more() {
    let layer = |id: u64, inner: Value| split(id, "layer", json!({}), &[inner, json!([{ "device": 9 }])]);
    let side_by_side = compiled(&root(json!([layer(60, json!([{ "device": 1 }])), layer(70, json!([{ "device": 2 }]))])), &Rack::default());
    assert_eq!(side_by_side.program.bufs, 2, "two splits in series reuse one pair");
    let nested = compiled(&root(json!([layer(60, json!([layer(70, json!([{ "device": 1 }]))]))])), &Rack::default());
    assert_eq!(nested.program.bufs, 4, "a split in a branch takes a pair above its parent's");
}

#[test]
fn values_do_not_change_the_shape_and_branches_do() {
    let band = |xover: f64, gain: f64| {
        let chain = root(json!([{ "split": { "id": 60, "kind": "band", "values": { "xover": [xover] }, "branches": [
            { "id": 61, "gain": gain, "nodes": [{ "device": 1 }] }, { "id": 62, "nodes": [] },
        ] } }]));
        compiled(&chain, &Rack::default()).program.plan(48000.0)
    };
    assert!(band(200.0, 0.0).same_shape(&band(900.0, -6.0)), "other values, the same shape");
    let three = compiled(&root(json!([split(60, "layer", json!({}), &[json!([]), json!([]), json!([])])])), &Rack::default());
    assert!(!band(200.0, 0.0).same_shape(&three.program.plan(48000.0)), "another split is another shape");
}

#[test]
fn a_band_split_takes_its_crossovers_or_spreads_them_when_they_do_not_fit() {
    let crossovers = |values: Value| {
        let chain = root(json!([split(60, "band", values, &[json!([]), json!([]), json!([])])]));
        compiled(&chain, &Rack::default()).program.crossovers
    };
    assert_eq!(crossovers(json!({ "xover": [300.0, 4000.0] })), [300.0, 4000.0]);
    assert_eq!(crossovers(json!({ "xover": [300.0] })), [120.0, 2000.0], "one crossover for three bands does not fit");
    assert_eq!(crossovers(json!({})), [120.0, 2000.0]);
}

#[test]
fn a_split_that_the_engine_does_not_play_plays_its_first_branch_in_series_and_says_why() {
    for (kind, why) in [
        ("drums.transient", "no loaded extension defines its kind `drums.transient`"),
        ("outs", "the engine does not play the kind `outs` yet"),
    ] {
        let chain = root(json!([{ "device": 1 }, { "split": { "id": 52, "kind": kind, "branches": [
            { "id": 53, "gain": -6.0, "nodes": [{ "device": 2 }] },
            { "id": 54, "nodes": [{ "device": 3 }] },
        ] } }]));
        let compiled = compiled(&chain, &Rack::default());
        assert_eq!(runs(&compiled.program.ops), [('r', 1), ('r', 2)], "only the first branch of `{kind}`");
        assert_eq!(compiled.program.gains, [], "in series, at unity");
        let said: Vec<String> = compiled.unplayed.iter().map(ToString::to_string).collect();
        assert_eq!(said, [format!("split 52 plays its first branch: {why}")]);
    }
}

#[test]
fn a_select_plays_the_branch_of_its_index_and_the_first_when_the_index_is_past_the_last() {
    let select = |index: u64| {
        let branches = [json!([{ "device": 1 }]), json!([{ "device": 2 }])];
        runs(&ops(&root(json!([split(60, "select", json!({ "index": index }), &branches)]))))
    };
    assert_eq!(select(1), [('r', 2)]);
    assert_eq!(select(5), [('r', 1)]);
}

#[test]
fn a_tap_goes_after_the_node_it_hears_and_a_tap_of_the_input_first() {
    let serial = |from: Option<u64>| {
        chain(json!({ "root": { "id": 50, "kind": "chain", "branches": [{ "id": 51, "nodes": [
            { "device": 2 }, { "device": 3 },
        ] }] }, "taps": [{ "device": 3, "from": from }] }))
    };
    let input = compiled(&serial(None), &Rack::default());
    assert_eq!(runs(&input.program.ops), [('t', 3), ('r', 2), ('r', 3)], "the tap of the input comes first");
    assert_eq!(input.tapped, [DeviceId::new(3)]);
    let after = compiled(&serial(Some(2)), &Rack::default());
    assert_eq!(runs(&after.program.ops), [('r', 2), ('t', 3), ('r', 3)], "the tap comes right after the synth");
    let offline = compiled(&serial(Some(2)), &Rack { offline: vec![3], ..Rack::default() });
    assert_eq!(offline.tapped, [], "an offline listener hears no tap");
}

#[test]
fn a_tap_of_a_branch_that_a_select_does_not_choose_fills_no_key() {
    let chain = chain(json!({ "root": { "id": 50, "kind": "chain", "branches": [{ "id": 51, "nodes": [
        split(52, "select", json!({ "index": 0 }), &[json!([]), json!([{ "device": 3 }])]),
        { "device": 2 },
    ] }] }, "taps": [{ "device": 2, "from": 3 }] }));
    let compiled = compiled(&chain, &Rack::default());
    assert_eq!(compiled.tapped, [], "the delay does not play, so the synth hears no tap");
    assert_eq!(runs(&compiled.program.ops), [('r', 2)], "no tap before the synth");
}

#[test]
fn a_branch_with_less_latency_waits_for_the_longest_and_the_chain_reports_it() {
    let chain = root(json!([split(60, "layer", json!({}), &[json!([{ "device": 1 }]), json!([{ "device": 2 }])])]));
    let rack = Rack { latency: HashMap::from([(1, 100)]), ..Rack::default() };
    let program = compiled(&chain, &rack).program;
    assert_eq!(program.latency(), 100);
    assert_eq!(program.rings, [100], "the second branch waits 100 frames");
}

/// A chain whose root has the macro 60 and the LFO 61, the delay 3 with
/// the parameter `time`, and `links`.
fn modulated(links: Value) -> Chain<NoLink> {
    chain(json!({ "root": { "id": 50, "kind": "chain",
        "macros": [{ "id": 60, "name": "Drive", "value": 0.5 }],
        "modulators": [{ "id": 61, "kind": "lfo" }],
        "links": links,
        "branches": [{ "id": 51, "nodes": [{ "device": 3 }] }] } }))
}

fn rack_with_time() -> Rack {
    Rack { params: HashMap::from([(3, Arc::new(vec![ParamInfo::new("time").range(0.0, 1000.0)]))]), ..Rack::default() }
}

#[test]
fn a_link_goes_to_the_plan_in_the_units_of_its_parameter_and_a_source_with_no_link_does_not() {
    let chain = modulated(json!([{ "source": 60, "device": 3, "param": "time", "depth": 0.5 }]));
    let compiled = compiled(&chain, &rack_with_time());
    let tags: Vec<(u64, ModSource)> = compiled.program.mods.iter().map(|m| (m.tag, m.source.clone())).collect();
    assert_eq!(tags, [(60, ModSource::Macro { value: 0.5 })], "only the macro that a link reads, not the LFO");
    assert_eq!(compiled.program.links, [ModLink { source: 0, device: slot(3), param: 0, depth: 500.0 }], "half of 0 to 1000");
    assert_eq!(compiled.targets[&slot(3)], [ModTarget::new(0, 300.0, 0.0, 1000.0)], "the base is the value of the project");
}

#[test]
fn a_source_that_no_link_reads_adds_no_work_to_the_plan() {
    let unread = compiled(&modulated(json!([])), &rack_with_time()).program;
    assert!(!unread.ops.iter().any(|op| matches!(op, Op::Modulate | Op::Follow { .. })), "no link, no operation");
    assert!(unread.plan(48000.0).mods.is_empty(), "and no source to move");
    let link = json!([{ "source": 61, "device": 3, "param": "time", "depth": 0.1 }]);
    let read = compiled(&modulated(link), &rack_with_time()).program;
    assert_eq!(read.ops.iter().filter(|op| matches!(op, Op::Modulate)).count(), 1, "one step of modulation a block");
}

#[test]
fn a_follower_hears_the_input_of_its_split() {
    let chain = chain(json!({ "root": { "id": 50, "kind": "chain",
        "modulators": [{ "id": 61, "kind": "follower" }],
        "links": [{ "source": 61, "device": 3, "param": "time", "depth": 0.5 }],
        "branches": [{ "id": 51, "nodes": [{ "device": 3 }] }] } }));
    let program = compiled(&chain, &rack_with_time()).program;
    assert!(matches!(program.ops[..3], [Op::Meter { .. }, Op::Modulate, Op::Follow { source: 0, .. }]), "{:?}", program.ops);
}

#[test]
fn a_new_source_leaves_the_state_of_each_running_source_as_it_was() {
    let lfo_link = json!({ "source": 61, "device": 3, "param": "time", "depth": 0.001 });
    let mut old = compiled(&modulated(json!([lfo_link])), &rack_with_time()).program.plan(48000.0);
    old.mods[0].free = 0.3;
    old.mods[0].value = 0.7;
    let macro_link = json!({ "source": 60, "device": 3, "param": "time", "depth": 0.0005 });
    let new = compiled(&modulated(json!([macro_link, lfo_link])), &rack_with_time()).program;
    assert!(matches!(new.mods[1].source, ModSource::Lfo { shape: LfoShape::Sine, .. }), "the LFO is second");
    let mut new = new.plan(48000.0);
    assert!(new.same_shape(&old), "a second link keeps the shape of the plan");
    new.adopt(&mut old);
    assert_eq!((new.mods[1].free, new.mods[1].value), (0.3, 0.7), "the LFO goes on from where it was");
}
