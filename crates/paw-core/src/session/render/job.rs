//! A render that runs: its file, its progress, the stops that its thread
//! asks the kernel thread for, and who takes its end. It knows no session:
//! the glue in `session/render.rs` starts it and acts on its end.

use std::sync::Arc;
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
use super::Work;
use super::needs::{Failed, Refusal};
use super::span::{Progress, Waits};
use super::words::Makes;
use crate::sync::LiveDevices;

/// A render that is running.
pub(in crate::session) struct Job {
    /// The file that the render writes: paw's own while the render runs.
    file: OwnFile,
    started: Instant,
    progress: Arc<Progress>,
    /// The render's job, beside the kernel thread: it asks the kernel
    /// thread for the states of its stops while it runs.
    work: Handle<Result<Value>>,
    /// The main side of the render's span: its devices, and the answers
    /// to what its thread asks.
    waits: Waits,
    /// The fraction last reported in a `render.progress` event, and when.
    reported: (f64, ScheduleTime),
    /// The modifiers that the render plays unchanged, as messages: they go
    /// with what it left out.
    unchanged: Vec<String>,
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

/// What the job of a render gave. Waits for its end: the thread closes
/// its channel just before it.
fn job_result(job: &Job) -> Result<Value> {
    match job.work.wait() {
        Some(Ok(result)) => result,
        Some(Err(_)) | None => Err(anyhow!("the render stopped unexpectedly")),
    }
}

/// What a render starts with: the claim of its file, its progress and its
/// job, and the main side of its span.
pub(super) struct JobStart {
    pub(super) file: OwnFile,
    pub(super) progress: Arc<Progress>,
    pub(super) work: Handle<Result<Value>>,
    pub(super) waits: Waits,
    pub(super) now: ScheduleTime,
    pub(super) unchanged: Vec<String>,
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
    pub(super) makes: Makes,
    pub(super) result: Result<Value>,
    /// The modifiers that it played unchanged and the needs that it played
    /// without, as messages.
    pub(super) unchanged: Vec<String>,
    /// The needs that it played without.
    pub(super) skipped: Vec<Failed>,
    /// The needs that failed, when they stopped the render.
    pub(super) refusal: Option<Refusal>,
    /// The main-thread side of its devices.
    pub(super) live: Option<LiveDevices>,
    pub(super) owner: Option<Owner>,
    pub(super) cancelled: bool,
    pub(super) file: OwnFile,
}

impl Job {
    pub(super) fn start(start: JobStart) -> Self {
        let JobStart { file, progress, work, waits, now, unchanged } = start;
        #[expect(clippy::disallowed_methods, reason = "the seconds that a render took are a measure of work")]
        let started = Instant::now();
        Self {
            file,
            started,
            progress,
            work,
            waits,
            reported: (0.0, now),
            unchanged,
            owner: None,
        }
    }

    /// Serve what the render's thread asks until it ends, and give the
    /// plugins that were late. With the stepped jobs, the turn after the
    /// start of a render waits here for its end.
    pub(super) fn run_out(&mut self) -> Vec<Id> {
        self.waits.run_out()
    }

    /// The main side of the render's span: the session moves its
    /// preparation on.
    pub(super) fn waits_mut(&mut self) -> &mut Waits {
        &mut self.waits
    }

    /// Whether the render is to stop: the user, a glue or a script stopped
    /// it, or nothing wants the bake that owns it any more.
    fn cancelled(&self) -> bool {
        self.progress.cancelled() || matches!(&self.owner, Some(Owner::Bake(task, _)) if task.cancelled())
    }

    /// Stop the thread of a render that was cancelled, and its preparation:
    /// it does not wait for the devices that still load.
    pub(super) fn heed_cancel(&mut self) {
        if self.cancelled() {
            self.progress.cancel();
            self.waits.stop_preparing();
        }
    }

    /// What the render makes, for the words of what it left out.
    pub(super) fn makes(&self) -> Makes {
        match self.owner {
            None => Makes::File,
            Some(Owner::Bake(..)) => Makes::Freeze,
            Some(Owner::ClipJob(_)) => Makes::Glue,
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

    /// Whether only a test holds a device that the render waits for.
    pub(super) fn is_held(&self) -> bool {
        self.waits.preparation().is_some_and(super::needs::Preparation::held)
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
    /// seconds, cancelling, stage }`, and `needs` while it prepares.
    pub(super) fn status(&self) -> Value {
        let mut status = json!({
            "path": self.file.path(),
            "fraction": self.progress.get(),
            "seconds": self.started.elapsed().as_secs_f64(),
            "cancelling": self.cancelled(),
            "stage": self.progress.stage(),
        });
        if let Some(preparation) = self.waits.preparation() {
            status["stage"] = json!("preparing");
            status["needs"] = preparation.status();
        }
        status
    }

    /// Serve the stops of the render, tell a bake that owns it how far it
    /// is, and give a report of progress when one is due at `now`. With
    /// `stepped` jobs the render runs out here.
    #[expect(clippy::float_cmp, reason = "a progress fraction is sent again only when it changes at all")]
    pub(super) fn poll(&mut self, stepped: bool, now: ScheduleTime) -> Polled {
        let (asked, late) = if stepped { (false, self.waits.run_out()) } else { self.waits.serve() };
        let ended = self.waits.ran_out() || self.work.is_done();
        if let Some(Owner::Bake(task, _)) = &self.owner {
            task.progress(self.progress.get());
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

    /// Add what the render plays without to what it tells at its end.
    pub(super) fn left_out(&mut self, words: impl IntoIterator<Item = String>) {
        self.unchanged.extend(words);
    }

    /// What the render leaves once its job ended: [`Self::poll`] said so,
    /// or [`Self::run_out`] waited for it.
    pub(super) fn end(mut self) -> Ended {
        let result = job_result(&self);
        let mut unchanged = std::mem::take(&mut self.unchanged);
        let skipped = self.waits.take_skipped();
        unchanged.extend(skipped.iter().map(|need| need.left_out(Work::Render)));
        Ended {
            makes: self.makes(),
            cancelled: self.cancelled(),
            result,
            unchanged,
            skipped,
            refusal: self.waits.take_refusal(),
            live: self.waits.take_live(),
            owner: self.owner.take(),
            file: self.file,
        }
    }

    /// What the render leaves for the loop: its thread in flight, its next
    /// report of progress, and a tick while a plugin gets ready for a
    /// stop's state. With `stepped` jobs it is ready at once. A render
    /// whose preparation only a test holds has no work in flight.
    pub(super) fn agenda(&self, stepped: bool) -> Agenda {
        if self.is_held() {
            return Agenda::default();
        }
        if stepped {
            return Agenda { ready: true, ..Agenda::default() };
        }
        Agenda {
            in_flight: 1,
            next_due: Some(self.reported.1 + PROGRESS),
            tick: self.waits.is_settling().then_some(crate::session::upkeep::FRAME),
            ..Agenda::default()
        }
    }
}
