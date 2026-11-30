//! A processor runs the plan of its chain: devices in series, and splits
//! whose branches are summed again. A monitored stereo input on part 1
//! is the source, so that each test knows what goes into the chain.
#![cfg_attr(test, expect(clippy::cast_possible_truncation, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::float_cmp, reason = "debt: pay down"))]

use std::sync::Arc;

use paw_engine::plan::{Devices, INPUT_TAG, Layout, OUTPUT_TAG, compile};
use paw_engine::{
    Device, DeviceSlot, Engine, EngineHandle, GraphPlan, Io, Msg, ParamInfo, ProcessCtx, SchedEntry, Schedule, PartRt,
    PartSlot,
};
use paw_types::chain::{Chain, SplitKinds};
use paw_types::ids::DeviceId;
use serde_json::{Value, json};

use crate::common::{SR, send};

/// Multiplies its input by a gain.
struct Scale(f32);

impl Device for Scale {
    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        for s in io.left.iter_mut().chain(io.right.iter_mut()) {
            *s *= self.0;
        }
    }
    fn set_param(&mut self, _index: u32, _value: f32) {}
}

/// Puts out its input a fixed number of frames late, as a device that
/// looks ahead does.
struct Late {
    line: Vec<[f32; 2]>,
    at: usize,
}

impl Late {
    fn new(frames: usize) -> Box<Self> {
        Box::new(Self { line: vec![[0.0; 2]; frames], at: 0 })
    }
}

impl Device for Late {
    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        for (l, r) in io.left.iter_mut().zip(io.right.iter_mut()) {
            let [old_l, old_r] = std::mem::replace(&mut self.line[self.at], [*l, *r]);
            (*l, *r) = (old_l, old_r);
            self.at = (self.at + 1) % self.line.len();
        }
    }
    fn set_param(&mut self, _index: u32, _value: f32) {}
}

const BLOCK: usize = 128;
const PART: PartSlot = PartSlot(1);

/// An engine that plays part 1 into the master, with `devices` in device
/// slots 0, 1, ... and the stereo input monitored on part 1.
struct Rig {
    engine: Engine,
    handle: EngineHandle,
    frame: usize,
}

impl Rig {
    fn new(devices: Vec<Box<dyn Device>>) -> Self {
        let (mut engine, mut handle) = Engine::new(SR).unwrap();
        send(&mut handle, Msg::InsertPart { slot: PART, part: PartRt::new() });
        for (i, device) in devices.into_iter().enumerate() {
            send(&mut handle, Msg::InsertDevice { slot: DeviceSlot(i as u32), device });
        }
        let entries =
            vec![SchedEntry::new(PART, PartSlot::MASTER), SchedEntry::new(PartSlot::MASTER, PartSlot::NONE)];
        send(&mut handle, Msg::SetSchedule(Box::new(Schedule::new(entries, 0))));
        send(&mut handle, Msg::SetInput { part: PART, first: 0, channels: 2, monitor: true, armed: false });
        send(&mut handle, Msg::Play);
        engine.pump();
        Self { engine, handle, frame: 0 }
    }

    fn set(&mut self, plan: Box<GraphPlan>) {
        send(&mut self.handle, Msg::SetGraph { slot: PART.into(), plan });
    }

    /// The next `frames` frames of the master, with `input` of each frame
    /// (counted from the start) on the input.
    fn run(&mut self, frames: usize, input: impl Fn(usize) -> [f32; 2]) -> Vec<[f32; 2]> {
        let mut out = Vec::with_capacity(frames);
        let (mut left, mut right) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
        for _ in 0..frames / BLOCK {
            let interleaved: Vec<f32> = (self.frame..self.frame + BLOCK).flat_map(&input).collect();
            self.engine.process_input(&interleaved, 2, &mut left, &mut right);
            out.extend(left.iter().zip(&right).map(|(l, r)| [*l, *r]));
            self.frame += BLOCK;
        }
        self.handle.collect_garbage();
        out
    }
}

/// The devices of a chain: device `n` in slot `n`, with the latency of
/// `latency`, and one parameter from 0 to 1.
#[derive(Default)]
struct Slots {
    latency: Vec<(u64, u32)>,
}

impl Devices for Slots {
    fn slot(&self, device: DeviceId) -> Option<DeviceSlot> {
        u32::try_from(device.get()).ok().map(DeviceSlot)
    }

    fn latency(&self, device: DeviceId) -> u32 {
        self.latency.iter().find(|(id, _)| *id == device.get()).map_or(0, |(_, frames)| *frames)
    }

    fn params(&self, _: DeviceId) -> Option<Arc<Vec<ParamInfo>>> {
        Some(Arc::new(vec![ParamInfo::new("level").range(0.0, 1.0)]))
    }

    fn base(&self, _: DeviceId, _: &ParamInfo) -> f64 {
        0.0
    }
}

/// The device `id`, as a node of a chain.
fn device(id: u64) -> Value {
    json!({ "device": id })
}

/// The branch `id` at unity.
fn branch(id: u64, nodes: Vec<Value>) -> Value {
    json!({ "id": id, "nodes": nodes })
}

/// The split 100 of `kind`.
fn split(kind: &str, branches: Vec<Value>) -> Value {
    json!({ "split": { "id": 100, "kind": kind, "branches": branches } })
}

/// The decibels of the linear gain `gain`.
fn db(gain: f64) -> f64 {
    20.0 * gain.log10()
}

/// The plan of `chain` with `slots`.
fn plan_of(chain: Value, slots: &Slots) -> Box<GraphPlan> {
    let chain: Chain = serde_json::from_value(chain).expect("a chain");
    compile(Layout::Chain(&chain), slots, &SplitKinds::builtin()).program.plan(SR as f32)
}

/// A chain whose root (900) holds `nodes`, with `taps`.
fn chain(nodes: Vec<Value>, taps: Value) -> Value {
    json!({ "root": { "id": 900, "kind": "chain", "branches": [{ "id": 901, "nodes": nodes }] }, "taps": taps })
}

fn plan(nodes: Vec<Value>) -> Box<GraphPlan> {
    plan_of(chain(nodes, json!([])), &Slots::default())
}

/// Two signals that differ in each channel and frame.
fn music(frame: usize) -> [f32; 2] {
    let t = frame as f32 / SR as f32;
    let l =
        0.5 * (2.0 * std::f32::consts::PI * 220.0 * t).sin() + 0.2 * (2.0 * std::f32::consts::PI * 3100.0 * t).sin();
    let r = 0.4 * (2.0 * std::f32::consts::PI * 330.0 * t).sin() - 0.3 * (2.0 * std::f32::consts::PI * 70.0 * t).cos();
    [l, r]
}

/// The master's output of `plan` over `frames`, with `devices`.
fn render(
    devices: Vec<Box<dyn Device>>,
    plan: Box<GraphPlan>,
    frames: usize,
    input: impl Fn(usize) -> [f32; 2],
) -> Vec<[f32; 2]> {
    let mut rig = Rig::new(devices);
    rig.set(plan);
    rig.run(frames, input)
}

fn scales() -> Vec<Box<dyn Device>> {
    vec![Box::new(Scale(0.5)), Box::new(Scale(-1.5))]
}

/// The largest difference of two renders, sample by sample.
fn largest_difference(a: &[[f32; 2]], b: &[[f32; 2]]) -> f32 {
    a.iter().zip(b).flat_map(|(x, y)| [(x[0] - y[0]).abs(), (x[1] - y[1]).abs()]).fold(0.0, f32::max)
}

#[test]
fn a_chain_in_a_split_of_one_plain_branch_renders_the_bits_of_the_chain_in_series() {
    let series = render(scales(), GraphPlan::serial(&[DeviceSlot(0), DeviceSlot(1)]), 4096, music);
    let rack = plan(vec![device(0), split("layer", vec![branch(1, vec![device(1)])])]);
    // A split that is not plain takes the long way: a copy into a branch
    // buffer, a merge and an output stage, each at unity.
    let keys = plan(vec![device(0), split("key", vec![branch(1, vec![device(1)])])]);
    assert!(series.iter().any(|f| f[0].abs() > 0.1), "something sounds");
    for (name, plan) in [("a rack", rack), ("a split of one branch", keys)] {
        let other = render(scales(), plan, 4096, music);
        assert_eq!(other, series, "{name} and the chain in series");
    }
}

#[test]
fn empty_splits_give_back_their_input_and_a_layer_sums_its_branches() {
    let reference = render(vec![], GraphPlan::serial(&[]), 4096, music);
    let empty = |kind, count: u64| plan(vec![split(kind, (1..=count).map(|t| branch(t, vec![])).collect())]);
    // The bits of a mid/side round trip can differ in the last place.
    let cases = [
        ("a left/right split", empty("lr", 2), 1.0, 0.0),
        ("a mid/side split", empty("ms", 2), 1.0, 1e-6),
        ("a layer of three equal branches", empty("layer", 3), 3.0, 1e-6),
    ];
    for (name, plan, gain, limit) in cases {
        let got = render(vec![], plan, 4096, music);
        let want: Vec<[f32; 2]> = reference.iter().map(|[l, r]| [l * gain, r * gain]).collect();
        let difference = largest_difference(&got, &want);
        assert!(difference <= limit, "{name}: off by {difference}");
    }
}

#[test]
fn the_bands_of_an_empty_band_split_sum_flat() {
    let branches: Vec<Value> = (1..=3).map(|t| branch(t, vec![])).collect();
    let band = json!({ "split": { "id": 100, "kind": "band", "values": { "xover": [120.0, 2000.0] }, "branches": branches } });
    let bands = || plan(vec![band.clone()]);
    let frames = 48000;
    // The level of the last quarter, after the filters have settled.
    let level = |out: &[[f32; 2]]| {
        let tail = &out[frames * 3 / 4..];
        (tail.iter().map(|f| f[0] * f[0]).sum::<f32>() / tail.len() as f32).sqrt()
    };
    for freq in [40.0f32, 120.0, 500.0, 2000.0, 9000.0] {
        let sine = |frame: usize| {
            let v = 0.5 * (2.0 * std::f32::consts::PI * freq * frame as f32 / SR as f32).sin();
            [v, v]
        };
        let through = level(&render(vec![], bands(), frames, sine));
        let straight = level(&render(vec![], GraphPlan::serial(&[]), frames, sine));
        let db = 20.0 * (through / straight).log10();
        // A hundredth of a dB: far under what anyone hears.
        assert!(db.abs() < 0.01, "{freq} Hz is {db} dB off");
    }
}

/// One impulse on frame 1000.
fn impulse(frame: usize) -> [f32; 2] {
    if frame == 1000 { [1.0, 1.0] } else { [0.0, 0.0] }
}

#[test]
fn a_late_branch_is_waited_for_so_that_the_branches_and_the_dry_signal_meet() {
    let slow = |gain: f64| json!({ "id": 1, "gain": db(gain), "nodes": [device(0)] });
    let fast = json!({ "id": 2, "gain": db(0.5), "nodes": [] });
    let late = |branches: Vec<Value>, mix: f64| {
        let split = json!({ "split": { "id": 100, "kind": "layer", "mix": mix, "branches": branches } });
        plan_of(chain(vec![split], json!([])), &Slots { latency: vec![(0, 64)] })
    };
    let cases = [
        ("two branches", late(vec![slow(0.5), fast], 1.0)),
        ("a branch and the dry signal", late(vec![slow(1.0)], 0.5)),
    ];
    for (name, plan) in cases {
        assert_eq!(plan.latency(), 64, "{name}: the latency of the chain");
        let out = render(vec![Late::new(64)], plan, 2048, impulse);
        let heard: Vec<usize> = (0..out.len()).filter(|&i| out[i][0].abs() > 1e-6).collect();
        assert_eq!(heard, [1064], "{name}: one impulse, as late as the slowest path");
        // The part's fader in the middle is a hair from unity.
        assert!((out[1064][0] - 1.0).abs() < 1e-5, "{name}: both halves arrive together: {}", out[1064][0]);
    }
}

/// A steady input of 1 on both channels.
fn steady(_frame: usize) -> [f32; 2] {
    [1.0, 1.0]
}

#[test]
fn a_plan_of_another_shape_fades_out_and_in_while_the_song_plays() {
    let mut rig = Rig::new(vec![Box::new(Scale(1.0)), Box::new(Scale(2.0))]);
    rig.set(GraphPlan::serial(&[DeviceSlot(0)]));
    let before = rig.run(1024, steady);
    rig.set(GraphPlan::serial(&[DeviceSlot(1)]));
    let after = rig.run(1024, steady);
    let level = before.last().unwrap()[0];
    // 5 ms out and 5 ms in, at 48 kHz: 240 frames each way.
    let fade = 240;
    let lowest = after[..2 * fade].iter().map(|f| f[0]).fold(f32::MAX, f32::min);
    assert!(lowest < 0.01 * level, "the old chain fades out to {lowest}");
    let largest_step = after.windows(2).map(|w| (w[1][0] - w[0][0]).abs()).fold(0.0, f32::max);
    assert!(largest_step <= 2.0 * level / fade as f32 * 1.01, "no step larger than the fade's: {largest_step}");
    // The swap waits for the end of the block where the old chain is out.
    let full = after[4 * BLOCK..].iter().all(|f| (f[0] - 2.0 * level).abs() < 1e-5);
    assert!(full, "the new chain plays in full after the fade");
}

#[test]
fn a_plan_of_the_same_shape_takes_over_without_a_fade() {
    let layer = |gain: f64| {
        let first = json!({ "id": 1, "gain": db(gain), "nodes": [device(0)] });
        plan(vec![split("layer", vec![first, branch(2, vec![])])])
    };
    let mut rig = Rig::new(vec![Box::new(Scale(1.0))]);
    rig.set(layer(1.0));
    let before = rig.run(1024, steady);
    rig.set(layer(2.0));
    let after = rig.run(1024, steady);
    let level = before.last().unwrap()[0] / 2.0;
    let lowest = after.iter().map(|f| f[0]).fold(f32::MAX, f32::min);
    assert!(lowest >= 2.0 * level - 1e-5, "it does not dip: {lowest}");
    assert!((after[BLOCK][0] - 3.0 * level).abs() < 1e-5, "the new gain after one block");
}

#[test]
fn the_engine_measures_each_device_and_branch() {
    let tree = plan(vec![split("layer", vec![branch(7, vec![device(0)]), branch(8, vec![])])]);
    let meters = tree.meters().clone();
    let mut rig = Rig::new(vec![Box::new(Scale(0.25))]);
    rig.set(tree);
    rig.run(1024, steady);
    let shared = rig.engine.shared();
    assert_eq!(shared.device_peak(DeviceSlot(0)), 0.25, "the peak after the device");
    assert!(shared.device_time(DeviceSlot(0)) > 0, "the time the device ran is counted");
    assert_eq!(meters.peak(7), Some((0.25, 0.25)), "the branch with the device");
    assert_eq!(meters.peak(8), Some((1.0, 1.0)), "the empty branch");
    assert_eq!(meters.peak(100), Some((1.25, 1.25)), "the split after its merge");
}

#[test]
fn the_engine_measures_the_loudness_of_each_node_and_of_the_input_and_output() {
    let tree = plan(vec![split("layer", vec![branch(7, vec![device(0)])])]);
    let meters = tree.meters().clone();
    meters.measure_loudness(true);
    let mut rig = Rig::new(vec![Box::new(Scale(0.25))]);
    rig.set(tree);
    rig.run(3 * 48_000, |frame| {
        let v = (std::f64::consts::TAU * 997.0 * frame as f64 / SR).sin() as f32;
        [v, v]
    });
    let near = |got: Option<f32>, want: f32, what: &str| {
        let got = got.unwrap_or(f32::NAN);
        assert!((got - want).abs() < 0.05, "{what}: {got} LUFS, not about {want}");
    };
    let device = rig.engine.shared().device_loudness(DeviceSlot(0));
    near(meters.loudness(INPUT_TAG), 0.0, "a full-scale sine of 997 Hz on both channels");
    near(Some(device), -12.04, "a quarter of the level is 12.04 dB quieter");
    near(meters.loudness(7), -12.04, "the branch after the device");
    near(meters.loudness(OUTPUT_TAG), -12.04, "the output of the chain");
}

#[test]
fn the_engine_measures_loudness_only_while_someone_reads_it() {
    let root = json!({ "id": 100, "kind": "layer", "branches": [branch(7, vec![device(0)])] });
    let tree = plan_of(json!({ "root": root }), &Slots::default());
    let meters = tree.meters().clone();
    let mut rig = Rig::new(vec![Box::new(Scale(0.25))]);
    rig.set(tree);
    let sine = |frame: usize| {
        let v = (std::f64::consts::TAU * 997.0 * frame as f64 / SR).sin() as f32;
        [v, v]
    };
    rig.run(1024, sine);
    assert_eq!(rig.engine.shared().loudness_frames(), 0, "no loudness work while nobody reads it");
    assert_eq!(meters.loudness(OUTPUT_TAG), Some(-70.0), "the output reads silence");
    meters.measure_loudness(true);
    rig.run(1024, sine);
    assert_eq!(rig.engine.shared().loudness_frames(), 5 * 1024, "the input, the split, the branch, the output and the device: 1024 frames each");
    assert_eq!(meters.loudness_seconds(), 1024.0 / 48_000.0, "the window holds the frames since it started");
    meters.measure_loudness(false);
    rig.run(1024, sine);
    assert_eq!(rig.engine.shared().loudness_frames(), 5 * 1024, "no more work after it stops");
    assert_eq!(meters.loudness_seconds(), 0.0, "and no seconds of sound behind a loudness that is not measured");
}

#[test]
fn a_device_put_in_a_slot_again_starts_with_a_silent_meter() {
    let mut rig = Rig::new(vec![Box::new(Scale(0.25))]);
    rig.set(plan(vec![device(0)]));
    rig.run(1024, steady);
    assert_eq!(rig.engine.shared().device_peak(DeviceSlot(0)), 0.25, "the old device sounded");
    send(&mut rig.handle, Msg::RemoveDevice { slot: DeviceSlot(0) });
    send(&mut rig.handle, Msg::InsertDevice { slot: DeviceSlot(0), device: Box::new(Scale(0.25)) });
    rig.engine.pump();
    assert_eq!(rig.engine.shared().device_peak(DeviceSlot(0)), 0.0, "the new device has not run");
}

/// Multiplies its input by its parameter 0, and keeps the offsets that it
/// is asked to move that parameter by when it moves it itself.
struct Level {
    gain: f32,
    native: Option<std::sync::Arc<std::sync::Mutex<Vec<f32>>>>,
}

impl Device for Level {
    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        for s in io.left.iter_mut().chain(io.right.iter_mut()) {
            *s *= self.gain;
        }
    }
    fn set_param(&mut self, index: u32, value: f32) {
        if index == 0 {
            self.gain = value;
        }
    }
    fn modulate(&mut self, _index: u32, offset: f32) -> bool {
        let Some(seen) = &self.native else { return false };
        seen.lock().unwrap().push(offset);
        true
    }
}

/// A plan of device 0 whose parameter 0 the macro 7 of `value` moves by
/// `depth`.
fn macro_plan(value: f64, depth: f64) -> Box<GraphPlan> {
    let chain = json!({ "root": { "id": 900, "kind": "chain",
        "macros": [{ "id": 7, "name": "Level", "value": value }],
        "links": [{ "source": 7, "device": 0, "param": "level", "depth": depth }],
        "branches": [{ "id": 901, "nodes": [device(0)] }] } });
    plan_of(chain, &Slots::default())
}

fn level_targets(rig: &mut Rig, base: Option<f32>) {
    use paw_engine::plan::modulation::ModTarget;
    let targets = base.map(|b| vec![ModTarget::new(0, b, 0.0, 1.0)].into_boxed_slice());
    send(&mut rig.handle, Msg::SetModTargets { device: DeviceSlot(0), targets });
}

/// The last frame of `out` is `want` on both sides, as near as the gain
/// of the part and the master gives it.
fn assert_level(out: &[[f32; 2]], want: f32, what: &str) {
    let last = out[out.len() - 1];
    assert!(last.iter().all(|s| (s - want).abs() < 1e-6), "{what}: {last:?}, not {want}");
}

#[test]
fn a_link_of_a_macro_adds_to_the_base_of_a_parameter_and_a_lane_moves_the_macro() {
    use paw_engine::{AutoLane, AutoTarget, Automation};
    let mut rig = Rig::new(vec![Box::new(Level { gain: 0.25, native: None })]);
    level_targets(&mut rig, Some(0.25));
    rig.set(macro_plan(0.5, 0.5));
    assert_level(&rig.run(BLOCK, steady), 0.5, "the base 0.25 and 0.5 of the macro times the depth 0.5");
    rig.set(macro_plan(1.0, 1.0));
    assert_level(&rig.run(BLOCK, steady), 1.0, "the sum stays in the range of the parameter");
    let lane = AutoLane::new(AutoTarget::Macro { tag: 7 }, vec![(0.0, 0.25), (1000.0, 0.25)]);
    send(&mut rig.handle, Msg::SetAutomation { part: PART, automation: Box::new(Automation { lanes: vec![lane], states: vec![] }) });
    assert_level(&rig.run(BLOCK, steady), 0.5, "a lane gives the macro 0.25 over the value of the project");
    send(&mut rig.handle, Msg::SetAutomation { part: PART, automation: Box::new(Automation::default()) });
    assert_level(&rig.run(BLOCK, steady), 1.0, "with no lane the macro has the value of the project again");
    level_targets(&mut rig, None);
    rig.set(plan(vec![device(0)]));
    assert_level(&rig.run(BLOCK * 8, steady), 0.25, "with no link the parameter goes back to its base");
}

#[test]
fn a_device_that_moves_a_parameter_itself_gets_the_offset_and_keeps_its_base() {
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let mut rig = Rig::new(vec![Box::new(Level { gain: 0.25, native: Some(seen.clone()) })]);
    level_targets(&mut rig, Some(0.25));
    rig.set(macro_plan(0.5, 0.5));
    assert_level(&rig.run(BLOCK * 2, steady), 0.25, "the device plays its base: it moves the parameter itself");
    level_targets(&mut rig, None);
    rig.set(plan(vec![device(0)]));
    rig.run(BLOCK, steady);
    assert_eq!(*seen.lock().unwrap(), [0.25, 0.0], "one offset while it stays the same, then 0 when the link goes");
}

/// Puts out what its side-chain hears, or silence with no side-chain.
struct Listen;

impl Device for Listen {
    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        let key = io.sidechain;
        for (ch, out) in [&mut *io.left, &mut *io.right].into_iter().enumerate() {
            match key {
                Some(key) => out.copy_from_slice(key[ch]),
                None => out.fill(0.0),
            }
        }
    }
    fn set_param(&mut self, _index: u32, _value: f32) {}
}

/// Scale(0.5) in slot 0 and Listen in slot 1.
fn scale_and_listen() -> Vec<Box<dyn Device>> {
    vec![Box::new(Scale(0.5)), Box::new(Listen)]
}

#[test]
fn a_device_hears_the_tap_of_the_node_it_listens_to() {
    let tapped = |nodes: Vec<Value>, from: Option<u64>| plan_of(chain(nodes, json!([{ "device": 1, "from": from }])), &Slots::default());
    let cases = [
        ("a tap of the input", tapped(vec![device(0), device(1)], None), 1.0),
        ("a tap after the device", tapped(vec![device(0), device(1)], Some(0)), 0.5),
        (
            "a tap in one branch, heard in the next",
            tapped(vec![split("layer", vec![branch(10, vec![device(0)]), branch(11, vec![device(1)])])], Some(0)),
            1.0,
        ),
    ];
    for (name, plan, gain) in cases {
        let mut rig = Rig::new(scale_and_listen());
        send(&mut rig.handle, Msg::SetKey { device: DeviceSlot(1), key: Some(paw_engine::key_buf()) });
        rig.set(plan);
        let got = rig.run(4096, music);
        let want: Vec<[f32; 2]> = (0..4096).map(|f| music(f).map(|v| v * gain)).collect();
        let difference = largest_difference(&got[BLOCK..], &want[BLOCK..]);
        assert!(difference < 1e-4, "{name}: off by {difference}");
    }
}

#[test]
fn a_tap_to_a_device_with_no_buffer_for_a_key_changes_nothing() {
    let tap = plan_of(chain(vec![device(1)], json!([{ "device": 1 }])), &Slots::default());
    let got = render(scale_and_listen(), tap, 1024, music);
    assert!(got.iter().all(|f| *f == [0.0, 0.0]), "the listener hears no key");
}

#[test]
fn a_tap_waits_for_the_latency_of_the_devices_it_skips_so_the_key_meets_the_signal() {
    let rack = || -> Vec<Box<dyn Device>> { vec![Late::new(64), Box::new(Listen)] };
    let slots = Slots { latency: vec![(0, 64)] };
    let cases = [
        ("the input to a device after a late one", None, 1064),
        ("the node before the listener, which is as late as the signal", Some(0), 1064),
    ];
    for (name, from, want) in cases {
        let mut rig = Rig::new(rack());
        send(&mut rig.handle, Msg::SetKey { device: DeviceSlot(1), key: Some(paw_engine::key_buf()) });
        rig.set(plan_of(chain(vec![device(0), device(1)], json!([{ "device": 1, "from": from }])), &slots));
        let out = rig.run(2048, impulse);
        let heard: Vec<usize> = (0..out.len()).filter(|&i| out[i][0].abs() > 1e-6).collect();
        assert_eq!(heard, [want], "{name}: the frame of the key");
    }
}
