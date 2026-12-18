//! The slices of an audio clip (`paw.api.clip_slices`): the slices of its
//! file (`sync/onsets.rs`) in the beats of the clip. The first ask for a
//! file starts the job that measures its onsets, and the kernel says
//! `changed` when the job ends, so that the views draw again.

use anyhow::{Context, Result, bail};
use serde::Serialize;

use super::Session;
use crate::clock::Agenda;
use crate::doorbell::Woken;
use crate::events::{KernelEvent as E, Nothing};
use crate::model::{ClipContent, Id};
use crate::sync::{FileOnsets, Sliced};
use crate::warp;

/// The slices of an audio clip, in beats from its start, in order. While
/// `measuring`, the onsets of its file are measured on a job, and the list
/// is empty.
#[derive(Debug, Default, Serialize, schemars::JsonSchema)]
pub(crate) struct ClipSlices {
    pub measuring: bool,
    pub slices: Vec<ClipSlice>,
}

/// One slice of a clip: where it starts and ends, in beats from the start
/// of the clip, and whether it is more than 24 dB under the loud level of
/// the file.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct ClipSlice {
    pub from: f64,
    pub to: f64,
    pub quiet: bool,
}

impl Session {
    /// The slices of the audio clip `id` at `sensitivity` (0 to 1): those of
    /// its file, where the clip plays them. A looped clip has none.
    pub(crate) fn clip_slices(&mut self, id: Id, sensitivity: f64) -> Result<ClipSlices> {
        if !(0.0..=1.0).contains(&sensitivity) {
            bail!("the sensitivity of the slices goes from 0 to 1, not {sensitivity}");
        }
        let clip = self.doc.project.need_clip(id)?.clone();
        let Some(ClipContent::Audio { file, offset, .. }) = clip.playable() else {
            bail!("clip {id} is not an audio clip; only audio clips have slices");
        };
        if clip.looped {
            return Ok(ClipSlices::default());
        }
        let (file, offset) = (file.clone(), *offset);
        let source = self.sounds.sources.record(&file).map(|r| r.hash);
        let ask = self.decode_ask();
        let found = match self.sounds.audio.slices(&file, source, ask, sensitivity)? {
            Sliced::Found(found) => found,
            Sliced::Failed => return Ok(ClipSlices::default()),
            Sliced::Measuring => return Ok(ClipSlices { measuring: true, slices: Vec::new() }),
            Sliced::Unknown => {
                self.measure_onsets(&file)?;
                return Ok(ClipSlices { measuring: true, slices: Vec::new() });
            }
        };
        let map = self.doc.project.tempo_map();
        let warp = warp::of(&clip, map).unwrap_or_else(|| warp::Warp::even(1.0));
        let start = map.seconds(clip.start) - warp.forward(offset);
        let beat = |seconds: f64| map.beat(start + warp.forward(seconds)) - clip.start;
        let slices = found
            .iter()
            .filter(|slice| slice.to > offset)
            .map(|slice| ClipSlice { from: beat(slice.from), to: beat(slice.to), quiet: slice.quiet })
            .take_while(|slice| slice.from < clip.length)
            .filter(|slice| slice.to > 0.0)
            .map(|slice| ClipSlice { from: slice.from.max(0.0), to: slice.to.min(clip.length), ..slice })
            .collect();
        Ok(ClipSlices { measuring: false, slices })
    }

    /// Start the job that measures the onsets of `file`.
    fn measure_onsets(&mut self, file: &std::path::Path) -> Result<()> {
        let path = file.to_path_buf();
        let decoded = self.sounds.audio.loaded(file);
        let store = self.sounds.audio.store.clone();
        let work = self
            .jobs()
            .submit(Woken::CLIP_JOBS, "onsets", move || crate::sync::measure_onsets(&path, decoded, store.as_ref()))
            .context("starting the job that measures the onsets of a file")?;
        self.sounds.audio.onsets.insert(file.to_path_buf(), FileOnsets::Measuring(work));
        Ok(())
    }

    /// Take in the onsets that the jobs measured. Gives true when a job
    /// ended: the views draw again.
    pub(super) fn poll_onsets(&mut self) -> bool {
        let mut ended = false;
        for kept in self.sounds.audio.onsets.values_mut() {
            let FileOnsets::Measuring(work) = kept else { continue };
            let Some(outcome) = work.take() else { continue };
            *kept = match outcome {
                Ok(Ok(onsets)) => FileOnsets::Found { onsets, slices: Default::default() },
                Ok(Err(error)) => {
                    tracing::debug!(target: "media", "the onsets of a file are not measured: {error:#}");
                    FileOnsets::Failed
                }
                Err(_) => FileOnsets::Failed,
            };
            ended = true;
        }
        if ended {
            self.doc.emit(E::Changed(Nothing {}));
        }
        ended
    }

    /// The jobs that measure onsets are in flight.
    pub(super) fn onsets_agenda(&self) -> Agenda {
        let running = self.sounds.audio.onsets.values().filter(|kept| matches!(kept, FileOnsets::Measuring(_))).count();
        Agenda { in_flight: u32::try_from(running).unwrap_or(u32::MAX), ..Agenda::default() }
    }
}

#[cfg(test)]
mod tests;
