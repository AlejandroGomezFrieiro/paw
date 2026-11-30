//! The jobs on audio clips that need their whole sound: normalize, which
//! finds the loudest sample on a thread of its own, and glue, which renders
//! the clips on the render of the session. The kernel thread does not wait
//! for either: a key starts the job and returns.
//!
//! A job keeps the clips as they were when it was asked for. When its work
//! ends, the session says `clip.job`, and the runtime lands the result
//! ([`Session::clip_job_apply`]) as one undo step. A job whose clips
//! changed, moved or went away while it ran lands nowhere. A project that
//! opens stops each job of the project before. One clip has one job at a
//! time: the same ask again stops the job, and another ask on its clips
//! takes its place.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};

use anyhow::{Context, Result, anyhow, bail};
use paw_engine::AudioData;
use paw_engine::DiskStore;
use serde::Serialize;

use super::files_watch::OwnFile;
use super::{RenderOpts, Session};
use crate::clock::Agenda;
use crate::doorbell::Woken;
use crate::edits::AudioEdit;
use crate::events::{ClipJobEnded, KernelEvent as E};
use crate::model::{Clip, ClipContent, Id, Project};

/// What a job does with its clips.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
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

/// Where a job is.
enum Stage {
    /// A thread finds the loudest sample; `cancel` stops it.
    Measuring { cancel: Arc<AtomicBool> },
    /// A glue waits for the render of the session and for the sounds that
    /// it plays.
    Waiting(Box<Glue>),
    /// The render of the session makes the file of a glue.
    Rendering { file: OwnFile },
    Ended(Result<Made>),
}

/// A glue that waits to render: the clips alone on a bare part, how to
/// render them, and the file to render into.
struct Glue {
    project: Project,
    opts: RenderOpts,
    file: OwnFile,
}

/// The loudest sample that the thread of a normalize found, by job.
type PeakFound = (u64, Result<f32>);

struct ClipJob {
    id: u64,
    ask: Ask,
    part: Id,
    /// The clips as they were when the job was asked for, the named one
    /// first. A clip of the project that is not the same `Arc` changed.
    clips: Vec<Arc<Clip>>,
    /// The tempo map when the job was asked for (`Project::tempo_stamp`).
    tempo: u64,
    stage: Stage,
}

impl ClipJob {
    fn ids(&self) -> HashSet<Id> {
        self.clips.iter().map(|c| c.id).collect()
    }
}

/// The jobs on audio clips of the session.
pub(crate) struct ClipJobs {
    next: u64,
    jobs: Vec<ClipJob>,
    /// The loudest samples that the threads found, by job.
    peaks: (Sender<PeakFound>, Receiver<PeakFound>),
    /// Jobs that were stopped while their thread runs: in flight until it
    /// ends.
    stopping: HashSet<u64>,
}

impl Default for ClipJobs {
    fn default() -> Self {
        Self { next: 0, jobs: Vec::new(), peaks: channel(), stopping: HashSet::new() }
    }
}

impl ClipJobs {
    fn find(&mut self, id: u64) -> Option<&mut ClipJob> {
        self.jobs.iter_mut().find(|job| job.id == id)
    }

    fn take(&mut self, id: u64) -> Option<ClipJob> {
        let at = self.jobs.iter().position(|job| job.id == id)?;
        Some(self.jobs.remove(at))
    }
}

/// What starting a job did: the job that runs now, and the job of the same
/// clips that it stopped.
#[derive(Debug, Default, Serialize)]
pub(crate) struct ClipJobAsked {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stopped: Option<u64>,
}

/// Where the result of a job landed.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Landed {
    /// In the project, as one edit.
    Done,
    /// Nowhere: a clip of the job changed or moved, or the tempo changed.
    Changed,
    /// Nowhere: a clip of the job or its part is gone.
    Gone,
}

/// What [`Session::clip_job_apply`] gives.
#[derive(Debug, Serialize)]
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
}

impl ClipJobApplied {
    fn nowhere(state: Landed, kind: ClipJobKind) -> Self {
        Self { state, kind, gain: None, id: None, file: None, glued: None }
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
        let edits = match &clip.content {
            ClipContent::Audio { edits, .. } => edits.clone(),
            _ => Vec::new(),
        };
        let input = PeakInput {
            decoded: self.audio.loaded(&file),
            seconds: self.played_seconds(&clip, offset),
            store: self.audio.store.clone(),
            file,
            edits,
            offset,
        };
        let job = self.clip_jobs.next;
        let cancel = Arc::new(AtomicBool::new(false));
        let (stop, results, bell) = (cancel.clone(), self.clip_jobs.peaks.0.clone(), self.bell.bell(Woken::CLIP_JOBS));
        std::thread::Builder::new()
            .name("normalize".into())
            .spawn(move || {
                let _ = results.send((job, input.peak(&stop)));
                bell.ring();
            })
            .context("starting the thread of the normalize")?;
        self.clip_job_push(ask, part, vec![clip], Stage::Measuring { cancel });
        Ok(asked)
    }

    /// Start a job that joins audio clips of one part into one clip that
    /// plays a new file (see [`glue_choice`](super::clipops)). The choice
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
        let start = picked.iter().map(|c| c.start).fold(f64::INFINITY, f64::min);
        let end = picked.iter().map(|c| c.start + c.length).fold(f64::NEG_INFINITY, f64::max);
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

    /// Stop the job that runs on any of `clips`. The same ask on the same
    /// clips only stops it: the start says false.
    fn clip_job_ask(&mut self, ask: Ask, clips: &[Arc<Clip>]) -> (ClipJobAsked, bool) {
        let ids: HashSet<Id> = clips.iter().map(|c| c.id).collect();
        let before = self.clip_jobs.jobs.iter().find(|job| !job.ids().is_disjoint(&ids)).map(|job| (job.id, job.ask == ask && job.ids() == ids));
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
        self.clip_jobs.jobs.push(ClipJob { id, ask, part, clips, tempo, stage });
    }

    /// Stop job `id`: its result lands nowhere. Gives whether it was there.
    pub(crate) fn clip_job_cancel(&mut self, id: u64) -> bool {
        let Some(job) = self.clip_jobs.take(id) else {
            return false;
        };
        match job.stage {
            Stage::Measuring { cancel } => {
                cancel.store(true, Relaxed);
                self.clip_jobs.stopping.insert(id);
            }
            Stage::Rendering { .. } => self.render_clip_job_cancel(id),
            Stage::Waiting(_) | Stage::Ended(_) => {}
        }
        true
    }

    /// Stop each job: another project opens.
    pub(super) fn clip_jobs_forget(&mut self) {
        let ids: Vec<u64> = self.clip_jobs.jobs.iter().map(|job| job.id).collect();
        for id in ids {
            self.clip_job_cancel(id);
        }
    }

    /// The render of the glue of job `id` ended.
    pub(super) fn clip_job_rendered(&mut self, id: u64, result: Result<()>) {
        let Some(job) = self.clip_jobs.find(id) else {
            return;
        };
        let stage = std::mem::replace(&mut job.stage, Stage::Ended(Err(anyhow!("the glue ended twice"))));
        job.stage = match (stage, result) {
            (Stage::Rendering { file }, Ok(())) => Stage::Ended(Ok(Made::Glued(file))),
            (_, Err(err)) => Stage::Ended(Err(err)),
            (_, Ok(())) => Stage::Ended(Err(anyhow!("the glue was not rendered"))),
        };
        self.doc.emit(E::ClipJobEnded(ClipJobEnded { job: id, kind: job.ask.kind() }));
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
        let job = &mut self.clip_jobs.jobs[at];
        let id = job.id;
        let Stage::Waiting(glue) = std::mem::replace(&mut job.stage, Stage::Ended(Err(anyhow!("the glue did not start")))) else {
            return;
        };
        let Glue { project, opts, file } = *glue;
        let path = file.path().to_path_buf();
        match self.render_snapshot(project, &path, &opts) {
            Ok(()) => {
                self.render_for_clip_job(id);
                if let Some(job) = self.clip_jobs.find(id) {
                    job.stage = Stage::Rendering { file };
                }
            }
            Err(err) => self.clip_job_rendered(id, Err(err)),
        }
    }

    /// Take in the loudest samples that the threads found, and start a glue
    /// that waits. Gives true when a thread ended.
    pub(super) fn poll_clip_jobs(&mut self) -> bool {
        let mut news = false;
        while let Ok((id, peak)) = self.clip_jobs.peaks.1.try_recv() {
            news = true;
            if self.clip_jobs.stopping.remove(&id) {
                continue;
            }
            if let Some(job) = self.clip_jobs.find(id) {
                job.stage = Stage::Ended(peak.map(Made::Peak));
                let kind = job.ask.kind();
                self.doc.emit(E::ClipJobEnded(ClipJobEnded { job: id, kind }));
            }
        }
        self.start_waiting_glue();
        news
    }

    /// What the jobs leave for the loop: each one that has not ended, and
    /// each thread of a stopped job, is in flight.
    pub(super) fn clip_jobs_agenda(&self) -> Agenda {
        let jobs = &self.clip_jobs;
        let running = jobs.jobs.iter().filter(|job| !matches!(job.stage, Stage::Ended(_))).count() + jobs.stopping.len();
        Agenda { in_flight: u32::try_from(running).unwrap_or(u32::MAX), ..Agenda::default() }
    }

    /// Land the result of job `id`, which ended, as one edit: the gain of a
    /// normalized clip, or the clip of a glue in place of the clips that it
    /// joins. A job whose clips changed or went away lands nowhere.
    ///
    /// # Errors
    ///
    /// A job that is not there or has not ended, or why its work failed.
    pub(crate) fn clip_job_apply(&mut self, id: u64) -> Result<ClipJobApplied> {
        if self.clip_jobs.find(id).is_some_and(|job| !matches!(job.stage, Stage::Ended(_))) {
            bail!("clip job {id} has not ended");
        }
        let job = self.clip_jobs.take(id).with_context(|| format!("no clip job {id}"))?;
        let kind = job.ask.kind();
        let Stage::Ended(made) = job.stage else {
            bail!("clip job {id} has not ended");
        };
        let made = made?;
        if let Some(state) = self.clip_job_stale(&job.clips, job.part, job.tempo) {
            return Ok(ClipJobApplied::nowhere(state, kind));
        }
        match (job.ask, made) {
            (Ask::Normalize { level }, Made::Peak(peak)) => {
                let gain = self.normalize_land(job.clips[0].id, level, peak)?;
                Ok(ClipJobApplied { gain: Some(gain), ..ClipJobApplied::nowhere(Landed::Done, kind) })
            }
            (Ask::Glue, Made::Glued(file)) => {
                let clip = self.glue_land(job.part, &job.clips, file.path())?;
                Ok(ClipJobApplied {
                    id: Some(clip),
                    file: Some(file.path().to_path_buf()),
                    glued: Some(job.clips.len()),
                    ..ClipJobApplied::nowhere(Landed::Done, kind)
                })
            }
            _ => bail!("clip job {id} made what another kind of job makes"),
        }
    }

    /// Why the clips of a job are not as they were: one is gone, or it
    /// changed or moved, or the tempo changed.
    fn clip_job_stale(&self, clips: &[Arc<Clip>], part: Id, tempo: u64) -> Option<Landed> {
        let project = &self.doc.project;
        for clip in clips {
            let Some((now_on, _)) = project.find_clip(clip.id) else {
                return Some(Landed::Gone);
            };
            let same = now_on == part && project.clip(clip.id).is_some_and(|now| Arc::ptr_eq(now, clip));
            if !same {
                return Some(Landed::Changed);
            }
        }
        (project.tempo_stamp() != tempo).then_some(Landed::Changed)
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::{BackendChoice, BackendOptions};

    use super::*;
    use crate::doorbell::Waiter;
    use crate::session::document::{ClipOpts, PartOpts};

    /// A session on the null backend whose workers ring `waiter`, and that
    /// decodes apart each sound file, however short: the kernel thread
    /// decodes none.
    fn session(waiter: &Waiter) -> Session {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        let mut session = Session::new(&backend, Registry::with_builtins()).unwrap();
        session.set_doorbell(waiter.doorbell().clone());
        session.audio.decode_apart_past(0.0);
        session
    }

    /// A second of a tone at half of full scale (-6.02 dB).
    fn tone(dir: &std::path::Path, name: &str) -> PathBuf {
        let wav = dir.join(name);
        let mut w = paw_engine::wav::Writer::create(&wav, 48_000, paw_engine::wav::WavFormat::Int16).unwrap();
        for _ in 0..48_000 {
            w.write(0.5).unwrap();
        }
        w.finish().unwrap();
        wav
    }

    /// Clips of `files` one after another on a new part, as one undo step.
    fn clips_of(session: &mut Session, files: &[&std::path::Path]) -> Vec<Id> {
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

    /// Turn the upkeep until no clip job is in flight, waiting for a ring
    /// between turns.
    fn until_ended(session: &mut Session, waiter: &Waiter) {
        loop {
            session.idle();
            if session.clip_jobs_agenda().in_flight == 0 {
                return;
            }
            waiter.wait(None).unwrap();
            waiter.doorbell().take();
        }
    }

    fn gain_of(session: &Session, id: Id) -> f64 {
        match &session.doc.project.clip(id).unwrap().content {
            ClipContent::Audio { gain, .. } => *gain,
            _ => panic!("an audio clip"),
        }
    }

    #[test]
    fn a_normalize_returns_before_its_work_and_lands_one_edit_with_no_decode_on_the_kernel_thread() {
        let dir = tempfile::tempdir().unwrap();
        let waiter = Waiter::new().unwrap();
        let mut session = session(&waiter);
        let id = clips_of(&mut session, &[&tone(dir.path(), "vox.wav")])[0];

        let asked = session.clip_normalize(id, -12.0).unwrap();
        let job = asked.job.expect("a job runs");
        assert_eq!(gain_of(&session, id), 0.0, "the ask changes nothing");
        assert_eq!(session.in_flight(session.now), [("clip_jobs", 1)], "its work is in flight until a turn takes it in");
        let not_yet = session.clip_job_apply(job).unwrap_err().to_string();
        assert_eq!(not_yet, format!("clip job {job} has not ended"));

        until_ended(&mut session, &waiter);
        let landed = session.clip_job_apply(job).unwrap();
        assert_eq!(landed.state, Landed::Done);
        assert!((gain_of(&session, id) - (-12.0 + 6.0206)).abs() < 1e-3, "the loudest sample at -12 dB: {}", gain_of(&session, id));
        assert_eq!(session.audio.on_kernel.decodes, 0, "the kernel thread decoded nothing");
        session.checkpoint();
        assert!(session.undo());
        assert_eq!(gain_of(&session, id), 0.0, "one undo takes the gain back");
    }

    #[test]
    fn a_job_whose_clip_changed_or_went_away_lands_nowhere_and_a_new_project_stops_it() {
        type Race = fn(&mut Session, Id);
        let rows: [(&str, Race, Option<Landed>); 4] = [
            ("the clip is renamed", |s, id| s.doc.edit(|p| Ok(p.clip_mut(id).unwrap().name = "other".into())).unwrap(), Some(Landed::Changed)),
            ("the clip moves", |s, id| s.doc.edit(|p| Ok(p.clip_mut(id).unwrap().start = 8.0)).unwrap(), Some(Landed::Changed)),
            ("the clip is deleted", |s, id| s.doc.clip_remove(id).unwrap(), Some(Landed::Gone)),
            ("another project opens", |s, _| s.project_new(), None),
        ];
        let dir = tempfile::tempdir().unwrap();
        let file = tone(dir.path(), "vox.wav");
        for (race, during, landed) in rows {
            let waiter = Waiter::new().unwrap();
            let mut session = session(&waiter);
            let id = clips_of(&mut session, &[&file])[0];
            let job = session.clip_normalize(id, -12.0).unwrap().job.unwrap();
            during(&mut session, id);
            until_ended(&mut session, &waiter);
            match landed {
                Some(state) => assert_eq!(session.clip_job_apply(job).unwrap().state, state, "{race}"),
                None => assert!(session.clip_job_apply(job).is_err(), "{race}: the job is gone with its project"),
            }
            if let Some(clip) = session.doc.project.clip(id) {
                assert_eq!(gain_of(&session, clip.id), 0.0, "{race}: no gain lands");
            }
        }
    }

    #[test]
    fn the_same_ask_again_stops_the_job_and_another_ask_on_its_clip_takes_its_place() {
        let dir = tempfile::tempdir().unwrap();
        let waiter = Waiter::new().unwrap();
        let mut session = session(&waiter);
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
    fn a_glue_of_long_files_returns_before_its_render_and_the_kernel_thread_decodes_none() {
        let dir = tempfile::tempdir().unwrap();
        let waiter = Waiter::new().unwrap();
        let mut session = session(&waiter);
        let (a, b) = (tone(dir.path(), "a.wav"), tone(dir.path(), "b.wav"));
        let ids = clips_of(&mut session, &[&a, &b]);
        let before = session.doc.project.clone();

        let job = session.clip_glue(&ids[..1]).unwrap().job.unwrap();
        assert!(Arc::ptr_eq(&before.parts[0], &session.doc.project.parts[0]), "the ask changes nothing");
        assert_eq!(session.in_flight(session.now).iter().find(|(name, _)| *name == "clip_jobs"), Some(&("clip_jobs", 1)));

        until_ended(&mut session, &waiter);
        let landed = session.clip_job_apply(job).unwrap();
        assert_eq!((landed.state, landed.glued), (Landed::Done, Some(2)));
        let part = &session.doc.project.parts[0];
        assert_eq!(part.clips.iter().map(|c| c.id).collect::<Vec<_>>(), [landed.id.unwrap()], "one clip in place of the two");
        assert_eq!(session.audio.on_kernel.decodes, 0, "the kernel thread decoded nothing");
        assert!(landed.file.unwrap().exists(), "the glued file is written");
    }
}
