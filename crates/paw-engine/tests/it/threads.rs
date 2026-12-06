//! Parts processed on several threads: a schedule that is wrong does no
//! harm, and only a group with enough work is shared. `null.rs` shows that
//! the output is the same, bit for bit, as on one thread.
#![cfg_attr(test, expect(clippy::cast_possible_truncation, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]

use paw_engine::GraphPlan;
use paw_engine::{
    AutoLane, AutoTarget, Automation, ClipSet, Delay, DeviceSlot, Engine, EngineHandle, MAX_BLOCK,
    Msg, Pool, Registry, SchedEntry, Schedule, SendRt, PartRt, PartSlot, WorkClock,
};

use crate::common::SR;

fn send(handle: &mut EngineHandle, engine: &mut Engine, msg: Msg) {
    handle.send_while(msg, engine);
}

fn device(kind: &str) -> Box<dyn paw_engine::Device> {
    Registry::with_builtins()
        .get(kind)
        .unwrap()
        .create(SR as f32, MAX_BLOCK)
        .unwrap()
        .device
}

/// Forty parts of a synth and a delay playing different notes, with volume
/// and pan automation. Most go to one of four buses, which go to the master;
/// some also send to another bus, a few from before their fader and late.
fn project(entries: impl FnOnce(Vec<SchedEntry>) -> Vec<SchedEntry>) -> (Engine, EngineHandle) {
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    // As a render: shared between threads whenever that is faster.
    engine.set_offline(true);
    let buses: Vec<PartSlot> = (1..=4).map(PartSlot).collect();
    let sources: Vec<PartSlot> = (5..45).map(PartSlot).collect();
    let mut next_device = 0;
    let mut list = Vec::new();
    for &slot in sources.iter().chain(&buses) {
        send(
            &mut handle,
            &mut engine,
            Msg::InsertPart {
                slot,
                part: PartRt::new(),
            },
        );
        let bus = buses.contains(&slot);
        let kinds: &[&str] = if bus { &["delay"] } else { &["synth", "delay"] };
        let chain: Box<[DeviceSlot]> = kinds
            .iter()
            .map(|kind| {
                let dev = DeviceSlot(next_device);
                next_device += 1;
                send(
                    &mut handle,
                    &mut engine,
                    Msg::insert_device(dev, device(kind)),
                );
                dev
            })
            .collect();
        send(
            &mut handle,
            &mut engine,
            Msg::SetGraph { slot: slot.into(), plan: GraphPlan::serial(&chain) },
        );
        let i = slot.index();
        if !bus {
            let mut clips = ClipSet::default();
            for step in 0..64 {
                let at = step as f64 * 0.25 + (i % 3) as f64 * 0.01;
                clips.push_note(at, at + 0.2, 36 + ((i * 7 + step * 5) % 48) as u8, 0.7);
            }
            clips.finish();
            send(
                &mut handle,
                &mut engine,
                Msg::SetClips {
                    part: slot,
                    clips: Box::new(clips),
                },
            );
        }
        let lanes = vec![
            AutoLane::new(AutoTarget::Volume, vec![(0.0, -12.0), (8.0, -3.0)]),
            AutoLane::new(AutoTarget::Pan, vec![(0.0, -0.5), (8.0, 0.5)]),
        ];
        send(
            &mut handle,
            &mut engine,
            Msg::SetAutomation {
                part: slot,
                automation: Box::new(Automation { lanes, ..Default::default() }),
            },
        );
        let mut entry = SchedEntry::new(slot, if bus { PartSlot::MASTER } else { buses[i % 4] });
        if !bus && i.is_multiple_of(5) {
            entry.sends.push(SendRt::new(buses[(i + 1) % 4], 0.3));
        }
        if !bus && i.is_multiple_of(7) {
            entry.sends.push(SendRt {
                pre: true,
                delay: Delay::new(100 + i),
                ..SendRt::new(buses[(i + 2) % 4], 0.5)
            });
            entry.delay = Delay::new(64);
        }
        list.push(entry);
    }
    list.push(SchedEntry::new(PartSlot::MASTER, PartSlot::NONE));
    send(
        &mut handle,
        &mut engine,
        Msg::SetSchedule(Box::new(Schedule::new(entries(list), 0))),
    );
    send(&mut handle, &mut engine, Msg::SetTempo(140.0));
    send(&mut handle, &mut engine, Msg::Play);
    (engine, handle)
}

/// Two seconds of output, in blocks of uneven sizes.
fn play(engine: &mut Engine) -> Vec<u32> {
    let mut out = Vec::new();
    let (mut left, mut right) = (vec![0.0f32; 700], vec![0.0f32; 700]);
    let mut done = 0;
    let mut size = 0;
    while done < 96000 {
        size = (size * 31 + 97) % 700 + 1;
        engine.process(&mut left[..size], &mut right[..size]);
        for (l, r) in left[..size].iter().zip(&right[..size]) {
            out.push(l.to_bits());
            out.push(r.to_bits());
        }
        done += size;
    }
    out
}

#[test]
fn a_schedule_that_names_a_part_twice_or_shares_a_device_does_no_harm() {
    // Every source twice over, and all of them through the first bus's
    // delay as well as their own: two threads must never be in one part or
    // one device at once. What comes out is not specified; that it comes
    // out, and is finite, is.
    let (mut engine, mut handle) = project(|mut entries| {
        let again: Vec<SchedEntry> = entries
            .iter()
            .filter(|e| e.slot >= PartSlot(5))
            .map(|e| SchedEntry::new(e.slot, e.output))
            .collect();
        let master = entries.pop().unwrap();
        entries.extend(again);
        entries.push(master);
        entries
    });
    for slot in 5..45 {
        // Device 0 is the first source's synth.
        let chain: Box<[DeviceSlot]> = Box::new([DeviceSlot(0), DeviceSlot(1)]);
        send(
            &mut handle,
            &mut engine,
            Msg::SetGraph { slot: PartSlot(slot).into(), plan: GraphPlan::serial(&chain) },
        );
    }
    engine.set_pool(Some(Box::new(Pool::new(8))));
    let out = play(&mut engine);
    assert!(out.iter().all(|bits| f32::from_bits(*bits).is_finite()));
}

#[test]
fn only_a_group_with_enough_work_is_shared_between_threads() {
    let cases = [
        (true, 1_000, false, "a render of 40 parts of 1 µs: 40 µs is under the 60 µs worth sharing"),
        (true, 10_000, true, "a render of 40 parts of 10 µs"),
        (false, 20_000, false, "live, 0.9 ms of work is under a quarter of the 5.3 ms of a block"),
        (false, 40_000, true, "live, 1.8 ms of work is over a quarter of the block"),
    ];
    for (offline, ns_per_part, shared, what) in cases {
        let (mut engine, _handle) = project(|entries| entries);
        engine.set_offline(offline);
        engine.set_work_clock(WorkClock::PerPart(ns_per_part));
        engine.set_pool(Some(Box::new(Pool::new(4))));
        let (mut left, mut right) = (vec![0.0f32; 256], vec![0.0f32; 256]);
        for _ in 0..200 {
            engine.process(&mut left, &mut right);
        }
        let groups = engine.shared().shared_groups();
        assert_eq!(groups > 0, shared, "{what}: {groups} groups shared in 200 blocks");
    }
}
