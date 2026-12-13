//! What a take writes when the disk falls behind: silence for exactly the
//! frames that a full ring lost, and every other sample on its frame.
#![expect(clippy::cast_precision_loss, reason = "a frame count far under 2^24 is exact in f32")]

use std::ops::Range;
use std::path::Path;
use std::sync::Arc;

use paw_engine::record::{AudioCapture, Take, TakeShared, WriterFaults, WriterInput, Written, audio_capture, spawn_writer};
use paw_engine::{Engine, EngineHandle, Msg};

use crate::common::{SR, send};

const BLOCK: usize = 512;

/// The input of engine frame `f`: `f + 1` on channel 0 and `-(f + 1)` on
/// channel 1, so that each sample names the frame it was played on.
fn play_ramp(engine: &mut Engine, frames: usize) {
    let mut done = 0;
    while done < frames {
        let n = BLOCK.min(frames - done);
        let input: Vec<f32> = (done..done + n).flat_map(|f| [(f + 1) as f32, -((f + 1) as f32)]).collect();
        let (mut left, mut right) = (vec![0.0f32; n], vec![0.0f32; n]);
        engine.process_input(&input, 2, &mut left, &mut right);
        done += n;
    }
}

/// Record `captures` while the engine plays `frames` frames of the ramp
/// with `setup` sent first, then let the writers write: what each wrote,
/// and its samples, frame by frame.
fn record(captures: Vec<(AudioCapture, WriterInput)>, setup: Option<Msg>, punch: Option<(f64, f64)>, frames: usize) -> Vec<(Written, Vec<Vec<f32>>)> {
    let (mut engine, mut handle) = Engine::new(SR).unwrap();
    let dir = tempfile::tempdir().unwrap();
    let shared = Arc::new(TakeShared::default());
    let (midi_tx, _midi_rx) = rtrb::RingBuffer::new(64);
    let (wraps_tx, _wraps_rx) = rtrb::RingBuffer::new(64);
    let channels: Vec<u16> = captures.iter().map(|(capture, _)| u16::try_from(capture.channels).unwrap()).collect();
    let (captures, inputs): (Vec<_>, Vec<_>) = captures.into_iter().unzip();
    let mut take = Take::new(captures, midi_tx, shared.clone(), wraps_tx);
    take.punch = punch;
    if let Some(msg) = setup {
        send(&mut handle, msg);
    }
    send(&mut handle, Msg::SetTake(Some(Box::new(take))));
    send(&mut handle, Msg::Play);
    play_ramp(&mut engine, frames);
    close(&mut engine, &mut handle);
    inputs
        .into_iter()
        .zip(channels)
        .enumerate()
        .map(|(i, (input, channels))| {
            let path = dir.path().join(format!("{i}.wav"));
            let writer = spawn_writer(&path, 48000, channels, input, shared.clone(), WriterFaults::default()).unwrap();
            (writer.join().unwrap(), frames_of(&path, usize::from(channels)))
        })
        .collect()
}

fn close(engine: &mut Engine, handle: &mut EngineHandle) {
    send(handle, Msg::SetTake(None));
    let (mut left, mut right) = ([0.0f32; 1], [0.0f32; 1]);
    engine.process_input(&[0.0, 0.0], 2, &mut left, &mut right);
}

fn frames_of(path: &Path, channels: usize) -> Vec<Vec<f32>> {
    let bytes = std::fs::read(path).unwrap();
    let samples: Vec<f32> = bytes[44..].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    samples.chunks_exact(channels).map(<[f32]>::to_vec).collect()
}

/// Each frame `f` of the file holds what the input played on its frame
/// `f + offset`, or silence inside `gaps`.
fn assert_on_their_frames(frames: &[Vec<f32>], offset: usize, gaps: &[Range<u64>], what: &str) {
    for (f, samples) in frames.iter().enumerate() {
        let silent = gaps.iter().any(|gap| gap.contains(&(f as u64)));
        let played = (f + offset + 1) as f32;
        let want: Vec<f32> = [played, -played].into_iter().take(samples.len()).map(|s| if silent { 0.0 } else { s }).collect();
        assert_eq!(*samples, want, "frame {f} of the file: {what}");
    }
}

#[test]
fn a_full_ring_on_one_of_two_inputs_keeps_its_later_samples_on_their_frames() {
    let (mut mono, mono_input) = audio_capture(0, 1, 1 << 16);
    mono.forced_full = Some((5000, 9000));
    let stereo = audio_capture(0, 2, 1 << 16);
    let written = record(vec![(mono, mono_input), stereo], None, None, 40 * BLOCK);
    let (mono, mono_frames) = &written[0];
    let lost = 9 * BLOCK as u64..18 * BLOCK as u64;
    assert_eq!(mono.gaps, std::slice::from_ref(&lost), "the blocks that touch the full stretch are silence");
    assert_eq!(mono_frames.len(), 40 * BLOCK, "and the file is as long as the take");
    assert_on_their_frames(mono_frames, 0, std::slice::from_ref(&lost), "the input that fell behind");
    let (stereo, stereo_frames) = &written[1];
    assert!(stereo.gaps.is_empty(), "the other input lost nothing");
    assert_eq!(stereo_frames.len(), 40 * BLOCK);
    assert_on_their_frames(stereo_frames, 0, &[], "the input that kept up is the signal played");
}

/// A take that loses frames at a boundary: what plays, what counts as a
/// full ring, and what the file then has.
struct Boundary {
    what: &'static str,
    looped: bool,
    punch: Option<(f64, f64)>,
    forced_full: (u64, u64),
    played: usize,
    /// The input frame of the first frame of the file.
    offset: usize,
    lost: Range<u64>,
    length: usize,
}

#[test]
fn a_gap_at_a_loop_or_punch_boundary_is_cut_where_the_blocks_are() {
    let beat = 24000;
    let rows = [
        Boundary { what: "over the wrap of the loop", looped: true, punch: None, forced_full: (beat - 200, beat + 200), played: 30000, offset: 0, lost: 23552..24576, length: 30000 },
        Boundary { what: "at the punch in", looped: false, punch: Some((1.0, 2.5)), forced_full: (0, 1), played: 64000, offset: 24000, lost: 0..64, length: 36000 },
        Boundary { what: "at the punch out", looped: false, punch: Some((1.0, 2.5)), forced_full: (35950, 36000), played: 64000, offset: 24000, lost: 35904..36000, length: 36000 },
    ];
    for row in rows {
        let (mut capture, input) = audio_capture(0, 1, 1 << 17);
        capture.forced_full = Some(row.forced_full);
        let setup = row.looped.then_some(Msg::SetLoop { enabled: true, start: 0.0, end: 1.0 });
        let written = record(vec![(capture, input)], setup, row.punch, row.played);
        let (written, frames) = &written[0];
        assert_eq!(written.gaps, std::slice::from_ref(&row.lost), "{}", row.what);
        assert_eq!(frames.len(), row.length, "the file is as long as the take: {}", row.what);
        assert_on_their_frames(frames, row.offset, std::slice::from_ref(&row.lost), row.what);
    }
}
