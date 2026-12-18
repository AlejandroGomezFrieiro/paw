//! The onsets of each sound file, measured once on a job at sensitivity 1
//! (`paw_measure::OnsetFinder`), and the slices made of them with the
//! overview of the file (`paw_measure::slices`), by sensitivity. A view
//! that draws the slices or a key that moves over them reads what is kept
//! here, and the kernel thread never measures.

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use anyhow::Result;
use paw_engine::AudioData;
use paw_measure::{BlockLevels, Onset, OnsetFinder, Slice};

use super::audio::{Ask, AudioCache};
use crate::jobs::Handle;
use crate::model::SourceHash;

/// What is known of the onsets of one file.
pub(crate) enum FileOnsets {
    /// A job measures them.
    Measuring(Handle<Result<Vec<Onset>>>),
    /// The onsets, and the slices made of them, by the bits of the
    /// sensitivity.
    Found { onsets: Vec<Onset>, slices: HashMap<u64, Arc<Vec<Slice>>> },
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

/// Measure the onsets of the file at `path` at sensitivity 1: its sound
/// as `decoded` holds it, else decoded here into memory, on the thread of
/// the job. The decode does not write the disk store: a decode apart of the
/// same file may write it at the same time.
pub(crate) fn measure(path: &Path, decoded: Option<Arc<AudioData>>) -> Result<Vec<Onset>> {
    let data = match decoded {
        Some(data) => data,
        None => AudioData::load(path)?,
    };
    let mut finder = OnsetFinder::new(f64::from(data.sample_rate));
    let [left, right] = &data.channels;
    finder.push(left, right);
    Ok(finder.finish(1.0))
}

impl AudioCache {
    /// The slices of the file at `path` at `sensitivity`, made of its
    /// onsets and its overview once for each sensitivity.
    pub(crate) fn slices(&mut self, path: &Path, source: Option<SourceHash>, ask: Ask, sensitivity: f64) -> Result<Sliced> {
        let key = sensitivity.to_bits();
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
        let made = Arc::new(paw_measure::slices(onsets, &BlockLevels { levels: &levels, block: summary.block_seconds() }, sensitivity));
        slices.insert(key, made.clone());
        Ok(Sliced::Found(made))
    }
}
