//! The further output pairs of a device play into the parts that the
//! schedule gives them, each on its own pair and no other.
#![cfg_attr(test, expect(clippy::float_cmp, reason = "constant blocks that no arithmetic changed"))]

use paw_engine::{
    Delay, Device, DeviceSlot, Engine, GraphPlan, Io, Msg, OutRt, PartRt, PartSlot, ProcessCtx, SchedEntry, Schedule,
    out_bufs,
};

use crate::common::{SR, send};

const BLOCK: usize = 128;
const KIT: PartSlot = PartSlot(1);
const SNARE_BUS: PartSlot = PartSlot(2);
/// A dead end: what plays into it does not reach the master.
const HATS_BUS: PartSlot = PartSlot(3);

const MAIN: f32 = 0.001;
const SNARE: f32 = 0.01;
const HATS: f32 = 0.1;

/// A device with three output pairs: each holds its own constant.
struct Kit;

impl Device for Kit {
    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        io.left.fill(MAIN);
        io.right.fill(MAIN);
        for (pair, value) in io.outputs.iter_mut().zip([SNARE, HATS]) {
            if let Some([left, right]) = pair {
                left[..BLOCK].fill(value);
                right[..BLOCK].fill(value);
            }
        }
    }
    fn set_param(&mut self, _index: u32, _value: f32) {}
}

/// The master after one block when the pairs `routed` (0 for the second
/// pair) play into the buses `targets`, in the same order.
fn master(routed: &[usize], targets: &[PartSlot]) -> f32 {
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    for slot in [KIT, SNARE_BUS, HATS_BUS] {
        send(&mut handle, Msg::InsertPart { slot, part: PartRt::new() });
    }
    send(&mut handle, Msg::InsertDevice { slot: DeviceSlot(0), device: Box::new(Kit) });
    send(&mut handle, Msg::SetGraph { slot: KIT.into(), plan: GraphPlan::serial(&[DeviceSlot(0)]) });
    send(&mut handle, Msg::SetOutputs { device: DeviceSlot(0), outs: Some(out_bufs(routed)) });
    let mut kit = SchedEntry::new(KIT, PartSlot::MASTER);
    for (&pair, &target) in routed.iter().zip(targets) {
        kit.outs.push(OutRt { device: DeviceSlot(0), pair, target, delay: Delay::new(0) });
    }
    let entries = vec![
        kit,
        SchedEntry::new(SNARE_BUS, PartSlot::MASTER),
        SchedEntry::new(HATS_BUS, PartSlot::NONE),
        SchedEntry::new(PartSlot::MASTER, PartSlot::NONE),
    ];
    send(&mut handle, Msg::SetSchedule(Box::new(Schedule::new(entries, 0))));
    send(&mut handle, Msg::Play);
    engine.pump();
    let (mut left, mut right) = (vec![0.0; BLOCK], vec![0.0; BLOCK]);
    engine.process(&mut left, &mut right);
    assert_eq!(left, right, "both channels carry the same constants");
    left[BLOCK - 1]
}

#[test]
fn each_further_pair_reaches_the_bus_it_is_wired_to_and_leaves_the_main_pair() {
    let rows: [(&[usize], &[PartSlot], f32); 5] = [
        (&[], &[], MAIN),
        (&[0], &[SNARE_BUS], MAIN + SNARE),
        (&[1], &[SNARE_BUS], MAIN + HATS),
        (&[0, 1], &[SNARE_BUS, HATS_BUS], MAIN + SNARE),
        (&[0, 1], &[HATS_BUS, SNARE_BUS], MAIN + HATS),
    ];
    for (routed, targets, want) in rows {
        let got = master(routed, targets);
        assert!((got - want).abs() < 1e-6, "pairs {routed:?} into {targets:?}: {got} against {want}");
    }
}
