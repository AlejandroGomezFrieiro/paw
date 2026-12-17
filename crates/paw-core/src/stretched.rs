//! Stretched and pitch-shifted sound: the stretch bake and its preview.
//!
//! A clip with a stretch, warp markers, a pitch shift or an edit list plays
//! a version of its file made for it (`stretch.rs`) at the engine's rate.
//! Sync asks the bake scheduler (`bake::scheduler`) for it by its [`Key`].
//! Until the bake starts, the clip plays a rough [`preview`]: its file in
//! short grains laid where the warp puts them, so the rhythm is heard. Once
//! the bake starts, the clip plays the version as far as it is made: it is
//! made from its start, into room laid out for all of it, many times faster
//! than it plays. Each swap is a new build of the clip's regions on the
//! kernel thread, sent to the engine as every edit is.
//!
//! In the bake cache, a version is known by its [`BakeJob`]: the hash of
//! its file's bytes (`media::Sources`; until it is known, the preview
//! plays) and what is made of it, so that it is found again in later runs
//! and by other projects. Each version is kept there with its provenance
//! (`bake::kept`). A small version plays from memory, a large one from
//! its files.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Result;
use paw_engine::{AudioData, AudioRegion, DiskStore, Sink};
use paw_types::TempoMap;
use crate::bake::kept::{self, Found};
use crate::bake::scheduler::{Bake, Made, Scheduler, Task};
use crate::bake::{BakeJob, Freshness, Input, Operation, Output, Provenance, Store, Stream, StretchParams};
use crate::media::Sources;
use crate::model::{AudioEdit, Clip, ClipContent, Id, SourceHash, StretchMode as Mode};
use crate::peaks::Summary;
use crate::stretch::{self, Params};
use crate::warp::{self, Warp};

pub(crate) use crate::bake::scheduler::SETTLE;

/// The sound `data` with the edit list `edits` made, in order: the clip
/// plays it in place of its file.
pub(crate) fn edited_sound(data: &AudioData, edits: &[AudioEdit]) -> AudioData {
    let mut channels = [data.channels[0].to_vec(), data.channels[1].to_vec()];
    crate::edits::apply(data.sample_rate, &mut channels, edits);
    let [left, right] = channels;
    AudioData { sample_rate: data.sample_rate, channels: [left.into(), right.into()] }
}

/// The bakes of stretched clips, by what they are made of.
pub(crate) type Renders = Scheduler<Key>;

/// What the session keeps beside the bakes: the keys a running export
/// waits for, the last `bake.progress` told, and the cache's tidying.
#[derive(Default)]
pub(crate) struct Upkeep {
    /// Files of stretched clips with no hash yet: their clips play the
    /// preview, and are built again once the hash is there.
    pub unhashed: std::collections::HashSet<PathBuf>,
    /// The keys of a running render, pinned in the cache while it runs.
    pub exporting: std::collections::HashSet<Key>,
    /// When `bake.progress` was last sent, and what it said.
    pub reported: Option<(crate::clock::ScheduleTime, crate::bake::scheduler::Busy)>,
    /// A tidy of the cache running on a thread of its own.
    pub tidying: Option<crate::jobs::Handle<crate::bake::Tidied>>,
    /// A bake ended while the cache was being tidied: tidy again after.
    pub tidy_again: bool,
    /// The pinned bakes alone were over the cache's limit, and that was told.
    pub told_over: bool,
    /// While the gate of the bakes is closed after a project opened: the
    /// count of changes to the project that are not actions of the user
    /// (`Document::changes`). A change more, an action of the user, opens
    /// the gate.
    pub closed_at: Option<u64>,
    /// A project opened, and the delivery of its `project.loaded` has not
    /// ended yet: the changes that the handlers of that delivery make are
    /// part of the opening (`Session::delivery_ends`). While it is set, the
    /// gate stays closed.
    pub opening: bool,
    /// How many deliveries of events to Lua run now, one inside another (a
    /// handler that calls `paw.flush` or `settle`).
    pub delivery_depth: u32,
    /// The count of changes and the count of the gate when the events with
    /// the `project.loaded` of the opening were taken.
    pub opening_from: Option<(u64, u64)>,
    /// The versions whose kept result was made from bytes that their file
    /// no longer has: they show as stale until they are made again.
    pub stale: std::collections::HashSet<Key>,
    /// What the windows on screen show, as the views told it last
    /// (`api.view_ranges_set`): the bakes of the clips there come before
    /// the rest. Empty when no window shows the timeline.
    pub views: Vec<ViewRange>,
}

/// A part of the song that a window shows.
#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize, schemars::JsonSchema)]
pub(crate) struct ViewRange {
    /// The first beat shown.
    pub from: f64,
    /// The beat after the last one shown.
    pub to: f64,
    /// The parts shown; all of them when there is no list.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<Id>>,
}

impl ViewRange {
    /// Whether the window shows the beats `from` to `to` of `part`.
    pub(crate) fn shows(&self, part: Id, from: f64, to: f64) -> bool {
        from < self.to && to > self.from && self.parts.as_ref().is_none_or(|parts| parts.contains(&part))
    }
}

/// Who makes a stretch: a new version of the stretch is a new entry. Raise
/// it when `stretch.rs` makes other sound from the same job, so that no
/// version that an older stretch made plays again.
const TOOL: &str = "paw.stretch/4";

/// The name of the sound in its cache entry (`DiskStore` files).
const SOUND: &str = "sound";

/// What a version is made of: cheap to work out in each sync, and the
/// identity of a bake while paw runs. Its cache entry also names the
/// file's bytes ([`Key::job`]).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    pub file: PathBuf,
    /// The engine's rate, which the version is at.
    pub rate: u32,
    /// The warp ([`Warp::bits`]) and the shift in semitones, as bits.
    warp: Vec<u64>,
    pitch: u64,
    pub mode: Mode,
    pub formants: bool,
    /// The clip's edit list (`edits.rs`), as text; empty for none.
    edits: String,
    /// Not stretched or shifted: the edits alone.
    plain: bool,
    /// The hash of the file's bytes, once it is known (`media::Sources`):
    /// it names the bake, so a changed file is baked again.
    pub source: Option<SourceHash>,
}

impl Key {
    /// What `clip` plays at `rate` with the song's tempo `map`, if it is an
    /// audio clip stretched, warped or shifted, or with an edit list.
    /// While its file is hashed again, it names no source: its record may
    /// name bytes that are gone, so the preview plays until the hash is
    /// known.
    pub(crate) fn of(clip: &Clip, rate: u32, map: &TempoMap, sources: &Sources) -> Option<Self> {
        let Some(ClipContent::Audio { file, edits, .. }) = clip.playable() else {
            return None;
        };
        let warp = warp::of(clip, map);
        if warp.is_none() && edits.is_empty() {
            return None;
        }
        let plain = warp.is_none();
        let warp = warp.unwrap_or_else(|| Warp::even(1.0));
        Some(Self {
            file: file.clone(),
            rate,
            warp: warp.bits(),
            pitch: if plain { 0 } else { clip.pitch.to_bits() },
            mode: clip.stretch_mode,
            formants: !plain && clip.formants && clip.pitch != 0.0,
            edits: if edits.is_empty() { String::new() } else { crate::edits::text(edits) },
            plain,
            source: if sources.is_hashing(file) { None } else { sources.record(file).map(|r| r.hash) },
        })
    }

    pub(crate) fn warp(&self) -> Warp {
        Warp::from_bits(&self.warp)
    }

    fn audio_edits(&self) -> Vec<AudioEdit> {
        serde_json::from_str(&self.edits).unwrap_or_default()
    }

    /// Whether this version is kept in the bake cache `bakes`.
    pub(crate) fn is_kept(&self, bakes: Option<&Store>) -> bool {
        kept::is_kept(bakes, self.job().as_ref(), TOOL)
    }

    /// The provenance of the version kept for this key, if one is kept.
    pub(crate) fn kept(&self, bakes: Option<&Store>) -> Option<Provenance> {
        let key = kept::entry(bakes, self.job().as_ref(), TOOL)?;
        bakes?.provenance(&key)
    }

    /// Whether `provenance`, of a version kept before, is still this
    /// version's.
    pub(crate) fn freshness(&self, provenance: &Provenance) -> Option<Freshness> {
        Some(provenance.freshness(&self.job()?, TOOL))
    }

    pub(crate) fn params(&self) -> Params {
        Params {
            warp: self.warp(),
            semitones: f64::from_bits(self.pitch),
            mode: self.mode,
            formants: self.formants,
        }
    }

    /// This version with the source `source`: what the version was made
    /// from before the file changed.
    pub(crate) fn with_source(&self, source: SourceHash) -> Self {
        Self { source: Some(source), ..self.clone() }
    }

    /// The bake of this version, once its file has a hash.
    pub(crate) fn job(&self) -> Option<BakeJob> {
        let source = self.source?;
        let params = StretchParams {
            warp: self.warp.clone(),
            pitch: self.pitch,
            mode: self.mode,
            formants: self.formants,
            edits: self.audio_edits(),
        };
        Some(BakeJob {
            operation: if self.plain { Operation::Edit(params) } else { Operation::Stretch(params) },
            version: 1,
            inputs: vec![Input::File { source }],
            output: Output { stream: Stream::Sound, rate: Some(self.rate), format: None },
        })
    }
}

/// The bake of `key` from `source` (the file at the engine's rate), kept in
/// `bakes`. With no `disk`, it is made in memory and not kept.
pub(crate) fn bake(key: Key, source: Arc<AudioData>, bakes: Option<Store>, disk: Option<DiskStore>) -> Arc<dyn Bake> {
    crate::bake::native::Native::of(crate::bake::native::Op::Stretch(Stretch { key, source, bakes, disk }))
}

/// A stretch to make: the native op of `bake::native`.
pub(crate) struct Stretch {
    key: Key,
    source: Arc<AudioData>,
    bakes: Option<Store>,
    disk: Option<DiskStore>,
}

impl Stretch {
    /// Whether the version is kept in the bake cache: then a closed gate
    /// lets it start, as it makes nothing.
    pub(crate) fn is_kept(&self) -> bool {
        self.disk.is_some() && self.key.is_kept(self.bakes.as_ref())
    }

    pub(crate) fn what(&self) -> String {
        let file = self.key.file.file_name().unwrap_or(self.key.file.as_os_str());
        format!("stretching {}", file.to_string_lossy())
    }

    /// The version kept in the cache, or made and kept there: its sound
    /// plays from its start as it is made ([`Task::partial`]).
    pub(crate) fn run(&self, task: &Task) -> Result<Made> {
        let key = &self.key;
        let job = key.job();
        let found = match self.disk {
            Some(_) => kept::find(self.bakes.as_ref(), job.as_ref(), TOOL, task),
            None => Found::Make(None),
        };
        let writer = match found {
            Found::Kept(entry) => {
                if let Some(data) = sound_store(entry.file(""), 0).open(SOUND) {
                    task.kept();
                    return Ok(Made::Sound(self.in_memory_if_small(data, task)?));
                }
                None
            }
            Found::Make(writer) => writer,
        };
        let params = key.params();
        let source = &*self.source;
        let frames = stretch::length(source.frames(), source.sample_rate, &params.warp);
        let store = writer.as_ref().map(|w| sound_store(w.file(""), 0));
        let sink = Sink::growing(frames, source.sample_rate, store.as_ref().map(|s| (s, SOUND.to_string())))?;
        task.partial(Arc::new(sink.playing().expect("a growing sink")));
        let edits = key.audio_edits();
        let edited;
        let sound = if edits.is_empty() {
            source
        } else {
            edited = edited_sound(source, &edits);
            &edited
        };
        let stop = task.stop_flag();
        let data = if key.plain { copy(sound, sink, stop)? } else { stretch::render(sound, &params, sink, stop)? };
        if let Some(writer) = writer
            && writer.file(&format!("{SOUND}.meta")).is_file()
        {
            kept::keep(writer);
        }
        Ok(Made::Sound(self.in_memory_if_small(data, task)?))
    }

    /// A sound in files, read into memory when it is no larger than the
    /// limit of the disk store: a small version plays from memory. Its
    /// overview is made here, off the kernel thread.
    fn in_memory_if_small(&self, data: AudioData, task: &Task) -> Result<Arc<AudioData>> {
        task.summary(Summary::new(&data));
        let small = self.disk.as_ref().is_none_or(|disk| (data.frames() as u64) * 8 <= disk.limit);
        if small && data.on_disk() {
            return Ok(Arc::new(copy(&data, Sink::memory(), task.stop_flag())?));
        }
        Ok(Arc::new(data))
    }
}

/// The sound files of an entry's folder `dir`. With a `limit` of 0, a
/// sound of any size goes in the files.
fn sound_store(dir: PathBuf, limit: u64) -> DiskStore {
    DiskStore { dir, limit }
}

/// A sound into a sink as it is, a part at a time, until `stop` is set.
fn copy(data: &AudioData, mut sink: Sink, stop: &AtomicBool) -> Result<AudioData> {
    const PART: usize = 1 << 15;
    let frames = data.frames();
    let mut at = 0;
    while at < frames {
        if stop.load(Ordering::Relaxed) {
            anyhow::bail!("stopped");
        }
        let to = (at + PART).min(frames);
        sink.push(&data.channels[0][at..to], Some(&data.channels[1][at..to]))?;
        at = to;
    }
    sink.finish(data.sample_rate)
}

/// The shortest grain of a preview, in seconds.
const GRAIN: f64 = 0.1;
/// The most grains a clip's preview has, so that a long clip costs the
/// engine as little as a short one.
const GRAINS: f64 = 256.0;

/// The regions of a rough preview of a clip whose version is not made yet:
/// its file `source` in short grains, each played as it is (its pitch, its
/// speed) from where the warp puts its start, so that the rhythm is heard.
/// `offset` is in seconds of the version, as the clip's regions take it.
pub(crate) fn preview(
    clip: &Clip,
    source: Arc<AudioData>,
    (offset, gain): (f64, f32),
    warp: &Warp,
    tempo: &TempoMap,
    out: &mut Vec<AudioRegion>,
) {
    let seconds = tempo.seconds_between(clip.start, clip.start + clip.length);
    // The clip's time in seconds, from `a` to `b`, plays the version from `at`.
    let spans: Vec<(f64, f64, f64)> = match clip.repeat() {
        None => vec![(0.0, seconds, offset)],
        Some((from, beats)) => {
            let period = tempo.seconds_between(clip.start, clip.start + beats);
            if period <= 1e-9 {
                return;
            }
            let lead = from * period / beats;
            crate::model::repeats(lead, period, seconds)
                .filter_map(|(a, b)| {
                    let (ra, rb) = (a.max(0.0), b.min(seconds));
                    (rb - ra > 1e-9).then_some((ra, rb, offset + lead + (ra - a)))
                })
                .collect()
        }
    };
    let grain = (seconds / GRAINS).max(GRAIN);
    let t0 = tempo.seconds(clip.start);
    let whole = source.whole_seconds();
    let first = out.len();
    for (a, b, at) in spans {
        let mut t = a;
        while t < b - 1e-9 {
            let e = (t + grain).min(b);
            let from = warp.inverse(at + (t - a)).max(0.0);
            if from < whole {
                out.push(AudioRegion {
                    start: tempo.beat(t0 + t),
                    end: tempo.beat(t0 + e),
                    data: source.clone(),
                    offset: from,
                    gain,
                    fade_in: 0.0,
                    fade_out: 0.0,
                    fade_in_curve: 0.0,
                    fade_out_curve: 0.0,
                    declick_in: from > 1e-6,
                    declick_out: true,
                    hold: Default::default(),
                    direction: Default::default(),
                });
            }
            t = e;
        }
    }
    if let Some(r) = out.get_mut(first) {
        r.fade_in = clip.fade_in.min(r.end - r.start);
        r.fade_in_curve = clip.fade_in_curve;
    }
    if out.len() > first
        && let Some(r) = out.last_mut()
    {
        r.fade_out = clip.fade_out.min(r.end - r.start);
        r.fade_out_curve = clip.fade_out_curve;
    }
}

#[cfg(test)]
mod tests {
    use super::ViewRange;

    #[test]
    fn a_view_shows_the_clips_that_overlap_its_beats_on_its_parts() {
        let all = ViewRange { from: 8.0, to: 16.0, parts: None };
        let some = ViewRange { parts: Some(vec![2, 3]), ..all };
        // (view, part, clip from, clip to, shown)
        let cases = [
            (&all, 1, 4.0, 9.0, true),
            (&all, 1, 15.0, 20.0, true),
            (&all, 1, 4.0, 8.0, false),
            (&all, 1, 16.0, 20.0, false),
            (&some, 3, 10.0, 12.0, true),
            (&some, 1, 10.0, 12.0, false),
        ];
        for (view, part, from, to, shown) in cases {
            assert_eq!(view.shows(part, from, to), shown, "part {part}, beats {from} to {to}");
        }
    }
}
