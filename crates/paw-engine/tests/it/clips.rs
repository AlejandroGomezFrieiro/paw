//! Replacing one part's clips while playing must not disturb the others.
#![cfg_attr(test, expect(clippy::cast_possible_truncation, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_sign_loss, reason = "debt: pay down"))]

use paw_test_support::assert_close;
use paw_engine::GraphPlan;
use paw_engine::{
    ClipSet, DeviceSlot, Engine, EngineHandle, MAX_BLOCK, Msg, Registry, SchedEntry, Schedule,
    PartRt, PartSlot,
};
use paw_types::EventKind;

use crate::common::{SR, send};

/// Two parts with a synth each. Part 1 holds one long note; part 2 holds
/// `second` (a note, or nothing).
fn engine(second: bool) -> (Engine, EngineHandle) {
    let (engine, mut handle) = Engine::new(SR).unwrap();
    let registry = Registry::with_builtins();
    for (n, device) in [(1u32, DeviceSlot(0)), (2, DeviceSlot(1))] {
        let slot = PartSlot(n);
        send(
            &mut handle,
            Msg::InsertPart {
                slot,
                part: PartRt::new(),
            },
        );
        let synth = registry
            .get("synth")
            .unwrap()
            .create(SR as f32, MAX_BLOCK)
            .unwrap()
            .device;
        send(
            &mut handle,
            Msg::insert_device(device, synth),
        );
        send(
            &mut handle,
            Msg::SetGraph { slot: slot.into(), plan: GraphPlan::serial(&[device]) },
        );
        let mut clips = ClipSet::default();
        if n == 1 || second {
            clips.push_note(0.0, 64.0, 57 + n as u8, 0.8);
        }
        clips.finish();
        send(
            &mut handle,
            Msg::SetClips {
                part: slot,
                clips: Box::new(clips),
            },
        );
    }
    let entry = |slot| SchedEntry::new(slot, PartSlot::MASTER);
    let entries = vec![
        entry(PartSlot(1)),
        entry(PartSlot(2)),
        SchedEntry::new(PartSlot::MASTER, PartSlot::NONE),
    ];
    send(
        &mut handle,
        Msg::SetSchedule(Box::new(Schedule::new(entries, 0))),
    );
    send(&mut handle, Msg::Play);
    (engine, handle)
}

fn run(engine: &mut Engine, blocks: usize) -> Vec<f32> {
    let mut out = Vec::new();
    let (mut l, mut r) = (vec![0.0; 256], vec![0.0; 256]);
    for _ in 0..blocks {
        engine.process(&mut l, &mut r);
        out.extend_from_slice(&l);
    }
    out
}

#[test]
fn replacing_one_parts_clips_leaves_the_others_playing() {
    let (mut reference, _keep) = engine(false);
    let expected = run(&mut reference, 400);

    let (mut edited, mut handle) = engine(false);
    let mut got = run(&mut edited, 100);
    // Part 2's clips are replaced (by the same nothing) three times while
    // part 1's note sounds. Part 1 must not be stopped and restarted.
    for _ in 0..3 {
        let mut empty = ClipSet::default();
        empty.finish();
        send(
            &mut handle,
            Msg::SetClips {
                part: PartSlot(2),
                clips: Box::new(empty),
            },
        );
        got.extend(run(&mut edited, 100));
    }
    handle.collect_garbage();
    let worst = expected
        .iter()
        .zip(&got)
        .map(|(a, b)| (a - b).abs())
        .fold(0f32, f32::max);
    assert_close!(
        worst, 0.0, 1e-6,
        "part 1 changed when only part 2's clips were replaced"
    );
}

#[test]
fn replacing_a_parts_clips_stops_its_own_notes() {
    let (mut edited, mut handle) = engine(true);
    run(&mut edited, 50);
    assert!(handle.shared.meter(PartSlot(2)).0 > 0.01, "part 2 sounds at first");
    let mut empty = ClipSet::default();
    empty.finish();
    send(
        &mut handle,
        Msg::SetClips {
            part: PartSlot(2),
            clips: Box::new(empty),
        },
    );
    // Release (0.2 s) plus the meter's fall.
    run(&mut edited, 400);
    assert!(
        handle.shared.meter(PartSlot(2)).0 < 1e-3,
        "the note on part 2 stopped with its clip"
    );
    assert!(handle.shared.meter(PartSlot(1)).0 > 0.01, "part 1 plays on");
}

#[test]
fn a_part_that_is_removed_leaves_no_level_in_its_slot() {
    let (mut edited, mut handle) = engine(true);
    run(&mut edited, 50);
    assert!(handle.shared.meter(PartSlot(2)).0 > 0.01, "part 2 sounds at first");
    let entry = |slot| SchedEntry::new(slot, PartSlot::MASTER);
    let entries = vec![entry(PartSlot(1)), SchedEntry::new(PartSlot::MASTER, PartSlot::NONE)];
    send(&mut handle, Msg::SetSchedule(Box::new(Schedule::new(entries, 0))));
    send(&mut handle, Msg::RemovePart { slot: PartSlot(2) });
    assert_eq!(
        handle.shared.meter(PartSlot(2)),
        (0.0, 0.0),
        "the slot of the removed part, before the engine takes the message"
    );
}

/// A part whose clips were just replaced must not stop and restart its
/// notes a block into playback: the note-on at the very start arrives once.
#[test]
fn a_note_at_the_start_is_started_once() {
    use paw_engine::{Device, Io, ProcessCtx};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};

    struct Counter(Arc<AtomicU32>);
    impl Device for Counter {
        fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
            for event in io.events.as_slice() {
                if matches!(event.kind, EventKind::NoteOn { .. }) {
                    self.0.fetch_add(1, Ordering::Relaxed);
                }
            }
        }
        fn set_param(&mut self, _index: u32, _value: f32) {}
    }

    let (mut engine, mut handle) = Engine::new(48000.0).unwrap();
    let count = Arc::new(AtomicU32::new(0));
    let mut clips = ClipSet::default();
    clips.push_note(0.0, 4.0, 60, 0.8);
    clips.finish();
    for msg in [
        Msg::InsertPart {
            slot: PartSlot(1),
            part: PartRt::new(),
        },
        Msg::insert_device(DeviceSlot(0), Box::new(Counter(count.clone()))),
        Msg::SetGraph { slot: PartSlot(1).into(), plan: GraphPlan::serial(&[DeviceSlot(0)]) },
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
        Msg::Seek(0.0),
        Msg::Play,
    ] {
        send(&mut handle, msg);
    }
    let (mut left, mut right) = (vec![0.0f32; 256], vec![0.0f32; 256]);
    for _ in 0..8 {
        engine.process(&mut left, &mut right);
    }
    assert_eq!(count.load(Ordering::Relaxed), 1);
}

/// `data` from beat 0 for `beats` beats, at unity gain, without fades.
fn plain_region(data: std::sync::Arc<paw_engine::AudioData>, beats: f64) -> paw_engine::AudioRegion {
    paw_engine::AudioRegion {
        start: 0.0,
        end: beats,
        data,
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
    }
}

/// One part playing `region`, at 120 BPM, from beat 0.
fn region_engine(region: paw_engine::AudioRegion) -> (Engine, EngineHandle) {
    let (engine, mut handle) = Engine::new(SR).unwrap();
    let mut clips = ClipSet::default();
    clips.audio.push(region);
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
        Msg::SetTempo(120.0),
        Msg::Seek(0.0),
        Msg::Play,
    ] {
        send(&mut handle, msg);
    }
    (engine, handle)
}

/// A sound still being made plays as far as it is there: past that it is
/// silent, and where more has come it starts again, without a click either
/// way.
#[test]
fn a_sound_being_made_plays_as_far_as_it_is_there_without_clicks() {
    use paw_engine::Sink;
    use std::sync::Arc;
    let sine: Vec<f32> = (0..SR as usize * 8)
        .map(|i| 0.5 * (std::f64::consts::TAU * 220.0 * i as f64 / SR).sin() as f32)
        .collect();
    let mut sink = Sink::growing(sine.len(), SR as u32, None).unwrap();
    let data = Arc::new(sink.playing().unwrap());
    let second = SR as usize;
    sink.push(&sine[..second], None).unwrap();
    let (mut engine, _handle) = region_engine(plain_region(data, 16.0));
    // A second there, two played: the second one silent.
    let mut out = run(&mut engine, 2 * second / 256);
    // More comes, as far as three seconds, and the third second plays.
    sink.push(&sine[second..3 * second], None).unwrap();
    out.extend(run(&mut engine, second / 256));
    let level = |from: f64, to: f64| {
        let s = &out[(from * SR) as usize..(to * SR) as usize];
        s.iter().fold(0.0f32, |m, x| m.max(x.abs()))
    };
    assert!(level(0.1, 0.99) > 0.45, "the first second plays");
    assert_close!(level(1.01, 2.0), 0.0, 1e-6, "silent past what is there");
    assert!(level(2.01, 2.99) > 0.45, "and plays again once more is there");
    let largest = out
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    let sine_step = sine
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0, f32::max);
    assert!(
        largest <= sine_step * 1.01,
        "a step of {largest} against the sine's {sine_step}"
    );
    // Once it is all there it plays as any sound does.
    sink.finish(SR as u32).unwrap();
    let done = run(&mut engine, second / 256);
    assert!(done.iter().fold(0.0f32, |m, x| m.max(x.abs())) > 0.45);
}

/// A region played backwards plays the same stretch of its source, from
/// its end to its start; sound still being made does not play backwards.
#[test]
fn a_reversed_region_plays_its_stretch_of_the_source_from_the_end() {
    use paw_engine::{AudioData, Sink};
    use std::sync::Arc;
    let ramp: Vec<f32> = (0..SR as usize).map(|k| k as f32 / SR as f32).collect();
    let data = Arc::new(AudioData {
        sample_rate: SR as u32,
        channels: [ramp.clone().into(), ramp.clone().into()],
    });
    // A beat at 120 BPM, from a quarter of a second in: source frames
    // 12 000 to 35 999, played from the last.
    let region = paw_engine::AudioRegion { offset: 0.25, ..plain_region(data, 1.0) };
    let (mut engine, _handle) = region_engine(region.reversed().unwrap());
    let out = run(&mut engine, 100);
    for frame in [0, 1, 255, 256, 12_345, 23_999] {
        let want = ramp[35_999 - frame];
        assert!((out[frame] - want).abs() < 1e-6, "frame {frame}: {} against {want}", out[frame]);
    }
    assert_close!(out[24_000], 0.0, 1e-6, "silent after the region");
    let mut sink = Sink::growing(1000, SR as u32, None).unwrap();
    sink.push(&ramp[..10], None).unwrap();
    let making = plain_region(Arc::new(sink.playing().unwrap()), 1.0);
    assert!(making.reversed().is_err());
}


/// A fade of curve `c` has the gain `x^(2^c)` at `x` of its way from the
/// edge of the region, on each end: a straight line at 0, slow at the edge
/// at 1, fast at the edge at -1. The fade out has the opposite curve of the
/// fade in, so that a swap of the two ends fails. The region is one beat at
/// 120 BPM, 24 000 frames, and each fade is half of it.
#[test]
#[expect(clippy::float_cmp, reason = "a row of the table is found by the curve value that the test gave")]
fn a_fade_has_the_gain_of_its_curve() {
    use std::sync::Arc;
    let ones = vec![1.0f32; SR as usize];
    let data = Arc::new(paw_engine::AudioData { sample_rate: SR as u32, channels: [ones.clone().into(), ones.into()] });
    let rows: [(f64, [f32; 3]); 3] = [
        (1.0, [0.0625, 0.25, 0.5625]),
        (0.0, [0.25, 0.5, 0.75]),
        (-1.0, [0.5, std::f32::consts::FRAC_1_SQRT_2, 0.866_025_4]),
    ];
    let gains_of = |curve: f64| rows.iter().find(|(c, _)| *c == curve).map(|(_, g)| *g).expect("a row of the curve");
    for (curve, gains) in rows {
        let region = paw_engine::AudioRegion {
            fade_in: 0.5,
            fade_out: 0.5,
            fade_in_curve: curve,
            fade_out_curve: -curve,
            ..plain_region(data.clone(), 1.0)
        };
        let (mut engine, _handle) = region_engine(region);
        let out = run(&mut engine, 100);
        for ((frames, want_in), want_out) in [3000, 6000, 9000].into_iter().zip(gains).zip(gains_of(-curve)) {
            let (rising, falling) = (out[frames], out[24_000 - frames]);
            assert!((rising - want_in).abs() < 1e-6, "curve {curve}, fade in at frame {frames}: {rising}, not {want_in}");
            assert!((falling - want_out).abs() < 1e-6, "curve {}, fade out {frames} frames before the end: {falling}, not {want_out}", -curve);
        }
    }
}
