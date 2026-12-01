//! The jobs on audio clips of the session: those that run, those whose
//! work ended and wait to land, and the rules that say whether a result
//! still fits the project. The glue in `session/clip_jobs.rs` starts the
//! work, renders the glues, moves the files that land nowhere and lands
//! the results.

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

use anyhow::{Context, Result, anyhow, bail};
use serde::Serialize;
use serde_json::Value;

use super::super::RenderOpts;
use super::super::clipops::played_seconds;
use super::super::files_watch::OwnFile;
use crate::edits::AudioEdit;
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
pub(in crate::session) enum Ask {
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

/// What the work of a job made.
enum Made {
    /// The loudest sample that the clip plays.
    Peak(f32),
    /// The file of the glue, claimed until it lands.
    Glued(OwnFile),
}

/// The job of a normalize: it gives the loudest sample that the clip plays.
pub(in crate::session) type Measure = Handle<Result<f32>>;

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
pub(in crate::session) struct Glue {
    pub project: Project,
    pub opts: RenderOpts,
    pub file: OwnFile,
}

/// A glue whose render starts now: the job, and what the render plays
/// and writes.
pub(in crate::session) struct GlueStart {
    pub id: u64,
    pub project: Project,
    pub opts: RenderOpts,
    pub path: PathBuf,
}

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

struct ClipJob {
    request: Request,
    stage: Stage,
}

/// A job whose work ended, and what it made: it waits to land.
struct Ended {
    request: Request,
    made: Result<Made>,
}

/// The jobs that an ask on some clips meets: the jobs on them that ended,
/// and the job on them that runs, with whether it is the same ask.
pub(in crate::session) struct Met {
    pub ended: Vec<u64>,
    pub running: Option<(u64, bool)>,
}

/// What stopping a job left for the glue.
pub(in crate::session) enum Stopped {
    /// No job has the number.
    Missing,
    /// The job stopped, and nothing more is to do.
    Done,
    /// The job ended with the file of a glue: it goes to `unused/`.
    Unused(OwnFile),
    /// The render of the glue runs: the glue stops it.
    Render,
}

/// A job whose work ended: the session says so (`clip.job`).
pub(in crate::session) struct JobEnd {
    pub job: u64,
    pub kind: ClipJobKind,
    /// The file of the oldest result past [`ENDED_KEPT`], which is
    /// dropped: it goes to `unused/`.
    pub unused: Option<OwnFile>,
}

/// What the end of the render of a glue left for the glue.
pub(in crate::session) enum Rendered {
    /// No job waits for the render.
    Nothing,
    /// The job was stopped: its file goes to `unused/`.
    Unused(OwnFile),
    /// The job ended. The file of a failed render goes to `unused/`.
    Ended { unused: Option<OwnFile>, end: JobEnd },
}

/// Where the result of an ended job goes.
pub(in crate::session) enum Landing {
    /// Nowhere: what the result depends on changed. The file of a glue
    /// goes to `unused/`.
    Nowhere { state: Landed, unused: Option<OwnFile> },
    /// The gain of clip `clip` that brings `peak` to `level` dB.
    Gain { clip: Id, level: f64, peak: f32 },
    /// The clip of `file` in place of the clips `clips` of part `part`.
    Glue { part: Id, clips: Vec<Id>, file: OwnFile },
}

/// The jobs on audio clips of the session.
#[derive(Default)]
pub(in crate::session) struct ClipJobs {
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
    /// The number that the next job gets.
    pub(in crate::session) fn next_id(&self) -> u64 {
        self.next
    }

    /// The jobs that an ask of `ask` on the clips `ids` meets.
    pub(in crate::session) fn met(&self, ask: Ask, ids: &HashSet<Id>) -> Met {
        let ended = self.ended.iter().map(|e| &e.request).filter(|r| !r.ids().is_disjoint(ids)).map(|r| r.id).collect();
        let running = self.jobs.iter().map(|job| &job.request).find(|r| !r.ids().is_disjoint(ids)).map(|r| (r.id, r.ask == ask && r.ids() == *ids));
        Met { ended, running }
    }

    /// Start a normalize of `clip` on part `part` of `project`, whose work
    /// `work` stops when `cancel` is set.
    pub(in crate::session) fn measure(&mut self, level: f64, part: Id, clip: Arc<Clip>, project: &Project, cancel: Arc<AtomicBool>, work: Measure) {
        self.push(Ask::Normalize { level }, part, vec![clip], project, Stage::Measuring { cancel, work });
    }

    /// A glue of `clips` of part `part` of `project` waits for the render
    /// of the session.
    pub(in crate::session) fn glue(&mut self, part: Id, clips: Vec<Arc<Clip>>, project: &Project, glue: Glue) {
        self.push(Ask::Glue, part, clips, project, Stage::Waiting(Box::new(glue)));
    }

    fn push(&mut self, ask: Ask, part: Id, clips: Vec<Arc<Clip>>, project: &Project, stage: Stage) {
        let id = self.next;
        self.next += 1;
        let ids: HashSet<Id> = clips.iter().map(|c| c.id).collect();
        let order = project.part(part).map(|p| in_order(p.clips.iter(), &ids)).unwrap_or_default();
        let request = Request { id, ask, part, clips, order, tempo: project.tempo_stamp() };
        self.jobs.push(ClipJob { request, stage });
    }

    /// Stop job `id`, or drop its result when it ended.
    pub(in crate::session) fn stop(&mut self, id: u64) -> Stopped {
        if let Some(ended) = self.take_ended(id) {
            return match ended.made {
                Ok(Made::Glued(file)) => Stopped::Unused(file),
                _ => Stopped::Done,
            };
        }
        let Some(job) = self.take(id) else {
            return Stopped::Missing;
        };
        match job.stage {
            Stage::Measuring { cancel, work } => {
                cancel.store(true, Relaxed);
                self.stopping.push(work);
                Stopped::Done
            }
            Stage::Rendering { file } => {
                self.dropping.insert(id, file);
                Stopped::Render
            }
            Stage::Waiting(_) => Stopped::Done,
        }
    }

    /// The numbers of each job that runs and each job that ended.
    pub(in crate::session) fn ids(&self) -> Vec<u64> {
        let jobs = self.jobs.iter().map(|job| job.request.id);
        jobs.chain(self.ended.iter().map(|e| e.request.id)).collect()
    }

    /// The render of the glue of job `id` ended with `result`.
    pub(in crate::session) fn rendered(&mut self, id: u64, result: Result<()>) -> Rendered {
        if let Some(file) = self.dropping.remove(&id) {
            return Rendered::Unused(file);
        }
        let Some(job) = self.take(id) else {
            return Rendered::Nothing;
        };
        let (unused, made) = match (job.stage, result) {
            (Stage::Rendering { file }, Ok(())) => (None, Ok(Made::Glued(file))),
            (Stage::Rendering { file }, Err(err)) => (Some(file), Err(err)),
            (_, Err(err)) => (None, Err(err)),
            (_, Ok(())) => (None, Err(anyhow!("the glue was not rendered"))),
        };
        Rendered::Ended { unused, end: self.end(job.request, made) }
    }

    /// The project of the first glue that waits for the render.
    pub(in crate::session) fn waiting_glue(&self) -> Option<&Project> {
        self.jobs.iter().find_map(|job| match &job.stage {
            Stage::Waiting(glue) => Some(&glue.project),
            _ => None,
        })
    }

    /// The render of the first glue that waits starts: the glue gives it.
    pub(in crate::session) fn start_glue(&mut self) -> Option<GlueStart> {
        let at = self.jobs.iter().position(|job| matches!(job.stage, Stage::Waiting(_)))?;
        let job = self.jobs.remove(at);
        let Stage::Waiting(glue) = job.stage else {
            return None;
        };
        let id = job.request.id;
        let Glue { project, opts, file } = *glue;
        let path = file.path().to_path_buf();
        self.jobs.insert(at, ClipJob { request: job.request, stage: Stage::Rendering { file } });
        Some(GlueStart { id, project, opts, path })
    }

    /// Take in the loudest samples that the jobs found. Gives whether a
    /// job of a normalize ended, and the jobs that ended.
    pub(in crate::session) fn poll(&mut self) -> (bool, Vec<JobEnd>) {
        let stopped = self.stopping.len();
        self.stopping.retain(|work| !work.is_done());
        let mut news = self.stopping.len() < stopped;
        let measured: Vec<u64> = self
            .jobs
            .iter()
            .filter(|job| matches!(&job.stage, Stage::Measuring { work, .. } if work.is_done()))
            .map(|job| job.request.id)
            .collect();
        let mut ends = Vec::new();
        for id in measured {
            news = true;
            let Some(ClipJob { request, stage: Stage::Measuring { work, .. } }) = self.take(id) else {
                continue;
            };
            let peak = match work.take() {
                Some(Ok(peak)) => peak,
                Some(Err(_)) | None => Err(anyhow!("the normalize stopped unexpectedly")),
            };
            ends.push(self.end(request, peak.map(Made::Peak)));
        }
        (news, ends)
    }

    /// The jobs in flight: each job that runs, each thread of a stopped
    /// normalize and each render of a stopped glue.
    pub(in crate::session) fn in_flight(&self) -> usize {
        self.jobs.len() + self.stopping.len() + self.dropping.len()
    }

    /// Take the result of job `id`, which ended, and say where it goes in
    /// `project`.
    ///
    /// # Errors
    ///
    /// A job that is not there or has not ended, or why its work failed.
    pub(in crate::session) fn land(&mut self, id: u64, project: &Project) -> Result<(ClipJobKind, Landing)> {
        if self.jobs.iter().any(|job| job.request.id == id) {
            bail!("clip job {id} has not ended");
        }
        let Ended { request, made } = self.take_ended(id).with_context(|| format!("no clip job {id}"))?;
        let kind = request.ask.kind();
        let made = made?;
        if let Some(state) = request.stale(project) {
            let unused = match made {
                Made::Glued(file) => Some(file),
                Made::Peak(_) => None,
            };
            return Ok((kind, Landing::Nowhere { state, unused }));
        }
        let landing = match (request.ask, made) {
            (Ask::Normalize { level }, Made::Peak(peak)) => Landing::Gain { clip: request.clips[0].id, level, peak },
            (Ask::Glue, Made::Glued(file)) => {
                Landing::Glue { part: request.part, clips: request.clips.iter().map(|c| c.id).collect(), file }
            }
            _ => bail!("clip job {id} made what another kind of job makes"),
        };
        Ok((kind, landing))
    }

    /// The work of a job ended: it waits to land. The oldest result past
    /// [`ENDED_KEPT`] is dropped.
    fn end(&mut self, request: Request, made: Result<Made>) -> JobEnd {
        let (job, kind) = (request.id, request.ask.kind());
        self.ended.push_back(Ended { request, made });
        let mut unused = None;
        if self.ended.len() > ENDED_KEPT
            && let Some(oldest) = self.ended.pop_front()
            && let Ok(Made::Glued(file)) = oldest.made
        {
            unused = Some(file);
        }
        JobEnd { job, kind, unused }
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

impl Request {
    fn ids(&self) -> HashSet<Id> {
        self.clips.iter().map(|c| c.id).collect()
    }

    /// Why the result of the job does not fit `project` now: a clip is
    /// gone, or it left its part, or the tempo changed, or what the result
    /// depends on changed. A normalize depends on the file, the offset and
    /// the edit list of its clip, and on the seconds of the file that it
    /// plays. A glue depends on all that its clips play and where they
    /// are, in their order. A name depends on nothing.
    fn stale(&self, project: &Project) -> Option<Landed> {
        let mut now = Vec::with_capacity(self.clips.len());
        for clip in &self.clips {
            let Some((on, _)) = project.find_clip(clip.id) else {
                return Some(Landed::Gone);
            };
            let Some(clip_now) = project.clip(clip.id) else {
                return Some(Landed::Gone);
            };
            if on != self.part {
                return Some(Landed::Changed);
            }
            now.push((clip, clip_now));
        }
        if project.tempo_stamp() != self.tempo {
            return Some(Landed::Changed);
        }
        let same = |(then, now): &(&Arc<Clip>, &Arc<Clip>)| {
            Arc::ptr_eq(then, now)
                || match self.ask {
                    Ask::Normalize { .. } => {
                        let played = |clip: &Clip| audio_source(clip).map(|(_, offset, _)| played_seconds(project, clip, offset));
                        audio_source(then) == audio_source(now) && played(then) == played(now)
                    }
                    Ask::Glue => glue_sound(then) == glue_sound(now),
                }
        };
        if !now.iter().all(same) {
            return Some(Landed::Changed);
        }
        let order = project.part(self.part).map(|p| in_order(p.clips.iter(), &self.ids()));
        (self.ask == Ask::Glue && order.as_ref() != Some(&self.order)).then_some(Landed::Changed)
    }
}

/// The file, the offset and the edit list of an audio clip.
pub(in crate::session) fn audio_source(clip: &Clip) -> Option<(&Path, f64, &[AudioEdit])> {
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
