//! The work of a normalize: the loudest sample that a clip plays, found on
//! a thread of its own.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use anyhow::{Result, bail};
use paw_engine::{AudioData, DiskStore};

use crate::model::AudioEdit;

/// What the thread of a normalize reads: the decoded sound when the cache
/// holds it, else the file to decode.
pub(in crate::session) struct PeakInput {
    pub decoded: Option<Arc<AudioData>>,
    pub file: PathBuf,
    pub store: Option<DiskStore>,
    pub edits: Vec<AudioEdit>,
    pub offset: f64,
    pub seconds: f64,
}

impl PeakInput {
    /// The loudest sample that the clip plays; `cancel` stops the work
    /// after the decode.
    ///
    /// # Errors
    ///
    /// The file cannot be decoded, or the work was stopped.
    pub(in crate::session) fn peak(self, cancel: &AtomicBool) -> Result<f32> {
        let data = match self.decoded {
            Some(data) => data,
            None => AudioData::load_with(&self.file, self.store.as_ref())?,
        };
        if cancel.load(Relaxed) {
            bail!("cancelled");
        }
        Ok(played_peak(&data, &self.edits, self.offset, self.seconds))
    }
}

/// The loudest finite sample of `seconds` of a sound from `offset`, after
/// the edit list.
fn played_peak(data: &AudioData, edits: &[AudioEdit], offset: f64, seconds: f64) -> f32 {
    let edited;
    let data = if edits.is_empty() {
        data
    } else {
        edited = crate::stretched::edited_sound(data, edits);
        &edited
    };
    let rate = f64::from(data.sample_rate);
    let from = frames_in(offset, rate);
    let frames = frames_in(seconds, rate);
    data.channels
        .iter()
        .flat_map(|channel| channel.iter().skip(from).take(frames))
        .fold(0f32, |m, s| if s.is_finite() { m.max(s.abs()) } else { m })
}

/// The frames in `seconds` at `rate`, rounded: none for a time that is
/// not a number or is below 0.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a whole number from 0; `as` saturates past the range of usize")]
fn frames_in(seconds: f64, rate: f64) -> usize {
    let frames = (seconds * rate).round();
    if frames > 0.0 { frames as usize } else { 0 }
}
