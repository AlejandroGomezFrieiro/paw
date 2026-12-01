//! The bakes of freezes: a render of a part or a block (`crate::freeze`)
//! as a job of the bake scheduler, in the background.
//!
//! A freeze is asked for ([`Session::bake_render`]) with a snapshot of the
//! project, and the key of its job: the stamps of what it plays
//! (`freeze::key`). The scheduler starts it (a freeze is an action of the
//! user, so it waits for it as for an export, and a closed gate lets it
//! start), or finds its result kept in the bake cache under that key. The
//! bake asks the session to run the render of the snapshot into the entry
//! of the cache: there is one render at a time, and it reports its
//! progress and is cancelled through the bake. The part or block plays
//! live meanwhile. When the entry is in place, the session puts its file
//! into the media folder of the project and says `bake.rendered`: the
//! runtime then replaces what was rendered with the file, as one undo
//! step ([`Session::freeze_apply`]). A project that opens asks for no
//! freeze: a stale freeze plays what it holds until the user freezes it
//! again.

use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::rc::Rc;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::render::select_render_parts;
use super::{RenderOpts, Session};
use crate::bake::key::{BakeJob, Digest, Operation, Output, RenderParams, Stream};
use crate::bake::kept::{self, Found};
use crate::bake::scheduler::{Bake, Gate, Lane, Made, Priority, Scheduler, Status, Task};
use crate::bake::store::{EntryWriter, Store};
use crate::jobs::Jobs;
use crate::events::{BakeRendered, KernelEvent as E};
use crate::freeze::key::{Scope, Stamps};
use crate::freeze::{self, Replaces, States};
use crate::media::SourceHash;
use crate::model::{ClipContent, Id, Project};

/// Who makes the file of a freeze: part of the key of its entry.
const TOOL: &str = "paw.freeze/1";

/// The name of the file of a freeze in its entry of the bake cache.
const SOUND: &str = "sound.wav";

/// The seconds that a freeze renders after the end when none are given.
const TAIL: f64 = 2.0;

/// What `paw.api.bake_render` takes: a part, or a block of a subproject
/// with the blocks that place it in the song, and the seconds after the
/// end.
#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "RenderBake")]
pub(crate) struct RenderAsk {
    /// The part to render as a freeze of it plays it.
    pub part: Option<Id>,
    /// The block (a clip of a subproject) to render as a freeze of it
    /// plays it.
    pub block: Option<Id>,
    /// For a block inside a subproject: the blocks that place it in the
    /// song, outer first.
    pub through: Vec<Id>,
    /// The seconds after the end (2 when not given).
    pub tail: Option<f64>,
}

/// What `paw.api.bake_render` gives: the input key of the job, in hex, and
/// whether its result is kept in the bake cache.
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "RenderBaked")]
pub(crate) struct RenderBaked {
    pub key: String,
    pub kept: bool,
}

/// What `paw.api.freeze_state` gives: what a freeze was made from, what
/// it would be made from now, and the groups that differ, in the order of
/// `clips`, `devices`, `automation`, `mix` and `tempo`.
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "FreezeState")]
pub(crate) struct FreezeState {
    /// The file that plays in place of what was frozen.
    pub file: Option<PathBuf>,
    /// For a block: the blocks that it was rendered through, from the song
    /// to the block.
    pub path: Vec<Id>,
    pub key: Option<Stamps>,
    pub now: Option<Stamps>,
    pub changed: Vec<&'static str>,
}

/// A freeze that is asked for, from its ask to its apply.
struct Asked {
    /// What the clip of the freeze replaces, and on which part.
    replaces: Replaces,
    part: Id,
    /// The snapshot of the project that the render plays, and how.
    project: Project,
    opts: RenderOpts,
    /// Where the clip of the file goes on the part, in beats.
    start: f64,
    length: f64,
    /// The file name in the media folder, made from the name of what is
    /// frozen.
    name: String,
    /// What the provenance of the clip keeps besides its scope.
    params: Map<String, Value>,
    /// The file of the freeze in the media folder, once it is made.
    file: Option<PathBuf>,
    /// The key of what the render plays, to find an edit while it bakes.
    stamps: Stamps,
}

/// What became of a freeze whose file arrived.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Applied {
    /// Its clip plays in place of what it rendered.
    Frozen,
    /// What it renders changed while it baked: a new bake is asked for, and
    /// nothing is swapped.
    Changed,
    /// The part or block is gone: the freeze is dropped.
    Gone,
}

impl Applied {
    /// The word of the state, as `paw.api.freeze_apply` gives it.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Frozen => "frozen",
            Self::Changed => "changed",
            Self::Gone => "gone",
        }
    }
}

/// Where the render of a freeze writes its file.
pub(super) enum Target {
    /// An entry of the bake cache, put in place when the render ends.
    Entry(EntryWriter),
    /// A file of the media folder: no cache can be written.
    File(PathBuf),
}

impl Target {
    fn path(&self) -> PathBuf {
        match self {
            Self::Entry(writer) => writer.file(SOUND),
            Self::File(path) => path.clone(),
        }
    }
}

/// A render that the scheduler started, for the session to run.
pub(super) struct Start {
    key: Digest,
    task: Task,
    target: Target,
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

/// The freezes of the session: their bakes, and the renders that the bakes
/// asked for and that wait for the render of the session.
pub(crate) struct Freezes {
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
    pub(super) fn set_gate(&mut self, gate: Gate) {
        self.bakes.set_gate(gate);
        self.states.replace(None);
        self.stale.replace(None);
    }

    pub(super) fn set_workers(&mut self, bell: paw_engine::Bell, jobs: crate::jobs::Jobs) {
        self.bakes.set_workers(bell, jobs);
    }

    pub(super) fn summary(&self) -> crate::bake::scheduler::Busy {
        self.bakes.summary()
    }

    pub(super) fn rows(&self) -> impl Iterator<Item = super::stretching::BakeRow> + '_ {
        self.bakes.rows().map(|row| super::stretching::BakeRow {
            what: row.what.to_owned(),
            state: super::stretching::state_name(row.status),
            why: row.priority.why(),
            progress: row.progress,
            error: row.error.map(str::to_owned),
            key: Some(row.key.to_string()),
            kept: row.kept,
            stale: false,
        })
    }

}

impl Session {
    /// Ask for a freeze of a part or a block: its render runs in the
    /// background through the bake scheduler. The part or block plays live
    /// until the file is made. The same freeze asked again is the same job.
    ///
    /// # Errors
    ///
    /// A part or block that cannot be frozen (the master, a stem that
    /// plays through the devices of its row, a block that no block of the
    /// song plays), with the reason.
    pub(crate) fn bake_render(&mut self, ask: &RenderAsk) -> Result<RenderBaked> {
        self.capture_states();
        let project = self.doc.project.clone();
        let tail = ask.tail.unwrap_or(TAIL);
        let mut asked = match (ask.part, ask.block) {
            (Some(part), None) => self.part_freeze(&project, part, tail)?,
            (None, Some(block)) => self.block_freeze(&project, block, &ask.through, tail)?,
            _ => bail!("a freeze renders a part or a block: give one of `part` and `block`"),
        };
        let mut snapshot = project.clone();
        select_render_parts(&mut snapshot, &asked.opts)?;
        let scope_path;
        let scope = match asked.replaces {
            Replaces::Part => Scope::Part(asked.part),
            Replaces::Block(block) => {
                scope_path = freeze::block_path(&project, block, &asked.opts.through)?;
                let map = project.tempo_map();
                let to = map.beat(map.seconds(asked.opts.end.unwrap_or(asked.opts.start)) + tail);
                Scope::Block { path: &scope_path, from: asked.opts.start, to }
            }
        };
        let registry = &self.host.registry;
        let version = |kind: &str| registry.get(kind).map(|f| f.info().version.clone());
        let stamps = Stamps::of(&project, &snapshot, &scope, &version);
        let rate = self.engine.stream.info.sample_rate;
        let end = asked.opts.end.unwrap_or_else(|| project.end());
        let job = BakeJob {
            operation: Operation::Render(RenderParams {
                scope: scope_word(asked.replaces).into(),
                key: stamps.clone(),
                tail: tail.to_bits(),
                beats: (end - asked.opts.start).to_bits(),
            }),
            version: 1,
            inputs: Vec::new(),
            output: Output { stream: Stream::Sound, rate: Some(rate), format: Some("wav".into()) },
        };
        let key = job.input_key();
        asked.params.insert("key".into(), serde_json::to_value(&stamps)?);
        asked.params.insert("tail".into(), json!(tail));
        asked.name = format!("{}-{}.wav", asked.name, &key.to_string()[..16]);
        asked.project = project;
        asked.stamps = stamps;
        let bake = RenderBake {
            what: format!("freezing {}", asked.name),
            key,
            job,
            store: self.sounds.audio.bakes.clone(),
            starts: self.freezes.starts.0.clone(),
        };
        let kept = bake.kept();
        self.freezes.failed.remove(&key);
        self.freezes.asked.entry(key).or_insert(asked);
        self.freezes.bakes.ask(&key, self.clock.now, || Some(Arc::new(bake)));
        Ok(RenderBaked { key: key.to_string(), kept })
    }

    /// What a freeze of part `part` renders and keeps.
    fn part_freeze(&self, project: &Project, part: Id, tail: f64) -> Result<Asked> {
        let t = project.part(part).with_context(|| format!("no part {part} to freeze"))?;
        if t.is_folder() {
            bail!("{} is a folder, which plays nothing of its own: freeze the parts in it, or give it a bus with `:group.bus` first", t.name);
        }
        let kinds: Vec<&str> = t.devices().iter().map(|d| d.kind.as_str()).collect();
        let instrument = t
            .devices()
            .iter()
            .find(|d| self.host.registry.get(&d.kind).is_some_and(|f| f.info().category == paw_engine::Category::Instrument))
            .or(t.devices().first())
            .map(|d| d.kind.clone());
        let mut params = Map::new();
        params.insert("devices".into(), json!(kinds));
        if let Some(instrument) = instrument {
            params.insert("instrument".into(), json!(instrument));
        }
        let end = project.end();
        let map = project.tempo_map();
        Ok(Asked {
            replaces: Replaces::Part,
            part,
            project: Project::default(),
            opts: RenderOpts { freeze: Some(part), start: 0.0, tail, bits: 32, master: false, ..RenderOpts::default() },
            start: 0.0,
            length: map.beat(map.seconds(end) + tail),
            name: format!("{}-frozen", file_word(&t.name)),
            params,
            file: None,
            stamps: Stamps::default(),
        })
    }

    /// What a freeze of block `block` renders and keeps: the block plays
    /// at the place of `through` in the song, or of the first blocks that
    /// place it.
    fn block_freeze(&self, project: &Project, block: Id, through: &[Id], tail: f64) -> Result<Asked> {
        let (row, _) = project.find_clip(block).context("no block of a subproject here: `:freeze` freezes a part or a block")?;
        let clip = project.clip(block).context("no block of a subproject here")?;
        let ClipContent::Nest { nest, .. } = clip.content else {
            bail!("no block of a subproject here: `:freeze` freezes a part or a block");
        };
        let path = freeze::block_path(project, block, through)?;
        let timing = freeze::path_timing(project, &path)?;
        let song = |beat: f64| timing.as_ref().map_or(beat, |t| t.song_beat(beat));
        let place = |beat: f64| timing.as_ref().map_or(beat, |t| t.nest_beat(beat));
        let (from, to) = (song(clip.start), song(clip.start + clip.length));
        let map = project.tempo_map();
        let tail_end = map.beat(map.seconds(to) + tail);
        let name = project.nest(nest).map_or_else(|| "block".to_owned(), |n| n.name.clone());
        let mut params = Map::new();
        params.insert("subproject".into(), json!(name));
        params.insert("path".into(), json!(path));
        Ok(Asked {
            replaces: Replaces::Block(block),
            part: row,
            project: Project::default(),
            opts: RenderOpts {
                block: Some(block),
                through: path,
                start: from,
                end: Some(to),
                tail,
                bits: 32,
                master: false,
                ..RenderOpts::default()
            },
            start: clip.start,
            length: place(tail_end) - clip.start,
            name: file_word(&name),
            params,
            file: None,
            stamps: Stamps::default(),
        })
    }

    /// Stop the freeze of `key`: it waits no more, and its render stops.
    pub(crate) fn bake_render_cancel(&mut self, key: &str) -> Result<bool> {
        let key: Digest = key.parse()?;
        Ok(self.freezes.asked.remove(&key).is_some())
    }

    /// Run the freeze of `key` to its end and give its file, for a script.
    /// The wait is for the end of the render that runs, or of the bake.
    ///
    /// # Errors
    ///
    /// The reason that the render failed, or a key that no freeze has.
    pub(crate) fn bake_render_wait(&mut self, key: &str) -> Result<PathBuf> {
        let key: Digest = key.parse()?;
        loop {
            self.render_poll();
            self.poll_freezes();
            if let Some(file) = self.freezes.asked.get(&key).and_then(|a| a.file.clone()) {
                return Ok(file);
            }
            if let Some(why) = self.freezes.failed.remove(&key) {
                bail!("{why}");
            }
            if !self.freezes.asked.contains_key(&key) {
                bail!("no freeze is asked for with the key {key}");
            }
            if self.rendering() {
                self.render_run_out();
            } else if !self.freezes.bakes.wait_for_an_end(None) {
                bail!("the freeze with the key {key} has no render that runs or can start");
            }
        }
    }

    /// Why the bake of the freeze of `key` failed.
    fn freeze_failure(&self, key: &Digest) -> String {
        let row = self.freezes.bakes.rows().find(|row| row.key == key);
        row.and_then(|row| row.error).unwrap_or("the render failed").to_owned()
    }

    /// What the bakes of freezes leave for the loop: those that run, and
    /// the renders that wait for the render of the session, which a poll
    /// starts at once when it is free.
    pub(super) fn freezes_agenda(&self) -> crate::clock::Agenda {
        let freezes = &self.freezes;
        let in_flight = freezes.bakes.summary().running + freezes.waiting.len();
        let next_due = (!freezes.waiting.is_empty() && !self.rendering()).then_some(self.clock.now);
        crate::clock::Agenda { in_flight: u32::try_from(in_flight).unwrap_or(u32::MAX), next_due, ..Default::default() }
    }

    /// Take in the bakes of freezes: start the renders that they asked
    /// for, one at a time, and put the files of those that ended into the
    /// media folder, with `bake.rendered`. Gives true when a bake ended.
    pub(super) fn poll_freezes(&mut self) -> bool {
        let wants: HashMap<Digest, Priority> = self.freezes.asked.keys().map(|k| (*k, Priority::Export)).collect();
        let news = self.freezes.bakes.poll(&wants, Duration::ZERO, self.clock.now);
        while let Ok(start) = self.freezes.starts.1.try_recv() {
            self.freezes.waiting.push_back(start);
        }
        if !self.rendering()
            && let Some(start) = self.freezes.waiting.pop_front()
        {
            self.start_freeze_render(start);
        }
        self.freezes.bakes.failures.clear();
        for key in std::mem::take(&mut self.freezes.bakes.finished) {
            if !self.freezes.asked.contains_key(&key) {
                continue;
            }
            let result = match self.freezes.bakes.status(&key) {
                Status::Ready => self.keep_freeze(&key),
                Status::Failed => Err(anyhow!("{}", self.freeze_failure(&key))),
                _ => continue,
            };
            let event = match result {
                Ok(file) => BakeRendered { key: key.to_string(), file: Some(file), error: None },
                Err(err) => {
                    self.freezes.asked.remove(&key);
                    self.freezes.bakes.retry();
                    let why = format!("{err:#}");
                    self.freezes.failed.insert(key, why.clone());
                    BakeRendered { key: key.to_string(), file: None, error: Some(why) }
                }
            };
            self.doc.emit(E::BakeRendered(event));
        }
        news
    }

    /// Put the file that the bake of `key` made into the media folder, and
    /// give where. A file with the same name is the same render: it stays.
    /// It is a copy, not a link: a file of the project that is changed in
    /// place must not change the entry of the bake cache.
    fn keep_freeze(&mut self, key: &Digest) -> Result<PathBuf> {
        let made = self.freezes.bakes.take(key).context("the freeze is gone")?;
        let asked = self.freezes.asked.get(key).context("the freeze was cancelled")?;
        let name = asked.name.clone();
        let file = match made {
            Made::Entry(entry) => {
                let kept = self.media_dir().join(&name);
                if !kept.exists() {
                    let path = self.media_new_path(&name)?;
                    self.files_watch
                        .own()
                        .copy(&entry.file(SOUND), &path)
                        .with_context(|| format!("copying the freeze to {}", path.display()))?;
                    path
                } else {
                    kept
                }
            }
            Made::File(path) => path,
            Made::Sound(_) | Made::Decoded(_) => bail!("a freeze makes a file"),
        };
        if let Some(asked) = self.freezes.asked.get_mut(key) {
            asked.file = Some(file.clone());
        }
        Ok(file)
    }

    /// Run the render that a bake asked for, on the render of the session.
    fn start_freeze_render(&mut self, start: Start) {
        let Start { key, task, target } = start;
        let Some(asked) = self.freezes.asked.get(&key) else {
            task.end(Err(anyhow!("cancelled")));
            return;
        };
        let (project, opts, name) = (asked.project.clone(), asked.opts.clone(), asked.name.clone());
        let target = match target {
            Target::File(_) => match self.media_new_path(&name) {
                Ok(path) => Target::File(path),
                Err(err) => {
                    task.end(Err(err));
                    return;
                }
            },
            target @ Target::Entry(_) => target,
        };
        let started = self.await_loads(Duration::from_secs(60)).and_then(|()| self.render_snapshot(project, &target.path(), &opts));
        match started {
            Ok(()) => self.render_bake(task, target),
            Err(err) => task.end(Err(err)),
        }
    }

    /// Put the clip of the freeze of `key` in place of what it renders, as
    /// one edit: on the lane `Freeze` of the part, which is made when the
    /// part has none. A freeze of the same part or block before is
    /// replaced. When what it renders changed while it baked, nothing is
    /// swapped and the caller asks for the freeze again: the swap must not
    /// hide the edit. A part or block that is gone drops the freeze.
    ///
    /// # Errors
    ///
    /// A key with no file yet.
    pub(crate) fn freeze_apply(&mut self, key: &str) -> Result<Applied> {
        let key: Digest = key.parse()?;
        let asked = self.freezes.asked.remove(&key).context("no freeze is made with that key")?;
        let file = asked.file.context("the file of the freeze is not made yet")?;
        match self.freeze_stamps(asked.replaces, asked.part, &asked.opts.through, asked.opts.tail) {
            Err(_) => return Ok(Applied::Gone),
            Ok(now) if now != asked.stamps => return Ok(Applied::Changed),
            Ok(_) => {}
        }
        let source = SourceHash::from(blake3::Hash::from_bytes(key.0));
        let made = freeze::provenance(asked.replaces, asked.params, source);
        self.doc.freeze_put(asked.part, asked.replaces, file, (asked.start, asked.length), made)?;
        Ok(Applied::Frozen)
    }

    /// Another project is open: the freezes of the one before stop, and
    /// none of their files goes into the new project.
    pub(super) fn freezes_forget(&mut self) {
        let freezes = &mut self.freezes;
        freezes.asked.clear();
        freezes.failed.clear();
        let starts: Vec<Start> = freezes.waiting.drain(..).chain(freezes.starts.1.try_iter()).collect();
        for start in starts {
            start.task.end(Err(anyhow!("another project is open")));
        }
        self.render_bake_cancel();
    }

    /// Take away the freeze of part `part`, or of block `block` of it: the
    /// part or block plays live again. One edit. Gives the name of what
    /// was frozen.
    ///
    /// # Errors
    ///
    /// A part or block that is not frozen.
    pub(crate) fn freeze_remove(&mut self, part: Option<Id>, block: Option<Id>) -> Result<String> {
        let (part, replaces) = match (part, block) {
            (Some(part), None) => (part, Replaces::Part),
            (None, Some(block)) => {
                let (row, _) = self.doc.project.find_clip(block).context("no block of a subproject here")?;
                (row, Replaces::Block(block))
            }
            _ => bail!("give one of `part` and `block`"),
        };
        self.doc.freeze_take(part, replaces)
    }

    /// What the freeze of part `part` or block `block` was made from, what
    /// it would be made from now, and the groups that differ. None when it
    /// is not frozen.
    ///
    /// # Errors
    ///
    /// A part or block that is not there.
    pub(crate) fn freeze_state(&self, part: Option<Id>, block: Option<Id>) -> Result<Option<FreezeState>> {
        let project = &self.doc.project;
        let (row, replaces) = match (part, block) {
            (Some(part), None) => (part, Replaces::Part),
            (None, Some(block)) => (project.find_clip(block).context("no block here")?.0, Replaces::Block(block)),
            _ => bail!("give one of `part` and `block`"),
        };
        let t = project.part(row).with_context(|| format!("no part {row}"))?;
        let Some(clip) = t.clips.iter().find(|c| freeze::replaces(c) == Some(replaces)) else {
            return Ok(None);
        };
        let made = freeze::freeze_of(clip).context("a clip of a freeze has its provenance")?;
        let mut state = self.freeze_compare(row, replaces, &made.params);
        if let ClipContent::Audio { file, .. } = &clip.content {
            state.file = Some(file.clone());
        }
        Ok(Some(state))
    }

    /// The state of the freeze of `replaces` on part `row`, made with
    /// `params`.
    fn freeze_compare(&self, row: Id, replaces: Replaces, params: &Map<String, Value>) -> FreezeState {
        let key: Option<Stamps> = params.get("key").and_then(|k| serde_json::from_value(k.clone()).ok());
        let tail = params.get("tail").and_then(Value::as_f64).unwrap_or(TAIL);
        let through: Vec<Id> = params.get("path").and_then(|p| serde_json::from_value(p.clone()).ok()).unwrap_or_default();
        let now = self.freeze_stamps(replaces, row, &through, tail).ok();
        let changed = key.as_ref().zip(now.as_ref()).map(|(key, now)| key.changed(now)).unwrap_or_default();
        FreezeState { file: None, path: through, key, now, changed }
    }

    /// The names of the subprojects that have a frozen block that is
    /// stale, for the status line. Kept until the project changes.
    pub(crate) fn freeze_stale(&self) -> Rc<Vec<String>> {
        let changes = self.doc.changes();
        if let Some((at, names)) = &*self.freezes.stale.borrow()
            && *at == changes
        {
            return Rc::clone(names);
        }
        let project = &self.doc.project;
        let mut names = Vec::new();
        for t in project.all_parts() {
            for c in t.clips.iter().filter(|c| t.plays(c)) {
                let Some(made) = freeze::freeze_of(c) else { continue };
                let Some(Replaces::Block(block)) = freeze::replaces(c) else { continue };
                if self.freeze_compare(t.id(), Replaces::Block(block), &made.params).changed.is_empty() {
                    continue;
                }
                let name = match project.clip(block).map(|b| &b.content) {
                    Some(ClipContent::Nest { nest, .. }) => project.nest(*nest).map(|n| n.name.clone()),
                    _ => None,
                };
                if let Some(name) = name.filter(|n| !names.contains(n)) {
                    names.push(name);
                }
            }
        }
        let names = Rc::new(names);
        self.freezes.stale.replace(Some((changes, Rc::clone(&names))));
        names
    }

    /// How part or block `id` plays when it is not live: `frozen`, or
    /// `held` for a part whose sound is in a frozen part that it feeds.
    pub(crate) fn freeze_played(&self, id: Id) -> Option<&'static str> {
        let changes = self.doc.changes();
        let mut cache = self.freezes.states.borrow_mut();
        let states = match &*cache {
            Some((at, states)) if *at == changes => Rc::clone(states),
            _ => {
                let states = Rc::new(States::of(&self.doc.project));
                *cache = Some((changes, Rc::clone(&states)));
                states
            }
        };
        states.parts.get(&id).copied().or_else(|| states.blocks.contains(&id).then_some("frozen"))
    }

    /// The stamps of what a freeze plays now.
    fn freeze_stamps(&self, replaces: Replaces, part: Id, through: &[Id], tail: f64) -> Result<Stamps> {
        let project = &self.doc.project;
        let asked = match replaces {
            Replaces::Part => self.part_freeze(project, part, tail)?,
            Replaces::Block(block) => self.block_freeze(project, block, through, tail)?,
        };
        let mut snapshot = project.clone();
        select_render_parts(&mut snapshot, &asked.opts)?;
        let path;
        let scope = match replaces {
            Replaces::Part => Scope::Part(part),
            Replaces::Block(_) => {
                path = asked.opts.through.clone();
                let map = project.tempo_map();
                let to = map.beat(map.seconds(asked.opts.end.unwrap_or(asked.opts.start)) + tail);
                Scope::Block { path: &path, from: asked.opts.start, to }
            }
        };
        let version = |kind: &str| self.host.registry.get(kind).map(|f| f.info().version.clone());
        Ok(Stamps::of(project, &snapshot, &scope, &version))
    }
}

/// The word of the scope of a freeze, as its job and provenance say it.
fn scope_word(replaces: Replaces) -> &'static str {
    match replaces {
        Replaces::Part => "part",
        Replaces::Block(_) => "block",
    }
}

/// A name in a file name: letters, digits, `-` and `_`; `_` for the rest.
fn file_word(name: &str) -> String {
    name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::Write;
    use crate::bake::key::EntryKey;
    use crate::clock::ScheduleTime;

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
