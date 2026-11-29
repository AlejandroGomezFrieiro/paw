//! Decoded audio files, their overviews and converted copies, kept between
//! syncs.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]

use std::collections::{HashMap, HashSet};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use paw_engine::{AudioData, DiskStore};

use crate::bake::{self, Store};
use crate::media::SourceHash;
use crate::peaks::{self, Span, Summary};

/// Decoded audio files, loaded once and shared between clips.
#[derive(Default)]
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
    /// The bakes of stretched and shifted clips: `stretched.rs`.
    pub(crate) renders: crate::stretched::Renders,
    /// Exports, progress and tidying of those bakes.
    pub(crate) upkeep: crate::stretched::Upkeep,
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

impl AudioCache {

    /// A cache that keeps waveform overviews in `store` between runs.
    #[cfg(test)]
    pub(crate) fn with_bakes(store: Store) -> Self {
        Self {
            bakes: Some(store),
            ..Self::default()
        }
    }

    /// Load a file, reporting why it could not be read.
    pub(crate) fn load(&mut self, path: &Path) -> anyhow::Result<Arc<AudioData>> {
        if let Some(Some(data)) = self.files.get(path) {
            return Ok(data.clone());
        }
        let loaded = AudioData::load_with(path, self.store.as_ref());
        self.files
            .insert(path.to_path_buf(), loaded.as_ref().ok().cloned());
        loaded
    }

    /// `n` (min, max) pairs covering `seconds` of a file from `offset`.
    /// `source` is the hash of the file's bytes, when it is known.
    pub(crate) fn peaks(
        &mut self,
        path: &Path,
        source: Option<SourceHash>,
        offset: f64,
        seconds: f64,
        n: usize,
    ) -> anyhow::Result<Arc<Vec<[f32; 3]>>> {
        let key = (path.to_path_buf(), offset.to_bits(), seconds.to_bits(), n);
        if let Some(peaks) = self.peaks.get(&key) {
            return Ok(peaks);
        }
        let spans: Vec<Span> = peaks::even(offset, offset + seconds, n).map(Span::whole).collect();
        let peaks = Arc::new(self.peaks_in(path, source, &spans)?);
        self.peaks.insert(key, peaks.clone());
        Ok(peaks)
    }

    /// A (min, max, rms) triple for each stretch of a file, in seconds, as
    /// [`peaks`](Self::peaks) gives them, not kept. A file not decoded yet
    /// is drawn from its overview where a point covers a block or more, and
    /// decoded only for a point that is narrower.
    pub(crate) fn peaks_in(
        &mut self,
        path: &Path,
        source: Option<SourceHash>,
        spans: &[Span],
    ) -> anyhow::Result<Vec<[f32; 3]>> {
        let summary = self.summary(path, source)?;
        let frames: Vec<Span> = spans.iter().map(|s| s.scaled(summary.sample_rate as f64)).collect();
        if let Some(Some(data)) = self.files.get(path) {
            return Ok(peaks::peaks_in(data, &summary, frames.iter().map(|s| (s.from, s.to))));
        }
        let mut out: Vec<[f32; 3]> = frames
            .iter()
            .map(|s| if s.coarse() { peaks::coarse(&summary, s.from, s.to) } else { [0.0; 3] })
            .collect();
        let narrow: Vec<usize> = (0..frames.len()).filter(|&i| !frames[i].coarse()).collect();
        if !narrow.is_empty() {
            let data = self.load(path)?;
            let exact = peaks::peaks_in(&data, &summary, narrow.iter().map(|&i| (frames[i].from, frames[i].to)));
            for (i, peak) in narrow.into_iter().zip(exact) {
                out[i] = peak;
            }
        }
        Ok(out)
    }

    /// True when no file, nor anything worked out from one, is kept.
    pub(crate) fn holds_nothing(&self) -> bool {
        self.files.is_empty()
            && self.summaries.is_empty()
            && self.peaks.is_empty()
            && self.played.is_empty()
            && self.converted.is_empty()
            && self.renders.is_empty()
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
            let source = self.get(&key.file, key.rate, warnings);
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

    /// Forget the decoded files, so that each is loaded again when it is
    /// next asked for. Whatever plays one keeps what it has.
    pub(crate) fn forget_loaded(&mut self) {
        self.files.clear();
        self.converted.clear();
        self.renders.retain(|_| false);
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
    /// memory only; it goes into the cache once the hash is known.
    fn summary(&mut self, path: &Path, source: Option<SourceHash>) -> anyhow::Result<Arc<Summary>> {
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
            return Ok(summary);
        }
        let kept = bake.as_ref().and_then(|(store, (_, key))| {
            Summary::read(&store.open(key)?.file(peaks::FILE))
        });
        let summary = match kept {
            Some(summary) => summary,
            None => {
                let summary = Summary::new(&*self.load(path)?);
                if let Some((store, (job, key))) = &bake {
                    Self::keep(store, job, key, &summary);
                }
                summary
            }
        };
        let summary = Arc::new(summary);
        self.summaries
            .insert(path.to_path_buf(), (summary.clone(), bake.is_some()));
        Ok(summary)
    }

    /// Put an overview into the bake cache. A cache that cannot be written
    /// only costs time.
    fn keep(store: &Store, job: &bake::BakeJob, key: &bake::EntryKey, summary: &Summary) {
        if let Ok(bake::Write::Make(entry)) = store.writer(job, key)
            && summary.write(&entry.file(peaks::FILE)).is_ok()
        {
            let _ = entry.commit();
        }
    }

    /// A file for playing at `rate`: converted when it is at another.
    pub(super) fn get(
        &mut self,
        path: &Path,
        rate: u32,
        warnings: &mut Vec<String>,
    ) -> Option<Arc<AudioData>> {
        let data = self.get_native(path, warnings)?;
        if data.sample_rate == rate {
            return Some(data);
        }
        let key = (path.to_path_buf(), rate);
        if let Some(converted) = self.converted.get(&key) {
            return Some(converted.clone());
        }
        // A long file converted is as long: it goes where the file went.
        let kept = self.store.as_ref().and_then(|store| {
            Some((store, paw_engine::store_name(path, &rate.to_string())?))
        });
        if let Some((store, name)) = &kept
            && let Some(converted) = store.open(name)
        {
            let converted = Arc::new(converted);
            self.converted.insert(key, converted.clone());
            return Some(converted);
        }
        match crate::resample::convert_into(&data, rate, paw_engine::Sink::new(kept)) {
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
