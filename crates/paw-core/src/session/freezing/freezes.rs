//! The freezes of the session: their bakes in the bake scheduler, the
//! freezes that are asked for, the renders that wait for the render of the
//! session, and the states that the views read. The glue in
//! `session/freezing.rs` runs the renders, puts the files in the media
//! folder and swaps the clips.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use anyhow::{Result, anyhow};

use super::super::stretching::{BakeRow, state_name};
use super::plan::Plan;
use crate::bake::key::{BakeJob, Digest};
use crate::bake::kept::{self, Found};
use crate::bake::scheduler::{Bake, Busy, Gate, Lane, Made, Priority, Scheduler, Status, Task};
use crate::bake::store::{EntryWriter, Store};
use crate::clock::{Agenda, ScheduleTime};
use crate::model::freeze::States;
use crate::model::freeze::key::Stamps;
use crate::jobs::Jobs;
use crate::model::Project;

/// Who makes the file of a freeze: part of the key of its entry.
const TOOL: &str = "paw.freeze/1";

/// The name of the file of a freeze in its entry of the bake cache.
const SOUND: &str = "sound.wav";

/// Where the render of a freeze writes its file.
pub(in crate::session) enum Target {
    /// An entry of the bake cache, put in place when the render ends.
    Entry(EntryWriter),
    /// A file of the media folder: no cache can be written.
    File(PathBuf),
}

impl Target {
    /// The file that the render writes.
    pub(in crate::session) fn path(&self) -> PathBuf {
        match self {
            Self::Entry(writer) => writer.file(SOUND),
            Self::File(path) => path.clone(),
        }
    }
}

/// A render that the scheduler started, for the session to run.
pub(in crate::session) struct Start {
    key: Digest,
    task: Task,
    target: Target,
}

/// A render of a freeze that starts now: the glue runs it on the render
/// of the session, and ends `task` when it cannot.
pub(in crate::session) struct RenderStart {
    pub task: Task,
    /// Where it writes. A `Target::File` has no path yet: the glue gives
    /// it a new file in the media folder named `name`.
    pub target: Target,
    pub project: Project,
    pub opts: super::super::RenderOpts,
    pub name: String,
}

/// The bake of a render that runs on the session's render: it gives the
/// kept entry, or asks the session to run the render.
struct RenderBake {
    what: String,
    key: Digest,
    job: BakeJob,
    store: Option<Store>,
    starts: Sender<Start>,
}

impl Bake for RenderBake {
    fn lane(&self) -> Lane {
        Lane::Native
    }

    fn what(&self) -> String {
        self.what.clone()
    }

    fn kept(&self) -> bool {
        kept::is_kept(self.store.as_ref(), Some(&self.job), TOOL)
    }

    fn start(self: Arc<Self>, task: Task, _: &Jobs) -> Result<()> {
        match kept::find(self.store.as_ref(), Some(&self.job), TOOL, &task) {
            Found::Kept(entry) => {
                task.kept();
                task.end(Ok(Made::Entry(entry)));
            }
            Found::Make(writer) => {
                let target = writer.map_or(Target::File(PathBuf::new()), Target::Entry);
                self.starts.send(Start { key: self.key, task, target }).map_err(|_| anyhow!("the session is gone"))?;
            }
        }
        Ok(())
    }
}

/// A freeze that is asked for, from its ask to its apply.
struct Asked {
    plan: Plan,
    /// The snapshot of the project that the render plays.
    project: Project,
    /// The file of the freeze in the media folder, once it is made.
    file: Option<PathBuf>,
    /// The key of what the render plays, to find an edit while it bakes.
    stamps: Stamps,
}

/// A freeze whose file is made, taken for its apply.
pub(in crate::session) struct Taken {
    pub plan: Plan,
    pub file: Option<PathBuf>,
    pub stamps: Stamps,
}

/// Where the freeze of a key is, for a script that waits for it.
pub(in crate::session) enum Waited {
    /// Its file is made.
    File(PathBuf),
    /// Its bake failed, for this reason.
    Failed(String),
    /// No freeze has the key.
    Missing,
    /// It bakes.
    Baking,
}

/// The file of a bake that ended, for the glue to put in the media folder.
pub(in crate::session) enum Baked {
    /// The file of an entry of the bake cache: the glue copies it.
    Entry(PathBuf),
    /// A file of the media folder that the render wrote.
    File(PathBuf),
}

/// A bake of a freeze that ended: the file that it made, or why it failed.
pub(in crate::session) struct Ended {
    pub key: Digest,
    /// The file and the name that it takes in the media folder.
    pub made: Result<(Baked, String)>,
}

/// The freezes of the session: their bakes, and the renders that the bakes
/// asked for and that wait for the render of the session.
pub(in crate::session) struct Freezes {
    bakes: Scheduler<Digest>,
    asked: HashMap<Digest, Asked>,
    starts: (Sender<Start>, Receiver<Start>),
    waiting: VecDeque<Start>,
    /// The states of the parts and blocks, with the count of changes of
    /// the project that they are true for: the views ask for them on each
    /// draw.
    states: RefCell<Option<(u64, Rc<States>)>>,
    /// Why each freeze that failed since it was last asked for failed, for
    /// a script that waits for it.
    failed: HashMap<Digest, String>,
    /// The names of the subprojects with a stale frozen block, with the
    /// count of changes that they are true for.
    stale: RefCell<Option<(u64, Rc<Vec<String>>)>>,
}

impl Default for Freezes {
    fn default() -> Self {
        Self {
            bakes: Scheduler::new(1, 1),
            asked: HashMap::new(),
            starts: channel(),
            waiting: VecDeque::new(),
            states: RefCell::new(None),
            failed: HashMap::new(),
            stale: RefCell::new(None),
        }
    }
}

impl Freezes {
    /// A project opens: the bakes of freezes wait for an action of the
    /// user, and the states are read again.
    pub(in crate::session) fn set_gate(&mut self, gate: Gate) {
        self.bakes.set_gate(gate);
        self.states.replace(None);
        self.stale.replace(None);
    }

    pub(in crate::session) fn set_workers(&mut self, bell: paw_engine::Bell, jobs: Jobs) {
        self.bakes.set_workers(bell, jobs);
    }

    pub(in crate::session) fn summary(&self) -> Busy {
        self.bakes.summary()
    }

    pub(in crate::session) fn rows(&self) -> impl Iterator<Item = BakeRow> + '_ {
        self.bakes.rows().map(|row| BakeRow {
            what: row.what.to_owned(),
            state: state_name(row.status),
            why: row.priority.why(),
            progress: row.progress,
            error: row.error.map(str::to_owned),
            key: Some(row.key.to_string()),
            kept: row.kept,
            stale: false,
        })
    }

    /// Ask for the freeze of `plan` with the key `job` at `now`: the render
    /// of `project`, kept in `store`. The same freeze asked again is the
    /// same job. Gives the key, and whether the result is kept.
    pub(in crate::session) fn ask(&mut self, plan: Plan, project: Project, stamps: Stamps, job: BakeJob, store: Option<Store>, now: ScheduleTime) -> (Digest, bool) {
        let key = job.input_key();
        let bake = RenderBake { what: format!("freezing {}", plan.name), key, job, store, starts: self.starts.0.clone() };
        let kept = bake.kept();
        self.failed.remove(&key);
        self.asked.entry(key).or_insert(Asked { plan, project, file: None, stamps });
        self.bakes.ask(&key, now, || Some(Arc::new(bake)));
        (key, kept)
    }

    /// Stop the freeze of `key`: it waits no more. Gives whether it was
    /// asked for.
    pub(in crate::session) fn cancel(&mut self, key: &Digest) -> bool {
        self.asked.remove(key).is_some()
    }

    /// Where the freeze of `key` is. A failure is told once.
    pub(in crate::session) fn waited(&mut self, key: &Digest) -> Waited {
        if let Some(file) = self.asked.get(key).and_then(|a| a.file.clone()) {
            return Waited::File(file);
        }
        if let Some(why) = self.failed.remove(key) {
            return Waited::Failed(why);
        }
        if self.asked.contains_key(key) { Waited::Baking } else { Waited::Missing }
    }

    /// Wait for the end of a bake that runs. Gives false when none runs or
    /// can start.
    pub(in crate::session) fn wait_for_an_end(&mut self) -> bool {
        self.bakes.wait_for_an_end(None)
    }

    /// What the bakes leave for the loop at `now`: those that run, and the
    /// renders that wait for the render of the session, which a poll starts
    /// at once when it is free (not `rendering`).
    pub(in crate::session) fn agenda(&self, rendering: bool, now: ScheduleTime) -> Agenda {
        let in_flight = self.bakes.summary().running + self.waiting.len();
        let next_due = (!self.waiting.is_empty() && !rendering).then_some(now);
        Agenda { in_flight: u32::try_from(in_flight).unwrap_or(u32::MAX), next_due, ..Default::default() }
    }

    /// Take in the bakes at `now`. Gives true when a bake ended.
    pub(in crate::session) fn poll(&mut self, now: ScheduleTime) -> bool {
        let wants: HashMap<Digest, Priority> = self.asked.keys().map(|k| (*k, Priority::Export)).collect();
        let news = self.bakes.poll(&wants, Duration::ZERO, now);
        while let Ok(start) = self.starts.1.try_recv() {
            self.waiting.push_back(start);
        }
        news
    }

    /// The next render that waits for the render of the session. A render
    /// of a freeze that was cancelled ends here.
    pub(in crate::session) fn next_render(&mut self) -> Option<RenderStart> {
        let Start { key, task, target } = self.waiting.pop_front()?;
        let Some(asked) = self.asked.get(&key) else {
            task.end(Err(anyhow!("cancelled")));
            return None;
        };
        let (project, opts, name) = (asked.project.clone(), asked.plan.opts.clone(), asked.plan.name.clone());
        Some(RenderStart { task, target, project, opts, name })
    }

    /// The bakes of freezes that ended since the last look.
    pub(in crate::session) fn ended(&mut self) -> Vec<Ended> {
        self.bakes.failures.clear();
        let mut ended = Vec::new();
        let mut finished = std::mem::take(&mut self.bakes.finished);
        finished.sort_unstable();
        for key in finished {
            let Some(name) = self.asked.get(&key).map(|asked| asked.plan.name.clone()) else {
                continue;
            };
            let made = match self.bakes.status(&key) {
                Status::Ready => match self.bakes.take(&key) {
                    Some(Made::Entry(entry)) => Ok((Baked::Entry(entry.file(SOUND)), name)),
                    Some(Made::File(path)) => Ok((Baked::File(path), name)),
                    Some(Made::Sound(_) | Made::Decoded(_)) => Err(anyhow!("a freeze makes a file")),
                    None => Err(anyhow!("the freeze is gone")),
                },
                Status::Failed => Err(anyhow!("{}", self.failure(&key))),
                _ => continue,
            };
            ended.push(Ended { key, made });
        }
        ended
    }

    /// Why the bake of the freeze of `key` failed.
    fn failure(&self, key: &Digest) -> String {
        let row = self.bakes.rows().find(|row| row.key == key);
        row.and_then(|row| row.error).unwrap_or("the render failed").to_owned()
    }

    /// The file of the freeze of `key` is in the media folder at `file`.
    pub(in crate::session) fn made(&mut self, key: &Digest, file: PathBuf) {
        if let Some(asked) = self.asked.get_mut(key) {
            asked.file = Some(file);
        }
    }

    /// The freeze of `key` failed for `why`: it is asked for no more, and a
    /// script that waits for it is told why.
    pub(in crate::session) fn fail(&mut self, key: Digest, why: String) {
        self.asked.remove(&key);
        self.bakes.retry();
        self.failed.insert(key, why);
    }

    /// Take the freeze of `key` for its apply.
    pub(in crate::session) fn take(&mut self, key: &Digest) -> Option<Taken> {
        self.asked.remove(key).map(|asked| Taken { plan: asked.plan, file: asked.file, stamps: asked.stamps })
    }

    /// Another project is open: each freeze stops, and each render that
    /// waits ends.
    pub(in crate::session) fn forget(&mut self) {
        self.asked.clear();
        self.failed.clear();
        let starts: Vec<Start> = self.waiting.drain(..).chain(self.starts.1.try_iter()).collect();
        for start in starts {
            start.task.end(Err(anyhow!("another project is open")));
        }
    }

    /// The states of the parts and blocks for the count of changes
    /// `changes`, made by `make` when the count changed.
    pub(in crate::session) fn states(&self, changes: u64, make: impl FnOnce() -> States) -> Rc<States> {
        let mut cache = self.states.borrow_mut();
        match &*cache {
            Some((at, states)) if *at == changes => Rc::clone(states),
            _ => {
                let states = Rc::new(make());
                *cache = Some((changes, Rc::clone(&states)));
                states
            }
        }
    }

    /// The names of the subprojects with a stale frozen block for the
    /// count of changes `changes`, made by `make` when the count changed.
    pub(in crate::session) fn stale(&self, changes: u64, make: impl FnOnce() -> Vec<String>) -> Rc<Vec<String>> {
        if let Some((at, names)) = &*self.stale.borrow()
            && *at == changes
        {
            return Rc::clone(names);
        }
        let names = Rc::new(make());
        self.stale.replace(Some((changes, Rc::clone(&names))));
        names
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::Write;
    use crate::bake::key::{EntryKey, Operation, Output, RenderParams, Stream};
    use crate::model::freeze::key::Scope;

    fn job() -> BakeJob {
        let version = |_: &str| None;
        let key = Stamps::of(&Project::default(), &Project::default(), &Scope::Part(1), &version);
        BakeJob {
            operation: Operation::Render(RenderParams { scope: "part".into(), key, tail: 0, beats: 4f64.to_bits() }),
            version: 1,
            inputs: Vec::new(),
            output: Output { stream: Stream::Sound, rate: Some(48_000), format: Some("wav".into()) },
        }
    }

    /// Ask the bake of `job` through a closed gate, as a freeze is asked
    /// for, and poll once: what the scheduler says, and the render that the
    /// bake asked the session for.
    fn bake(store: &Store) -> (Status, Option<Start>) {
        let job = job();
        let key = job.input_key();
        let (send, starts) = channel();
        let mut bakes: Scheduler<Digest> = Scheduler::new(1, 1);
        bakes.set_gate(Gate::Closed);
        let bake = RenderBake { what: "freezing Keys".into(), key, job, store: Some(store.clone()), starts: send };
        bakes.ask(&key, ScheduleTime::ZERO, || Some(Arc::new(bake) as Arc<dyn Bake>));
        let wants = HashMap::from([(key, Priority::Export)]);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        bakes.poll(&wants, Duration::ZERO, ScheduleTime::ZERO);
        (bakes.status(&key), starts.try_recv().ok())
    }

    #[test]
    fn a_freeze_starts_through_a_closed_gate_and_asks_the_session_to_render_into_the_cache() {
        let dir = tempfile::tempdir().expect("a folder");
        let store = Store::new(dir.path().to_path_buf(), u64::MAX);
        let (status, start) = bake(&store);
        assert_eq!(status, Status::Running, "a freeze waits for the render of the session");
        let start = start.expect("the bake asks for its render");
        assert!(matches!(start.target, Target::Entry(_)), "the render writes the entry of the cache");
    }

    #[test]
    fn a_freeze_kept_in_the_cache_ends_at_once_with_no_render() {
        let dir = tempfile::tempdir().expect("a folder");
        let store = Store::new(dir.path().to_path_buf(), u64::MAX);
        let job = job();
        let Ok(Write::Make(writer)) = store.writer(&job, &EntryKey { input: job.input_key(), tool: TOOL.into() }) else {
            panic!("a writer of a new entry");
        };
        std::fs::write(writer.file(SOUND), b"RIFF").expect("the file");
        writer.commit().expect("the entry");
        let (status, start) = bake(&store);
        assert_eq!(status, Status::Ready, "the kept file is the result");
        assert!(start.is_none(), "no render is asked for");
    }
}
