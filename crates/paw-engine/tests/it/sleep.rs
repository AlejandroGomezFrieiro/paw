//! When the song is stopped and nothing sounds, the whole engine rests, and
//! it stays awake while something can sound. `null.rs` shows that devices
//! that sleep sound the same as devices that run every block.
#![cfg_attr(test, expect(clippy::cast_possible_truncation, reason = "debt: pay down"))]

use paw_engine::{Device, GraphPlan, Io, ProcessCtx};
use paw_engine::launch::{Launch, Target};
use paw_engine::{
    DeviceSlot, Engine, EngineHandle, MAX_BLOCK, Msg, Registry, SchedEntry, Schedule,
    PartRt, PartSlot,
};
use paw_types::{Attr, EventKind, Quantize};

use crate::common::SR;

fn send(handle: &mut EngineHandle, engine: &mut Engine, msg: Msg) {
    handle.send_while(msg, engine);
}

/// A stopped engine with a part for each chain, each into the master.
fn stopped(sleep: bool, chains: &[&[&str]]) -> (Engine, EngineHandle) {
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    engine.set_sleep(sleep);
    let registry = Registry::with_builtins();
    let mut list = Vec::new();
    let mut next = 0;
    for (n, kinds) in chains.iter().enumerate() {
        let slot = PartSlot(n as u32 + 1);
        let part = PartRt::new();
        send(&mut handle, &mut engine, Msg::InsertPart { slot, part });
        let mut chain = Vec::new();
        for kind in kinds.iter() {
            let factory = registry.get(kind).unwrap();
            let device = factory.create(SR as f32, MAX_BLOCK).unwrap().device;
            let dev = DeviceSlot(next);
            next += 1;
            send(&mut handle, &mut engine, Msg::insert_device(dev, device));
            chain.push(dev);
        }
        send(&mut handle, &mut engine, Msg::SetGraph { slot: slot.into(), plan: GraphPlan::serial(&chain) });
        list.push(SchedEntry::new(slot, PartSlot::MASTER));
    }
    list.push(SchedEntry::new(PartSlot::MASTER, PartSlot::NONE));
    let schedule = Box::new(Schedule::new(list, 0));
    send(&mut handle, &mut engine, Msg::SetSchedule(schedule));
    (engine, handle)
}

/// One callback of 512 frames, with a channel of input: left, then right.
fn block_with(engine: &mut Engine, input: &[f32]) -> Vec<f32> {
    let (mut left, mut right) = (vec![0.0f32; 512], vec![0.0f32; 512]);
    engine.process_input(input, usize::from(!input.is_empty()), &mut left, &mut right);
    left.into_iter().chain(right).collect()
}

fn block(engine: &mut Engine) -> Vec<f32> {
    block_with(engine, &[])
}

fn note(on: bool) -> EventKind {
    if on {
        EventKind::NoteOn {
            key: 60,
            vel: 0.9,
            ch: 0,
            attr: Attr::NONE,
        }
    } else {
        EventKind::NoteOff { key: 60, ch: 0 }
    }
}

#[test]
fn a_stopped_engine_with_nothing_to_sound_rests() {
    let (mut engine, mut h) = stopped(true, &[&["synth"][..]; 64]);
    // A launch while stopped happens at once: it does not keep the engine
    // awake after that.
    let launch = Launch {
        part: PartSlot(1),
        target: Target::Arrangement,
        quantize: Quantize::Off,
        legato: false,
        from: None,
    };
    send(&mut h, &mut engine, Msg::Launch(Box::new([launch])));
    for _ in 0..16 {
        block(&mut engine);
    }
    let shared = engine.shared().clone();
    for _ in 0..10 {
        let (rests, (runs, _)) = (shared.engine_rests(), shared.device_blocks());
        assert!(block(&mut engine).iter().all(|s| *s == 0.0));
        assert_eq!(shared.engine_rests(), rests + 1, "the engine rests each block");
        assert_eq!(shared.device_blocks().0, runs, "and no device runs");
    }
}

#[test]
fn a_note_that_comes_while_the_engine_rests_sounds_in_the_same_block() {
    let (mut awake, mut a) = stopped(false, &[&["synth"]]);
    let (mut rested, mut r) = stopped(true, &[&["synth"]]);
    for _ in 0..16 {
        block(&mut awake);
        block(&mut rested);
    }
    assert!(rested.shared().engine_rests() > 0, "the engine rests");
    let live = || Msg::Live {
        part: PartSlot(1),
        event: note(true),
    };
    send(&mut a, &mut awake, live());
    send(&mut r, &mut rested, live());
    let first = |b: Vec<f32>| b.iter().position(|s| *s != 0.0);
    let want = first(block(&mut awake));
    assert!(want.is_some(), "the note sounds");
    assert_eq!(first(block(&mut rested)), want);
}

/// Each block of an engine with sleep on is the same as with it off, from
/// `setup` on, and the engine does not rest while `awake` says so.
fn sounds_in_full(
    chains: &[&[&str]],
    blocks: usize,
    input: &[f32],
    setup: impl Fn(&mut Engine, &mut EngineHandle),
) -> Engine {
    let (mut awake, mut a) = stopped(false, chains);
    let (mut engine, mut h) = stopped(true, chains);
    setup(&mut awake, &mut a);
    setup(&mut engine, &mut h);
    for round in 0..blocks {
        let want = block_with(&mut awake, input);
        assert!(block_with(&mut engine, input) == want, "block {round} is the same");
    }
    engine
}

#[test]
fn a_ringing_reverb_keeps_the_engine_awake() {
    let reverb = DeviceSlot(1);
    let (mut engine, mut h) = stopped(true, &[&["synth", "reverb"]]);
    let (mut awake, mut a) = stopped(false, &[&["synth", "reverb"]]);
    for (engine, h) in [(&mut engine, &mut h), (&mut awake, &mut a)] {
        let part = PartSlot(1);
        send(h, engine, Msg::Live { part, event: note(true) });
        for _ in 0..20 {
            block(engine);
        }
        send(h, engine, Msg::Live { part, event: note(false) });
    }
    let shared = engine.shared().clone();
    let (mut last_run, mut first_rest) = (0, None);
    for round in 0..2000 {
        let (rests, ran) = (shared.engine_rests(), shared.device_processed(reverb));
        assert!(block(&mut awake) == block(&mut engine), "block {round} is the same");
        if shared.device_processed(reverb) > ran {
            last_run = round;
        }
        if shared.engine_rests() > rests {
            first_rest.get_or_insert(round);
        }
    }
    let first_rest = first_rest.expect("the engine rests once the tail has died away");
    assert!(first_rest > last_run, "it rests after the reverb's last run ({last_run})");
}

/// A stopped engine with nothing in its clips stays awake, block for block
/// the same as with sleep off, while something can sound: a device that
/// never sleeps, a monitored input, or a count-in, whose four clicks half a
/// second apart leave far more than eight blocks of silence between them.
#[test]
fn a_stopped_engine_stays_awake_while_something_can_sound() {
    let silent = [0.0f32; 512];
    let monitor = |engine: &mut Engine, h: &mut EngineHandle| {
        send(h, engine, Msg::SetInput { part: PartSlot(1), first: 0, channels: 1, monitor: true, armed: false });
    };
    let count_in = |engine: &mut Engine, h: &mut EngineHandle| {
        send(h, engine, Msg::CountIn { frames: 96000, every: 24000.0, clicks: 4, per_bar: 4 });
    };
    type Setup = fn(&mut Engine, &mut EngineHandle);
    type Case<'a> = (&'a str, &'a [&'a str], usize, &'a [f32], Setup);
    let cases: [Case; 3] = [
        ("a device that never sleeps", &["compressor"], 100, &[], |_, _| {}),
        ("a monitored input", &[], 100, &silent, monitor),
        ("a count-in", &["synth"], 180, &[], count_in),
    ];
    for (what, chain, blocks, input, setup) in cases {
        let engine = sounds_in_full(&[chain], blocks, input, setup);
        assert_eq!(engine.shared().engine_rests(), 0, "{what} keeps the engine awake");
    }
}

/// A device that plays a constant level.
struct Level(f32);

impl Device for Level {
    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        io.left.fill(self.0);
        io.right.fill(self.0);
    }
    fn set_param(&mut self, _index: u32, _value: f32) {}
}

#[test]
fn a_device_that_takes_the_slot_of_a_removed_one_reads_silence_before_its_first_block() {
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    let slot = DeviceSlot(0);
    send(&mut handle, &mut engine, Msg::InsertPart { slot: PartSlot(1), part: PartRt::new() });
    send(&mut handle, &mut engine, Msg::insert_device(slot, Box::new(Level(0.5))));
    send(&mut handle, &mut engine, Msg::SetGraph { slot: PartSlot(1).into(), plan: GraphPlan::serial(&[slot]) });
    let entries = vec![SchedEntry::new(PartSlot(1), PartSlot::MASTER), SchedEntry::new(PartSlot::MASTER, PartSlot::NONE)];
    send(&mut handle, &mut engine, Msg::SetSchedule(Box::new(Schedule::new(entries, 0))));
    send(&mut handle, &mut engine, Msg::Play);
    block(&mut engine);
    assert!(handle.shared.device_peak(slot) >= 0.5, "the first device sounds");

    send(&mut handle, &mut engine, Msg::RemoveDevice { slot });
    send(&mut handle, &mut engine, Msg::insert_device(slot, Box::new(Level(0.0))));

    assert_eq!(handle.shared.device_peak(slot).to_bits(), 0.0f32.to_bits(), "the new device has no peak before it runs");
    assert_eq!(handle.shared.device_loudness(slot).to_bits(), paw_engine::plan::LOUDNESS_FLOOR.to_bits(), "and no loudness");
}
