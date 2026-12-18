//! The onsets of each sound file, measured once on a job at sensitivity 1
//! (`paw_measure::OnsetFinder`), and the slices made of them with the
//! overview of the file (`paw_measure::slices`), by sensitivity. A view
//! that draws the slices or a key that moves over them reads what is kept
//! here, and the kernel thread never measures.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::{Context, Result};
use paw_engine::AudioData;
use paw_engine::clip::RELEASE_FRAMES;
use paw_measure::{BlockLevels, Onset, OnsetFinder, Slice};

use super::audio::{Ask, AudioCache};
use crate::jobs::Handle;
use crate::model::SourceHash;

/// What is known of the onsets of one file.
pub(crate) enum FileOnsets {
    /// A job measures them.
    Measuring(Handle<Result<Vec<Onset>>>),
    /// The onsets, and the slices made of them, by the sensitivity in
    /// hundredths.
    Found { onsets: Vec<Onset>, slices: HashMap<u8, Arc<Vec<Slice>>> },
    /// The file could not be measured.
    Failed,
}

/// The slices of a file, or that they are not known yet.
pub(crate) enum Sliced {
    Found(Arc<Vec<Slice>>),
    /// The onsets are measured, or the overview made, apart.
    Measuring,
    /// No job was asked for the file yet.
    Unknown,
    Failed,
}

/// Measure the onsets of the file at `path` at sensitivity 1, on the
/// thread of the job: from its sound as `decoded` holds it, a page of the
/// disk at a time, else decoded here block by block. Either way the job
/// holds a bounded amount of sound for a file of any length, and it does
/// not write the disk store, that a decode apart of the same file may
/// write at the same time.
pub(crate) fn measure(path: &Path, decoded: Option<Arc<AudioData>>) -> Result<Vec<Onset>> {
    let Some(data) = decoded else {
        let mut finder = None;
        AudioData::decode_blocks(path, |rate, left, right| {
            finder.get_or_insert_with(|| OnsetFinder::new(f64::from(rate))).push(left, right);
            Ok(())
        })?;
        return finder.map(|finder| finder.finish(1.0)).context("the file holds no audio");
    };
    let mut finder = OnsetFinder::new(f64::from(data.sample_rate));
    let [left, right] = &data.channels;
    let frames = left.len().min(right.len());
    let mut at = 0;
    while at < frames {
        let to = (at + RELEASE_FRAMES).min(frames);
        finder.push(&left[at..to], &right[at..to]);
        data.release_past(at, to);
        at = to;
    }
    Ok(finder.finish(1.0))
}

impl AudioCache {
    /// The slices of the file at `path` at `sensitivity` (0 to 1), rounded
    /// to a hundredth, made of its onsets and its overview once for each
    /// such sensitivity: at most 101 lists for a file.
    pub(crate) fn slices(&mut self, path: &Path, source: Option<SourceHash>, ask: Ask, sensitivity: f64) -> Result<Sliced> {
        let key = hundredths(sensitivity);
        match self.onsets.get(path) {
            None => return Ok(Sliced::Unknown),
            Some(FileOnsets::Measuring(_)) => return Ok(Sliced::Measuring),
            Some(FileOnsets::Failed) => return Ok(Sliced::Failed),
            Some(FileOnsets::Found { slices, .. }) => {
                if let Some(kept) = slices.get(&key) {
                    return Ok(Sliced::Found(kept.clone()));
                }
            }
        }
        let Some(summary) = self.summary(path, source, ask)? else {
            return Ok(Sliced::Measuring);
        };
        let Some(FileOnsets::Found { onsets, slices }) = self.onsets.get_mut(path) else {
            return Ok(Sliced::Measuring);
        };
        let levels = summary.levels();
        let made = Arc::new(paw_measure::slices(onsets, &BlockLevels { levels: &levels, block: summary.block_seconds() }, f64::from(key) / 100.0));
        slices.insert(key, made.clone());
        Ok(Sliced::Found(made))
    }
}

/// A sensitivity from 0 to 1 in hundredths.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "the value is clamped to 0 to 100 first")]
fn hundredths(sensitivity: f64) -> u8 {
    (sensitivity.clamp(0.0, 1.0) * 100.0).round() as u8
}
