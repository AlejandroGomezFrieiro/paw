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
use crate::session::statelanes::{self, Settle, Settling, Stop};
use super::thread::Ask;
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
    asks: std::sync::mpsc::Receiver<Ask>,
    answers: std::sync::mpsc::Sender<()>,
    /// The modifiers that the render plays unchanged, as messages: they go
    /// with what it left out.
    unchanged: Vec<String>,
    /// The stop being given, while the plugin gets ready; or the start,
    /// while all the plugins get ready (no device).
    settling: Option<(Option<Id>, Settle)>,
    settle: Duration,
    /// Who asked for the render when the user did not: the session takes
    /// its end, and no `render.*` event tells of it.
    owner: Option<Owner>,
    /// [`run_out`] saw the thread close its channel: the render ended, and
    /// its value comes in a moment.
    ran_out: bool,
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

/// Serve what the render's thread asks until it ends, and give the
/// plugins that were late. Blocks on the channel of the thread: the thread
/// closes it as it ends. While plugins get ready, it looks at them on each
/// frame tick. With the stepped jobs, the turn after the start of a render
/// waits here for its end.
pub(super) fn run_out(job: &mut Job) -> Vec<Id> {
    use std::sync::mpsc::RecvTimeoutError;
    let mut late = Vec::new();
    loop {
        let ask = match &job.settling {
            Some(_) => job.asks.recv_timeout(crate::session::upkeep::FRAME),
            None => job.asks.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match ask {
            Ok(ask) => late.extend(serve_ask(job, ask)),
            Err(RecvTimeoutError::Timeout) => late.extend(look_at_settling(job)),
            Err(RecvTimeoutError::Disconnected) => {
                job.ran_out = true;
                return late;
            }
        }
    }
}

/// What the job of a render gave. Waits for its end: the thread closes
/// its channel just before it.
fn job_result(job: &Job) -> Result<Value> {
    match job.work.wait() {
        Some(Ok(result)) => result,
        Some(Err(_)) | None => Err(anyhow!("the render stopped unexpectedly")),
    }
}

/// Take what the render's thread asked, and answer it once the plugins
/// are ready. Never waits. Gives whether the thread asked, and the
/// plugins that were late.
fn serve_stops(job: &mut Job) -> (bool, Vec<Id>) {
    if job.settling.is_none()
        && let Ok(ask) = job.asks.try_recv()
    {
        return (true, serve_ask(job, ask));
    }
    (false, look_at_settling(job))
}

/// Begin what the render's thread asks: give a stop's state, and wait for
/// the plugins to be ready. Gives the plugins that were late.
fn serve_ask(job: &mut Job, ask: Ask) -> Vec<Id> {
    let Some(live) = job.live.as_mut() else {
        let _ = job.answers.send(());
        return Vec::new();
    };
    match ask {
        Ask::Start => job.settling = Some((None, Settle::new(job.settle))),
        Ask::Stop(at) => match job.stops.get(at).and_then(|stop| Some((stop, live.get_mut(&stop.device)?))) {
            Some((stop, device)) => {
                // A state that cannot be given is left out; the render goes on.
                let _ = statelanes::give(device, &stop.state);
                job.settling = Some((Some(stop.device), Settle::new(job.settle)));
            }
            None => {
                let _ = job.answers.send(());
            }
        },
    }
    look_at_settling(job)
}

/// Look once at the plugins that the render waits for, and answer its
/// thread when they are ready or late. Gives the plugins that were late.
fn look_at_settling(job: &mut Job) -> Vec<Id> {
    let (Some(live), Some((device, settle))) = (job.live.as_mut(), job.settling.as_mut()) else {
        return Vec::new();
    };
    let late = match settle.look(live, device.as_ref().map(std::slice::from_ref)) {
        Settling::Working => return Vec::new(),
        Settling::Ready => Vec::new(),
        Settling::Late(late) => late,
    };
    job.settling = None;
    let _ = job.answers.send(());
    late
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
    pub(super) asks: std::sync::mpsc::Receiver<Ask>,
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
    /// The plugins that still worked when the time to get ready was over.
    pub(super) late: Vec<Id>,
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
            ran_out: false,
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
        let (asked, late) = if stepped { (false, run_out(self)) } else { serve_stops(self) };
        let ended = self.ran_out || self.work.is_done();
        if let Some(Owner::Bake(task, _)) = &self.owner {
            task.progress(self.progress.get());
            if task.cancelled() {
                self.progress.cancel();
            }
        }
        let mut polled = Polled { asked, progress: None, ended, late };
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
