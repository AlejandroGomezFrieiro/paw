//! What the meter of a strip reads in each mode of `StripMeter`.

use std::sync::Arc;

use paw_engine::{
    AudioData, AudioRegion, ClipSet, Engine, EngineHandle, Msg, PartRt, PartSlot, SchedEntry, Schedule,
    StripMeter, gain_to_db,
};

use crate::common::{SR, send};

/// One second of a 997 Hz sine at `peak`, on both channels.
fn sine(peak: f32) -> Arc<AudioData> {
    let frames: Vec<f32> = (0..SR as usize)
        .map(|i| peak * (std::f64::consts::TAU * 997.0 * i as f64 / SR).sin() as f32)
        .collect();
    Arc::new(AudioData { sample_rate: SR as u32, channels: [frames.clone().into(), frames.into()] })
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
fn a_sine_at_minus_12_dbfs_reads_its_peak_rms_or_loudness_and_holds_its_peak() {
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
