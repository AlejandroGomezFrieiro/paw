//! A render that runs: its file, its progress, the stops that its thread
//! asks the kernel thread for, and who takes its end. It knows no session:
//! the glue in `session/render.rs` starts it and acts on its end.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

use crate::bake::scheduler::Task;
use crate::clock::{Agenda, ScheduleTime};
use crate::events::RenderProgress;
use crate::jobs::Handle;
use crate::model::Id;
use crate::session::files_watch::OwnFile;
use crate::session::freezing::Target;
use crate::session::statelanes::{self, Settle, Stop};
use crate::sync::LiveDevices;

/// Where a render is up to, shared with its thread.
#[derive(Default)]
pub(super) struct Progress {
    /// Fraction done, as the bits of an `f64`.
    fraction: AtomicU64,
    cancel: AtomicBool,
    /// The file is being encoded by ffmpeg: `fraction` is now the encode's.
    encoding: AtomicBool,
}

impl Progress {
    pub(super) fn set(&self, fraction: f64) {
        self.fraction.store(fraction.to_bits(), Ordering::Relaxed);
    }

    fn get(&self) -> f64 {
        f64::from_bits(self.fraction.load(Ordering::Relaxed))
    }

    pub(super) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// From now, `fraction` is the encode's.
    pub(super) fn set_encoding(&self) {
        self.encoding.store(true, Ordering::Relaxed);
    }

    fn stage(&self) -> &'static str {
        if self.encoding.load(Ordering::Relaxed) {
            "encoding"
        } else {
            "rendering"
        }
    }
}

/// A render that is running.
pub(in crate::session) struct Job {
    /// The file that the render writes: paw's own while the render runs.
    file: OwnFile,
    started: Instant,
    progress: Arc<Progress>,
    /// The render's job, beside the kernel thread: it asks the kernel
    /// thread for the states of its stops while it runs.
    work: Handle<Result<Value>>,
    /// The main-thread side of the render's devices: kept here until its
    /// engine, on the render's thread, is gone.
    live: Option<LiveDevices>,
    /// The fraction last reported in a `render.progress` event, and when.
    reported: (f64, ScheduleTime),
    /// Where the render stops for a state lane's state that the main
    /// thread gives (see `statelanes.rs`): the render's thread asks by the
    /// stop's number, and is answered once the plugin is ready.
    stops: Vec<Stop>,
    asks: std::sync::mpsc::Receiver<usize>,
    answers: std::sync::mpsc::Sender<()>,
    /// The modifiers that the render plays unchanged, as messages: they go
    /// with what it left out.
    unchanged: Vec<String>,
    /// The stop being given, while the plugin gets ready.
    settling: Option<(Id, Settle)>,
    settle: Duration,
    /// Who asked for the render when the user did not: the session takes
    /// its end, and no `render.*` event tells of it.
    owner: Option<Owner>,
}

/// Who takes the end of a render that the user did not ask for.
pub(super) enum Owner {
    /// The bake of a freeze: it hears the progress and the end, and its
    /// cancel stops the render.
    Bake(Task, Target),
    /// A glue, by the number of its job (`clip_jobs.rs`).
    ClipJob(u64),
}


/// The time between two reports of a render's progress.
const PROGRESS: Duration = Duration::from_millis(100);

/// Serve the stops of the render until its job ends: the render's thread
/// may stop on a state lane's point and wait for the kernel thread, which
/// is here. With the stepped jobs, the turn after the start of a render
/// waits here for its end.
pub(super) fn run_out(job: &mut Job) {
    while !job.work.is_done() {
        serve_stops(job);
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// What the job of a render that ended gave.
pub(super) fn job_result(job: &Job) -> Result<Value> {
    match job.work.take() {
        Some(Ok(result)) => result,
        Some(Err(_)) | None => Err(anyhow!("the render stopped unexpectedly")),
    }
}

/// Give the states the render's thread stopped for, and answer it once the
/// plugin is ready. Never waits. Gives true when the thread asked for one.
fn serve_stops(job: &mut Job) -> bool {
    let Some(live) = job.live.as_mut() else {
        return false;
    };
    let mut asked = false;
    if job.settling.is_none()
        && let Ok(at) = job.asks.try_recv()
    {
        asked = true;
        if let Some(stop) = job.stops.get(at)
            && let Some(device) = live.get_mut(&stop.device)
        {
            // A state that cannot be given is left out; the render goes on.
            let _ = statelanes::give(device, &stop.state);
            job.settling = Some((stop.device, Settle::new(job.settle)));
        } else {
            let _ = job.answers.send(());
        }
    }
    if let Some((device, settle)) = &mut job.settling
        && settle.ready(live, Some(&[*device]))
    {
        job.settling = None;
        let _ = job.answers.send(());
    }
    asked
}


/// What a render starts with: the claim of its file, its progress and its
/// job, its devices, and the stops that its thread asks for.
pub(super) struct JobStart {
    pub(super) file: OwnFile,
    pub(super) progress: Arc<Progress>,
    pub(super) work: Handle<Result<Value>>,
    pub(super) live: LiveDevices,
    pub(super) now: ScheduleTime,
    pub(super) stops: Vec<Stop>,
    pub(super) asks: std::sync::mpsc::Receiver<usize>,
    pub(super) answers: std::sync::mpsc::Sender<()>,
    pub(super) unchanged: Vec<String>,
    pub(super) settle: Duration,
}

/// What a poll of a running render found.
pub(super) struct Polled {
    /// The render's thread asked for a stop's state.
    pub(super) asked: bool,
    /// A report of progress for the user, now and then.
    pub(super) progress: Option<RenderProgress>,
    /// The render's job ended: [`Job::end`] gives what it left.
    pub(super) ended: bool,
}

/// What a render that ended leaves.
pub(super) struct Ended {
    pub(super) result: Result<Value>,
    /// The modifiers that it played unchanged, as messages.
    pub(super) unchanged: Vec<String>,
    /// The main-thread side of its devices.
    pub(super) live: Option<LiveDevices>,
    pub(super) owner: Option<Owner>,
    pub(super) cancelled: bool,
    pub(super) file: OwnFile,
}

impl Job {
    pub(super) fn start(start: JobStart) -> Self {
        let JobStart { file, progress, work, live, now, stops, asks, answers, unchanged, settle } = start;
        #[expect(clippy::disallowed_methods, reason = "the seconds that a render took are a measure of work")]
        let started = Instant::now();
        Self {
            file,
            started,
            progress,
            work,
            live: Some(live),
            reported: (0.0, now),
            stops,
            asks,
            answers,
            unchanged,
            settling: None,
            settle,
            owner: None,
        }
    }

    /// Give the end of the render to `owner` in place of the user.
    pub(super) fn set_owner(&mut self, owner: Owner) {
        self.owner = Some(owner);
    }

    /// Whether the render makes the file of a bake.
    pub(super) fn is_bake(&self) -> bool {
        matches!(self.owner, Some(Owner::Bake(..)))
    }

    /// Whether the render makes the file of the glue of clip job `id`.
    pub(super) fn is_clip_job(&self, id: u64) -> bool {
        matches!(self.owner, Some(Owner::ClipJob(of)) if of == id)
    }

    /// The file that the render writes.
    pub(super) fn path(&self) -> &std::path::Path {
        self.file.path()
    }

    /// Ask the render's thread to stop.
    pub(super) fn cancel(&self) {
        self.progress.cancel();
    }

    /// The render as `paw.api.render_status` gives it: `{ path, fraction,
    /// seconds, cancelling, stage }`.
    pub(super) fn status(&self) -> Value {
        json!({
            "path": self.file.path(),
            "fraction": self.progress.get(),
            "seconds": self.started.elapsed().as_secs_f64(),
            "cancelling": self.progress.cancelled(),
            "stage": self.progress.stage(),
        })
    }

    /// Serve the stops of the render, tell a bake that owns it how far it
    /// is, and give a report of progress when one is due at `now`. With
    /// `stepped` jobs the render runs out here.
    pub(super) fn poll(&mut self, stepped: bool, now: ScheduleTime) -> Polled {
        if stepped {
            run_out(self);
        }
        let asked = serve_stops(self);
        let ended = self.work.is_done();
        if let Some(Owner::Bake(task, _)) = &self.owner {
            task.progress(self.progress.get());
            if task.cancelled() {
                self.progress.cancel();
            }
        }
        let mut polled = Polled { asked, progress: None, ended };
        if ended || self.owner.is_some() {
            return polled;
        }
        let fraction = self.progress.get();
        if fraction != self.reported.0 && now - self.reported.1 >= PROGRESS {
            self.reported = (fraction, now);
            polled.progress = Some(RenderProgress {
                path: self.file.path().to_path_buf(),
                fraction,
                stage: self.progress.stage().to_string(),
                seconds: self.started.elapsed().as_secs_f64(),
            });
        }
        polled
    }

    /// What the render leaves once its job ended: [`Self::poll`] said so,
    /// or [`run_out`] waited for it.
    pub(super) fn end(mut self) -> Ended {
        let result = job_result(&self);
        Ended {
            result,
            unchanged: std::mem::take(&mut self.unchanged),
            live: self.live.take(),
            owner: self.owner.take(),
            cancelled: self.progress.cancelled(),
            file: self.file,
        }
    }

    /// What the render leaves for the loop: its thread in flight, its next
    /// report of progress, and a tick while a plugin gets ready for a
    /// stop's state. With `stepped` jobs it is ready at once.
    pub(super) fn agenda(&self, stepped: bool) -> Agenda {
        if stepped {
            return Agenda { ready: true, ..Agenda::default() };
        }
        Agenda {
            in_flight: 1,
            next_due: Some(self.reported.1 + PROGRESS),
            tick: self.settling.is_some().then_some(crate::session::upkeep::FRAME),
            ..Agenda::default()
        }
    }
}
