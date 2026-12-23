//! What the meter of a strip reads in each mode of `StripMeter`.

use std::sync::Arc;

use paw_engine::{
    AudioData, AudioRegion, ClipSet, Engine, EngineHandle, Msg, PartRt, PartSlot, SchedEntry, Schedule,
    StripMeter, gain_to_db,
};

use crate::common::{SR, send};

/// The sample rate of the sine, the same as [`SR`]: one second of frames.
const RATE: u16 = 48_000;

/// One second of a 997 Hz sine at `peak`, on both channels.
fn sine(peak: f32) -> Arc<AudioData> {
    let step = std::f32::consts::TAU * 997.0 / f32::from(RATE);
    let frames: Vec<f32> = (0..RATE).map(|i| peak * (step * f32::from(i)).sin()).collect();
    Arc::new(AudioData { sample_rate: u32::from(RATE), channels: [frames.clone().into(), frames.into()] })
}

/// One part that plays `data` for 4 beats at 120 BPM, with its meter in `mode`.
fn engine(data: Arc<AudioData>, mode: StripMeter) -> (Engine, EngineHandle) {
    let (engine, mut handle) = Engine::new(SR).unwrap();
    let mut clips = ClipSet::default();
    clips.audio.push(AudioRegion {
        start: 0.0,
        end: 4.0,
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
    });
    let entries = vec![SchedEntry::new(PartSlot(1), PartSlot::MASTER), SchedEntry::new(PartSlot::MASTER, PartSlot::NONE)];
    for msg in [
        Msg::InsertPart { slot: PartSlot(1), part: PartRt::new() },
        Msg::SetClips { part: PartSlot(1), clips: Box::new(clips) },
        Msg::SetSchedule(Box::new(Schedule::new(entries, 0))),
        Msg::SetStripMeter(mode),
        Msg::SetTempo(120.0),
        Msg::Seek(0.0),
        Msg::Play,
    ] {
        send(&mut handle, msg);
    }
    (engine, handle)
}

fn db((left, right): (f32, f32)) -> [f64; 2] {
    [gain_to_db(left), gain_to_db(right)]
}

#[test]
fn each_mode_of_the_strip_meter_reads_a_sine_at_minus_12_dbfs_over_its_held_peak() {
    let rows = [(StripMeter::Peak, -12.0), (StripMeter::Rms, -15.0), (StripMeter::Lufs, -12.0)];
    for (mode, want) in rows {
        let (mut engine, handle) = engine(sine(paw_engine::db_to_gain(-12.0)), mode);
        let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
        for _ in 0..150 {
            engine.process(&mut left, &mut right);
        }
        for (ch, got) in db(handle.shared.meter(PartSlot(1))).into_iter().enumerate() {
            assert!((got - want).abs() < 0.1, "{mode:?}: channel {ch} reads {got} dB, not {want}");
        }
        for (ch, got) in db(handle.shared.peak(PartSlot(1))).into_iter().enumerate() {
            assert!((got - -12.0).abs() < 0.1, "{mode:?}: the peak of channel {ch} is {got} dB");
        }
    }
}

#[test]
fn the_peak_before_the_fader_reads_the_sound_of_a_part_that_its_fader_or_its_mute_turns_down() {
    let rows = [(0.03, false, -41.0), (1.0, true, -100.0)];
    for (gain, mute, after) in rows {
        let (mut engine, mut handle) = engine(sine(paw_engine::db_to_gain(-12.0)), StripMeter::Peak);
        send(&mut handle, Msg::SetMix { slot: PartSlot(1), gain, pan: 0.0, mute, quiet: false, mono: false });
        let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
        for _ in 0..150 {
            engine.process(&mut left, &mut right);
        }
        let before = gain_to_db(handle.shared.take_pre_fader_peak(PartSlot(1)));
        assert!((before - -12.0).abs() < 0.1, "gain {gain}, mute {mute}: before the fader {before} dB");
        let got = db(handle.shared.peak(PartSlot(1)))[0];
        assert!(got < after, "gain {gain}, mute {mute}: after the fader {got} dB");
    }
}

#[test]
fn the_peak_before_the_fader_ends_with_the_sound_and_does_not_fall_as_a_meter() {
    let (mut engine, handle) = engine(sine(1.0), StripMeter::Peak);
    let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
    for _ in 0..190 {
        let _ = handle.shared.take_pre_fader_peak(PartSlot(1));
        engine.process(&mut left, &mut right);
    }
    let (held, _) = handle.shared.peak(PartSlot(1));
    assert!(held > 0.5, "the meter after the fader still falls: {held}");
    assert_eq!(handle.shared.take_pre_fader_peak(PartSlot(1)), 0.0, "the sound ended at block 188");
}

#[test]
fn the_peak_before_the_fader_is_of_the_whole_block_when_a_loop_cuts_it() {
    let sound = sine(1.0);
    let late: Vec<f32> = sound.channels[0].iter().enumerate().map(|(frame, sample)| if frame < 24_000 { 0.0 } else { *sample }).collect();
    let (mut engine, mut handle) = engine(Arc::new(AudioData { sample_rate: sound.sample_rate, channels: [late.clone().into(), late.into()] }), StripMeter::Peak);
    send(&mut handle, Msg::SetLoop { enabled: true, start: 0.0, end: 1.5 });
    let (mut left, mut right) = (vec![0.0; 256], vec![0.0; 256]);
    let peaks: Vec<f32> = (0..142)
        .map(|_| {
            engine.process(&mut left, &mut right);
            handle.shared.take_pre_fader_peak(PartSlot(1))
        })
        .collect();
    assert!(peaks[140] > 0.5, "the block whose first 160 frames sound: {}", peaks[140]);
    assert_eq!(peaks[141], 0.0, "the loop starts in silence");
}
