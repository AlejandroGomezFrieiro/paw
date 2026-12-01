//! The jobs on audio clips that need their whole sound: normalize, which
//! finds the loudest sample on a thread of its own, and glue, which renders
//! the clips on the render of the session. The kernel thread does not wait
//! for either: a key starts the job and returns.
//!
//! A job keeps the clips as they were when it was asked for. When its work
//! ends, the session says `clip.job`, and the runtime lands the result
//! ([`Session::clip_job_apply`]) as one undo step. A job lands nowhere when
//! what its result depends on changed while it ran: the sound that a clip
//! plays, where a glued clip is, or the tempo. A name does not count. A
//! project that opens stops each job of the project before. One clip has
//! one job that runs at a time: the same ask again stops the job, and
//! another ask on its clips takes its place.
//!
//! The project never deletes a file: the file of a glue that lands nowhere
//! goes to `unused/` beside the media folder.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use anyhow::{Context, Result, anyhow, bail};
use paw_engine::AudioData;
use paw_engine::DiskStore;
use serde::Serialize;
use serde_json::Value;

use super::files_watch::OwnFile;
use super::{RenderOpts, Session};
use crate::clock::Agenda;
use crate::doorbell::Woken;
use crate::edits::AudioEdit;
use crate::events::{ClipJobEnded, KernelEvent as E};
use crate::jobs::Handle;
use crate::model::{Clip, ClipContent, Id, Project};

/// How many results of ended jobs wait to land at most: a caller that
/// never lands its results does not keep each one.
const ENDED_KEPT: usize = 64;

/// What a job does with its clips.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ClipJobKind {
    Normalize,
    Glue,
}

/// What a job was asked to do.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ask {
    /// Bring the loudest sample to `level` dB by the clip's gain.
    Normalize { level: f64 },
    Glue,
}

impl Ask {
    fn kind(self) -> ClipJobKind {
        match self {
            Self::Normalize { .. } => ClipJobKind::Normalize,
            Self::Glue => ClipJobKind::Glue,
        }
    }
}

/// What the work of a job made.
enum Made {
    /// The loudest sample that the clip plays.
    Peak(f32),
    /// The file of the glue, claimed until it lands.
    Glued(OwnFile),
}

/// Where a job that runs is.
enum Stage {
    /// A job finds the loudest sample; `cancel` stops it.
    Measuring { cancel: Arc<AtomicBool>, work: Measure },
    /// A glue waits for the render of the session and for the sounds that
    /// it plays.
    Waiting(Box<Glue>),
    /// The render of the session makes the file of a glue.
    Rendering { file: OwnFile },
}

/// A glue that waits to render: the clips alone on a bare part, how to
/// render them, and the file to render into.
struct Glue {
    project: Project,
    opts: RenderOpts,
    file: OwnFile,
}

/// The job of a normalize: it gives the loudest sample that the clip plays.
type Measure = Handle<Result<f32>>;

/// What a job was asked for, and the project as its result needs it.
struct Request {
    id: u64,
    ask: Ask,
    part: Id,
    /// The clips as they were when the job was asked for, the named one
    /// first.
    clips: Vec<Arc<Clip>>,
    /// The clips of a glue in the order of the part.
    order: Vec<Id>,
    /// The tempo map when the job was asked for (`Project::tempo_stamp`).
    tempo: u64,
}

impl Request {
    fn ids(&self) -> HashSet<Id> {
        self.clips.iter().map(|c| c.id).collect()
    }
}

struct ClipJob {
    request: Request,
    stage: Stage,
}

/// A job whose work ended, and what it made: it waits to land.
struct Ended {
    request: Request,
    made: Result<Made>,
}

/// The jobs on audio clips of the session.
#[derive(Default)]
pub(crate) struct ClipJobs {
    next: u64,
    /// The jobs that run.
    jobs: Vec<ClipJob>,
    /// The jobs that ended, oldest first, until they land.
    ended: VecDeque<Ended>,
    /// The jobs of normalizes that were stopped while they run: in flight
    /// until they end.
    stopping: Vec<Measure>,
    /// Glues that were stopped while their render runs: their file goes to
    /// `unused/` when it ends.
    dropping: HashMap<u64, OwnFile>,
}

impl ClipJobs {
    fn find(&mut self, id: u64) -> Option<&mut ClipJob> {
        self.jobs.iter_mut().find(|job| job.request.id == id)
    }

    fn take(&mut self, id: u64) -> Option<ClipJob> {
        let at = self.jobs.iter().position(|job| job.request.id == id)?;
        Some(self.jobs.remove(at))
    }

    fn take_ended(&mut self, id: u64) -> Option<Ended> {
        let at = self.ended.iter().position(|e| e.request.id == id)?;
        self.ended.remove(at)
    }
}

/// What starting a job did: the job that runs now, and the job of the same
/// clips that it stopped.
#[derive(Debug, Default, Serialize, schemars::JsonSchema)]
pub(crate) struct ClipJobAsked {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<u64>,
}

/// Where the result of a job landed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "ClipJobLanded")]
pub(crate) enum Landed {
    /// In the project, as one edit.
    Done,
    /// Nowhere: the sound of a clip of the job changed, a glued clip moved,
    /// or the tempo changed.
    Changed,
    /// Nowhere: a clip of the job or its part is gone.
    Gone,
}

/// What [`Session::clip_job_apply`] gives.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub(crate) struct ClipJobApplied {
    pub state: Landed,
    pub kind: ClipJobKind,
    /// The new gain of a normalized clip, in dB.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain: Option<f64>,
    /// The clip of a glue, its file, and how many clips it joined.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub glued: Option<usize>,
    /// Where the file of a glue that landed nowhere went, in `unused/`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unused: Option<PathBuf>,
}

impl ClipJobApplied {
    fn nowhere(state: Landed, kind: ClipJobKind) -> Self {
        Self { state, kind, gain: None, id: None, file: None, glued: None, unused: None }
    }
}

/// The loudest finite sample of `seconds` of a sound from `offset`, after
/// the edit list.
fn played_peak(data: &AudioData, edits: &[AudioEdit], offset: f64, seconds: f64) -> f32 {
    let edited;
    let data = if edits.is_empty() {
        data
    } else {
        edited = crate::edits::apply(data, edits);
        &edited
    };
    let rate = f64::from(data.sample_rate);
    let from = frames_in(offset, rate);
    let frames = frames_in(seconds, rate);
    data.channels
        .iter()
        .flat_map(|channel| channel.iter().skip(from).take(frames))
        .fold(0f32, |m, s| if s.is_finite() { m.max(s.abs()) } else { m })
}

/// The frames in `seconds` at `rate`, rounded: none for a time that is
/// not a number or is below 0.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a whole number from 0; `as` saturates past the range of usize")]
fn frames_in(seconds: f64, rate: f64) -> usize {
    let frames = (seconds * rate).round();
    if frames > 0.0 { frames as usize } else { 0 }
}

/// What the thread of a normalize reads: the decoded sound when the cache
/// holds it, else the file to decode.
struct PeakInput {
    decoded: Option<Arc<AudioData>>,
    file: PathBuf,
    store: Option<DiskStore>,
    edits: Vec<AudioEdit>,
    offset: f64,
    seconds: f64,
}

impl PeakInput {
    fn peak(self, cancel: &AtomicBool) -> Result<f32> {
        let data = match self.decoded {
            Some(data) => data,
            None => AudioData::load_with(&self.file, self.store.as_ref())?,
        };
        if cancel.load(Relaxed) {
            bail!("cancelled");
        }
        Ok(played_peak(&data, &self.edits, self.offset, self.seconds))
    }
}

/// The file, the offset and the edit list of an audio clip.
fn audio_source(clip: &Clip) -> Option<(&Path, f64, &[AudioEdit])> {
    match &clip.content {
        ClipContent::Audio { file, offset, edits, .. } => Some((file, *offset, edits)),
        _ => None,
    }
}

/// What a glue of `clip` plays: the clip without its name and its data of
/// extensions.
fn glue_sound(clip: &Clip) -> Option<Value> {
    let mut value = serde_json::to_value(clip).ok()?;
    if let Some(fields) = value.as_object_mut() {
        fields.remove("name");
        fields.remove("meta");
    }
    Some(value)
}

/// The ids of `picked` in the order of `clips`.
fn in_order<'a>(clips: impl IntoIterator<Item = &'a Arc<Clip>>, picked: &HashSet<Id>) -> Vec<Id> {
    clips.into_iter().map(|c| c.id).filter(|id| picked.contains(id)).collect()
}

impl Session {
    /// Start a job that brings the loudest sample an audio clip plays to
    /// `level` dB, by its gain. A level that is not a number at or below 0
    /// is refused at once.
    pub(crate) fn clip_normalize(&mut self, id: Id, level: f64) -> Result<ClipJobAsked> {
        if !level.is_finite() || level > 0.0 {
            bail!("normalize to a level in dB at or below 0, such as -1");
        }
        let (clip, file, offset, _) = self.audio_clip(id)?;
        let (part, _) = self.doc.project.find_clip(id).with_context(|| format!("no clip {id}"))?;
        let ask = Ask::Normalize { level };
        let (asked, start) = self.clip_job_ask(ask, std::slice::from_ref(&clip));
        if !start {
            return Ok(asked);
        }
        let edits = audio_source(&clip).map(|(_, _, edits)| edits.to_vec()).unwrap_or_default();
        let input = PeakInput {
            decoded: self.sounds.audio.loaded(&file),
            seconds: self.played_seconds(&clip, offset),
            store: self.sounds.audio.store.clone(),
            file,
            edits,
            offset,
        };
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let work = self
            .jobs()
            .submit(Woken::CLIP_JOBS, "normalize", move || input.peak(&stop))
            .context("starting the thread of the normalize")?;
        self.clip_job_push(ask, part, vec![clip], Stage::Measuring { cancel, work });
        Ok(asked)
    }

    /// Start a job that joins audio clips of one part into one clip that
    /// plays a new file (see `clipops::glue_choice`). The choice
    /// of the clips is checked at once.
    pub(crate) fn clip_glue(&mut self, ids: &[Id]) -> Result<ClipJobAsked> {
        let first = *ids.first().context("no clips to glue")?;
        let (part, _) = self.doc.project.find_clip(first).with_context(|| format!("no clip {first}"))?;
        let clips: Vec<Arc<Clip>> = self.doc.project.part(part).context("no such part")?.clips.to_vec();
        let chosen = super::clipops::glue_choice(&clips, ids, first)?;
        let mut picked: Vec<Arc<Clip>> = chosen.iter().filter_map(|id| clips.iter().find(|c| c.id == *id).cloned()).collect();
        if let Some(at) = picked.iter().position(|c| c.id == first) {
            picked.swap(0, at);
        }
        let (start, end) = super::clipops::glue_span(&picked);
        let project = self.glue_project(part, &chosen)?;
        let (asked, go) = self.clip_job_ask(Ask::Glue, &picked);
        if !go {
            return Ok(asked);
        }
        let file = self.new_media_file(&picked[0], "glued")?;
        let opts = RenderOpts {
            start,
            end: Some(end),
            tail: 0.0,
            bits: 32,
            tap: Some(super::render::Tap::Groups),
            ..RenderOpts::default()
        };
        self.clip_job_push(Ask::Glue, part, picked, Stage::Waiting(Box::new(Glue { project, opts, file })));
        self.start_waiting_glue();
        Ok(asked)
    }

    /// Stop the job that runs on any of `clips`, and drop the results of
    /// their jobs that ended. The same ask on the same clips as a job that
    /// runs only stops it: the start says false.
    fn clip_job_ask(&mut self, ask: Ask, clips: &[Arc<Clip>]) -> (ClipJobAsked, bool) {
        let ids: HashSet<Id> = clips.iter().map(|c| c.id).collect();
        let ended: Vec<u64> = self.clip_jobs.ended.iter().map(|e| &e.request).filter(|r| !r.ids().is_disjoint(&ids)).map(|r| r.id).collect();
        for id in ended {
            self.clip_job_cancel(id);
        }
        let before = self.clip_jobs.jobs.iter().map(|job| &job.request).find(|r| !r.ids().is_disjoint(&ids)).map(|r| (r.id, r.ask == ask && r.ids() == ids));
        let Some((stopped, same)) = before else {
            return (ClipJobAsked { job: Some(self.clip_jobs.next), stopped: None }, true);
        };
        self.clip_job_cancel(stopped);
        let job = (!same).then_some(self.clip_jobs.next);
        (ClipJobAsked { job, stopped: Some(stopped) }, !same)
    }

    fn clip_job_push(&mut self, ask: Ask, part: Id, clips: Vec<Arc<Clip>>, stage: Stage) {
        let id = self.clip_jobs.next;
        self.clip_jobs.next += 1;
        let tempo = self.doc.project.tempo_stamp();
        let ids: HashSet<Id> = clips.iter().map(|c| c.id).collect();
        let order = self.doc.project.part(part).map(|p| in_order(p.clips.iter(), &ids)).unwrap_or_default();
        let request = Request { id, ask, part, clips, order, tempo };
        self.clip_jobs.jobs.push(ClipJob { request, stage });
    }

    /// Stop job `id`, or drop its result when it ended: nothing lands, and
    /// the file of a glue goes to `unused/`. Gives whether it was there.
    pub(crate) fn clip_job_cancel(&mut self, id: u64) -> bool {
        if let Some(ended) = self.clip_jobs.take_ended(id) {
            if let Ok(Made::Glued(file)) = ended.made {
                self.clip_job_unused(file);
            }
            return true;
        }
        let Some(job) = self.clip_jobs.take(id) else {
            return false;
        };
        match job.stage {
            Stage::Measuring { cancel, work } => {
                cancel.store(true, Relaxed);
                self.clip_jobs.stopping.push(work);
            }
            Stage::Rendering { file } => {
                self.render_clip_job_cancel(id);
                self.clip_jobs.dropping.insert(id, file);
            }
            Stage::Waiting(_) => {}
        }
        true
    }

    /// Stop each job and drop each result: another project opens.
    pub(super) fn clip_jobs_forget(&mut self) {
        let jobs = self.clip_jobs.jobs.iter().map(|job| job.request.id);
        let ids: Vec<u64> = jobs.chain(self.clip_jobs.ended.iter().map(|e| e.request.id)).collect();
        for id in ids {
            self.clip_job_cancel(id);
        }
    }

    /// Move the file of a glue that lands nowhere to `unused/` beside its
    /// folder, at the same path. Gives where it went; a file that the
    /// render did not write goes nowhere.
    fn clip_job_unused(&mut self, file: OwnFile) -> Option<PathBuf> {
        let path = file.path();
        if !path.is_file() {
            return None;
        }
        let folder = path.parent()?;
        let root = folder.parent()?;
        let rel = Path::new(folder.file_name()?).join(path.file_name()?);
        let to = root.join(super::folder::unused_place(root, &rel));
        let moved = to
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| self.files_watch.own().rename(path, &to));
        match moved {
            Ok(()) => Some(to),
            Err(err) => {
                self.doc.warnings.push(format!("could not move {} to unused/: {err}", path.display()));
                None
            }
        }
    }

    /// The work of job `id` ended: it waits to land, and the session says
    /// so. The oldest result past [`ENDED_KEPT`] is dropped.
    fn clip_job_ended(&mut self, request: Request, made: Result<Made>) {
        let (job, kind) = (request.id, request.ask.kind());
        self.clip_jobs.ended.push_back(Ended { request, made });
        if self.clip_jobs.ended.len() > ENDED_KEPT
            && let Some(oldest) = self.clip_jobs.ended.front().map(|e| e.request.id)
        {
            self.clip_job_cancel(oldest);
        }
        self.doc.emit(E::ClipJobEnded(ClipJobEnded { job, kind }));
    }

    /// The render of the glue of job `id` ended. The file of a glue that
    /// was stopped, or whose render failed, goes to `unused/`.
    pub(super) fn clip_job_rendered(&mut self, id: u64, result: Result<()>) {
        if let Some(file) = self.clip_jobs.dropping.remove(&id) {
            self.clip_job_unused(file);
            return;
        }
        let Some(job) = self.clip_jobs.take(id) else {
            return;
        };
        let made = match (job.stage, result) {
            (Stage::Rendering { file }, Ok(())) => Ok(Made::Glued(file)),
            (Stage::Rendering { file }, Err(err)) => {
                self.clip_job_unused(file);
                Err(err)
            }
            (_, Err(err)) => Err(err),
            (_, Ok(())) => Err(anyhow!("the glue was not rendered")),
        };
        self.clip_job_ended(job.request, made);
    }

    /// Start the render of the first glue that waits, when the render of
    /// the session is free and each sound that the glue plays is ready.
    fn start_waiting_glue(&mut self) {
        if self.rendering() {
            return;
        }
        let Some(at) = self.clip_jobs.jobs.iter().position(|job| matches!(job.stage, Stage::Waiting(_))) else {
            return;
        };
        let rate = self.engine.stream.info.sample_rate;
        let ready = match &self.clip_jobs.jobs[at].stage {
            Stage::Waiting(glue) => {
                let project = glue.project.clone();
                self.render_sounds_ready(&project, rate)
            }
            _ => false,
        };
        if !ready {
            return;
        }
        let job = self.clip_jobs.jobs.remove(at);
        let Stage::Waiting(glue) = job.stage else {
            return;
        };
        let id = job.request.id;
        let Glue { project, opts, file } = *glue;
        let path = file.path().to_path_buf();
        self.clip_jobs.jobs.insert(at, ClipJob { request: job.request, stage: Stage::Rendering { file } });
        match self.render_snapshot(project, &path, &opts) {
            Ok(()) => self.render_for_clip_job(id),
            Err(err) => self.clip_job_rendered(id, Err(err)),
        }
    }

    /// Take in the loudest samples that the jobs found, and start a glue
    /// that waits. Gives true when a job of a normalize ended.
    pub(super) fn poll_clip_jobs(&mut self) -> bool {
        let stopped = self.clip_jobs.stopping.len();
        self.clip_jobs.stopping.retain(|work| !work.is_done());
        let mut news = self.clip_jobs.stopping.len() < stopped;
        let measured: Vec<u64> = self
            .clip_jobs
            .jobs
            .iter()
            .filter(|job| matches!(&job.stage, Stage::Measuring { work, .. } if work.is_done()))
            .map(|job| job.request.id)
            .collect();
        for id in measured {
            news = true;
            let Some(ClipJob { request, stage: Stage::Measuring { work, .. } }) = self.clip_jobs.take(id) else {
                continue;
            };
            let peak = match work.take() {
                Some(Ok(peak)) => peak,
                Some(Err(_)) | None => Err(anyhow!("the normalize stopped unexpectedly")),
            };
            self.clip_job_ended(request, peak.map(Made::Peak));
        }
        self.start_waiting_glue();
        news
    }

    /// What the jobs leave for the loop: each job that runs, each thread of
    /// a stopped normalize and each render of a stopped glue is in flight.
    pub(super) fn clip_jobs_agenda(&self) -> Agenda {
        let jobs = &self.clip_jobs;
        let running = jobs.jobs.len() + jobs.stopping.len() + jobs.dropping.len();
        Agenda { in_flight: u32::try_from(running).unwrap_or(u32::MAX), ..Agenda::default() }
    }

    /// Land the result of job `id`, which ended, as one edit: the gain of a
    /// normalized clip, or the clip of a glue in place of the clips that it
    /// joins. A job lands nowhere when what its result depends on changed.
    ///
    /// # Errors
    ///
    /// A job that is not there or has not ended, or why its work failed.
    pub(crate) fn clip_job_apply(&mut self, id: u64) -> Result<ClipJobApplied> {
        if self.clip_jobs.find(id).is_some() {
            bail!("clip job {id} has not ended");
        }
        let Ended { request, made } = self.clip_jobs.take_ended(id).with_context(|| format!("no clip job {id}"))?;
        let kind = request.ask.kind();
        let made = made?;
        if let Some(state) = self.clip_job_stale(&request) {
            let unused = match made {
                Made::Glued(file) => self.clip_job_unused(file),
                Made::Peak(_) => None,
            };
            return Ok(ClipJobApplied { unused, ..ClipJobApplied::nowhere(state, kind) });
        }
        match (request.ask, made) {
            (Ask::Normalize { level }, Made::Peak(peak)) => {
                let gain = self.normalize_land(request.clips[0].id, level, peak)?;
                Ok(ClipJobApplied { gain: Some(gain), ..ClipJobApplied::nowhere(Landed::Done, kind) })
            }
            (Ask::Glue, Made::Glued(file)) => {
                let now: Vec<Arc<Clip>> = request.clips.iter().filter_map(|c| self.doc.project.clip(c.id).cloned()).collect();
                let clip = self.glue_land(request.part, &now, file.path())?;
                Ok(ClipJobApplied {
                    id: Some(clip),
                    file: Some(file.path().to_path_buf()),
                    glued: Some(now.len()),
                    ..ClipJobApplied::nowhere(Landed::Done, kind)
                })
            }
            _ => bail!("clip job {id} made what another kind of job makes"),
        }
    }

    /// Why the result of a job does not fit the project now: a clip is
    /// gone, or it left its part, or the tempo changed, or what the result
    /// depends on changed. A normalize depends on the file, the offset and
    /// the edit list of its clip, and on the seconds of the file that it
    /// plays. A glue depends on all that its clips play and where they
    /// are, in their order. A name depends on nothing.
    fn clip_job_stale(&self, request: &Request) -> Option<Landed> {
        let project = &self.doc.project;
        let mut now = Vec::with_capacity(request.clips.len());
        for clip in &request.clips {
            let Some((on, _)) = project.find_clip(clip.id) else {
                return Some(Landed::Gone);
            };
            let Some(clip_now) = project.clip(clip.id) else {
                return Some(Landed::Gone);
            };
            if on != request.part {
                return Some(Landed::Changed);
            }
            now.push((clip, clip_now));
        }
        if project.tempo_stamp() != request.tempo {
            return Some(Landed::Changed);
        }
        let same = |(then, now): &(&Arc<Clip>, &Arc<Clip>)| {
            Arc::ptr_eq(then, now)
                || match request.ask {
                    Ask::Normalize { .. } => {
                        let seconds = |clip: &Clip| audio_source(clip).map(|(_, offset, _)| self.played_seconds(clip, offset));
                        audio_source(then) == audio_source(now) && seconds(then) == seconds(now)
                    }
                    Ask::Glue => glue_sound(then) == glue_sound(now),
                }
        };
        if !now.iter().all(same) {
            return Some(Landed::Changed);
        }
        let order = project.part(request.part).map(|p| in_order(p.clips.iter(), &request.ids()));
        (request.ask == Ask::Glue && order.as_ref() != Some(&request.order)).then_some(Landed::Changed)
    }
}
#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::{BackendChoice, BackendOptions};

    use super::*;
    use crate::doorbell::Waiter;
    use crate::model::Factor;
    use crate::session::document::{ClipOpts, PartOpts};

    /// A session on the null backend whose workers ring `waiter`, whose
    /// project is in `dir` (its media in `dir/media`), and that decodes
    /// apart each sound file, however short: the kernel thread decodes
    /// none.
    fn session(waiter: &Waiter, dir: &Path) -> Session {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        let mut session = Session::new(&backend, Registry::with_builtins()).unwrap();
        session.set_doorbell(waiter.doorbell().clone(), crate::jobs::Mode::Threads);
        session.sounds.audio.decode_apart_past(0.0);
        session.opened.path = Some(dir.join("song"));
        session
    }

    /// A second of a tone at half of full scale (-6.02 dB).
    fn tone(dir: &Path, name: &str) -> PathBuf {
        let wav = dir.join(name);
        let mut w = paw_engine::wav::Writer::create(&wav, 48_000, paw_engine::wav::WavFormat::Int16).unwrap();
        for _ in 0..48_000 {
            w.write(0.5).unwrap();
        }
        w.finish().unwrap();
        wav
    }

    /// Clips of `files` one after another on a new part, as one undo step.
    fn clips_of(session: &mut Session, files: &[&Path]) -> Vec<Id> {
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        let mut ids = Vec::new();
        let mut start = 0.0;
        for file in files {
            let id = session.clip_add(part, ClipOpts { file: Some(file.to_path_buf()), start, ..ClipOpts::default() }).unwrap();
            start += session.doc.project.clip(id).unwrap().length;
            ids.push(id);
        }
        session.checkpoint();
        session.flush();
        ids
    }

    /// Turn the upkeep until `done`. Between turns the clock moves to the
    /// next due time of the session, as the loop wakes then, or else the
    /// test waits for a ring.
    fn until(session: &mut Session, waiter: &Waiter, done: impl Fn(&Session) -> bool) {
        loop {
            session.idle();
            if done(session) {
                return;
            }
            match session.agenda(session.clock.now).next_due {
                Some(due) => session.set_now(due.max(session.clock.now)),
                None => {
                    waiter.wait(None).unwrap();
                    waiter.doorbell().take();
                }
            }
        }
    }

    fn until_ended(session: &mut Session, waiter: &Waiter) {
        until(session, waiter, |s| s.clip_jobs_agenda().in_flight == 0);
    }

    fn until_rendering(session: &mut Session, waiter: &Waiter) {
        until(session, waiter, Session::rendering);
    }

    fn gain_of(session: &Session, id: Id) -> f64 {
        match &session.doc.project.clip(id).unwrap().content {
            ClipContent::Audio { gain, .. } => *gain,
            _ => panic!("an audio clip"),
        }
    }

    fn edit(session: &mut Session, id: Id, change: impl FnOnce(&mut Clip)) {
        session
            .doc
            .edit(|p| {
                change(p.clip_mut(id).unwrap());
                Ok(())
            })
            .unwrap();
    }

    /// The files in `dir`, by name, none when it is not there.
    fn files_in(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir)
            .map(|list| list.filter_map(|e| Some(e.ok()?.file_name().to_string_lossy().into_owned())).collect())
            .unwrap_or_default();
        names.sort();
        names
    }

    fn peak_of(file: &Path) -> f32 {
        let data = AudioData::load(file).unwrap();
        data.channels.iter().flatten().fold(0f32, |m, s| m.max(s.abs()))
    }

    #[test]
    fn a_normalize_returns_before_its_work_and_lands_its_gain_with_no_decode_on_the_kernel_thread() {
        let dir = tempfile::tempdir().unwrap();
        let waiter = Waiter::new().unwrap();
        let mut session = session(&waiter, dir.path());
        let id = clips_of(&mut session, &[&tone(dir.path(), "vox.wav")])[0];

        let asked = session.clip_normalize(id, -12.0).unwrap();
        let job = asked.job.expect("a job runs");
        assert!(gain_of(&session, id).abs() < 1e-9, "the ask changes nothing");
        assert_eq!(session.in_flight(session.clock.now), [("clip_jobs", 1)], "its work is in flight until a turn takes it in");
        let not_yet = session.clip_job_apply(job).unwrap_err().to_string();
        assert_eq!(not_yet, format!("clip job {job} has not ended"));

        until_ended(&mut session, &waiter);
        let landed = session.clip_job_apply(job).unwrap();
        assert_eq!(landed.state, Landed::Done);
        assert!((gain_of(&session, id) - (-12.0 + 6.0206)).abs() < 1e-3, "the loudest sample at -12 dB: {}", gain_of(&session, id));
        assert_eq!(session.sounds.audio.on_kernel.decodes, 0, "the kernel thread decoded nothing");
    }

    #[test]
    fn a_job_lands_nowhere_when_what_its_result_depends_on_changed_and_a_dropped_glue_file_goes_to_unused() {
        type Race = fn(&mut Session, Id);
        let rows: [(&str, Race, Option<Landed>, Option<Landed>); 8] = [
            ("the clip is renamed", |s, id| edit(s, id, |c| c.name = "other".into()), Some(Landed::Done), Some(Landed::Done)),
            ("the clip moves", |s, id| edit(s, id, |c| c.start += 8.0), Some(Landed::Done), Some(Landed::Changed)),
            ("the clip gain changes", |s, id| edit(s, id, |c| {
                if let ClipContent::Audio { gain, .. } = &mut c.content {
                    *gain = -3.0;
                }
            }), Some(Landed::Done), Some(Landed::Changed)),
            ("the clip is trimmed", |s, id| edit(s, id, |c| c.length /= 2.0), Some(Landed::Changed), Some(Landed::Changed)),
            ("an edit is added", |s, id| {
                s.clip_edit_add(id, AudioEdit::Reverse).unwrap();
            }, Some(Landed::Changed), Some(Landed::Changed)),
            ("the tempo changes", |s, _| s.doc.tempo_set(0.0, 90.0, None).unwrap(), Some(Landed::Changed), Some(Landed::Changed)),
            ("the clip is deleted", |s, id| s.doc.clip_remove(id).unwrap(), Some(Landed::Gone), Some(Landed::Gone)),
            ("another project opens", |s, _| s.project_new(), None, None),
        ];
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (tone(dir.path(), "a.wav"), tone(dir.path(), "b.wav"));
        for (race, during, normalized, glued) in rows {
            for (kind, landed) in [(ClipJobKind::Normalize, normalized), (ClipJobKind::Glue, glued)] {
                let song = tempfile::tempdir().unwrap();
                let waiter = Waiter::new().unwrap();
                let mut session = session(&waiter, song.path());
                let ids = clips_of(&mut session, &[&a, &b]);
                let job = match kind {
                    ClipJobKind::Normalize => session.clip_normalize(ids[0], -12.0),
                    ClipJobKind::Glue => session.clip_glue(&ids[..1]),
                }
                .unwrap()
                .job
                .unwrap();
                during(&mut session, ids[0]);
                until_ended(&mut session, &waiter);
                let what = format!("{race}, {kind:?}");
                let Some(state) = landed else {
                    assert!(session.clip_job_apply(job).is_err(), "{what}: the job is gone with its project");
                    assert!(files_in(&song.path().join("media")).is_empty(), "{what}: no file of the glue is left in media/");
                    continue;
                };
                let applied = session.clip_job_apply(job).unwrap();
                assert_eq!(applied.state, state, "{what}");
                let unused = files_in(&song.path().join("unused/media"));
                match (kind, state) {
                    (ClipJobKind::Glue, Landed::Done) => assert!(unused.is_empty(), "{what}: the glued file is used"),
                    (ClipJobKind::Glue, _) => {
                        assert_eq!(applied.unused.as_deref().map(Path::exists), Some(true), "{what}: {applied:?}");
                        assert_eq!(unused.len(), 1, "{what}: the file of the glue is in unused/");
                        assert!(files_in(&song.path().join("media")).is_empty(), "{what}: and not in media/");
                    }
                    (ClipJobKind::Normalize, Landed::Done) => {
                        assert!((gain_of(&session, ids[0]) - (-12.0 + 6.0206)).abs() < 1e-3, "{what}: the gain lands");
                    }
                    (ClipJobKind::Normalize, _) => {
                        if session.doc.project.clip(ids[0]).is_some() {
                            assert!(gain_of(&session, ids[0]).abs() < 1e-9 || race == "the clip gain changes", "{what}: no gain lands");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_same_ask_again_stops_the_job_and_another_ask_on_its_clip_takes_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let waiter = Waiter::new().unwrap();
        let mut session = session(&waiter, dir.path());
        let id = clips_of(&mut session, &[&tone(dir.path(), "vox.wav")])[0];
        let first = session.clip_normalize(id, -12.0).unwrap().job.unwrap();

        let again = session.clip_normalize(id, -12.0).unwrap();
        assert_eq!((again.job, again.stopped), (None, Some(first)), "the same key twice stops the job");
        let other = session.clip_normalize(id, -3.0).unwrap();
        let second = other.job.unwrap();
        assert_eq!(other.stopped, None, "nothing ran to stop");
        let third = session.clip_normalize(id, -1.0).unwrap();
        assert_eq!(third.stopped, Some(second), "another level takes the place of the job");

        until_ended(&mut session, &waiter);
        assert!(session.clip_job_apply(first).is_err() && session.clip_job_apply(second).is_err(), "a stopped job lands nowhere");
        assert_eq!(session.clip_job_apply(third.job.unwrap()).unwrap().state, Landed::Done);
        assert!((gain_of(&session, id) - (-1.0 + 6.0206)).abs() < 1e-3, "the last ask lands");
    }

    #[test]
    fn a_job_that_ended_and_did_not_land_does_not_stop_the_same_ask_again() {
        let dir = tempfile::tempdir().unwrap();
        let waiter = Waiter::new().unwrap();
        let mut session = session(&waiter, dir.path());
        let ids = clips_of(&mut session, &[&tone(dir.path(), "a.wav"), &tone(dir.path(), "b.wav")]);
        for kind in [ClipJobKind::Normalize, ClipJobKind::Glue] {
            let ask = |s: &mut Session| match kind {
                ClipJobKind::Normalize => s.clip_normalize(ids[0], -12.0).unwrap(),
                ClipJobKind::Glue => s.clip_glue(&ids[..1]).unwrap(),
            };
            let first = ask(&mut session).job.unwrap();
            until_ended(&mut session, &waiter);
            let again = ask(&mut session);
            assert_eq!(again.stopped, None, "{kind:?}: no job ran");
            assert!(again.job.is_some(), "{kind:?}: the same ask starts a job");
            assert!(session.clip_job_apply(first).is_err(), "{kind:?}: the result before is dropped");
            assert!(session.clip_job_cancel(again.job.unwrap()));
            until_ended(&mut session, &waiter);
        }
        assert_eq!(files_in(&dir.path().join("unused/media")).len(), 1, "the file of the glue that ended and did not land is in unused/");
    }

    #[test]
    fn a_glue_of_long_files_returns_before_its_render_and_the_kernel_thread_decodes_none() {
        let dir = tempfile::tempdir().unwrap();
        let waiter = Waiter::new().unwrap();
        let mut session = session(&waiter, dir.path());
        let (a, b) = (tone(dir.path(), "a.wav"), tone(dir.path(), "b.wav"));
        let ids = clips_of(&mut session, &[&a, &b]);
        let before = session.doc.project.clone();

        let job = session.clip_glue(&ids[..1]).unwrap().job.unwrap();
        assert!(Arc::ptr_eq(&before.parts[0], &session.doc.project.parts[0]), "the ask changes nothing");
        assert_eq!(session.in_flight(session.clock.now).iter().find(|(name, _)| *name == "clip_jobs"), Some(&("clip_jobs", 1)));

        until_ended(&mut session, &waiter);
        let landed = session.clip_job_apply(job).unwrap();
        assert_eq!((landed.state, landed.glued), (Landed::Done, Some(2)));
        let part = &session.doc.project.parts[0];
        assert_eq!(part.clips.iter().map(|c| c.id).collect::<Vec<_>>(), [landed.id.unwrap()], "one clip in place of the two");
        assert_eq!(session.sounds.audio.on_kernel.decodes, 0, "the kernel thread decoded nothing");
        assert!(landed.file.unwrap().exists(), "the glued file is written");
    }

    #[test]
    fn a_normalize_and_a_glue_play_the_edit_list_of_their_clips() {
        let dir = tempfile::tempdir().unwrap();
        let waiter = Waiter::new().unwrap();
        let mut session = session(&waiter, dir.path());
        let (a, b) = (tone(dir.path(), "a.wav"), tone(dir.path(), "b.wav"));
        let plain = clips_of(&mut session, &[&a, &b]);
        let edited = clips_of(&mut session, &[&a, &b]);
        for id in &edited {
            session.clip_edit_add(*id, AudioEdit::Gain { from: 0.0, to: 1.0, db: 6.0206 }).unwrap();
        }

        let job = session.clip_normalize(edited[0], -12.0).unwrap().job.unwrap();
        until_ended(&mut session, &waiter);
        session.clip_job_apply(job).unwrap();
        assert!((gain_of(&session, edited[0]) - -12.0).abs() < 1e-3, "the edit doubles the loudest sample: {}", gain_of(&session, edited[0]));

        let mut glued = Vec::new();
        for ids in [&plain, &edited] {
            let job = session.clip_glue(&ids[1..2]).unwrap().job.unwrap();
            until_ended(&mut session, &waiter);
            glued.push(session.clip_job_apply(job).unwrap().file.unwrap());
        }
        let ratio = peak_of(&glued[1]) / peak_of(&glued[0]);
        assert!((ratio - 2.0).abs() < 1e-2, "the glue of the edited clips is twice as loud: {ratio}");
    }

    #[test]
    fn a_glue_waits_behind_the_bake_of_a_stretched_clip_and_a_stop_while_it_waits_or_renders_lands_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (tone(dir.path(), "a.wav"), tone(dir.path(), "b.wav"));
        for stop in [None, Some("waits"), Some("renders")] {
            let song = tempfile::tempdir().unwrap();
            let waiter = Waiter::new().unwrap();
            let mut session = session(&waiter, song.path());
            let ids = clips_of(&mut session, &[&a, &b]);
            edit(&mut session, ids[1], |c| c.stretch = Factor(2.0));
            let job = session.clip_glue(&ids[..1]).unwrap().job.unwrap();
            assert!(!session.rendering(), "{stop:?}: the glue waits for the stretched sound");
            match stop {
                Some("waits") => assert!(session.clip_job_cancel(job)),
                Some(_) => {
                    until_rendering(&mut session, &waiter);
                    assert!(session.clip_job_cancel(job));
                }
                None => {}
            }
            until_ended(&mut session, &waiter);
            match stop {
                None => {
                    assert_eq!(session.clip_job_apply(job).unwrap().state, Landed::Done, "the glue ends with no due time");
                    assert_eq!(session.doc.project.parts[0].clips.len(), 1);
                }
                Some(_) => {
                    assert!(session.clip_job_apply(job).is_err(), "{stop:?}: nothing to land");
                    assert_eq!(session.doc.project.parts[0].clips.len(), 2, "{stop:?}: the clips stay");
                    assert!(files_in(&song.path().join("media")).is_empty(), "{stop:?}: no file of the glue in media/");
                }
            }
        }
    }
}
