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

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::bake::scheduler::Status;
    use crate::clock::ScheduleTime;
    use crate::doorbell::{Waiter, Woken};
    use crate::sync::AudioCache;
    use crate::sync::audio::KernelWork;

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

    /// A second of a sine at 44.1 kHz: a file that is converted to play at
    /// 48 kHz.
    fn a_second_at_44k(path: &Path) {
        let mut w = paw_engine::wav::Writer::create(path, 44_100, paw_engine::wav::WavFormat::Int16).unwrap();
        for i in 0..44_100u16 {
            let s = 0.5 * (f32::from(i) * 0.05).sin();
            w.write(s).unwrap();
            w.write(-s).unwrap();
        }
        w.finish().unwrap();
    }

    /// Start the decodes `cache` asked for, wait for the ring of their end,
    /// and take them in: the files decoded.
    fn decode_all(cache: &mut AudioCache) -> Vec<PathBuf> {
        let waiter = Waiter::new().unwrap();
        cache.decodes.set_bell(waiter.doorbell().bell(Woken::BAKES));
        assert!(cache.poll_decodes(ScheduleTime::ZERO).is_empty(), "nothing ended before it started");
        waiter.wait(None).unwrap();
        cache.poll_decodes(ScheduleTime::ZERO)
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
        let peaks = cache.peaks(&wav, None, 0.0, 3600.0, 100).unwrap();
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
        a_second_at_44k(&wav);
        let mut warnings = Vec::new();
        let mut here = AudioCache::default();
        let played_here = here.get(&wav, 48_000, ScheduleTime::ZERO, &mut warnings).expect("decoded here");
        let drawn_here = here.peaks(&wav, None, 0.0, 1.0, 50).unwrap();
        assert_eq!(here.on_kernel, KernelWork { decodes: 1, conversions: 1, summaries: 1 }, "a short file costs the kernel thread");

        let mut apart = AudioCache::apart_past(0.0);
        assert!(apart.get(&wav, 48_000, ScheduleTime::ZERO, &mut warnings).is_none(), "asked for");
        assert_eq!(decode_all(&mut apart), std::slice::from_ref(&wav), "decoded");
        let played = apart.get(&wav, 48_000, ScheduleTime::ZERO, &mut warnings).expect("decoded apart");
        let drawn = apart.peaks(&wav, None, 0.0, 1.0, 50).unwrap();
        assert_eq!(apart.on_kernel, KernelWork::default(), "the kernel thread did no work on the file");
        assert_eq!((played.sample_rate, played.frames()), (48_000, played_here.frames()), "converted");
        let frames = played.frames();
        for side in 0..2 {
            assert!(played.channels[side][0..frames] == played_here.channels[side][0..frames], "the same samples on side {side}");
        }
        assert_eq!(drawn, drawn_here, "the same waveform");
        assert!(warnings.is_empty(), "{warnings:?}");
    }
}
