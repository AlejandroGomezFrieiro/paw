//! The slices of audio clips, measured on a job.
#![expect(clippy::cast_possible_truncation, reason = "the samples of a test sound are inside the range of f32")]

use std::path::{Path, PathBuf};

use paw_engine::Registry;
use paw_engine::backend::BackendChoice;

use super::*;
use crate::doorbell::Waiter;
use crate::document::{ClipOpts, PartOpts};

/// Two seconds of silence with a tone at 0.5 s and at 1.25 s, each 0.2 s
/// long with a fade out of 20 ms, the second 30 dB down.
fn bursts(dir: &Path) -> PathBuf {
    let wav = dir.join("bursts.wav");
    let mut w = paw_engine::wav::Writer::create(&wav, 48_000, paw_engine::wav::WavFormat::Int16).unwrap();
    for i in 0..96_000u32 {
        let (level, from) = match i {
            24_000..33_600 => (0.5, 24_000),
            60_000..69_600 => (0.5 * 10f64.powf(-30.0 / 20.0), 60_000),
            _ => (0.0, 0u32),
        };
        let fade = (f64::from((from + 9_600).saturating_sub(i)) / 960.0).min(1.0);
        let sample = (level * fade * (std::f64::consts::TAU * 440.0 * f64::from(i) / 48_000.0).sin()) as f32;
        w.write(sample).unwrap();
        w.write(sample).unwrap();
    }
    w.finish().unwrap();
    wav
}

/// A session whose jobs wait for the turn, with a clip of `file` at beat
/// 2 that plays it from 0.25 s for three beats. With `apart`, the file is
/// decoded apart, as a long file is, and the kernel thread holds none of it.
fn session(waiter: &Waiter, file: &Path, apart: bool) -> (Session, Id) {
    let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
    session.set_doorbell(waiter.doorbell().clone(), crate::jobs::Mode::Stepped);
    if apart {
        session.sounds.audio.decode_apart_past(0.0);
    }
    let part = session.doc.part_add(PartOpts::default()).unwrap();
    let opts = ClipOpts { file: Some(file.to_path_buf()), start: 2.0, offset: 0.25, length: Some(3.0), ..ClipOpts::default() };
    let id = session.clip_add(part, opts).unwrap();
    session.checkpoint();
    (session, id)
}

#[test]
fn the_slices_of_a_clip_come_from_one_job_for_its_file_in_beats_of_the_clip() {
    let dir = tempfile::tempdir().unwrap();
    let waiter = Waiter::new().unwrap();
    let (mut session, id) = session(&waiter, &bursts(dir.path()), false);

    let asked = session.clip_slices(id, 0.5).unwrap();
    assert!(asked.measuring && asked.slices.is_empty(), "the first ask starts the job: {asked:?}");
    assert_eq!(session.in_flight(session.clock.now), [("onsets", 1)]);
    session.clip_slices(id, 0.5).unwrap();
    assert_eq!(session.in_flight(session.clock.now), [("onsets", 1)], "one job for each file");

    session.jobs().clone().run_queued();
    session.idle();

    assert!(session.doc.events.iter().any(|e| matches!(e.event, E::Changed(_))), "the views draw again");
    let found = session.clip_slices(id, 0.5).unwrap();
    let expected = [(0.5, 0.9, false), (2.0, 2.4, true)];
    assert_eq!(found.slices.len(), expected.len(), "{found:?}");
    for (slice, (from, to, quiet)) in found.slices.iter().zip(expected) {
        assert!(
            (slice.from - from).abs() < 0.005 && (slice.to - to).abs() < 0.02 && slice.quiet == quiet,
            "each burst from its start to the silence after it, within a block, the clip starting 0.25 s into the file, the second quiet: {found:?}"
        );
    }
    assert_eq!(session.sounds.audio.on_kernel.decodes, 1, "the kernel thread decoded the short file once, when the clip came");
}

#[test]
fn the_slices_of_a_file_that_is_decoded_apart_are_measured_on_a_job_and_the_kernel_thread_decodes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let waiter = Waiter::new().unwrap();
    let (mut session, id) = session(&waiter, &bursts(dir.path()), true);

    assert!(session.clip_slices(id, 0.5).unwrap().measuring);
    let mut found = ClipSlices::default();
    for _ in 0..4 {
        session.jobs().clone().run_queued();
        session.idle();
        found = session.clip_slices(id, 0.5).unwrap();
        if !found.measuring {
            break;
        }
    }

    assert!(session.doc.events.iter().any(|e| matches!(e.event, E::Changed(_))), "the views draw again");
    assert_eq!(found.slices.len(), 2, "{found:?}");
    assert_eq!(session.sounds.audio.on_kernel.decodes, 0, "the kernel thread decoded nothing");
}

#[test]
fn a_looped_clip_has_no_slices_and_a_midi_clip_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let waiter = Waiter::new().unwrap();
    let (mut session, id) = session(&waiter, &bursts(dir.path()), false);
    session.doc.edit(|p| {
        let clip = p.clip_mut(id).unwrap();
        clip.looped = true;
        clip.loop_length = Some(1.0);
        Ok(())
    }).unwrap();

    let looped = session.clip_slices(id, 0.5).unwrap();

    assert!(!looped.measuring && looped.slices.is_empty(), "{looped:?}");
    assert!(session.clip_slices(id, 1.5).is_err(), "a sensitivity past 1");
}
