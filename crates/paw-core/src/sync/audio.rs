//! Decoded audio files, their overviews and converted copies, kept between
//! syncs.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use paw_engine::probe::Probe;
use paw_engine::{AudioData, DiskStore};

use super::decode::{self, APART, Decode, DecodeKey, Decoded, Decodes};
use crate::bake::scheduler::{Made, Priority, Status};
use crate::bake::{self, Store};
use crate::clock::ScheduleTime;
use crate::model::SourceHash;
use crate::peaks::{self, Span, Summary};

/// Decoded audio files, loaded once and shared between clips.
pub struct AudioCache {
    files: HashMap<PathBuf, Option<Arc<AudioData>>>,
    /// Overviews, and whether each is in the bake cache too.
    summaries: HashMap<PathBuf, (Arc<Summary>, bool)>,
    /// Recent answers to [`peaks`](Self::peaks), since views ask every frame.
    peaks: Recent<PeaksKey, Arc<Vec<[f32; 3]>>>,
    /// Recent waveforms of what clips play (`Session::clip_peaks`), by what
    /// each depends on.
    pub(crate) played: Recent<PlayedKey, Arc<Vec<[f32; 3]>>>,
    /// Files at another rate than the engine's, converted, by file and rate.
    converted: HashMap<(PathBuf, u32), Arc<AudioData>>,
    /// The bake cache, where waveform overviews are kept between runs
    /// (`peaks::Summary`), so that drawing a file need not decode it;
    /// nowhere when `None`.
    pub(crate) bakes: Option<Store>,
    /// Where the decoded sound of long files is kept and played from,
    /// instead of memory; nowhere when `None`.
    pub store: Option<DiskStore>,
    /// The onsets of each file, and the slices made of them
    /// (`onsets.rs`).
    pub(crate) onsets: HashMap<PathBuf, super::FileOnsets>,
    /// The bakes of stretched and shifted clips: `stretched.rs`.
    pub(crate) renders: crate::stretched::Renders,
    /// Exports, progress and tidying of those bakes.
    pub(crate) upkeep: crate::stretched::Upkeep,
    /// The decodes of long files on bake threads: `decode.rs`.
    pub(crate) decodes: Decodes,
    /// The header of each file asked for, when the file is decoded apart;
    /// `None` for a file decoded on the kernel thread.
    probes: HashMap<PathBuf, Option<Probe>>,
    /// The lengths in seconds that [`length`](Self::length) gave of files
    /// decoded apart, from their headers or guessed, before their decodes
    /// ended.
    told: HashMap<PathBuf, f64>,
    /// The files whose decodes found another length than the one told:
    /// the session corrects the clips that took it.
    pub(crate) corrections: Vec<Correction>,
    /// The size of decoded sound past which a file is decoded apart.
    apart: Apart,
    /// The work done on the kernel thread, counted, so that a test can
    /// check that a long file costs the kernel none.
    pub(crate) on_kernel: KernelWork,
}

/// The size of decoded sound, in bytes, past which a file is decoded
/// apart ([`APART`] unless a test sets another).
struct Apart(f64);

impl Default for Apart {
    fn default() -> Self {
        Self(APART)
    }
}

/// How far in seconds the length a decode finds may be from the length
/// told before it, and the told length kept.
const CORRECTED_PAST: f64 = 0.010;

/// A file whose decode found another length than the one told of it, by
/// more than [`CORRECTED_PAST`].
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Correction {
    pub file: PathBuf,
    /// The length told, in seconds.
    pub told: f64,
    /// The length decoded, in seconds.
    pub seconds: f64,
}

/// When a decode apart is asked for, and the rate that the file plays at.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Ask {
    pub now: ScheduleTime,
    pub rate: u32,
}

/// The peaks of the stretches of a file: exact, or some of them from the
/// overview while the file is decoded apart, which a cache must not keep.
pub(crate) struct Drawn {
    pub peaks: Vec<[f32; 3]>,
    pub exact: bool,
}

/// How many times the kernel thread decoded a file, converted one to
/// another rate, or made a waveform overview.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct KernelWork {
    pub decodes: usize,
    pub conversions: usize,
    pub summaries: usize,
}

/// File, offset and length in seconds (as bits, to hash them), and points.
type PeaksKey = (PathBuf, u64, u64, usize);

/// How many answers a [`Recent`] keeps: views ask for the same few each
/// frame, and zooming and scrolling leave the others behind.
const KEPT: usize = 256;

/// The answers used last, up to a bound: the one used longest ago goes
/// first.
pub(crate) struct Recent<K, V> {
    used: u64,
    entries: HashMap<K, (V, u64)>,
}

impl<K, V> Default for Recent<K, V> {
    fn default() -> Self {
        Self { used: 0, entries: HashMap::new() }
    }
}

impl<K: Hash + Eq + Clone, V: Clone> Recent<K, V> {
    pub(crate) fn get(&mut self, key: &K) -> Option<V> {
        self.used += 1;
        let entry = self.entries.get_mut(key)?;
        entry.1 = self.used;
        Some(entry.0.clone())
    }

    pub(crate) fn insert(&mut self, key: K, value: V) {
        if self.entries.len() >= KEPT && !self.entries.contains_key(&key) {
            let oldest = self.entries.iter().min_by_key(|(_, (_, used))| *used).map(|(k, _)| k.clone());
            if let Some(oldest) = oldest {
                self.entries.remove(&oldest);
            }
        }
        self.used += 1;
        self.entries.insert(key, (value, self.used));
    }

    fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    fn retain(&mut self, mut keep: impl FnMut(&K) -> bool) {
        self.entries.retain(|key, _| keep(key));
    }
}

/// What the waveform of what a clip plays depends on.
#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct PlayedKey {
    /// The file it plays, so that a file that is forgotten takes its
    /// waveforms with it.
    pub file: PathBuf,
    pub source: Option<SourceHash>,
    /// The tempo map (`Project::tempo_stamp`).
    pub tempo: u64,
    /// The version made of the clip, which holds its stretch, warp, pitch
    /// and edits; none when it plays its file as it is.
    pub render: Option<crate::stretched::Key>,
    /// True when that version is ready: that is drawn, and not the file.
    pub ready: bool,
    /// Where the clip starts, its length and its offset into the file, as
    /// bits.
    pub place: [u64; 3],
    /// Where its repeats start and how long each is, as bits.
    pub repeat: Option<(u64, u64)>,
    pub n: usize,
    /// The beats asked for, as bits.
    pub beats: (u64, u64),
}

#[cfg(test)]
impl Default for AudioCache {
    fn default() -> Self {
        Self::new(1)
    }
}

impl AudioCache {
    /// An empty cache whose renders and decodes run `bakes` bakes on
    /// threads at once (`Threads::bakes`), and two helpers.
    pub fn new(bakes: usize) -> Self {
        Self {
            files: HashMap::new(),
            summaries: HashMap::new(),
            peaks: Recent::default(),
            played: Recent::default(),
            converted: HashMap::new(),
            bakes: None,
            store: None,
            onsets: HashMap::new(),
            renders: crate::bake::scheduler::Scheduler::new(bakes, 2),
            upkeep: crate::stretched::Upkeep::default(),
            decodes: crate::bake::scheduler::Scheduler::new(bakes, 2),
            probes: HashMap::new(),
            told: HashMap::new(),
            corrections: Vec::new(),
            apart: Apart::default(),
            on_kernel: KernelWork::default(),
        }
    }


    /// A cache that keeps waveform overviews in `store` between runs.
    #[cfg(test)]
    pub(crate) fn with_bakes(store: Store) -> Self {
        Self {
            bakes: Some(store),
            ..Self::default()
        }
    }

    /// Decode apart from now each file with more decoded sound than
    /// `bytes`.
    #[cfg(test)]
    pub(crate) fn decode_apart_past(&mut self, bytes: f64) {
        self.apart = Apart(bytes);
    }

    /// Load a file, reporting why it could not be read. The kernel thread
    /// waits for the decode: for a command that needs the whole file.
    pub(crate) fn load(&mut self, path: &Path) -> anyhow::Result<Arc<AudioData>> {
        if let Some(Some(data)) = self.files.get(path) {
            return Ok(data.clone());
        }
        self.on_kernel.decodes += 1;
        let loaded = AudioData::load_with(path, self.store.as_ref());
        self.files
            .insert(path.to_path_buf(), loaded.as_ref().ok().cloned());
        loaded
    }

    /// The decoded sound of a file, when it is held: never decodes.
    pub(crate) fn loaded(&self, path: &Path) -> Option<Arc<AudioData>> {
        self.files.get(path)?.clone()
    }

    /// The length of a file in seconds. A file decoded apart is not
    /// waited for: its length comes from its header, or is guessed from
    /// its size when the header gives none (`decode::guessed_seconds`).
    /// When its decode finds another length, it is in
    /// [`corrections`](Self::corrections).
    pub(crate) fn length(&mut self, path: &Path) -> anyhow::Result<f64> {
        if let Some(Some(data)) = self.files.get(path) {
            return Ok(data.seconds());
        }
        let Some(probe) = self.long(path) else {
            return Ok(self.load(path)?.seconds());
        };
        let seconds = probe.seconds.unwrap_or_else(|| decode::guessed_seconds(path));
        self.told.insert(path.to_path_buf(), seconds);
        Ok(seconds)
    }

    /// The header of `path`, when the file is decoded apart: its decoded
    /// sound is larger than the limit, or its header does not say how long
    /// it is. A file whose header cannot be read is decoded on the kernel
    /// thread: the decode stops at the same header, and tells why.
    fn long(&mut self, path: &Path) -> Option<Probe> {
        let limit = self.apart.0;
        self.probe(path)
            .filter(|p| p.seconds.is_none_or(|seconds| seconds * p.sample_rate as f64 * 8.0 > limit))
    }

    /// The header of `path`, read once. `None` when it cannot be read.
    fn probe(&mut self, path: &Path) -> Option<Probe> {
        *self
            .probes
            .entry(path.to_path_buf())
            .or_insert_with(|| paw_engine::probe::probe(path).ok())
    }

    /// Ask at `now` for a decode of a long file at a rate. Nothing is asked
    /// while a decode of the file at any rate waits or runs (what plays it
    /// is built again when it ends, and asks again), nor for a file that
    /// could not be decoded.
    fn decode_apart(&mut self, key: DecodeKey, now: ScheduleTime) {
        if self.unreadable(&key.0) || self.decodes.making_any(|(file, _)| *file == key.0) {
            return;
        }
        let decoded = self.files.get(&key.0).cloned().flatten();
        let store = self.store.clone();
        self.decodes.ask(&key, now, || Some(Decode::bake(key.clone(), decoded, store)));
    }

    /// Whether `path` could not be read: it plays nothing until it is
    /// forgotten.
    pub(crate) fn unreadable(&self, path: &Path) -> bool {
        matches!(self.files.get(path), Some(None))
    }

    /// Take in the decodes that ended, and start those asked for. Gives
    /// the files that were decoded, could not be, or whose decodes were
    /// stopped while something still wanted them: what plays them is to be
    /// built again, which asks again for what is still missing. Only a
    /// decode that failed makes its file unreadable.
    pub(crate) fn poll_decodes(&mut self, now: ScheduleTime) -> Vec<PathBuf> {
        let wants: HashMap<DecodeKey, Priority> =
            self.decodes.rows().map(|row| (row.key.clone(), Priority::Playing)).collect();
        self.decodes.poll(&wants, Duration::ZERO, now);
        let finished: Vec<DecodeKey> = std::mem::take(&mut self.decodes.finished);
        let mut files = Vec::with_capacity(finished.len());
        for key in finished {
            match self.decodes.take(&key) {
                Some(Made::Decoded(decoded)) => self.keep_decoded(&key, decoded),
                _ if self.decodes.status(&key) == Status::Failed => {
                    self.files.entry(key.0.clone()).or_insert(None);
                }
                _ => {}
            }
            files.push(key.0);
        }
        files
    }

    /// Keep what a decode made, as if the kernel thread had made it.
    fn keep_decoded(&mut self, (path, rate): &DecodeKey, decoded: Decoded) {
        let Decoded { file, playing, summary } = decoded;
        if let Some(told) = self.told.remove(path)
            && (told - file.seconds()).abs() > CORRECTED_PAST
        {
            self.corrections.push(Correction { file: path.clone(), told, seconds: file.seconds() });
        }
        if file.sample_rate != *rate {
            self.converted.insert((path.clone(), *rate), playing);
        }
        self.files.insert(path.clone(), Some(file));
        self.summaries.entry(path.clone()).or_insert((summary, false));
    }

    /// `n` (min, max) pairs covering `seconds` of a file from `offset`.
    /// `source` is the hash of the file's bytes, when it is known. While a
    /// long file is decoded apart, asked for by `ask`, they are silent, and
    /// not kept.
    pub(crate) fn peaks(
        &mut self,
        path: &Path,
        source: Option<SourceHash>,
        offset: f64,
        seconds: f64,
        n: usize,
        ask: Ask,
    ) -> anyhow::Result<Arc<Vec<[f32; 3]>>> {
        let key = (path.to_path_buf(), offset.to_bits(), seconds.to_bits(), n);
        if let Some(peaks) = self.peaks.get(&key) {
            return Ok(peaks);
        }
        let spans: Vec<Span> = peaks::even(offset, offset + seconds, n).map(Span::whole).collect();
        let Some(drawn) = self.peaks_in(path, source, &spans, ask)? else {
            return Ok(Arc::new(vec![[0.0; 3]; n]));
        };
        let peaks = Arc::new(drawn.peaks);
        if drawn.exact {
            self.peaks.insert(key, peaks.clone());
        }
        Ok(peaks)
    }

    /// A (min, max, rms) triple for each stretch of a file, in seconds, as
    /// [`peaks`](Self::peaks) gives them, not kept. A file that has an
    /// overview but is not held is drawn from the overview, and the kernel
    /// thread does not decode it: a point narrower than a block of the
    /// overview takes the value of its block, and the file is decoded apart,
    /// asked for by `ask`, so that a later draw is exact. `None` while the
    /// overview of a long file is made apart. The first overview of a short
    /// file is made from its sound, decoded on the kernel thread.
    pub(crate) fn peaks_in(
        &mut self,
        path: &Path,
        source: Option<SourceHash>,
        spans: &[Span],
        ask: Ask,
    ) -> anyhow::Result<Option<Drawn>> {
        let Some(summary) = self.summary(path, source, ask)? else {
            return Ok(None);
        };
        let frames: Vec<Span> = spans.iter().map(|s| s.scaled(summary.sample_rate as f64)).collect();
        if let Some(Some(data)) = self.files.get(path) {
            let peaks = peaks::peaks_in(data, &summary, frames.iter().map(|s| (s.from, s.to)));
            return Ok(Some(Drawn { peaks, exact: true }));
        }
        let peaks = frames.iter().map(|s| peaks::coarse(&summary, s.from, s.to)).collect();
        let exact = frames.iter().all(Span::coarse);
        if !exact {
            self.decode_apart((path.to_path_buf(), ask.rate), ask.now);
        }
        Ok(Some(Drawn { peaks, exact }))
    }

    /// The length of a file in seconds, when it is known without a decode:
    /// from its sound, its overview or its header. `None` for a file that
    /// cannot be read.
    pub(crate) fn known_length(&mut self, path: &Path) -> Option<f64> {
        match self.files.get(path) {
            Some(Some(data)) => return Some(data.seconds()),
            Some(None) => return None,
            None => {}
        }
        if let Some((summary, _)) = self.summaries.get(path) {
            return Some(summary.seconds());
        }
        self.probe(path)?.seconds
    }

    /// True when no file, nor anything worked out from one, is kept.
    pub(crate) fn holds_nothing(&self) -> bool {
        self.files.is_empty()
            && self.summaries.is_empty()
            && self.peaks.is_empty()
            && self.played.is_empty()
            && self.converted.is_empty()
            && self.renders.is_empty()
            && self.decodes.is_empty()
            && self.onsets.is_empty()
    }

    /// Forget every file but those in `keep`, and what was worked out from
    /// them (converted copies, overviews, peaks). Files a clip in the engine
    /// or a running render still plays stay in memory until they let go.
    pub(crate) fn retain(&mut self, keep: &HashSet<PathBuf>) {
        self.files.retain(|path, _| keep.contains(path));
        self.summaries.retain(|path, _| keep.contains(path));
        self.peaks.retain(|key| keep.contains(&key.0));
        self.played.retain(|key| keep.contains(&key.file));
        self.converted.retain(|key, _| keep.contains(&key.0));
        self.renders.retain(|k| keep.contains(&k.file));
        self.decodes.retain(|(file, _)| keep.contains(file));
        self.probes.retain(|path, _| keep.contains(path));
        self.told.retain(|path, _| keep.contains(path));
        self.onsets.retain(|path, _| keep.contains(path));
    }

    /// Forget the file at `path` and what was worked out from it: its bytes
    /// changed, so each is made again from the new file when it is next
    /// asked for. Whatever plays the old one keeps it until it lets go.
    pub(crate) fn forget(&mut self, path: &Path) {
        self.files.remove(path);
        self.summaries.remove(path);
        self.peaks.retain(|key| key.0 != path);
        self.played.retain(|key| key.file != path);
        self.converted.retain(|key, _| key.0 != path);
        self.renders.retain(|key| key.file != path);
        self.decodes.retain(|(file, _)| file != path);
        self.probes.remove(path);
        self.told.remove(path);
        self.onsets.remove(path);
        self.corrections.retain(|c| c.file != path);
    }

    /// What a stretched or shifted clip plays, if its bake has started (as
    /// far as it is made); if not, it is asked for at `now` (see
    /// `stretched.rs`).
    pub(crate) fn stretched(
        &mut self,
        key: &crate::stretched::Key,
        now: crate::clock::ScheduleTime,
        warnings: &mut Vec<String>,
    ) -> Option<Arc<AudioData>> {
        if key.source.is_none() {
            // Asked again once the file has a hash: its preview plays meanwhile.
            self.upkeep.unhashed.insert(key.file.clone());
            return None;
        }
        if !self.renders.known(key) {
            let source = self.get(&key.file, key.rate, now, warnings);
            let (bakes, disk) = (self.bakes.clone(), self.store.clone());
            self.renders.ask(key, now, || Some(crate::stretched::bake(key.clone(), source?, bakes, disk)));
        }
        self.renders.sound(key)
    }

    /// What the engine plays of a file at `rate`, if it has been loaded:
    /// the file's own samples or their conversion.
    pub(crate) fn playing(&self, path: &Path, rate: u32) -> Option<&Arc<AudioData>> {
        let data = self.files.get(path)?.as_ref()?;
        if data.sample_rate == rate {
            return Some(data);
        }
        self.converted
            .get(&(path.to_path_buf(), rate))
            .or(Some(data))
    }

    /// Whether a file that has been loaded is played from the disk.
    pub(crate) fn on_disk(&self, path: &Path) -> Option<bool> {
        Some(self.files.get(path)?.as_ref()?.on_disk())
    }

    /// How many times the pages of a loaded file were given back: zero for
    /// a file that is not loaded or not on the disk.
    pub(crate) fn releases(&self, path: &Path) -> u64 {
        self.files.get(path).and_then(Option::as_ref).map_or(0, |data| data.releases())
    }

    /// Forget the decoded files, so that each is loaded again when it is
    /// next asked for. Whatever plays one keeps what it has.
    pub(crate) fn forget_loaded(&mut self) {
        self.files.clear();
        self.converted.clear();
        self.renders.retain(|_| false);
        self.decodes.retain(|_| false);
        self.probes.clear();
        self.told.clear();
    }

    /// How many files are held, decoded or known to be unreadable.
    pub(crate) fn len(&self) -> usize {
        self.files.len()
    }

    /// A file's waveform overview: kept in memory, read from the bake
    /// cache when it was made before for the same bytes, or made from the
    /// samples and kept there. `source` is the hash of the file's bytes
    /// (the media table's, `crate::media`), which names the overview
    /// wherever the file is. Until it is known (hashing runs in the
    /// background), the overview is made from the samples and kept in
    /// memory only; it goes into the cache once the hash is known. A long
    /// file's overview is made apart, with its decode: `None` until then.
    pub(super) fn summary(&mut self, path: &Path, source: Option<SourceHash>, ask: Ask) -> anyhow::Result<Option<Arc<Summary>>> {
        let bake = self
            .bakes
            .clone()
            .zip(source)
            .map(|(store, source)| (store, peaks::bake(source)));
        if let Some((summary, cached)) = self.summaries.get(path).cloned() {
            if !cached && let Some((store, (job, key))) = &bake {
                Self::keep(store, job, key, &summary);
                self.summaries.insert(path.to_path_buf(), (summary.clone(), true));
            }
            return Ok(Some(summary));
        }
        let kept = bake.as_ref().and_then(|(store, (_, key))| {
            Summary::read(&store.open(key)?.file(peaks::FILE))
        });
        let summary = match kept {
            Some(summary) => summary,
            None => {
                if self.long(path).is_some() {
                    self.decode_apart((path.to_path_buf(), ask.rate), ask.now);
                    return Ok(None);
                }
                let data = self.load(path)?;
                self.on_kernel.summaries += 1;
                let summary = Summary::new(&data);
                if let Some((store, (job, key))) = &bake {
                    Self::keep(store, job, key, &summary);
                }
                summary
            }
        };
        let summary = Arc::new(summary);
        self.summaries
            .insert(path.to_path_buf(), (summary.clone(), bake.is_some()));
        Ok(Some(summary))
    }

    /// Put an overview into the bake cache. A cache that cannot be written
    /// only costs time, so the error goes to the log and not to the user.
    fn keep(store: &Store, job: &bake::BakeJob, key: &bake::EntryKey, summary: &Summary) {
        if let Ok(bake::Write::Make(entry)) = store.writer(job, key)
            && summary.write(&entry.file(peaks::FILE)).is_ok()
            && let Err(err) = entry.commit()
        {
            tracing::debug!(target: "bake", "an overview is not kept in the bake cache: {err:#}");
        }
    }

    /// A file for playing at `rate`: converted when it is at another. A
    /// long file is decoded apart, asked for at `now`: `None` until it is.
    pub(crate) fn get(
        &mut self,
        path: &Path,
        rate: u32,
        now: ScheduleTime,
        warnings: &mut Vec<String>,
    ) -> Option<Arc<AudioData>> {
        let key = (path.to_path_buf(), rate);
        if let Some(converted) = self.converted.get(&key) {
            return Some(converted.clone());
        }
        match self.files.get(path) {
            Some(None) => return None,
            Some(Some(data)) if data.sample_rate == rate => return Some(data.clone()),
            _ => {}
        }
        if self.long(path).is_some() {
            self.decode_apart(key, now);
            return None;
        }
        let data = self.get_native(path, warnings)?;
        if data.sample_rate == rate {
            return Some(data);
        }
        self.on_kernel.conversions += 1;
        match decode::convert(path, &data, rate, self.store.as_ref()) {
            Ok(converted) => {
                let converted = Arc::new(converted);
                self.converted.insert(key, converted.clone());
                Some(converted)
            }
            Err(err) => {
                warnings.push(format!("{}: {err:#}", path.display()));
                Some(data)
            }
        }
    }

    fn get_native(&mut self, path: &Path, warnings: &mut Vec<String>) -> Option<Arc<AudioData>> {
        if let Some(known) = self.files.get(path) {
            return known.clone();
        }
        // A file that is not there is reported once, with the others
        // missing, when the project is opened (session/media.rs).
        let missing = !path.exists();
        self.load(path)
            .map_err(|err| {
                if !missing {
                    warnings.push(format!("{err:#}"))
                }
            })
            .ok()
    }
}
