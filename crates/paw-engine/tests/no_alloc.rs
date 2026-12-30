//! The audio thread never allocates or frees: checked with a global allocator
//! that counts every allocation and deallocation made while the current
//! thread is marked as the audio thread, across every message the engine
//! takes and every built-in device.

#![expect(clippy::unwrap_used, reason = "test code: a failed unwrap is a failed test")]
#![cfg_attr(test, expect(clippy::cast_lossless, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_possible_truncation, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_sign_loss, reason = "debt: pay down"))]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use paw_engine::midi_filter::{Control, MidiFilter, Rule};
use paw_engine::record::{Take, TakeShared, audio_capture};
use paw_engine::{GraphPlan, PlaceMap};
use paw_engine::{
    AudioData, AudioRegion, AutoLane, AutoTarget, Automation, ClipSet, Delay, DeviceSlot, Engine,
    EngineHandle, KeyRt, MAX_BLOCK, MAX_DEVICES, Msg, OutRt, Pool, Quality, Registry, SchedEntry, Schedule, StripMeter,
    SendRt, StateChange, StateLane, Switch, PartRt, PartSlot,
};
use paw_types::chain::{Chain, SplitKinds};
use paw_types::ids::DeviceId;
use paw_types::{Attr, Ctl, EventKind, NoteCtl, TempoMap};

// Not `assert_no_alloc`: it forbids only inside a closure and counts on the
// thread that broke the rule, so it cannot mark the pool's workers for good and
// count what they do while the engine plays on them ("playback on four threads").
struct Guard;

thread_local! {
    static AUDIO: Cell<bool> = const { Cell::new(false) };
}
static VIOLATIONS: AtomicUsize = AtomicUsize::new(0);

fn audio() -> bool {
    let on = AUDIO.try_with(|a| a.get()).unwrap_or(false);
    if on {
        let _ = HERE.try_with(|h| h.set(h.get() + 1));
    }
    on
}

thread_local! {
    /// Violations on this thread alone, for tests that run beside others.
    static HERE: Cell<usize> = const { Cell::new(0) };
    /// Bytes this thread asked the allocator for, on any thread mark.
    static BYTES: Cell<usize> = const { Cell::new(0) };
}

fn count_bytes(size: usize) {
    let _ = BYTES.try_with(|b| b.set(b.get() + size));
}

// SAFETY: every call goes on to `System` with the same arguments, so the
// memory is `System`'s and keeps its guarantees. The counting before it does
// not allocate: the thread-locals are const-initialized `Cell`s without a
// destructor, and the counter is an atomic.
unsafe impl GlobalAlloc for Guard {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count_bytes(layout.size());
        if audio() {
            VIOLATIONS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: the caller's promises for `alloc`, passed on.
        unsafe { System.alloc(layout) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count_bytes(layout.size());
        if audio() {
            VIOLATIONS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: the caller's promises for `alloc_zeroed`, passed on.
        unsafe { System.alloc_zeroed(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        if audio() {
            VIOLATIONS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: `ptr` came from this allocator with `layout`, so from
        // `System` with it.
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count_bytes(new_size);
        if audio() {
            VIOLATIONS.fetch_add(1, Ordering::Relaxed);
        }
        // SAFETY: as in `dealloc`, and the caller's promise for `new_size`.
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static GLOBAL: Guard = Guard;

const SR: f64 = 48000.0;

/// Run `blocks` callbacks of `frames` frames, with `channels` channels of
/// input, as the audio thread, and return how many allocations they made.
fn run(engine: &mut Engine, blocks: usize, frames: usize, channels: usize) -> usize {
    let mut left = vec![0.0f32; frames];
    let mut right = vec![0.0f32; frames];
    let input: Vec<f32> = (0..frames * channels)
        .map(|i| (i as f32 * 0.01).sin())
        .collect();
    let before = VIOLATIONS.load(Ordering::Relaxed);
    AUDIO.with(|a| a.set(true));
    for _ in 0..blocks {
        engine.process_input(&input, channels, &mut left, &mut right);
    }
    AUDIO.with(|a| a.set(false));
    VIOLATIONS.load(Ordering::Relaxed) - before
}

fn send(handle: &mut EngineHandle, msg: Msg) {
    assert!(handle.try_send(msg).is_ok(), "message queue full");
}

fn device(kind: &str) -> Box<dyn paw_engine::Device> {
    Registry::with_builtins()
        .get(kind)
        .unwrap()
        .create(SR as f32, MAX_BLOCK)
        .unwrap()
        .device
}

fn clips(audio: &Arc<AudioData>, notes: usize) -> Box<ClipSet> {
    let mut set = ClipSet::default();
    for i in 0..notes {
        let at = i as f64 * 0.25;
        let key = 36 + (i % 48) as u8;
        // Every other note with an articulation, as MIDI 2.0 has them.
        let attr = match i % 2 {
            0 => Attr::NONE,
            _ => Attr {
                kind: 0x11,
                data: (i % 16) as u16 * 0x1000,
            },
        };
        set.push_note_attr(at, at + 0.5, key, 0.8, attr);
        // Controllers of the channel and of the note, as MIDI 2.0 has them.
        let value = (i % 10) as f64 / 10.0;
        for kind in [
            EventKind::Control {
                ctl: Ctl::Cc(64),
                value,
                ch: 0,
            },
            EventKind::Control {
                ctl: Ctl::Bend,
                value: value - 0.5,
                ch: 0,
            },
            EventKind::NoteControl {
                key,
                ctl: NoteCtl::Bend,
                value: 0.01,
                ch: 0,
            },
            EventKind::Program {
                program: 3,
                bank: Some(1),
                ch: 0,
            },
        ] {
            set.push_event(at + 0.1, kind);
        }
    }
    set.finish();
    // What the instrument is told to play from each beat on (keyswitches
    // and controllers), which playback chases where it starts.
    for i in 0..notes / 4 {
        let from = set.switches.events.len();
        set.switches.events.push(EventKind::NoteOn {
            key: 24 + (i % 4) as u8,
            vel: 0.5,
            ch: 0,
            attr: Attr::NONE,
        });
        set.switches.events.push(EventKind::Control {
            ctl: Ctl::Cc(32),
            value: 0.3,
            ch: 1,
        });
        set.switches.list.push(Switch {
            beat: i as f64,
            events: from..set.switches.events.len(),
        });
    }
    for i in 0..8 {
        set.audio.push(AudioRegion {
            start: i as f64 * 4.0,
            end: i as f64 * 4.0 + 3.0,
            data: audio.clone(),
            offset: 0.1,
            gain: 0.5,
            fade_in: 0.5,
            fade_out: 0.25,
            fade_in_curve: 0.5,
            fade_out_curve: -0.5,
            declick_in: true,
            declick_out: true,
            hold: Default::default(),
            direction: Default::default(),
        });
    }
    Box::new(set)
}

/// The device of each part that listens to a side-chain: its last.
const KINDS: [&str; 6] = [
    "synth",
    "drums",
    "gain",
    "saturation",
    "delay",
    "compressor",
];
fn keyed_device(part: usize) -> DeviceSlot {
    DeviceSlot((part * KINDS.len() + KINDS.len() - 1) as u32)
}

/// Each part's drum kit, which has further output pairs.
fn kit_device(part: usize) -> DeviceSlot {
    DeviceSlot((part * KINDS.len() + 1) as u32)
}

/// A lane of states on a device: parameters, a program change and a
/// message, at points that blocks end on, inside the loop and across it.
fn state_lane(device: DeviceSlot) -> StateLane {
    let changes = vec![
        StateChange {
            params: vec![(5, 300.0), (6, 0.4)].into(),
            program: Some((7, Some(2))),
            message: Some(vec![1, 2, 3, 4].into()),
        },
        StateChange {
            params: vec![(5, 2000.0)].into(),
            program: None,
            message: Some(vec![5; 64].into()),
        },
        StateChange::default(),
    ];
    let points: Vec<(f64, u32)> = (0..48).map(|i| (i as f64 * 0.37, (i % 3) as u32)).collect();
    StateLane::new(device, points, changes)
}

/// The tag of the send that the lanes of the second part move.
const SEND_TAG: u64 = 7;

fn schedule(parts: &[PartSlot]) -> Box<Schedule> {
    let mut entries: Vec<SchedEntry> = parts
        .iter()
        .enumerate()
        .map(|(i, &slot)| {
            // The first part feeds the second, which sends to the third,
            // before its fader and through a delay, as when devices are late.
            // Lanes move the level and the mute of the send.
            let output = if i == 0 { parts[1] } else { PartSlot::MASTER };
            let mut entry = SchedEntry::new(slot, output);
            if i == 1 {
                entry.sends.push(SendRt {
                    pre: true,
                    delay: Delay::new(300),
                    tag: SEND_TAG,
                    ..SendRt::new(parts[2], 0.5)
                });
                entry.delay = Delay::new(128);
            }
            // The fourth keys a compressor on the fifth, late, and the fifth
            // one on the sixth from before its fader.
            if i == 3 || i == 4 {
                entry.keys.push(KeyRt {
                    device: keyed_device(i + 1),
                    part: parts[i + 1],
                    pre: i == 4,
                    delay: Delay::new(if i == 3 { 64 } else { 0 }),
                });
            }
            // The fourth's drum kit plays its kick pair into the sixth, late,
            // and its hats into the fifth.
            if i == 3 {
                for (pair, target, delay) in [(0, parts[5], 32), (2, parts[4], 0)] {
                    entry.outs.push(OutRt {
                        device: kit_device(i),
                        pair,
                        target,
                        delay: Delay::new(delay),
                    });
                }
            }
            entry
        })
        .collect();
    entries.push(SchedEntry::new(PartSlot::MASTER, PartSlot::NONE));
    Box::new(Schedule::new(entries, 300))
}

/// Every message, every device, playback with loops, seeks, live notes,
/// MIDI input, monitoring and recording: none of it may allocate on the
/// audio thread.
#[test]
#[expect(clippy::too_many_lines, reason = "one test of a long scenario, read from top to bottom")]
fn the_audio_thread_never_allocates() {
    // The guard itself works: an allocation and a free while marked count.
    let before = VIOLATIONS.load(Ordering::Relaxed);
    AUDIO.with(|a| a.set(true));
    drop(std::hint::black_box(vec![1u8; 16]));
    AUDIO.with(|a| a.set(false));
    assert_eq!(
        VIOLATIONS.load(Ordering::Relaxed) - before,
        2,
        "the guard counts"
    );

    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    // A source at another rate, so that audio regions are resampled.
    let audio = Arc::new(AudioData {
        sample_rate: 44100,
        channels: [
            (0..44100 * 4)
                .map(|i| (i as f32 * 0.03).sin())
                .collect::<Vec<f32>>()
                .into(),
            (0..44100 * 4)
                .map(|i| (i as f32 * 0.05).sin())
                .collect::<Vec<f32>>()
                .into(),
        ],
    });
    // Three in a chain, and three more beside them that nothing feeds.
    let parts: Vec<PartSlot> = (1..=6).map(PartSlot).collect();
    let mut plan_meters = Vec::new();
    let kinds = KINDS;
    for (i, &slot) in parts.iter().enumerate() {
        send(
            &mut handle,
            Msg::InsertPart {
                slot,
                part: PartRt::new(),
            },
        );
        for (k, kind) in kinds.iter().enumerate() {
            let dev = DeviceSlot((i * kinds.len() + k) as u32);
            send(
                &mut handle,
                Msg::insert_device(dev, device(kind)),
            );
        }
        let chain: Box<[DeviceSlot]> = (0..kinds.len())
            .map(|k| DeviceSlot((i * kinds.len() + k) as u32))
            .collect();
        let plan = GraphPlan::serial(&chain);
        plan_meters.push(plan.meters().clone());
        send(&mut handle, Msg::SetGraph { slot: slot.into(), plan });
        // The saturation at 4x (its parameter 2), which edit quality plays
        // without oversampling.
        send(
            &mut handle,
            Msg::SetParam {
                device: DeviceSlot((i * kinds.len() + 3) as u32),
                param: 2,
                value: 1.0,
            },
        );
        // Every other part has a time of its own, as a subproject's part
        // does: its devices see its bars.
        if i % 2 == 1 {
            let tempo = [paw_types::TempoPoint { beat: 0.0, bpm: 90.0, ramp: false }];
            let six = [paw_types::SigPoint { beat: 0.0, num: 6, den: 8 }];
            let count = |map: fn(TempoMap) -> PlaceMap| {
                if i == 3 { map(TempoMap::new(&tempo, &six)) } else { PlaceMap::Song }
            };
            let blocks = vec![
                (paw_engine::Place { from: 0.0, to: 8.0, zero: 0.0 }, count(PlaceMap::Meter)),
                (paw_engine::Place { from: 8.0, to: 64.0, zero: 6.0 }, count(PlaceMap::Own)),
            ];
            let time = paw_engine::LocalTime::new(blocks);
            send(&mut handle, Msg::SetLocalTime { part: slot, time: Some(Box::new(time)) });
        }
        send(
            &mut handle,
            Msg::SetClips {
                part: slot,
                clips: clips(&audio, 400),
            },
        );
        let lanes = vec![
            AutoLane::new(AutoTarget::Volume, vec![(0.0, -12.0), (8.0, 0.0)]),
            AutoLane::new(AutoTarget::Pan, vec![(0.0, -1.0), (8.0, 1.0)]),
            AutoLane::new(AutoTarget::Send { tag: SEND_TAG, mute: false }, vec![(0.0, -24.0), (8.0, 0.0)]),
            AutoLane::new(AutoTarget::Send { tag: SEND_TAG, mute: true }, vec![(0.0, 0.0), (4.0, 1.0)]),
            AutoLane::new(AutoTarget::Mute, vec![(0.0, 0.0), (2.0, 1.0), (3.0, 0.0)]),
            AutoLane::new(
                AutoTarget::Param {
                    device: DeviceSlot((i * kinds.len()) as u32),
                    index: 5,
                },
                vec![(0.0, 200.0), (8.0, 4000.0)],
            ),
        ];
        send(
            &mut handle,
            Msg::SetAutomation {
                part: slot,
                automation: Box::new(Automation {
                    lanes,
                    states: vec![state_lane(DeviceSlot((i * kinds.len()) as u32))],
                }),
            },
        );
        send(
            &mut handle,
            Msg::SetMix {
                slot,
                gain: 0.8,
                pan: 0.1,
                mute: false,
                quiet: i == 5,
                mono: i == 3,
            },
        );
        send(
            &mut handle,
            Msg::SetInput {
                part: slot,
                first: i,
                channels: 2,
                monitor: true,
                armed: i == 2,
            },
        );
        // One part takes MIDI from one port and channel.
        send(
            &mut handle,
            Msg::SetMidiInput {
                part: slot,
                port: if i == 1 { 77 } else { 0 },
                channel: if i == 1 { 2 } else { 0 },
                heard: i == 1,
                armed: i == 1,
            },
        );
        // Two parts send what they play to MIDI output ports, one of them
        // on a channel of its own.
        if i < 2 {
            send(
                &mut handle,
                Msg::SetMidiOutput {
                    part: slot,
                    port: 99 + i as u32,
                    channel: if i == 0 { 5 } else { 0 },
                    form: if i == 0 {
                        paw_types::midi_form::Form::Mpe(15)
                    } else {
                        paw_types::midi_form::Form::Auto
                    },
                },
            );
        }
        if i == 4 || i == 5 {
            send(
                &mut handle,
                Msg::SetKey {
                    device: keyed_device(i),
                    key: Some(paw_engine::key_buf()),
                },
            );
        }
        if i == 3 {
            send(
                &mut handle,
                Msg::SetOutputs {
                    device: kit_device(i),
                    outs: Some(paw_engine::out_bufs(&[0, 2])),
                },
            );
        }
    }
    // MIDI output goes into a queue nobody reads here: once it is full,
    // what does not fit is counted and dropped.
    let (queue, _midi_out) = paw_engine::midi_out::MidiOutQueue::unwatched();
    handle.set_midi_output(queue);
    // The song's clock goes to two ports: ticks, starts, stops and jumps.
    let clock_ports = paw_engine::midi_out::ClockPorts::new(&[201, 202]).expect("two ports");
    send(&mut handle, Msg::SetClockOut(clock_ports));
    // So does a copy of the output for a listener elsewhere; and one
    // replaced by another is let go of off the audio thread.
    let _first = handle.monitor(0.05);
    let _monitor = handle.monitor(0.05);
    send(&mut handle, Msg::SetSchedule(schedule(&parts)));
    send(&mut handle, Msg::SetTempo(133.0));
    send(&mut handle, Msg::SetTimeSig { num: 7, den: 8 });
    // A map with ramps and signature changes, swapped in whole.
    let ramps: Vec<_> = (0..64)
        .map(|i| paw_types::TempoPoint {
            beat: i as f64 * 0.75,
            bpm: 80.0 + (i * 7 % 60) as f64,
            ramp: i % 2 == 0,
        })
        .collect();
    let sigs: Vec<_> = (0..16)
        .map(|i| paw_types::SigPoint {
            beat: i as f64 * 2.5,
            num: 3 + i % 4,
            den: 8,
        })
        .collect();
    send(
        &mut handle,
        Msg::SetTempoMap(Box::new(TempoMap::new(&ramps, &sigs))),
    );
    send(&mut handle, Msg::SetTempo(133.0));
    send(
        &mut handle,
        Msg::SetLoop {
            enabled: true,
            start: 2.0,
            end: 6.0,
        },
    );
    send(&mut handle, Msg::SetMetronome(true));
    send(&mut handle, Msg::Play);
    assert_eq!(run(&mut engine, 200, 512, 4), 0, "set-up and playback");
    plan_meters.iter().for_each(|m| m.measure_loudness(true));
    assert_eq!(run(&mut engine, 20, 512, 4), 0, "loudness measured from now on");
    plan_meters.iter().for_each(|m| m.measure_loudness(false));
    assert_eq!(run(&mut engine, 20, 512, 4), 0, "loudness no longer measured");
    plan_meters.iter().for_each(|m| m.measure_loudness(true));
    send(&mut handle, Msg::SetQuality(Quality::Edit));
    assert_eq!(run(&mut engine, 20, 512, 4), 0, "playback in edit quality");
    send(&mut handle, Msg::SetQuality(Quality::Full));
    assert_eq!(run(&mut engine, 20, 512, 4), 0, "back to full quality");
    for mode in [StripMeter::Rms, StripMeter::Lufs, StripMeter::Peak] {
        send(&mut handle, Msg::SetStripMeter(mode));
        assert_eq!(run(&mut engine, 20, 512, 4), 0, "strip meters in the mode {mode:?}");
    }

    // The rest on several threads. The workers count as audio threads too:
    // every one of them is marked before the engine is given the pool. The
    // barrier holds each thread in its item until all four have one.
    let mut pool = Pool::new(4);
    let all_four = std::sync::Barrier::new(4);
    pool.run(4, &|_| {
        AUDIO.with(|a| a.set(true));
        all_four.wait();
    });
    AUDIO.with(|a| a.set(false));
    send(&mut handle, Msg::SetPool(Some(Box::new(pool))));
    assert_eq!(run(&mut engine, 200, 512, 4), 0, "playback on four threads");

    // Clip launching: slots given and replaced, launched on every kind of
    // boundary, legato, stopped, back to the arrangement, across seeks, the
    // loop going round and the song stopping.
    use paw_engine::launch::{Launch, SlotClip, Slots, Target};
    use paw_types::Quantize;
    let slots = |round: usize| {
        let rows = (0..4)
            .map(|row| {
                (row != 2).then(|| SlotClip {
                    clips: *clips(&audio, 20 + round),
                    length: 1.0 + row as f64 + round as f64 * 0.5,
                })
            })
            .collect();
        Box::new(Slots { rows })
    };
    let quantizes = [
        Quantize::Off,
        Quantize::Grid(0.25),
        Quantize::Beat,
        Quantize::Bars(1),
        Quantize::Bars(4),
    ];
    let targets = [
        Target::Slot(0),
        Target::Slot(1),
        Target::Slot(2),
        Target::Slot(3),
        Target::Slot(9),
        Target::Stop,
        Target::Arrangement,
    ];
    for round in 0..12 {
        for &slot in &parts {
            send(
                &mut handle,
                Msg::SetSlots {
                    part: slot,
                    slots: slots(round),
                },
            );
        }
        let launches = parts
            .iter()
            .enumerate()
            .map(|(i, &part)| Launch {
                part,
                target: targets[(i + round) % targets.len()],
                quantize: quantizes[(i * 3 + round) % quantizes.len()],
                legato: (i + round) % 3 == 0,
                from: (round % 5 == 2).then_some(round as f64 * 0.3),
            })
            .collect();
        send(&mut handle, Msg::Launch(launches));
        if round % 4 == 1 {
            send(&mut handle, Msg::Seek(round as f64 * 0.7));
        }
        if round == 7 {
            send(&mut handle, Msg::Stop);
            send(&mut handle, Msg::Play);
        }
        if round == 3 {
            let other = paw_engine::midi_out::ClockPorts::new(&[203]).expect("one port");
            send(&mut handle, Msg::SetClockOut(other));
        }
        assert_eq!(run(&mut engine, 30, 512, 4), 0, "launching clips");
        handle.collect_garbage();
    }

    // Recording: a take capturing two parts' input and MIDI input, and
    // two inputs that the disk falls behind on: a ring that fills and
    // stays full, and a stretch of frames that counts as full, so that
    // its gap goes into the ring of gaps after it.
    let (capture, mut audio_rx) = audio_capture(0, 2, 1 << 19);
    let (full, _full_rx) = audio_capture(0, 1, 2048);
    let (mut behind, mut behind_rx) = audio_capture(1, 1, 1 << 19);
    behind.forced_full = Some((1000, 3000));
    let (midi_tx, mut midi_rx) = rtrb::RingBuffer::new(1024);
    let (wraps_tx, _wraps_rx) = rtrb::RingBuffer::new(64);
    let take = Take::new(
        vec![capture, full, behind],
        midi_tx,
        Arc::new(TakeShared::default()),
        wraps_tx,
    );
    send(&mut handle, Msg::SetTake(Some(Box::new(take))));
    // Some keys taken by the input filter, swapped in on the audio thread.
    let rule = |key| Rule {
        port: 77,
        channel: 0,
        control: Control::Note(key),
    };
    let filter = MidiFilter::try_from((40..50).map(rule).collect::<Vec<_>>()).unwrap();
    send(&mut handle, Msg::SetMidiFilter(Box::new(filter)));
    for key in 40..60 {
        send(
            &mut handle,
            Msg::MidiIn {
                port: 77,
                kind: EventKind::NoteOn {
                    key,
                    vel: 0.5,
                    ch: 1,
                    attr: Attr::NONE,
                },
            },
        );
        send(
            &mut handle,
            Msg::Live {
                part: parts[0],
                event: EventKind::NoteOn {
                    key,
                    vel: 0.5,
                    ch: 0,
                    attr: Attr::NONE,
                },
            },
        );
    }
    let mut midi = handle.take_midi_input().unwrap();
    for key in 40..60 {
        let _ = midi.push((77, EventKind::NoteOff { key, ch: 1 }));
    }
    assert_eq!(run(&mut engine, 100, 256, 4), 0, "recording");
    while audio_rx.samples.pop().is_ok() {}
    while behind_rx.samples.pop().is_ok() {}
    assert!(behind_rx.gaps.pop().is_ok(), "the gap of the input that fell behind came");
    while midi_rx.pop().is_ok() {}

    // A take punched in and out inside the loop, and a count-in before
    // playing again, with the metronome on and off.
    let (capture, mut audio_rx) = audio_capture(0, 2, 1 << 19);
    let (midi_tx, mut midi_rx) = rtrb::RingBuffer::new(1024);
    let (wraps_tx, _wraps_rx) = rtrb::RingBuffer::new(64);
    let mut take = Take::new(
        vec![capture],
        midi_tx,
        Arc::new(TakeShared::default()),
        wraps_tx,
    );
    take.punch = Some((3.0, 4.5));
    send(&mut handle, Msg::SetTake(Some(Box::new(take))));
    for key in 40..50 {
        send(
            &mut handle,
            Msg::MidiIn {
                port: 0,
                kind: EventKind::NoteOn {
                    key,
                    vel: 0.5,
                    ch: 0,
                    attr: Attr::NONE,
                },
            },
        );
    }
    assert_eq!(run(&mut engine, 100, 256, 4), 0, "punched recording");
    for metronome in [true, false] {
        send(&mut handle, Msg::SetMetronome(metronome));
        send(
            &mut handle,
            Msg::CountIn {
                frames: 48000,
                every: 6000.0,
                clicks: 8,
                per_bar: 4,
            },
        );
        assert_eq!(run(&mut engine, 120, 512, 4), 0, "counting in");
        send(
            &mut handle,
            Msg::CountIn {
                frames: 48000,
                every: 12000.0,
                clicks: 4,
                per_bar: 4,
            },
        );
        send(&mut handle, Msg::Stop);
        send(&mut handle, Msg::Play);
        assert_eq!(run(&mut engine, 10, 512, 4), 0, "a count called off");
    }
    send(&mut handle, Msg::SetTake(None));
    assert_eq!(run(&mut engine, 4, 256, 4), 0, "punched take let go");
    handle.collect_garbage();
    while audio_rx.samples.pop().is_ok() {}
    while midi_rx.pop().is_ok() {}

    // Everything replaced while playing: the old parts go to the garbage queue.
    for round in 0..20 {
        for (i, &slot) in parts.iter().enumerate() {
            send(
                &mut handle,
                Msg::SetClips {
                    part: slot,
                    clips: clips(&audio, 100 + round),
                },
            );
            send(
                &mut handle,
                Msg::SetAutomation {
                    part: slot,
                    automation: Box::default(),
                },
            );
            let dev = DeviceSlot((i * kinds.len()) as u32);
            send(
                &mut handle,
                Msg::SetParam {
                    device: dev,
                    param: (round % 8) as u32,
                    value: 0.5,
                },
            );
            send(
                &mut handle,
                Msg::SetBypass {
                    device: DeviceSlot(dev.0 + 1),
                    bypass: round % 2 == 0,
                },
            );
            send(
                &mut handle,
                Msg::insert_device(DeviceSlot(dev.0 + 2), device("gain")),
            );
            let chain: Box<[DeviceSlot]> = (0..kinds.len())
                .rev()
                .map(|k| DeviceSlot((i * kinds.len() + k) as u32))
                .collect();
            send(&mut handle, Msg::SetGraph { slot: slot.into(), plan: GraphPlan::serial(&chain) });
            // Side-chains and output pairs taken away and given again.
            if i == 4 {
                send(
                    &mut handle,
                    Msg::SetKey {
                        device: keyed_device(i),
                        key: (round % 2 == 1).then(paw_engine::key_buf),
                    },
                );
            }
            if i == 3 {
                send(
                    &mut handle,
                    Msg::SetOutputs {
                        device: kit_device(i),
                        outs: (round % 2 == 0).then(|| paw_engine::out_bufs(&[0, 2])),
                    },
                );
            }
        }
        send(&mut handle, Msg::SetSchedule(schedule(&parts)));
        send(&mut handle, Msg::Seek(round as f64 * 1.5));
        send(&mut handle, Msg::SetTake(None));
        assert_eq!(
            run(&mut engine, 5, 1024 + 7, 2),
            0,
            "replacing pieces, round {round}"
        );
        handle.collect_garbage();
    }

    let bus = PartSlot(7);
    send(&mut handle, Msg::InsertPart { slot: bus, part: PartRt::new() });
    let mut entries: Vec<SchedEntry> = parts.iter().map(|&slot| SchedEntry::new(slot, if slot.0 <= 2 { bus } else { PartSlot::MASTER })).collect();
    entries.push(SchedEntry::new(bus, PartSlot::MASTER));
    entries.push(SchedEntry::new(PartSlot::MASTER, PartSlot::NONE));
    send(&mut handle, Msg::SetSchedule(Box::new(Schedule::new(entries, 0))));
    for vca_db in [-3.0, -9.0, 0.0] {
        for &slot in &parts[..3] {
            let gain = paw_engine::db_to_gain(-1.5 + vca_db);
            send(&mut handle, Msg::SetMix { slot, gain, pan: 0.0, mute: false, quiet: false, mono: slot.0 == 1 });
        }
        assert_eq!(run(&mut engine, 3, 512, 2), 0, "a bus slot and the faders of a VCA at {vca_db} dB");
    }
    handle.collect_garbage();
    for mono in [true, false, true] {
        for &slot in &parts[..3] {
            send(&mut handle, Msg::SetMix { slot, gain: 1.0, pan: 0.0, mute: false, quiet: false, mono });
        }
        assert_eq!(run(&mut engine, 2, 64, 2), 0, "the fade of the mono sum of a part as it plays, mono {mono}");
    }

    // Clips sent as a piece each, then edited a few at a time while playing:
    // the pieces taken out go to the garbage queue in the edit.
    let piece = |id: u64, order: u64| {
        let set = clips(&audio, 8 + id as usize % 5);
        let audio = set.audio.iter().take(2).map(|r| AudioRegion {
            start: r.start + id as f64,
            end: r.end + id as f64,
            data: r.data.clone(),
            offset: r.offset,
            gain: r.gain,
            fade_in: r.fade_in,
            fade_out: r.fade_out,
            fade_in_curve: r.fade_in_curve,
            fade_out_curve: r.fade_out_curve,
            declick_in: r.declick_in,
            declick_out: r.declick_out,
            hold: Default::default(),
            direction: Default::default(),
        });
        // Its events counted from where it plays them, as copies of a clip share them.
        paw_engine::Piece::new(id, order, set.midi.into(), audio.collect()).with_offset(id as f64)
    };
    for &slot in &parts[..3] {
        let pieces = (0..40).map(|id| piece(id, (id + 1) * 1000)).collect();
        let set = Box::new(ClipSet::default().with_pieces(pieces, 64));
        send(&mut handle, Msg::SetClips { part: slot, clips: set });
    }
    send(&mut handle, Msg::Seek(2.0));
    assert_eq!(run(&mut engine, 4, 512, 2), 0, "pieces set");
    for round in 0..30u64 {
        for &slot in &parts[..3] {
            let gone = round % 40;
            let edit = paw_engine::PieceEdit {
                remove: vec![(gone, (gone + 1) * 1000 + round / 40), (1000 + round, 500 + round - 1)],
                add: vec![piece(gone, (gone + 1) * 1000 + round / 40 + 1), piece(1000 + round + 1, 500 + round)],
                removed: Vec::with_capacity(2),
            };
            send(&mut handle, Msg::EditClips { part: slot, edit: Box::new(edit) });
        }
        assert_eq!(run(&mut engine, 3, 512, 2), 0, "pieces edited, round {round}");
        handle.collect_garbage();
    }

    // Removing everything, stopping, and messages for slots that do not exist.
    for (i, &slot) in parts.iter().enumerate() {
        for k in 0..kinds.len() {
            send(
                &mut handle,
                Msg::RemoveDevice {
                    slot: DeviceSlot((i * kinds.len() + k) as u32),
                },
            );
        }
        send(&mut handle, Msg::RemovePart { slot });
    }
    send(
        &mut handle,
        Msg::SetClips {
            part: PartSlot(999),
            clips: Box::default(),
        },
    );
    send(
        &mut handle,
        Msg::InsertPart {
            slot: PartSlot(u32::MAX - 1),
            part: PartRt::new(),
        },
    );
    send(
        &mut handle,
        Msg::insert_device(DeviceSlot(u32::MAX - 1), device("delay")),
    );
    send(
        &mut handle,
        Msg::insert_device(DeviceSlot(MAX_DEVICES as u32 - 1), device("gain")),
    );
    send(&mut handle, Msg::RemoveDevice { slot: DeviceSlot(MAX_DEVICES as u32 - 1) });
    send(
        &mut handle,
        Msg::SetGraph { slot: PartSlot(999).into(), plan: GraphPlan::serial(&[DeviceSlot(1), DeviceSlot(2)]) },
    );
    send(
        &mut handle,
        Msg::SetParam {
            device: DeviceSlot(99999),
            param: 0,
            value: 1.0,
        },
    );
    send(
        &mut handle,
        Msg::Live {
            part: PartSlot(999),
            event: EventKind::AllNotesOff,
        },
    );
    send(&mut handle, Msg::Stop);
    send(&mut handle, Msg::SetSchedule(Box::default()));
    assert_eq!(run(&mut engine, 20, 64, 0), 0, "removing");

    // A garbage queue nobody empties: the engine must leak, not free.
    for _ in 0..20000 {
        if handle
            .try_send(Msg::SetAutomation {
                part: PartSlot::MASTER,
                automation: Box::default(),
            })
            .is_err()
        {
            assert_eq!(run(&mut engine, 1, 16, 0), 0, "full garbage queue");
        }
    }
    assert_eq!(run(&mut engine, 1, 16, 0), 0, "full garbage queue");
    assert!(
        handle.shared.leaked() > 0,
        "the queue should have overflowed"
    );
    handle.collect_garbage();

    the_sampler_never_allocates();
    a_sound_being_made_never_allocates();
    a_file_heard_on_its_own_never_allocates();
    an_engine_at_rest_never_allocates();
    plans_with_splits_never_allocate();
    modulation_never_allocates();
    reversed_slices_never_allocate();
    a_stepped_stream_never_allocates();
}

/// The stepped backend runs blocks on the caller's thread, with each kind
/// of test input, without allocating. Run from the test above.
fn a_stepped_stream_never_allocates() {
    use paw_engine::backend::{self, BackendOptions, TestInput, TestSignal};
    for signal in [TestSignal::Sine { frequency: 440.0, level: -12.0 }, TestSignal::Loopback] {
        let opts = BackendOptions {
            backend: "step".into(),
            test_input: Some(TestInput { signal, channels: 2 }),
            ..Default::default()
        };
        let opened = backend::open(&opts).unwrap();
        let (engine, handle) = Engine::new(f64::from(opened.sample_rate())).unwrap();
        let mut stream = opened.start(engine).unwrap();
        let at = stream.end_of(100).unwrap();
        let before = VIOLATIONS.load(Ordering::Relaxed);
        AUDIO.with(|a| a.set(true));
        let ran = stream.run_to(at);
        AUDIO.with(|a| a.set(false));
        assert_eq!(VIOLATIONS.load(Ordering::Relaxed) - before, 0, "stepped blocks");
        assert_eq!(ran, 100, "the blocks ran");
        drop(stream);
        drop(handle);
    }
}

/// A clip cut into a thousand slices, played backwards with fades, across
/// block edges and a loop, and edited while it plays: none of it allocates.
/// Run from the test above.
fn reversed_slices_never_allocate() {
    use paw_engine::{Piece, PieceEdit};
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    let tone: Vec<f32> = (0..44100).map(|i| (i as f32 * 0.05).sin()).collect();
    let data = Arc::new(AudioData {
        sample_rate: 44100,
        channels: [tone.clone().into(), tone.into()],
    });
    let slices = |id: u64| {
        let audio = (0..1000)
            .map(|k| {
                let start = k as f64 * 0.01;
                AudioRegion {
                    start,
                    end: start + 0.01,
                    data: data.clone(),
                    offset: (k % 50) as f64 * 0.01,
                    gain: 0.5,
                    fade_in: 0.002,
                    fade_out: 0.003,
                    fade_in_curve: 0.0,
                    fade_out_curve: 0.0,
                    declick_in: true,
                    declick_out: true,
                    hold: Default::default(),
                    direction: Default::default(),
                }
                .reversed()
                .unwrap()
            })
            .rev()
            .collect();
        Piece::new(id, id, Arc::from([]), audio)
    };
    let clips = ClipSet::default().with_pieces(vec![slices(1)], 4);
    for msg in [
        Msg::InsertPart { slot: PartSlot(1), part: PartRt::new() },
        Msg::SetClips { part: PartSlot(1), clips: Box::new(clips) },
        Msg::SetSchedule(Box::new(Schedule::new(
            vec![
                SchedEntry::new(PartSlot(1), PartSlot::MASTER),
                SchedEntry::new(PartSlot::MASTER, PartSlot::NONE),
            ],
            0,
        ))),
        Msg::SetTempo(120.0),
        Msg::SetLoop { enabled: true, start: 2.0, end: 6.0 },
        Msg::Seek(1.5),
        Msg::Play,
    ] {
        send(&mut handle, msg);
    }
    assert_eq!(run(&mut engine, 200, 512 + 3, 0), 0, "reversed slices");
    let edit = PieceEdit { remove: vec![(1, 1)], add: vec![slices(2)], removed: Vec::with_capacity(1) };
    send(&mut handle, Msg::EditClips { part: PartSlot(1), edit: Box::new(edit) });
    assert_eq!(run(&mut engine, 100, 512, 0), 0, "reversed slices replaced");
    handle.collect_garbage();
}

/// A sound file heard on its own, at another rate than the engine's, while
/// the transport plays and while it does not, replaced while it plays (the
/// old one fading out), its level changed, played to its end and stopped,
/// all without allocating. Run from the test above.
fn a_file_heard_on_its_own_never_allocates() {
    use paw_engine::Preview;
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    let tone: Vec<f32> = (0..44100).map(|i| (i as f32 * 0.05).sin()).collect();
    let data = Arc::new(AudioData {
        sample_rate: 44100,
        channels: [tone.clone().into(), tone.into()],
    });
    let voice = |id| Msg::SetPreview(Some(Box::new(Preview::new(data.clone(), SR, 0.25, id))));
    send(&mut handle, voice(1));
    assert_eq!(run(&mut engine, 20, 512, 0), 0, "a file heard while stopped");
    assert_eq!(handle.shared.preview().map(|p| p.0), Some(1));
    send(&mut handle, Msg::Play);
    send(&mut handle, voice(2));
    send(&mut handle, Msg::SetPreviewGain(0.5));
    assert_eq!(run(&mut engine, 20, 512, 0), 0, "another file while playing");
    assert_eq!(run(&mut engine, 200, 512, 0), 0, "a file played to its end");
    assert_eq!(handle.shared.preview(), None, "it has ended");
    send(&mut handle, voice(3));
    assert_eq!(run(&mut engine, 4, 512, 0), 0, "a file started again");
    send(&mut handle, Msg::SetPreview(None));
    assert_eq!(run(&mut engine, 4, 512, 0), 0, "a file stopped");
    assert_eq!(handle.shared.preview(), None, "it has stopped");
    handle.collect_garbage();
}

/// The devices of the plans of the tests below: device `n` in slot `n`,
/// with the latency of `latency` and one parameter `p` from 0 to 1.
struct Slots {
    latency: Vec<(u64, u32)>,
}

impl paw_engine::plan::Devices for Slots {
    fn slot(&self, device: DeviceId) -> Option<DeviceSlot> {
        u32::try_from(device.get()).ok().map(DeviceSlot)
    }

    fn latency(&self, device: DeviceId) -> u32 {
        self.latency.iter().find(|(id, _)| *id == device.get()).map_or(0, |(_, frames)| *frames)
    }

    fn params(&self, _: DeviceId) -> Option<Arc<Vec<paw_engine::ParamInfo>>> {
        Some(Arc::new(vec![paw_engine::ParamInfo::new("p").range(0.0, 1.0)]))
    }

    fn base(&self, _: DeviceId, _: &paw_engine::ParamInfo) -> f64 {
        0.5
    }
}

/// The plan of `chain` at the rate of the tests.
fn plan_of(chain: serde_json::Value, slots: &Slots) -> Box<GraphPlan> {
    let chain: Chain = serde_json::from_value(chain).unwrap();
    let compiled = paw_engine::plan::compile(paw_engine::plan::Layout::Chain(&chain), slots, &SplitKinds::builtin());
    assert_eq!(compiled.unplayed, [], "each split plays");
    compiled.program.plan(SR as f32)
}

/// A plan with each kind of split, a late branch, a dry mix and a tap: played,
/// given values of the same shape, and swapped for a plan of another shape
/// with a fade, without allocating. Run from the test above.
fn plans_with_splits_never_allocate() {
    use serde_json::json;
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    let slot = PartSlot(1);
    send(&mut handle, Msg::InsertPart { slot, part: PartRt::new() });
    for (n, kind) in KINDS.into_iter().enumerate() {
        send(&mut handle, Msg::insert_device(DeviceSlot(n as u32), device(kind)));
    }
    let tone: paw_engine::Samples = vec![0.1f32; 4096].into();
    let audio = Arc::new(AudioData { sample_rate: SR as u32, channels: [tone.clone(), tone] });
    send(&mut handle, Msg::SetClips { part: slot, clips: clips(&audio, 200) });
    let entries = vec![SchedEntry::new(slot, PartSlot::MASTER), SchedEntry::new(PartSlot::MASTER, PartSlot::NONE)];
    send(&mut handle, Msg::SetSchedule(Box::new(Schedule::new(entries, 0))));
    let slots = Slots { latency: vec![(4, 32)] };
    let branch = |id: u64, nodes: serde_json::Value, zone: Option<(u8, u8)>| {
        json!({ "id": id, "gain": -2.0, "pan": 0.3, "zone": zone.map(|(low, high)| json!({ "low": low, "high": high })), "nodes": nodes })
    };
    let split = |id: u64, kind: &str, values: serde_json::Value, branches: Vec<serde_json::Value>, mix: f64| {
        json!({ "split": { "id": id, "kind": kind, "values": values, "mix": mix, "gain": -1.0, "branches": branches } })
    };
    let tree = |gain: f64, last: u64| {
        let band = split(
            102,
            "band",
            json!({ "xover": [200.0 * gain, 3000.0] }),
            vec![branch(103, json!([{ "device": 1 }]), None), branch(104, json!([{ "device": 2 }]), None), branch(105, json!([]), None)],
            1.0,
        );
        let ms = split(106, "ms", json!({}), vec![branch(107, json!([{ "device": 3 }]), None), branch(108, json!([]), None)], 0.5);
        let lr = split(109, "lr", json!({}), vec![branch(110, json!([{ "device": 4 }]), None), branch(111, json!([]), None)], 0.7);
        let keys = split(
            101,
            "key",
            json!({}),
            vec![branch(112, json!([{ "device": 0 }, band]), Some((0, 60))), branch(113, json!([ms]), Some((61, 127)))],
            1.0,
        );
        let vel = split(114, "vel", json!({}), vec![branch(115, json!([lr]), Some((0, 90)))], 0.6);
        json!({
            "root": { "id": 100, "kind": "chain", "branches": [{ "id": 116, "nodes": [keys, vel, { "device": last }] }] },
            "taps": [{ "device": 5, "from": 0 }],
        })
    };
    send(&mut handle, Msg::SetKey { device: DeviceSlot(5), key: Some(paw_engine::key_buf()) });
    send(&mut handle, Msg::SetGraph { slot: slot.into(), plan: plan_of(tree(1.0, 5), &slots) });
    send(&mut handle, Msg::Play);
    assert_eq!(run(&mut engine, 50, 512, 2), 0, "a plan with splits plays");
    send(&mut handle, Msg::SetGraph { slot: slot.into(), plan: plan_of(tree(1.5, 5), &slots) });
    assert_eq!(run(&mut engine, 20, 512, 2), 0, "a plan of the same shape goes on from the old one");
    send(&mut handle, Msg::SetGraph { slot: slot.into(), plan: plan_of(tree(1.0, 0), &slots) });
    assert_eq!(run(&mut engine, 2, 64, 2), 0, "a plan of another shape waits for a fade");
    send(&mut handle, Msg::SetGraph { slot: slot.into(), plan: plan_of(tree(1.0, 3), &slots) });
    assert_eq!(run(&mut engine, 20, 512, 2), 0, "a newer plan waits instead, and takes over");
    send(&mut handle, Msg::SetGraph { slot: slot.into(), plan: GraphPlan::serial(&[DeviceSlot(0)]) });
    assert_eq!(run(&mut engine, 20, 512, 2), 0, "the plan before goes back to be freed");
    handle.collect_garbage();
}

/// A plan with each kind of source of modulation, linked to parameters of
/// a built-in device and of the host's mix, a follower on a split, a lane
/// of a macro, keys and notes: played, swapped for a plan of the same shape
/// and given new targets, without allocating. Run from the test above.
fn modulation_never_allocates() {
    use paw_engine::plan::modulation::ModTarget;
    use paw_engine::{AutoLane, AutoTarget};
    use serde_json::json;
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    let slot = PartSlot(1);
    send(&mut handle, Msg::InsertPart { slot, part: PartRt::new() });
    for (n, kind) in ["synth", "gain"].into_iter().enumerate() {
        send(&mut handle, Msg::insert_device(DeviceSlot(n as u32), device(kind)));
    }
    let entries = vec![SchedEntry::new(slot, PartSlot::MASTER), SchedEntry::new(PartSlot::MASTER, PartSlot::NONE)];
    send(&mut handle, Msg::SetSchedule(Box::new(Schedule::new(entries, 0))));
    let slots = Slots { latency: Vec::new() };
    let modulators = json!([
        { "id": 101, "kind": "lfo", "values": { "rate": 2.0, "shape": "sine" } },
        { "id": 102, "kind": "lfo", "values": { "sync": "1/4", "shape": "saw", "phase": 25.0 } },
        { "id": 103, "kind": "follower", "values": { "attack": 10.0, "release": 200.0 } },
        { "id": 104, "kind": "midi", "values": { "source": "velocity" } },
        { "id": 105, "kind": "random", "values": { "rate": 4.0, "smooth": 0.5, "seed": 9 } },
    ]);
    let tree = |depth: f64| {
        let links: Vec<serde_json::Value> =
            (0..6u64).map(|i| json!({ "source": 100 + i, "device": i % 2, "param": "p", "depth": depth })).collect();
        json!({ "root": { "id": 19, "kind": "chain", "macros": [{ "id": 100, "name": "Drive", "value": 0.5 }],
            "modulators": modulators, "links": links, "branches": [{ "id": 22, "nodes": [
                { "device": 0 },
                { "split": { "id": 20, "kind": "layer", "branches": [{ "id": 21, "gain": -2.0, "nodes": [{ "device": 1 }] }] } },
            ] }] } })
    };
    let targets = || Some(vec![ModTarget::new(0, 0.5, 0.0, 1.0)].into_boxed_slice());
    send(&mut handle, Msg::SetModTargets { device: DeviceSlot(0), targets: targets() });
    send(&mut handle, Msg::SetModTargets { device: DeviceSlot(1), targets: targets() });
    send(&mut handle, Msg::SetGraph { slot: slot.into(), plan: plan_of(tree(0.2), &slots) });
    assert_eq!(run(&mut engine, 20, 512, 2), 0, "sources move while the song is stopped");
    let lane = AutoLane::new(AutoTarget::Macro { tag: 100 }, vec![(0.0, 0.0), (8.0, 1.0)]);
    let param = AutoLane::new(AutoTarget::Param { device: DeviceSlot(1), index: 0 }, vec![(0.0, 0.2), (8.0, 0.9)]);
    send(&mut handle, Msg::SetAutomation { part: slot, automation: Box::new(Automation { lanes: vec![lane, param], states: vec![] }) });
    send(&mut handle, Msg::Play);
    for event in [EventKind::NoteOn { key: 60, vel: 0.7, ch: 0, attr: Attr::NONE }, EventKind::NoteOff { key: 60, ch: 0 }] {
        send(&mut handle, Msg::Live { part: slot, event });
    }
    assert_eq!(run(&mut engine, 50, 512, 2), 0, "sources follow the song, a lane moves a macro and a base");
    send(&mut handle, Msg::SetGraph { slot: slot.into(), plan: plan_of(tree(0.4), &slots) });
    send(&mut handle, Msg::SetModTargets { device: DeviceSlot(0), targets: targets() });
    send(&mut handle, Msg::SetModTargets { device: DeviceSlot(1), targets: None });
    assert_eq!(run(&mut engine, 20, 512, 2), 0, "a new depth goes on from the old plan, and a target goes back to its base");
    handle.collect_garbage();
}

/// A stopped engine with synths comes to rest, rests, and wakes for a note
/// and rests again, without allocating. Run from the test above.
fn an_engine_at_rest_never_allocates() {
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    let mut entries = Vec::new();
    for n in 1..=4 {
        let slot = PartSlot(n);
        let part = PartRt::new();
        send(&mut handle, Msg::InsertPart { slot, part });
        let (dev, device) = (DeviceSlot(n), device("synth"));
        send(&mut handle, Msg::insert_device(dev, device));
        send(&mut handle, Msg::SetGraph { slot: slot.into(), plan: GraphPlan::serial(&[dev]) });
        entries.push(SchedEntry::new(slot, PartSlot::MASTER));
    }
    entries.push(SchedEntry::new(PartSlot::MASTER, PartSlot::NONE));
    send(&mut handle, Msg::SetSchedule(Box::new(Schedule::new(entries, 0))));
    assert_eq!(run(&mut engine, 40, 512, 2), 0, "coming to rest, and resting");
    assert!(handle.shared.engine_rests() > 0, "the engine rests");
    let on = EventKind::NoteOn {
        key: 60,
        vel: 0.8,
        ch: 0,
        attr: Attr::NONE,
    };
    let off = EventKind::NoteOff { key: 60, ch: 0 };
    for event in [on, off] {
        let part = PartSlot(1);
        send(&mut handle, Msg::Live { part, event });
    }
    assert_eq!(run(&mut engine, 400, 512, 2), 0, "woken by a note, and at rest again");
    handle.collect_garbage();
}

/// A sound played while it is made, run out of and caught up with, is
/// played without allocating. Run from the test above.
fn a_sound_being_made_never_allocates() {
    use paw_engine::Sink;
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    let mut sink = Sink::growing(SR as usize * 4, SR as u32, None).unwrap();
    let mut clips = ClipSet::default();
    clips.audio.push(AudioRegion {
        start: 0.0,
        end: 8.0,
        data: Arc::new(sink.playing().unwrap()),
        offset: 0.0,
        gain: 1.0,
        fade_in: 0.0,
        fade_out: 0.0,
        fade_in_curve: 0.0,
        fade_out_curve: 0.0,
        declick_in: false,
        declick_out: false,
        hold: Default::default(),
        direction: Default::default(),
    });
    for msg in [
        Msg::InsertPart {
            slot: PartSlot(1),
            part: PartRt::new(),
        },
        Msg::SetClips {
            part: PartSlot(1),
            clips: Box::new(clips),
        },
        Msg::SetSchedule(Box::new(Schedule::new(
            vec![
                SchedEntry::new(PartSlot(1), PartSlot::MASTER),
                SchedEntry::new(PartSlot::MASTER, PartSlot::NONE),
            ],
            0,
        ))),
        Msg::Play,
    ] {
        send(&mut handle, msg);
    }
    let piece: Vec<f32> = (0..SR as usize / 2)
        .map(|i| (i as f32 * 0.03).sin())
        .collect();
    for _ in 0..8 {
        // Half a second made for each second played: it runs out, then
        // picks up again.
        sink.push(&piece, None).unwrap();
        assert_eq!(run(&mut engine, 94, 512, 2), 0, "a sound being made");
    }
}

/// The sampler plays a kit, is handed new kits while it plays, and gives the
/// old ones back, all without allocating on the audio thread. Run from the
/// test above, so that the counter is not shared with it.
fn the_sampler_never_allocates() {
    use paw_engine::{Event, EventBuf, Io, ProcessCtx};
    let dir = std::env::temp_dir().join(format!("paw-noalloc-sampler-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("hit.wav");
    let spec = hound::WavSpec {
        channels: 2,
        sample_rate: 44100,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(&file, spec).unwrap();
    for i in 0..8000 {
        w.write_sample(((i as f32 * 0.07).sin() * 8000.0) as i16)
            .unwrap();
        w.write_sample(((i as f32 * 0.05).sin() * 8000.0) as i16)
            .unwrap();
    }
    w.finalize().unwrap();
    let mut kit = String::from("sampler 1\n");
    for note in 30..90 {
        kit.push_str(&format!(
            "{note} -3 0.3 {} {} {}\n",
            note % 5,
            note % 3,
            file.display()
        ));
    }
    let instance = Registry::with_builtins()
        .get("sampler")
        .unwrap()
        .create(SR as f32, MAX_BLOCK)
        .unwrap();
    let (mut device, mut control) = (instance.device, instance.controller.unwrap());
    control.load_state(kit.as_bytes()).unwrap();
    let ctx = ProcessCtx::at(SR as f32, 120.0, 4, 4, true);
    let mut events = EventBuf::with_capacity(256);
    let (mut left, mut right) = (vec![0.0f32; 512], vec![0.0f32; 512]);
    let before = VIOLATIONS.load(Ordering::Relaxed);
    for block in 0..400 {
        if block % 50 == 25 {
            // A new kit while notes ring: built here, taken there.
            control.load_state(kit.as_bytes()).unwrap();
            control.idle();
        }
        events.clear();
        for i in 0..40u32 {
            events.push(Event {
                frame: i * 12,
                kind: EventKind::NoteOn {
                    key: 30 + ((block as u32 * 7 + i) % 62) as u8,
                    vel: 0.8,
                    ch: 0,
                    attr: Attr::NONE,
                },
            });
        }
        AUDIO.with(|a| a.set(true));
        device.set_param(0, -6.0);
        device.process(
            &ctx,
            &mut Io {
                left: &mut left,
                right: &mut right,
                events: &mut events,
                sidechain: None,
                outputs: &mut [],
            },
        );
        AUDIO.with(|a| a.set(false));
    }
    assert_eq!(
        VIOLATIONS.load(Ordering::Relaxed) - before,
        0,
        "the sampler"
    );
    assert!(left.iter().any(|s| *s != 0.0), "and it played");
}

/// Every built-in effect, with each of its parameters moved to the ends of
/// its range while it plays, and its face asked for its readings meanwhile.
#[test]
fn built_in_effects_do_not_allocate() {
    use paw_engine::{EventBuf, Io, ProcessCtx};
    let registry = Registry::with_builtins();
    let ctx = ProcessCtx::at(SR as f32, 120.0, 4, 4, true);
    for factory in registry.iter() {
        let info = factory.info().clone();
        if info.category != paw_engine::Category::Effect {
            continue;
        }
        let instance = factory.create(SR as f32, MAX_BLOCK).unwrap();
        let mut device = instance.device;
        let mut events = EventBuf::with_capacity(16);
        let mut left: Vec<f32> = (0..512).map(|i| (i as f32 * 0.03).sin()).collect();
        let mut right = left.clone();
        // Every other block with a side-chain, for those that listen to one.
        let key: Vec<f32> = (0..512).map(|i| (i as f32 * 0.07).sin()).collect();
        let before = HERE.with(|h| h.get());
        for block in 0..(info.params.len() * 4 + 40) {
            let which = block / 4;
            AUDIO.with(|a| a.set(true));
            if let Some(p) = info.params.get(which % info.params.len().max(1)) {
                let value = if block % 2 == 0 { p.max } else { p.min };
                device.set_param((which % info.params.len()) as u32, value);
            }
            for (i, (l, r)) in left.iter_mut().zip(right.iter_mut()).enumerate() {
                let x = ((block * 512 + i) as f32 * 0.031).sin() * 0.8;
                *l = x;
                *r = -x;
            }
            device.process(
                &ctx,
                &mut Io {
                    left: &mut left,
                    right: &mut right,
                    events: &mut events,
                    sidechain: (block % 2 == 1).then_some([&key[..], &key[..]]),
                    outputs: &mut [],
                },
            );
            AUDIO.with(|a| a.set(false));
        }
        assert_eq!(
            HERE.with(|h| h.get()) - before,
            0,
            "{} allocates while processing",
            info.kind
        );
    }
}

/// A delay holds 4 s of each channel. The allocator can give it memory
/// that was freed before and write zeros on all of it, so the delay takes
/// its lines from the system, whose pages cost nothing until written.
#[test]
fn a_new_delay_takes_its_long_lines_from_the_system_not_the_allocator() {
    let registry = Registry::with_builtins();
    let factory = registry.get("delay").unwrap();
    let before = BYTES.with(Cell::get);
    let delay = factory.create(SR as f32, MAX_BLOCK).unwrap();
    let allocated = BYTES.with(Cell::get) - before;
    drop(delay);
    assert!(allocated < 64 * 1024, "a new delay asked the allocator for {allocated} bytes");
}
