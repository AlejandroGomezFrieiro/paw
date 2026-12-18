//! The sound of a clip's file outside the clip (`Session::hidden_peaks`).

use std::path::{Path, PathBuf};

use paw_engine::Registry;
use paw_engine::backend::BackendChoice;

use super::*;
use crate::document::{ClipOpts, PartOpts};
use crate::model::{Factor, WarpMarker};

/// Two seconds of sound: the first at a quarter of full scale, the second
/// at three quarters.
fn two_levels(dir: &Path) -> PathBuf {
    let wav = dir.join("two.wav");
    let mut w = paw_engine::wav::Writer::create(&wav, 48_000, paw_engine::wav::WavFormat::Int16).unwrap();
    for i in 0..96_000 {
        let level = if i < 48_000 { 0.25 } else { 0.75 };
        w.write(level).unwrap();
        w.write(level).unwrap();
    }
    w.finish().unwrap();
    wav
}

/// A session at 120 BPM with a clip of `file` at beat `start`, one beat
/// long, that plays its file from `offset` seconds.
fn with_clip(file: &Path, start: f64, offset: f64) -> (Session, Id) {
    let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
    let part = session.doc.part_add(PartOpts::default()).unwrap();
    let opts = ClipOpts { file: Some(file.to_path_buf()), start, offset, length: Some(1.0), ..ClipOpts::default() };
    let id = session.clip_add(part, opts).unwrap();
    session.checkpoint();
    (session, id)
}

/// The highest sample of each column, to two places.
fn highs(peaks: &[[f32; 3]]) -> Vec<f32> {
    peaks.iter().map(|p| (p[1] * 100.0).round() / 100.0).collect()
}

#[test]
fn the_hidden_sound_is_the_file_before_and_after_the_clip_at_the_gain_of_the_clip() {
    let dir = tempfile::tempdir().unwrap();
    let file = two_levels(dir.path());
    let rows: [(&str, f64, f32); 3] = [
        ("a clip at beat 4 that plays the second second", 4.0, 1.0),
        ("a clip at beat 0 whose offset is before the song starts", 0.0, 1.0),
        ("the clip at -8 dB", 4.0, 0.4),
    ];
    for (what, start, gain) in rows {
        let (mut session, id) = with_clip(&file, start, 1.0);
        session.doc.edit(|p| {
            if let ClipContent::Audio { gain: db, .. } = &mut p.clip_mut(id).unwrap().content {
                *db = 20.0 * f64::from(gain).log10();
            }
            Ok(())
        }).unwrap();

        let peaks = session.hidden_peaks(id, 4, -2.0, 2.0).unwrap().expect("a plain clip");

        assert_eq!(highs(&peaks), [0.25, 0.25, 0.75, 0.75].map(|level| (level * gain * 100.0).round() / 100.0), "{what}");
    }
}

#[test]
fn a_clip_that_stretches_warps_or_loops_its_file_has_no_hidden_sound() {
    let dir = tempfile::tempdir().unwrap();
    let file = two_levels(dir.path());
    type Change = fn(&mut Clip);
    let changes: [(&str, Change); 3] = [
        ("stretched", |clip| clip.stretch = Factor(2.0)),
        ("warped", |clip| clip.warp = vec![WarpMarker { source: 1.2, target: 1.3 }]),
        ("looped", |clip| {
            clip.looped = true;
            clip.loop_length = Some(0.5);
        }),
    ];
    for (what, change) in changes {
        let (mut session, id) = with_clip(&file, 4.0, 1.0);
        session.doc.edit(|p| {
            change(p.clip_mut(id).unwrap());
            Ok(())
        }).unwrap();

        assert!(session.hidden_peaks(id, 4, -2.0, 2.0).unwrap().is_none(), "{what}");
    }
}

#[test]
fn the_hidden_sound_of_a_file_that_is_not_held_decodes_nothing_on_the_kernel_thread() {
    let dir = tempfile::tempdir().unwrap();
    let file = two_levels(dir.path());
    let (mut session, id) = with_clip(&file, 4.0, 1.0);
    std::fs::remove_file(&file).unwrap();
    session.sounds.audio.forget(&file);
    let before = session.sounds.audio.on_kernel.decodes;

    let hidden = session.hidden_peaks(id, 4, -2.0, 2.0).unwrap();

    assert!(hidden.is_none(), "{hidden:?}");
    assert_eq!(session.sounds.audio.on_kernel.decodes, before, "no decode on the kernel thread");
}
