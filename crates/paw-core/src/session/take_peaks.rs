//! The waveform of a take of an audio clip that does not play
//! (`paw.takes.peaks`): the file of the take, stretched in time as the
//! clip stretches its own file, and repeated as a looped clip repeats.
//! The take lanes of the arrange view and its painter draw it.

use std::path::Path;

use anyhow::Result;

use super::clip_time::Seconds;
use super::{ClipTime, Session, finite, sounds::Sounds};
use crate::model::{Clip, ClipContent, Id};
use crate::rows::{WindowTime, window_seconds};
use crate::sync::Ask;

/// The point of a stretch with no sound.
const SILENT: [f32; 3] = [0.0, 0.0, 0.0];

/// The most points of one repeat of a looped take.
const MOST_PER_REPEAT: f64 = 4096.0;

/// Two times of a file closer than this are one time.
const SAME_TIME: f64 = 1e-9;

/// What reads the sound of a file: `count` points over `seconds` from
/// `offset`, none for a file with no sound.
pub(super) trait Media {
    fn peaks(&mut self, file: &Path, offset: f64, seconds: f64, count: usize) -> Vec<[f32; 3]>;
}

/// The files that the sounds of the session hold, read as `ask` asks.
struct Files<'a> {
    sounds: &'a mut Sounds,
    ask: Ask,
}

impl Media for Files<'_> {
    fn peaks(&mut self, file: &Path, offset: f64, seconds: f64, count: usize) -> Vec<[f32; 3]> {
        file_peaks(self.sounds, file, (offset, seconds, count), self.ask).unwrap_or_default()
    }
}

/// `count` points of `seconds` of the sound file `file` from `offset`
/// (`paw.api.media_peaks`): none for no time.
///
/// # Errors
///
/// The file cannot be read.
pub(super) fn file_peaks(sounds: &mut Sounds, file: &Path, (offset, seconds, count): (f64, f64, usize), ask: Ask) -> Result<Vec<[f32; 3]>> {
    if seconds <= 0.0 || count == 0 {
        return Ok(Vec::new());
    }
    let source = sounds.sources.record(file).map(|record| record.hash);
    Ok(sounds.audio.peaks(file, source, offset.max(0.0), seconds, count, ask)?.to_vec())
}

/// A take of a clip as its waveform reads it: the clip's time, its own
/// offset in its file, its length and loop, and the sound of the take:
/// its file, where in it the take starts, and its gain in dB.
pub(super) struct Reading<'a> {
    pub time: ClipTime,
    pub clip_offset: f64,
    pub length: f64,
    pub looped: Option<(f64, f64)>,
    pub file: &'a Path,
    pub offset: f64,
    pub gain: f64,
}

/// The waveform of a take that `Reading` names, in the seconds of the
/// window, read through `media`.
pub(super) struct TakeWave<'a, M> {
    pub reading: &'a Reading<'a>,
    pub seconds: Seconds<'a>,
    pub media: &'a mut M,
}

impl<M: Media> TakeWave<'_, M> {
    /// `n` points across the beats `from` to `to` of the clip, each the
    /// sound that starts in its stretch of beats, and silence outside the
    /// clip, with the gain of the take.
    pub(super) fn peaks(&mut self, n: usize, (from, to): (f64, f64)) -> Vec<[f32; 3]> {
        if n == 0 || to <= from {
            return Vec::new();
        }
        let peaks = match self.reading.looped {
            Some(repeat) => self.repeated(repeat, n, (from, to)),
            None => self.stretched(n, (from, to)),
        };
        let gain = 10f64.powf(self.reading.gain / 20.0);
        #[expect(clippy::cast_possible_truncation, reason = "a level of a waveform")]
        peaks.into_iter().map(|point| point.map(|value| (f64::from(value) * gain) as f32)).collect()
    }

    /// The seconds of the file that `beats` beats from the beat `at` of the
    /// clip (its start when none) play.
    fn file_seconds(&self, beats: f64, at: Option<f64>) -> f64 {
        self.reading.time.file_seconds(self.seconds, beats, at)
    }

    /// The time of the file that plays `by` beats after the start of the clip.
    fn file_at(&self, by: f64) -> f64 {
        self.reading.time.file_at(self.seconds, by)
    }

    /// A looped take: one repeat of its file, read once at the resolution
    /// of the window, and for each point the place in the repeat that plays
    /// at its middle.
    fn repeated(&mut self, (loop_start, loop_length): (f64, f64), n: usize, (from, to): (f64, f64)) -> Vec<[f32; 3]> {
        let seconds = self.file_seconds(to - from, Some(self.reading.time.start + from));
        let period = self.file_seconds(loop_length, None);
        let lead = loop_start / loop_length * period;
        let count = whole((points(n) * period / seconds).ceil().clamp(1.0, MOST_PER_REPEAT));
        let repeat = self.sound(self.reading.offset + lead, period, count);
        if repeat.is_empty() {
            return Vec::new();
        }
        let width = (to - from) / points(n);
        (0..n)
            .map(|i| {
                let middle = from + (points(i) + 0.5) * width;
                if middle < 0.0 || middle > self.reading.length {
                    return SILENT;
                }
                let phase = (self.file_seconds(middle, None) - lead).rem_euclid(period) / period;
                repeat[whole((phase * points(repeat.len())).floor()).min(repeat.len() - 1)]
            })
            .collect()
    }

    /// A take that is not looped: silence outside the clip, its file read
    /// for all the points inside it together, and once for each point that
    /// the start or the end of the clip cuts.
    fn stretched(&mut self, n: usize, (from, to): (f64, f64)) -> Vec<[f32; 3]> {
        let width = (to - from) / points(n);
        let first = whole((-from / width - SAME_TIME).ceil());
        let last = whole(((self.reading.length - from) / width + SAME_TIME).floor()).min(n);
        let mut runs: Vec<(usize, usize)> = (0..n).map(|i| (i, i + 1)).collect();
        if first < last {
            runs = (0..first).map(|i| (i, i + 1)).chain([(first, last)]).chain((last..n).map(|i| (i, i + 1))).collect();
        }
        let mut peaks = vec![SILENT; n];
        for (i, j) in runs {
            let lo = (from + points(i) * width).max(0.0);
            let hi = (from + points(j) * width).min(self.reading.length);
            if hi > lo {
                peaks[i..j].copy_from_slice(&self.take_stretches((lo, hi), j - i));
            }
        }
        peaks
    }

    /// The sound of the take for the beats `from` to `to` of its clip, as
    /// `n` equal stretches of them: the time of the file of each stretch is
    /// the clip's own, moved to the take's offset. The range is cut in two
    /// where the time of the file is not a straight line of the beats (a
    /// tempo change or a warp marker), and the file is read once for each
    /// straight part. Each cut halves a part, so a part ends at one stretch.
    fn take_stretches(&mut self, (from, to): (f64, f64), n: usize) -> Vec<[f32; 3]> {
        let lead = self.reading.offset - self.reading.clip_offset;
        let width = (to - from) / points(n);
        let mut out = vec![SILENT; n];
        let mut parts = vec![(0, n)];
        while let Some((i, j)) = parts.pop() {
            let (a, b) = (from + points(i) * width, from + points(j) * width);
            if j - i > 1 && !self.straight(a, b) {
                let middle = (i + j).div_ceil(2);
                parts.extend([(middle, j), (i, middle)]);
                continue;
            }
            let start = self.file_at(a) + lead;
            let got = self.sound(start, self.file_at(b) + lead - start, j - i);
            for (k, slot) in out[i..j].iter_mut().enumerate() {
                *slot = got.get(k).copied().unwrap_or(SILENT);
            }
        }
        out
    }

    /// Whether the time of the file is a straight line of the beats of the
    /// clip from `from` to `to`, as it is where no tempo change or warp
    /// marker is inside.
    fn straight(&self, from: f64, to: f64) -> bool {
        let first = self.file_at(from);
        let step = (self.file_at(to) - first) / 4.0;
        (1..4).map(f64::from).all(|i| (self.file_at(from + (to - from) * i / 4.0) - first - step * i).abs() <= SAME_TIME)
    }

    /// `count` points of the file of the take over `seconds` from `offset`.
    /// A part before the start of the file is silent, so the waveform of a
    /// take whose offset is before the start of the clip does not move
    /// earlier. None when the file gives no sound.
    fn sound(&mut self, offset: f64, seconds: f64, count: usize) -> Vec<[f32; 3]> {
        let silent = if offset < 0.0 { whole((points(count) * -offset / seconds + SAME_TIME).floor()).min(count) } else { 0 };
        let mut out = vec![SILENT; silent];
        if silent == count {
            return out;
        }
        let rest = seconds * points(count - silent) / points(count);
        let sound = self.media.peaks(self.reading.file, offset.max(0.0), rest, count - silent);
        if sound.is_empty() {
            return Vec::new();
        }
        out.extend(sound);
        out
    }
}

impl Session {
    /// The waveform of take `index` (from 1) of the audio clip `id`, as `n`
    /// (min, max, rms) across the beats `from` to `to` of the clip (all of
    /// it when not given), as [`Session::clip_peaks`] gives the clip's. The
    /// take that plays is the clip's own waveform. Another take is its file
    /// in the time of the window `window` ([`TakeWave`]). Nothing for a
    /// missing file or a take of no sound.
    ///
    /// # Errors
    ///
    /// No clip has the id, there are too many points, `from` or `to` is
    /// not finite, or the take that plays has no waveform ([`Session::clip_peaks`]).
    pub(crate) fn take_peaks(&mut self, id: Id, index: usize, n: usize, from: Option<f64>, to: Option<f64>, window: WindowTime) -> Result<Vec<[f32; 3]>> {
        check_peak_count(n)?;
        let project = &self.doc.project;
        let clip = super::clips::clip_of(project, id)?;
        if clip.takes.as_ref().is_none_or(|takes| takes.active + 1 == index) {
            return self.clip_peaks(id, n, from, to);
        }
        let clip = std::sync::Arc::clone(clip);
        let span = (from.map(|b| finite("from", b)).transpose()?.unwrap_or(0.0), to.map(|b| finite("to", b)).transpose()?.unwrap_or(clip.length));
        let Some(take) = take_sound(&clip, index) else {
            return Ok(Vec::new());
        };
        let reading = Reading {
            time: ClipTime::of(&clip, project.tempo_map()),
            clip_offset: take.clip_offset,
            length: clip.length,
            looped: clip.looped.then_some(clip.loop_length).flatten().map(|length| (clip.loop_start, length)),
            file: &take.file,
            offset: take.offset,
            gain: take.gain,
        };
        let ask = self.decode_ask();
        let seconds = |beats, at| window_seconds(&self.doc.project, window, beats, at);
        let mut files = Files { sounds: &mut self.sounds, ask };
        Ok(TakeWave { reading: &reading, seconds: &seconds, media: &mut files }.peaks(n, span))
    }
}

/// The sound of a take of an audio clip: its file, where in it the take
/// starts, its gain in dB, and where in its own file the clip starts.
struct TakeSound {
    file: std::path::PathBuf,
    offset: f64,
    gain: f64,
    clip_offset: f64,
}

/// The sound of take `index` (from 1) of the audio clip `clip`: the
/// clip's own when the take holds nothing. None for a clip or a take of
/// no sound.
fn take_sound(clip: &Clip, index: usize) -> Option<TakeSound> {
    let ClipContent::Audio { offset: clip_offset, .. } = &clip.content else {
        return None;
    };
    let content = index.checked_sub(1).and_then(|at| clip.take_content(at).ok()).unwrap_or_else(|| clip.content.clone());
    match content {
        ClipContent::Audio { file, offset, gain, .. } => Some(TakeSound { file, offset, gain, clip_offset: *clip_offset }),
        _ => None,
    }
}

/// A count as a number of points.
#[expect(clippy::cast_precision_loss, reason = "a count of points, far under 2^52")]
fn points(count: usize) -> f64 {
    count as f64
}

/// A whole number that is not negative as a count of points.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a count of points, at most the points of a waveform")]
fn whole(value: f64) -> usize {
    value.max(0.0) as usize
}

/// More points than any screen has columns.
const MAX_PEAKS: usize = 1 << 16;

/// Refuse a waveform of more than [`MAX_PEAKS`] points.
pub(super) fn check_peak_count(n: usize) -> anyhow::Result<()> {
    if n > MAX_PEAKS {
        anyhow::bail!("a waveform has at most {MAX_PEAKS} points, not {n}");
    }
    Ok(())
}

#[cfg(test)]
mod tests;
