//! Slices: the pieces of a sound that a musician hears as one hit or one
//! note, from its onsets ([`crate::Onset`]) and the level of each short
//! block of it.
//!
//! A slice starts at the foot of an onset that the sensitivity keeps, or
//! where sound starts after a silence. It ends at the next slice or where
//! a silence starts. A silence is a run of blocks, [`GAP_SECONDS`] long at
//! least, more than [`SILENCE_DB`] under the loud level of the sound: the
//! level of its loudest block. A slice whose loudest block is more than
//! [`QUIET_DB`] under the loud level is quiet. A foot in a silence, such as
//! the click of a sound that stops at once, moves to the end of the
//! silence. Two starts closer than
//! [`GAP_SECONDS`] are one: the foot of an onset stays, as it is found to
//! the sample and a start of sound only to the block, else the earlier.
#![expect(
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::cast_sign_loss,
    reason = "counts of blocks and levels of sound are far inside the range of each type"
)]

use serde::Serialize;

use crate::Onset;

/// How far under the loud level a silence is.
const SILENCE_DB: f64 = 45.0;
/// How far under the loud level a quiet slice is.
const QUIET_DB: f64 = 24.0;
/// The shortest silence, and the least time between two starts.
const GAP_SECONDS: f64 = 0.03;

/// One slice, in seconds from the start of the sound.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Slice {
    pub from: f64,
    pub to: f64,
    pub quiet: bool,
}

/// The level of a sound: the root mean square of each block of `block`
/// seconds, in order.
pub struct BlockLevels<'a> {
    pub levels: &'a [f32],
    pub block: f64,
}

impl BlockLevels<'_> {
    fn seconds(&self) -> f64 {
        self.levels.len() as f64 * self.block
    }

    fn block_at(&self, seconds: f64) -> usize {
        ((seconds / self.block).floor().max(0.0) as usize).min(self.levels.len())
    }

    /// The stretches of silence under `floor`, in seconds, each
    /// [`GAP_SECONDS`] long at least.
    fn silences(&self, floor: f32) -> Vec<(f64, f64)> {
        let mut out = Vec::new();
        let mut run: Option<usize> = None;
        for (at, level) in self.levels.iter().chain(std::iter::once(&f32::INFINITY)).enumerate() {
            match (run, *level < floor) {
                (None, true) => run = Some(at),
                (Some(from), false) => {
                    let (from, to) = (from as f64 * self.block, at as f64 * self.block);
                    if to - from >= GAP_SECONDS {
                        out.push((from, to.min(self.seconds())));
                    }
                    run = None;
                }
                _ => {}
            }
        }
        out
    }

    /// The level of the loudest block from `from` to `to` seconds.
    fn loudest(&self, from: f64, to: f64) -> f32 {
        let (first, last) = (self.block_at(from), self.block_at(to).max(self.block_at(from) + 1).min(self.levels.len()));
        self.levels.get(first..last).unwrap_or_default().iter().copied().fold(0.0, f32::max)
    }
}

/// A level `db` decibels under `level`.
fn under(level: f32, db: f64) -> f32 {
    (f64::from(level) * 10f64.powf(-db / 20.0)) as f32
}

/// The slices of a sound with `onsets`, measured at sensitivity 1, and the
/// levels of its blocks, at `sensitivity` (0 to 1): the onsets with a
/// strength of at least `10^(-3 * sensitivity)` start slices.
pub fn slices(onsets: &[Onset], levels: &BlockLevels<'_>, sensitivity: f64) -> Vec<Slice> {
    let loud = levels.levels.iter().copied().fold(0.0, f32::max);
    if loud <= 0.0 {
        return Vec::new();
    }
    let silences = levels.silences(under(loud, SILENCE_DB));
    let floor = 10f64.powf(-3.0 * sensitivity.clamp(0.0, 1.0));
    let out_of_silence = |at: f64| match silences.iter().find(|&&(from, to)| at >= from && at < to) {
        Some(&(_, to)) => (to < levels.seconds()).then_some((to, false)),
        None => Some((at, true)),
    };
    let feet = onsets.iter().filter(|onset| onset.strength >= floor).filter_map(|onset| out_of_silence(onset.foot.max(0.0)));
    let sound_starts = silences.iter().map(|&(_, to)| to).filter(|&to| to < levels.seconds());
    let starts_at_zero = levels.levels.first().is_some_and(|&first| first >= under(loud, SILENCE_DB));
    let mut found: Vec<(f64, bool)> =
        feet.chain(sound_starts.chain(starts_at_zero.then_some(0.0)).map(|at| (at, false))).collect();
    found.sort_by(|a, b| a.0.total_cmp(&b.0));
    found.dedup_by(|later, earlier| {
        let one = later.0 - earlier.0 < GAP_SECONDS;
        if one && later.1 && !earlier.1 {
            *earlier = *later;
        }
        one
    });
    let starts: Vec<f64> = found.into_iter().map(|(at, _)| at).collect();
    let quiet = under(loud, QUIET_DB);
    let end = levels.seconds();
    starts
        .iter()
        .enumerate()
        .filter_map(|(i, &from)| {
            let next = starts.get(i + 1).copied().unwrap_or(end);
            let silence = silences.iter().map(|&(at, _)| at).find(|&at| at > from).unwrap_or(end);
            let to = next.min(silence).min(end);
            (to > from).then(|| Slice { from, to, quiet: levels.loudest(from, to) < quiet })
        })
        .collect()
}

#[cfg(test)]
#[path = "slices_tests.rs"]
mod tests;
