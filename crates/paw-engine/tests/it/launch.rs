//! Clips launched from slots start and stop on their boundary, to the frame,
//! and the timeline is silent on a part while it plays a slot.
#![cfg_attr(test, expect(clippy::cast_possible_truncation, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]
#![cfg_attr(test, expect(clippy::cast_sign_loss, reason = "debt: pay down"))]

use paw_test_support::assert_close;
use std::sync::Arc;

use paw_engine::launch::{Launch, SlotClip, Slots, Target};
use paw_engine::{
    AudioData, AudioRegion, ClipSet, Engine, EngineHandle, Msg, SchedEntry, Schedule, PartSlot,
};
use paw_types::{Quantize, TempoMap, TempoPoint};

use crate::common::{SR, send};

/// Frames in a beat at 120 BPM.
const BEAT: usize = 24000;
const PART: PartSlot = PartSlot(1);

/// Sound that is `level` throughout, for ten seconds.
fn steady(level: f32) -> Arc<AudioData> {
    let samples: Vec<f32> = vec![level; 10 * SR as usize];
    Arc::new(AudioData {
        sample_rate: SR as u32,
        channels: [samples.clone().into(), samples.into()],
    })
}

fn region(level: f32, start: f64, end: f64) -> AudioRegion {
    AudioRegion {
        start,
        end,
        data: steady(level),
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

/// One part playing 0.25 on the timeline, with a slot 0 that plays 0.5
/// for `sounding` beats of every `length`, and a slot 1 that plays 0.125.
fn engine(length: f64, sounding: f64) -> (Engine, EngineHandle) {
    let (engine, mut handle) = Engine::new(SR).unwrap();
    send(
        &mut handle,
        Msg::InsertPart {
            slot: PART,
            part: paw_engine::PartRt::new(),
        },
    );
    let mut timeline = ClipSet::default();
    timeline.audio.push(region(0.25, 0.0, 64.0));
    send(
        &mut handle,
        Msg::SetClips {
            part: PART,
            clips: Box::new(timeline),
        },
    );
    let slot = |level: f32, length: f64, sounding: f64| {
        let mut clips = ClipSet::default();
        clips.audio.push(region(level, 0.0, sounding));
        Some(SlotClip { clips, length })
    };
    send(
        &mut handle,
        Msg::SetSlots {
            part: PART,
            slots: Box::new(Slots {
                rows: vec![slot(0.5, length, sounding), slot(0.125, 4.0, 4.0)],
            }),
        },
    );
    let entries = vec![
        SchedEntry::new(PART, PartSlot::MASTER),
        SchedEntry::new(PartSlot::MASTER, PartSlot::NONE),
    ];
    send(
        &mut handle,
        Msg::SetSchedule(Box::new(Schedule::new(entries, 0))),
    );
    (engine, handle)
}

/// Run `frames` frames in blocks of `block` and return the left output.
fn run(engine: &mut Engine, frames: usize, block: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames);
    let mut done = 0;
    while done < frames {
        let n = block.min(frames - done);
        let (mut left, mut right) = (vec![0.0f32; n], vec![0.0f32; n]);
        engine.process(&mut left, &mut right);
        out.extend_from_slice(&left);
        done += n;
    }
    out
}

fn launch(target: Target, quantize: Quantize) -> Msg {
    Msg::Launch(Box::new([Launch {
        part: PART,
        target,
        quantize,
        legato: false,
        from: None,
    }]))
}

/// The first frame from `from` on whose level is not `level`.
fn changes(out: &[f32], from: usize, level: f32) -> usize {
    from + out[from..]
        .iter()
        .position(|s| (s - level).abs() > 1e-4)
        .unwrap_or(out.len() - from)
}

#[test]
fn a_slot_goes_round_its_loop() {
    // Two beats long, sounding for the first.
    let (mut engine, mut handle) = engine(2.0, 1.0);
    send(&mut handle, Msg::Play);
    send(&mut handle, launch(Target::Slot(0), Quantize::Off));
    let out = run(&mut engine, 6 * BEAT, 512);
    for beat in 0..6 {
        let level = if beat % 2 == 0 { 0.5 } else { 0.0 };
        let at = beat * BEAT;
        // The end of the sound inside the clip is placed as on the timeline,
        // to within a frame; where the clip goes round is on the frame.
        assert!(changes(&out, at + 1, level) >= at + BEAT - 1, "beat {beat}");
        if level > 0.0 {
            assert_eq!(changes(&out, at - 2.min(at), 0.0), at, "beat {beat}");
        }
    }
}

/// One step of a launch case.
#[derive(Clone, Copy)]
enum Step {
    Play,
    Stop,
    Seek(f64),
    Loop(f64, f64),
    /// A launch, quantized, counted from a beat if given.
    Launch(Target, Quantize, Option<f64>),
    /// Run frames in blocks of a size, and keep the output.
    Run(usize, usize),
    /// Run frames in blocks of a size, and forget the output so far.
    Skip(usize, usize),
    /// What plays now, and what is queued for which beat.
    Shows(Target, Option<(Target, f64)>),
}

/// Where the output changes: from a frame on, the level that it holds,
/// and the frame where it stops holding it (`None`: to the end).
#[derive(Clone, Copy)]
enum Change {
    At(usize, f32, Option<usize>),
    /// The same, within a frame.
    Near(usize, f32, usize),
    /// The level holds at least to the frame.
    AtLeast(usize, f32, usize),
}

/// The state that a case expects at its end: what plays, since which
/// beat, and the beat of the slot's own clock.
type Expected = Option<(Target, Option<f64>, Option<f64>)>;

struct Case {
    what: &'static str,
    length: f64,
    sounding: f64,
    steps: &'static [Step],
    changes: &'static [Change],
    state: Expected,
}

const CASES: &[Case] = &[
    Case {
        what: "a launch lands on the next bar to the frame and silences the timeline",
        length: 4.0,
        sounding: 4.0,
        steps: &[Step::Play, Step::Run(1000, 333), Step::Launch(Target::Slot(0), Quantize::Bars(1), None), Step::Run(6 * BEAT, 333)],
        changes: &[Change::At(0, 0.25, Some(4 * BEAT)), Change::At(4 * BEAT, 0.5, None)],
        state: Some((Target::Slot(0), Some(4.0), Some(2.0 + 1000.0 / BEAT as f64))),
    },
    Case {
        what: "stopping and going back to the arrangement wait for their boundary",
        length: 4.0,
        sounding: 4.0,
        steps: &[
            Step::Play,
            Step::Launch(Target::Slot(0), Quantize::Off, None),
            Step::Run(BEAT / 2, 256),
            Step::Launch(Target::Stop, Quantize::Beat, None),
            Step::Run(2 * BEAT + 100, 256),
            Step::Launch(Target::Arrangement, Quantize::Grid(0.25), None),
            Step::Run(BEAT, 256),
        ],
        changes: &[
            Change::At(0, 0.5, Some(BEAT)),
            Change::At(BEAT, 0.0, Some(BEAT * 11 / 4)),
            Change::At(BEAT * 11 / 4, 0.25, None),
        ],
        state: Some((Target::Arrangement, None, None)),
    },
    Case {
        what: "a queued launch shows, and a second launch replaces it",
        length: 4.0,
        sounding: 4.0,
        steps: &[
            Step::Play,
            Step::Skip(100, 100),
            Step::Launch(Target::Slot(1), Quantize::Bars(2), None),
            Step::Skip(100, 100),
            Step::Shows(Target::Arrangement, Some((Target::Slot(1), 8.0))),
            Step::Launch(Target::Slot(0), Quantize::Bars(1), None),
            Step::Run(5 * BEAT, 100),
            Step::Shows(Target::Slot(0), None),
        ],
        changes: &[Change::At(0, 0.25, Some(4 * BEAT - 200))],
        state: None,
    },
    Case {
        what: "stopping the song plays the timeline again",
        length: 4.0,
        sounding: 4.0,
        steps: &[
            Step::Play,
            Step::Launch(Target::Slot(0), Quantize::Off, None),
            Step::Skip(1000, 500),
            Step::Stop,
            Step::Seek(0.0),
            Step::Play,
            Step::Run(1000, 500),
        ],
        changes: &[Change::At(0, 0.25, None)],
        state: None,
    },
    Case {
        what: "a launch past the end of the loop lands where the loop begins again",
        length: 4.0,
        sounding: 4.0,
        steps: &[
            Step::Loop(0.0, 6.0),
            Step::Seek(5.0),
            Step::Play,
            Step::Skip(375, 375),
            Step::Launch(Target::Slot(0), Quantize::Bars(1), None),
            Step::Run(2 * BEAT, 256),
        ],
        changes: &[Change::Near(0, 0.25, BEAT - 375), Change::At(BEAT - 375 + 1, 0.5, None)],
        state: Some((Target::Slot(0), Some(0.0), None)),
    },
    Case {
        what: "a launch counted from an earlier beat starts where the clip would have got to",
        length: 3.0,
        sounding: 1.0,
        steps: &[Step::Play, Step::Launch(Target::Slot(0), Quantize::Off, Some(-1.0)), Step::Run(4 * BEAT, 256)],
        changes: &[Change::At(0, 0.0, Some(2 * BEAT)), Change::AtLeast(2 * BEAT, 0.5, 3 * BEAT - 1)],
        state: None,
    },
];

fn play_case(case: &Case) -> (Engine, Vec<f32>) {
    let (mut engine, mut handle) = engine(case.length, case.sounding);
    let mut out = Vec::new();
    for step in case.steps {
        match *step {
            Step::Play => send(&mut handle, Msg::Play),
            Step::Stop => send(&mut handle, Msg::Stop),
            Step::Seek(beat) => send(&mut handle, Msg::Seek(beat)),
            Step::Loop(start, end) => send(&mut handle, Msg::SetLoop { enabled: true, start, end }),
            Step::Launch(target, quantize, from) => {
                send(&mut handle, Msg::Launch(Box::new([Launch { part: PART, target, quantize, legato: false, from }])));
            }
            Step::Run(frames, block) => out.extend(run(&mut engine, frames, block)),
            Step::Skip(frames, block) => {
                run(&mut engine, frames, block);
                out.clear();
            }
            Step::Shows(playing, queued) => {
                let state = engine.shared().launch(PART).unwrap();
                assert_eq!((state.playing, state.queued), (playing, queued), "{}: what plays and what is queued", case.what);
            }
        }
    }
    (engine, out)
}

#[test]
fn a_launch_starts_and_stops_on_its_boundary_to_the_frame() {
    for case in CASES {
        let what = case.what;
        let (engine, out) = play_case(case);
        for change in case.changes {
            match *change {
                Change::At(from, level, at) => {
                    assert_eq!(changes(&out, from, level), at.unwrap_or(out.len()), "{what}: {level} from {from}");
                }
                Change::Near(from, level, at) => {
                    let got = changes(&out, from, level);
                    assert!(got.abs_diff(at) <= 1, "{what}: {level} from {from} to {got}, not {at}");
                }
                Change::AtLeast(from, level, at) => {
                    assert!(changes(&out, from, level) >= at, "{what}: {level} from {from} to {at} at least");
                }
            }
        }
        if let Some((playing, since, phase)) = case.state {
            let state = engine.shared().launch(PART).unwrap();
            assert_eq!(state.playing, playing, "{what}: what plays");
            if let Some(since) = since {
                assert_close!(state.since, since, 1e-6, "{what}: since");
            }
            if let Some(phase) = phase {
                assert!((state.phase - phase).abs() < 1e-6, "{what}: the phase {} against {phase}", state.phase);
            }
        }
    }
}

#[test]
fn boundaries_follow_bars_and_the_signature() {
    let map = TempoMap::constant(120.0, 4, 4);
    assert_close!(Quantize::Bars(1).next(&map, 4.0), 4.0, 1e-6);
    assert_close!(Quantize::Bars(1).next(&map, 4.01), 8.0, 1e-6);
    assert_close!(Quantize::Bars(2).next(&map, 4.1), 8.0, 1e-6);
    assert_close!(Quantize::Bars(4).next(&map, 0.5), 16.0, 1e-6);
    assert_close!(Quantize::Grid(0.25).next(&map, 1.1), 1.25, 1e-6);
    assert_close!(Quantize::Beat.next(&map, 1.1), 2.0, 1e-6);
    assert_close!(Quantize::Off.next(&map, 1.1), 1.1, 1e-6);
    // In 6/8 a beat is an eighth, and a bar three quarter notes.
    let map = TempoMap::new(
        &[TempoPoint {
            beat: 0.0,
            bpm: 120.0,
            ramp: false,
        }],
        &[paw_types::SigPoint {
            beat: 0.0,
            num: 6,
            den: 8,
        }],
    );
    assert_close!(Quantize::Beat.next(&map, 1.1), 1.5, 1e-6);
    assert_close!(Quantize::Bars(1).next(&map, 1.1), 3.0, 1e-6);
    // A grid does not run past the bar's end.
    assert_close!(Quantize::Grid(2.0).next(&map, 2.5), 3.0, 1e-6);
}
