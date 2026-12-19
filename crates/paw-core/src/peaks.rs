//! Waveform overviews of audio files, for drawing clips.
//!
//! An overview is made once per file and kept in the bake cache
//! (`bake::Store`), keyed by the hash of the file's bytes, so that drawing a
//! long file zoomed out after the first time reads the overview and not the
//! file, wherever the file is now.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::io::Read;
use std::path::{Path, PathBuf};

use paw_engine::AudioData;

use crate::bake::key::PeaksParams;
use crate::bake::{BakeJob, EntryKey, Input, Operation, Output, Stream};
use crate::model::SourceHash;

/// Frames covered by each entry of a [`Summary`].
const BLOCK: u32 = 256;

/// [`BLOCK`] as a count of frames.
const FRAMES: usize = BLOCK as usize;

/// The lowest and highest sample of each run of [`BLOCK`] frames and the
/// mean of their squares, both channels together, so that drawing a long
/// file zoomed out reads a fraction of its samples.
pub(crate) struct Summary {
    blocks: Vec<[f32; 3]>,
    pub frames: usize,
    pub sample_rate: u32,
}

/// What a stored overview starts with: a name and a version.
const MAGIC: &[u8; 8] = b"PAWPKS01";

impl Summary {
    /// The overview of all of `data`. It gives back the pages of sound on
    /// the disk as it reads them ([`AudioData::release_past`]).
    pub(crate) fn new(data: &AudioData) -> Self {
        let frames = data.frames();
        let blocks = (0..frames.div_ceil(FRAMES))
            .map(|b| {
                let (start, end) = (b * FRAMES, ((b + 1) * FRAMES).min(frames));
                data.release_past(start, end);
                scan(data, start, end)
            })
            .collect();
        data.release();
        Self {
            blocks,
            frames: data.frames(),
            sample_rate: data.sample_rate,
        }
    }

    /// The root mean square of each block, in order.
    pub(crate) fn levels(&self) -> Vec<f32> {
        self.blocks.iter().map(|block| block[2].sqrt()).collect()
    }

    /// The seconds of the sound.
    pub(crate) fn seconds(&self) -> f64 {
        self.frames as f64 / f64::from(self.sample_rate)
    }

    /// The seconds of a block.
    pub(crate) fn block_seconds(&self) -> f64 {
        f64::from(BLOCK) / f64::from(self.sample_rate)
    }

    /// An overview stored by [`write`](Self::write), or `None` when there
    /// is none or it cannot be read.
    pub(crate) fn read(path: &Path) -> Option<Self> {
        let mut bytes = Vec::new();
        std::fs::File::open(path)
            .ok()?
            .read_to_end(&mut bytes)
            .ok()?;
        let body = bytes.strip_prefix(MAGIC)?;
        let (head, body) = body.split_at_checked(20)?;
        let sample_rate = u32::from_le_bytes(head[..4].try_into().ok()?);
        let frames = u64::from_le_bytes(head[4..12].try_into().ok()?) as usize;
        let count = u64::from_le_bytes(head[12..20].try_into().ok()?) as usize;
        if count != frames.div_ceil(FRAMES) || body.len() != count * 12 || sample_rate == 0 {
            return None;
        }
        let blocks = body
            .as_chunks::<12>()
            .0
            .iter()
            .map(|c| {
                let f = |i: usize| f32::from_le_bytes(c[i..i + 4].try_into().expect("4 bytes"));
                [f(0), f(4), f(8)]
            })
            .collect();
        Some(Self {
            blocks,
            frames,
            sample_rate,
        })
    }

    /// Keep the overview in a file (of a bake entry, which is put in
    /// place whole).
    pub(crate) fn write(&self, path: &Path) -> std::io::Result<()> {
        let mut bytes = Vec::with_capacity(28 + self.blocks.len() * 12);
        bytes.extend_from_slice(MAGIC);
        bytes.extend_from_slice(&self.sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(self.frames as u64).to_le_bytes());
        bytes.extend_from_slice(&(self.blocks.len() as u64).to_le_bytes());
        for block in &self.blocks {
            for v in block {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
        }
        std::fs::write(path, bytes)
    }
}

/// Who makes overviews: a new form of [`Summary`] is a new tool.
pub(crate) const TOOL: &str = "paw.peaks/1";

/// The file of an overview in its bake entry.
pub(crate) const FILE: &str = "peaks.bin";

/// The bake of the overview of the file whose bytes hash to `source`, and
/// its key.
pub(crate) fn bake(source: SourceHash) -> (BakeJob, EntryKey) {
    let job = BakeJob {
        operation: Operation::Peaks(PeaksParams { block: BLOCK }),
        version: 1,
        inputs: vec![Input::File { source }],
        output: Output {
            stream: Stream::Data,
            rate: None,
            format: Some("peaks".into()),
        },
    };
    let key = EntryKey::new(&job, TOOL);
    (job, key)
}

/// The cache directory the decoded sound of long files is kept in and
/// played from: `$XDG_CACHE_HOME/paw/media`.
pub(crate) fn media_dir(dirs: &paw_proto::dirs::Dirs) -> PathBuf {
    dirs.paw_cache().join("media")
}

/// `n` equal ranges of frames that cover `from..to`.
pub(crate) fn even(from: f64, to: f64, n: usize) -> impl Iterator<Item = (f64, f64)> + Clone {
    let step = (to - from) / n.max(1) as f64;
    (0..n).map(move |i| (from + step * i as f64, from + step * (i + 1) as f64))
}

/// A stretch to draw as one point: `from..to`, of a point `width` wide,
/// in one unit. A point is wider than its stretch where the end of a clip
/// or of a repeat cuts it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Span {
    pub from: f64,
    pub to: f64,
    pub width: f64,
}

impl Span {
    /// A stretch that is all of its point.
    pub(crate) fn whole((from, to): (f64, f64)) -> Self {
        Self { from, to, width: to - from }
    }

    /// The same stretch in a unit `k` times smaller.
    pub(crate) fn scaled(self, k: f64) -> Self {
        Self { from: self.from * k, to: self.to * k, width: self.width * k }
    }

    /// True when its point covers a block or more of frames, so that the
    /// overview draws it as the samples do.
    pub(crate) fn coarse(&self) -> bool {
        self.width >= f64::from(BLOCK)
    }
}

/// As [`peaks_in`] gives it for the frames `from..to`, from the overview
/// alone: each block whose middle the range holds, at least one, so that a
/// sound is drawn at most half a block from its frame, early or late.
pub(crate) fn coarse(summary: &Summary, from: f64, to: f64) -> [f32; 3] {
    let count = summary.blocks.len();
    let block = |at: f64| ((at.max(0.0) / f64::from(BLOCK)).round() as usize).min(count);
    let (start, end) = (block(from), block(to).max(block(from) + 1).min(count));
    if start >= end || start * FRAMES >= summary.frames {
        return [0.0, 0.0, 0.0];
    }
    let mut range = [f32::INFINITY, f32::NEG_INFINITY];
    let mut squares = 0.0f64;
    for block in &summary.blocks[start..end] {
        range = [range[0].min(block[0]), range[1].max(block[1])];
        squares += block[2] as f64;
    }
    let rms = (squares / (end - start) as f64).sqrt() as f32;
    [range[0], range[1], rms]
}

/// The lowest sample, the highest, and the mean of the squares of the
/// frames `from..to`.
fn scan(data: &AudioData, from: usize, to: usize) -> [f32; 3] {
    let mut range = [f32::INFINITY, f32::NEG_INFINITY];
    let (mut squares, mut count) = (0.0f64, 0usize);
    for channel in &data.channels {
        for &s in &channel[from..to] {
            range = [range[0].min(s), range[1].max(s)];
            squares += (s * s) as f64;
            count += 1;
        }
    }
    let mean = if count > 0 {
        squares / count as f64
    } else {
        0.0
    };
    [range[0], range[1], mean as f32]
}

/// A (min, max, rms) triple for each range of frames, exact to the frame:
/// a range holds each frame that starts in it. Frames past the end of the
/// file are silence. A range narrower than a frame shows the frame it falls
/// in, so zooming in past the samples still draws.
pub(crate) fn peaks_in(
    data: &AudioData,
    summary: &Summary,
    ranges: impl Iterator<Item = (f64, f64)>,
) -> Vec<[f32; 3]> {
    let frames = data.frames();
    let at = |x: f64| x.max(0.0) as usize;
    ranges
        .map(|(a, b)| {
            let (mut start, mut end) = (at(a.ceil()), at(b.ceil()));
            if end <= start {
                start = at(a);
                end = start + 1;
            }
            let (start, end) = (start.min(frames), end.min(frames));
            if start >= end {
                return [0.0, 0.0, 0.0];
            }
            // Partial blocks at either end come from the samples, whole ones
            // in between from the summary.
            let head = end.min(start.next_multiple_of(FRAMES));
            let tail = head.max(end / FRAMES * FRAMES);
            let first = scan(data, start, head);
            let mut range = [first[0], first[1]];
            // Squares are added up by how many frames each part covers.
            let mut squares = first[2] as f64 * (head - start) as f64;
            for block in &summary.blocks[head / FRAMES..tail / FRAMES] {
                range = [range[0].min(block[0]), range[1].max(block[1])];
                squares += block[2] as f64 * FRAMES as f64;
            }
            let last = scan(data, tail, end);
            squares += last[2] as f64 * (end - tail) as f64;
            let rms = (squares / (end - start) as f64).sqrt() as f32;
            [range[0].min(last[0]), range[1].max(last[1]), rms]
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::Store;
    use crate::sync::{Ask, AudioCache};

    const ASK: Ask = Ask { now: crate::clock::ScheduleTime::ZERO, rate: 48_000 };

    #[test]
    fn an_overview_is_kept_by_the_bytes_of_the_file_wherever_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("tone.wav");
        let write = |wav: &Path, level: f32| {
            let mut w = paw_engine::wav::Writer::create(wav, 48_000, paw_engine::wav::WavFormat::Int16).unwrap();
            for i in 0..48_000 * 4 {
                let s = level * (i as f32 * 0.05).sin();
                w.write(s).unwrap();
                w.write(s).unwrap();
            }
            w.finish().unwrap();
        };
        write(&wav, 0.5);
        let store = Store::new(dir.path().join("bakes"), crate::bake::store::DEFAULT_LIMIT);
        let entries = || store.tidy(&Default::default()).kept;
        let source = crate::media::hash::source(&wav).unwrap();
        let first = AudioCache::with_bakes(store.clone()).peaks(&wav, Some(source), 0.0, 4.0, 100, ASK).unwrap();
        assert!((first[50][1] - 0.5).abs() < 0.01, "{:?}", first[50]);
        let one = entries();
        assert!(one > 0, "one overview is kept");

        // The entry holds what is drawn: put another overview in it, then
        // move the file. Drawn zoomed out, the moved file shows the entry.
        let entry = store.open(&bake(source).1).unwrap();
        let quiet = dir.path().join("quiet.wav");
        write(&quiet, 0.25);
        let data = AudioData::load_with(&quiet, None).unwrap();
        Summary::new(&data).write(&entry.file(FILE)).unwrap();
        let moved = dir.path().join("moved").join("tone.wav");
        std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
        std::fs::rename(&wav, &moved).unwrap();
        let again = AudioCache::with_bakes(store.clone()).peaks(&moved, Some(source), 0.0, 4.0, 100, ASK).unwrap();
        assert!((again[50][1] - 0.25).abs() < 0.01, "drawn from the entry: {:?}", again[50]);
        assert_eq!(entries(), one, "no second entry");
    }

    #[test]
    fn a_file_not_held_is_drawn_from_its_overview_alone_and_a_point_under_a_block_asks_for_a_decode_apart() {
        let dir = tempfile::tempdir().unwrap();
        let wav = dir.path().join("tone.wav");
        let mut w = paw_engine::wav::Writer::create(&wav, 48_000, paw_engine::wav::WavFormat::Int16).unwrap();
        for i in 0..48_000 {
            let s = 0.5 * (i as f32 * 0.05).sin();
            w.write(s).unwrap();
            w.write(s).unwrap();
        }
        w.finish().unwrap();
        let store = Store::new(dir.path().join("bakes"), crate::bake::store::DEFAULT_LIMIT);
        let source = crate::media::hash::source(&wav).unwrap();
        AudioCache::with_bakes(store.clone()).peaks(&wav, Some(source), 0.0, 1.0, 10, ASK).unwrap();
        std::fs::remove_file(&wav).unwrap();
        let mut cache = AudioCache::with_bakes(store);
        let cut = [Span::whole((0.0, 0.01)), Span { from: 0.01, to: 0.0105, width: 0.01 }];
        let drawn = cache.peaks_in(&wav, Some(source), &cut, ASK).expect("the overview alone, though the file is gone").expect("a short file");
        assert!(drawn.peaks.iter().all(|p| (p[1] - 0.5).abs() < 0.01), "{:?}", drawn.peaks);

        let narrow = [Span::whole((0.01, 0.0105))];
        let drawn = cache.peaks_in(&wav, Some(source), &narrow, ASK).unwrap().expect("the overview");

        assert!((drawn.peaks[0][1] - 0.5).abs() < 0.01 && !drawn.exact, "the block of the point, not exact: {:?}", drawn.peaks);
        assert_eq!(cache.on_kernel.decodes, 0, "the kernel thread decodes nothing");
        assert!(cache.decodes.making_any(|(file, _)| *file == wav), "the file is decoded apart");
    }

    /// Silence of `frames` frames with one loud frame at `at`.
    fn click(frames: usize, at: usize) -> AudioData {
        let mut left = vec![0.0f32; frames];
        left[at] = 1.0;
        AudioData { sample_rate: 48_000, channels: [left.into(), vec![0.0; frames].into()] }
    }

    #[test]
    fn a_range_holds_the_frames_that_start_in_it() {
        let data = click(4096, 1000);
        let summary = Summary::new(&data);
        let loud = |ranges: &[(f64, f64)]| -> Vec<bool> {
            peaks_in(&data, &summary, ranges.iter().copied()).iter().map(|p| p[1] > 0.5).collect()
        };
        assert_eq!(loud(&[(990.7, 1000.7), (1000.7, 1010.7)]), [true, false], "the frame at 1000 starts in the first");
        assert_eq!(loud(&[(990.0, 1000.0), (1000.0, 1010.0)]), [false, true], "a range ends before its end");
        assert_eq!(loud(&[(1000.25, 1000.5), (999.5, 999.75)]), [true, false], "narrower than a frame: the frame it is in");
    }

    #[test]
    fn zoomed_out_a_block_goes_to_the_range_that_holds_its_middle() {
        let summary = Summary::new(&click(4096, 1030));
        let loud = |ranges: &[(f64, f64)]| -> Vec<bool> {
            ranges.iter().map(|&(a, b)| coarse(&summary, a, b)[1] > 0.5).collect()
        };
        assert_eq!(loud(&[(850.0, 1150.0), (1150.0, 1450.0)]), [false, true], "the block of frames 1024 to 1279");
        assert_eq!(loud(&[(860.0, 1160.0), (1160.0, 1460.0)]), [true, false]);
    }

    #[test]
    fn the_overview_alone_draws_what_the_samples_do_when_zoomed_out() {
        let data = AudioData {
            sample_rate: 48_000,
            channels: [
                (0..100_000)
                    .map(|i| ((i as f32) * 0.01).sin() * 0.8)
                    .collect::<Vec<f32>>()
                    .into(),
                vec![0.0; 100_000].into(),
            ],
        };
        let summary = Summary::new(&data);
        let exact = peaks_in(&data, &summary, even(0.0, 100_000.0, 50));
        let rough: Vec<[f32; 3]> = even(0.0, 100_000.0, 50).map(|(a, b)| coarse(&summary, a, b)).collect();
        for (a, b) in exact.iter().zip(&rough) {
            assert!(
                (a[0] - b[0]).abs() < 0.05 && (a[1] - b[1]).abs() < 0.05,
                "{a:?} {b:?}"
            );
        }
    }
}
