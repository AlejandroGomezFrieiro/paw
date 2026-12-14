//! Long sound files, decoded off the kernel thread.
//!
//! A file whose decoded sound is larger than [`APART`] is decoded,
//! converted to the rate it plays at and given its waveform overview by a
//! bake of the native lane (`bake::native`), so that no key waits for it.
//! Until the bake ends, its clips play silence and draw no waveform. Then
//! the session builds them again (`Session::poll_decodes`). A smaller file
//! is decoded on the kernel thread when it is first asked for.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Result, bail};
use paw_engine::{AudioData, DiskStore};

use crate::bake::native::{Native, Op};
use crate::bake::scheduler::{Bake, Made, Scheduler, Task};
use crate::peaks::Summary;

/// The size of decoded sound, in bytes (two channels of 32-bit samples),
/// past which a file is decoded apart: about 22 seconds at 48 kHz.
pub(crate) const APART: f64 = 8.0 * 1024.0 * 1024.0;

/// A file, and the rate that it plays at.
pub(crate) type DecodeKey = (PathBuf, u32);

/// The decodes of long files, by file and rate.
pub(crate) type Decodes = Scheduler<DecodeKey>;

/// What a decode made.
pub(crate) struct Decoded {
    /// The file's own samples.
    pub file: Arc<AudioData>,
    /// The samples at the rate that the file plays at: `file` when the
    /// rates agree.
    pub playing: Arc<AudioData>,
    /// The overview of `file`.
    pub summary: Arc<Summary>,
}

/// A long file to decode on a bake thread: the native op of `bake::native`.
pub(crate) struct Decode {
    file: PathBuf,
    rate: u32,
    /// The file's samples, when they are decoded already: only the
    /// conversion and the overview are left to make.
    decoded: Option<Arc<AudioData>>,
    /// Where the decoded sound of a long file is kept, as
    /// [`AudioCache::store`](super::AudioCache::store) says.
    store: Option<DiskStore>,
}

impl Decode {
    pub(crate) fn bake((file, rate): DecodeKey, decoded: Option<Arc<AudioData>>, store: Option<DiskStore>) -> Arc<dyn Bake> {
        Native::of(Op::Decode(Self { file, rate, decoded, store }))
    }

    pub(crate) fn what(&self) -> String {
        let name = self.file.file_name().unwrap_or(self.file.as_os_str());
        format!("decoding {}", name.to_string_lossy())
    }

    pub(crate) fn run(&self, task: &Task) -> Result<Made> {
        let file = match &self.decoded {
            Some(data) => data.clone(),
            None => AudioData::load_with(&self.file, self.store.as_ref())?,
        };
        if task.cancelled() {
            bail!("stopped");
        }
        let playing = if file.sample_rate == self.rate {
            file.clone()
        } else {
            Arc::new(convert(&self.file, &file, self.rate, self.store.as_ref())?)
        };
        let summary = Arc::new(Summary::new(&file));
        file.release();
        playing.release();
        Ok(Made::Decoded(Decoded { file, playing, summary }))
    }
}

/// `data`, the samples of `path`, at `rate`. Long sound is kept in `store`,
/// and found there again when it was kept before.
pub(super) fn convert(path: &Path, data: &AudioData, rate: u32, store: Option<&DiskStore>) -> Result<AudioData> {
    let kept = store.and_then(|store| Some((store, paw_engine::store_name(path, &rate.to_string())?)));
    if let Some((store, name)) = &kept
        && let Some(converted) = store.open(name)
    {
        return Ok(converted);
    }
    crate::resample::convert_into(data, rate, paw_engine::Sink::new(kept))
}

/// The bit rate at which the length of a file whose header gives none is
/// guessed until its decode ends: such a file is most often an MP3 stream
/// at 128 kbit/s.
const GUESSED_BITS: f64 = 128_000.0;

/// How long a file whose header gives no length is guessed to be, from
/// its size: a second at least.
pub(super) fn guessed_seconds(path: &Path) -> f64 {
    let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
    let bytes = f64::from(u32::try_from(bytes).unwrap_or(u32::MAX));
    (bytes * 8.0 / GUESSED_BITS).max(1.0)
}

/// An MP3 file whose header says nothing of its length: a fixture
/// without its first frame, which tells it.
#[cfg(test)]
pub(crate) fn an_mp3_with_no_length(path: &Path) {
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/tone-stereo-44k.mp3");
    let bytes = std::fs::read(fixture).unwrap();
    let info = bytes.windows(4).position(|w| w == b"Info").expect("a frame that tells the length");
    let frame = bytes[..info].windows(2).rposition(|w| w == [0xff, 0xfb]).unwrap();
    let next = info + bytes[info..].windows(2).position(|w| w == [0xff, 0xfb]).unwrap();
    std::fs::write(path, [&bytes[..frame], &bytes[next..]].concat()).unwrap();
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use std::collections::HashSet;

    use super::*;
    use crate::bake::scheduler::Status;
    use crate::clock::ScheduleTime;
    use crate::doorbell::{Waiter, Woken};
    use crate::sync::audio::{Correction, KernelWork};
    use crate::sync::{Ask, AudioCache};

    const ASK: Ask = Ask { now: ScheduleTime::ZERO, rate: 48_000 };
    const NOW: ScheduleTime = ScheduleTime::ZERO;

    /// A WAV file whose header says it holds an hour of stereo at 96 kHz,
    /// with only a few frames after it: as the kernel thread sees a long
    /// file, which it reads no further than the header of.
    fn an_hour_at_96k(path: &Path) {
        let frames: u32 = 3600 * 96_000;
        let data = frames * 4;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&96_000u32.to_le_bytes());
        bytes.extend_from_slice(&(96_000u32 * 4).to_le_bytes());
        bytes.extend_from_slice(&4u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        bytes.extend_from_slice(&[0; 4096]);
        std::fs::write(path, bytes).unwrap();
    }

    /// A second of a sine at 44.1 kHz that peaks at `level`: a file that is
    /// converted to play at 48 kHz.
    fn a_second_at_44k(path: &Path, level: f32) {
        let mut w = paw_engine::wav::Writer::create(path, 44_100, paw_engine::wav::WavFormat::Int16).unwrap();
        for i in 0..44_100u16 {
            let s = level * (f32::from(i) * 0.05).sin();
            w.write(s).unwrap();
            w.write(-s).unwrap();
        }
        w.finish().unwrap();
    }

    /// A cache that decodes apart each file, however short.
    fn apart() -> AudioCache {
        let mut cache = AudioCache::default();
        cache.decode_apart_past(0.0);
        cache
    }

    /// The decodes of `cache` that start from now ring the waiter given.
    fn ringing(cache: &mut AudioCache) -> Waiter {
        let waiter = Waiter::new().unwrap();
        cache.decodes.set_workers(waiter.doorbell().bell(Woken::BAKES), crate::jobs::Jobs::new(waiter.doorbell().clone(), crate::jobs::Mode::Threads));
        waiter
    }

    /// Start the decodes `cache` asked for, wait for the ring of their end,
    /// and take them in: the files decoded.
    fn decode_all(cache: &mut AudioCache) -> Vec<PathBuf> {
        let waiter = ringing(cache);
        assert!(cache.poll_decodes(NOW).is_empty(), "nothing ended before it started");
        assert!(cache.decodes.making_any(|_| true), "a decode runs, whose end rings");
        waiter.wait(None).unwrap();
        cache.poll_decodes(NOW)
    }

    /// The loudest point of the waveform of the first second of `path`.
    fn loudest(cache: &mut AudioCache, path: &Path) -> f32 {
        cache.peaks(path, None, 0.0, 1.0, 10, ASK).unwrap().iter().map(|p| p[1]).fold(0.0, f32::max)
    }

    #[test]
    fn a_long_file_costs_the_kernel_thread_no_decode_conversion_or_overview() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("hour.wav");
        an_hour_at_96k(&wav);
        let mut cache = AudioCache::default();
        let mut warnings = Vec::new();
        assert!((cache.length(&wav).unwrap() - 3600.0).abs() < 1e-9, "the length comes from the header");
        assert!(cache.get(&wav, 48_000, ScheduleTime::ZERO, &mut warnings).is_none(), "nothing plays yet");
        let peaks = cache.peaks(&wav, None, 0.0, 3600.0, 100, ASK).unwrap();
        assert!(peaks.iter().flatten().all(|v| *v == 0.0), "no waveform yet");
        assert_eq!(cache.on_kernel, KernelWork::default(), "the kernel thread did no work on the file");
        assert_eq!(cache.decodes.status(&(wav, 48_000)), Status::Waiting, "a decode is asked for");
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn a_long_file_that_cannot_be_decoded_says_why_once_and_plays_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("hour.wav");
        an_hour_at_96k(&wav);
        let mut cache = AudioCache::default();
        let mut warnings = Vec::new();
        cache.get(&wav, 96_000, ScheduleTime::ZERO, &mut warnings);
        assert_eq!(decode_all(&mut cache), std::slice::from_ref(&wav), "what played it is built again");
        let failures = std::mem::take(&mut cache.decodes.failures);
        assert_eq!(failures.len(), 1, "{failures:?}");
        assert!(failures[0].starts_with("decoding hour.wav: "), "{failures:?}");
        assert!(failures[0].contains("is truncated"), "{failures:?}");
        assert!(cache.get(&wav, 96_000, ScheduleTime::ZERO, &mut warnings).is_none(), "it plays nothing");
        assert!(!cache.decodes.making_any(|_| true), "and is not decoded again");
    }

    #[test]
    fn a_file_decoded_apart_plays_and_draws_as_one_decoded_on_the_kernel_thread() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("second.wav");
        a_second_at_44k(&wav, 0.5);
        let mut warnings = Vec::new();
        let mut here = AudioCache::default();
        let played_here = here.get(&wav, 48_000, ScheduleTime::ZERO, &mut warnings).expect("decoded here");
        let drawn_here = here.peaks(&wav, None, 0.0, 1.0, 50, ASK).unwrap();
        assert_eq!(here.on_kernel, KernelWork { decodes: 1, conversions: 1, summaries: 1 }, "a short file costs the kernel thread");

        let mut apart = apart();
        assert!(apart.get(&wav, 48_000, ScheduleTime::ZERO, &mut warnings).is_none(), "asked for");
        assert_eq!(decode_all(&mut apart), std::slice::from_ref(&wav), "decoded");
        let played = apart.get(&wav, 48_000, ScheduleTime::ZERO, &mut warnings).expect("decoded apart");
        let drawn = apart.peaks(&wav, None, 0.0, 1.0, 50, ASK).unwrap();
        assert_eq!(apart.on_kernel, KernelWork::default(), "the kernel thread did no work on the file");
        assert_eq!((played.sample_rate, played.frames()), (48_000, played_here.frames()), "converted");
        let frames = played.frames();
        for side in 0..2 {
            assert!(played.channels[side][0..frames] == played_here.channels[side][0..frames], "the same samples on side {side}");
        }
        assert_eq!(drawn, drawn_here, "the same waveform");
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn a_file_with_no_length_in_its_header_is_decoded_apart_and_its_true_length_told() {
        let dir = tempfile::tempdir().unwrap();
        let mp3 = dir.path().join("stream.mp3");
        an_mp3_with_no_length(&mp3);
        assert_eq!(paw_engine::probe::probe(&mp3).unwrap().seconds, None, "no length in the header");
        let mut cache = AudioCache::default();
        let mut warnings = Vec::new();
        let told = cache.length(&mp3).unwrap();
        assert!(cache.get(&mp3, 48_000, NOW, &mut warnings).is_none(), "nothing plays yet");
        assert_eq!(cache.on_kernel, KernelWork::default(), "the kernel thread did no work on the file");
        assert_eq!(decode_all(&mut cache), std::slice::from_ref(&mp3), "decoded");
        assert!(cache.get(&mp3, 48_000, NOW, &mut warnings).is_some(), "it plays");
        let seconds = cache.length(&mp3).unwrap();
        assert!((seconds - told).abs() > 0.01, "the guess was not the length: {told} and {seconds}");
        assert_eq!(cache.corrections, [Correction { file: mp3, told, seconds }], "the length to correct");
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn a_decode_stopped_while_it_runs_is_no_failure_and_is_asked_for_again() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("second.wav");
        a_second_at_44k(&wav, 0.5);
        let mut cache = apart();
        let mut warnings = Vec::new();
        cache.get(&wav, 48_000, NOW, &mut warnings);
        let waiter = ringing(&mut cache);
        cache.poll_decodes(NOW);
        assert_eq!(cache.decodes.status(&(wav.clone(), 48_000)), Status::Running);
        cache.retain(&HashSet::new());
        assert!(cache.get(&wav, 48_000, NOW, &mut warnings).is_none(), "wanted again at once, as after an undo");
        waiter.wait(None).unwrap();
        assert_eq!(cache.poll_decodes(NOW), std::slice::from_ref(&wav), "what plays it is built again");
        assert!(!cache.unreadable(&wav), "a decode stopped is no failure");
        assert!(cache.decodes.failures.is_empty(), "{:?}", cache.decodes.failures);
        assert!(cache.get(&wav, 48_000, NOW, &mut warnings).is_none(), "asked for again");
        assert_eq!(decode_all(&mut cache), std::slice::from_ref(&wav));
        assert!(cache.get(&wav, 48_000, NOW, &mut warnings).is_some(), "it plays");
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn a_file_that_changes_while_it_is_decoded_is_decoded_again_from_its_new_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("second.wav");
        a_second_at_44k(&wav, 0.5);
        let mut cache = apart();
        let mut warnings = Vec::new();
        cache.get(&wav, 48_000, NOW, &mut warnings);
        let waiter = ringing(&mut cache);
        cache.poll_decodes(NOW);
        let quieter = dir.path().join("quieter.wav");
        a_second_at_44k(&quieter, 0.25);
        std::fs::rename(&quieter, &wav).unwrap();
        cache.forget(&wav);
        waiter.wait(None).unwrap();
        assert_eq!(cache.poll_decodes(NOW), std::slice::from_ref(&wav), "what plays it is built again");
        assert!(cache.get(&wav, 48_000, NOW, &mut warnings).is_none(), "asked for again");
        assert_eq!(decode_all(&mut cache), std::slice::from_ref(&wav));
        assert!((loudest(&mut cache, &wav) - 0.25).abs() < 0.01, "the new sound");
        assert!(warnings.is_empty(), "{warnings:?}");
    }

    #[test]
    fn a_file_wanted_at_two_rates_is_decoded_once_then_converted_for_the_second() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("second.wav");
        a_second_at_44k(&wav, 0.5);
        let mut cache = apart();
        let mut warnings = Vec::new();
        assert!(cache.get(&wav, 48_000, NOW, &mut warnings).is_none());
        assert!(cache.get(&wav, 96_000, NOW, &mut warnings).is_none());
        assert_eq!(cache.decodes.status(&(wav.clone(), 96_000)), Status::Unknown, "one decode at a time");
        assert_eq!(decode_all(&mut cache), std::slice::from_ref(&wav));
        assert!(cache.get(&wav, 96_000, NOW, &mut warnings).is_none(), "the second rate is asked for now");
        assert_eq!(decode_all(&mut cache), std::slice::from_ref(&wav));
        let played = cache.get(&wav, 96_000, NOW, &mut warnings).expect("converted");
        assert_eq!(played.sample_rate, 96_000);
        assert_eq!(cache.on_kernel, KernelWork::default(), "the kernel thread did no work on the file");
        assert!(warnings.is_empty(), "{warnings:?}");
    }
}
