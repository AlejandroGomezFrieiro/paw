//! The bakes of freezes: a render of a part or a block (`crate::model::freeze`)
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

use std::path::PathBuf;
use std::rc::Rc;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::json;

mod freezes;
mod plan;
pub(super) use freezes::{Freezes, Target};
use freezes::{Baked, Ended, RenderStart, Waited};
pub(crate) use plan::FreezeState;
use plan::{Plan, TAIL, compare};

use super::Session;
use crate::bake::key::{BakeJob, Digest, Operation, Output, RenderParams, Stream};
use crate::events::{BakeRendered, KernelEvent as E};
use crate::model::freeze::{self, Replaces, States};
use crate::model::{ClipContent, Id, SourceHash};

/// Why a freeze whose file is made does not play.
const REFUSED: &str = "the freeze cannot be put in place";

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
        let registry = &self.host.registry;
        let mut plan = match (ask.part, ask.block) {
            (Some(part), None) => {
                freeze::whole::check(&project, part)?;
                Plan::of_part(&project, registry, part, tail)?
            }
            (None, Some(block)) => Plan::of_block(&project, block, &ask.through, tail)?,
            _ => bail!("a freeze renders a part or a block: give one of `part` and `block`"),
        };
        let path = match plan.replaces {
            Replaces::Part => Vec::new(),
            Replaces::Block(block) => freeze::block_path(&project, block, &plan.opts.through)?,
        };
        let stamps = plan.stamps(&project, registry, &path)?;
        let rate = self.engine.stream.info.sample_rate;
        let end = plan.opts.end.unwrap_or_else(|| project.end());
        let job = BakeJob {
            operation: Operation::Render(RenderParams {
                scope: scope_word(plan.replaces).into(),
                key: stamps.clone(),
                tail: tail.to_bits(),
                beats: (end - plan.opts.start).to_bits(),
            }),
            version: 1,
            inputs: Vec::new(),
            output: Output { stream: Stream::Sound, rate: Some(rate), format: Some("wav".into()) },
        };
        let key = job.input_key();
        plan.params.insert("key".into(), serde_json::to_value(&stamps)?);
        plan.params.insert("tail".into(), json!(tail));
        plan.name = format!("{}-{}.wav", plan.name, &key.to_string()[..16]);
        let store = self.sounds.audio.bakes.clone();
        let (key, kept) = self.freezes.ask(plan, project, stamps, job, store, self.clock.now);
        Ok(RenderBaked { key: key.to_string(), kept })
    }

    /// Stop the freeze of `key`: it waits no more, and its render stops.
    pub(crate) fn bake_render_cancel(&mut self, key: &str) -> Result<bool> {
        let key: Digest = key.parse()?;
        Ok(self.freezes.cancel(&key))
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
            match self.freezes.waited(&key) {
                Waited::File(file) => return Ok(file),
                Waited::Failed(why) => bail!("{why}"),
                Waited::Missing => bail!("no freeze is asked for with the key {key}"),
                Waited::Baking => {}
            }
            if self.rendering() {
                self.render_run_out();
            } else if !self.freezes.wait_for_an_end() {
                bail!("the freeze with the key {key} has no render that runs or can start");
            }
        }
    }

    /// What the bakes of freezes leave for the loop: those that run, and
    /// the renders that wait for the render of the session, which a poll
    /// starts at once when it is free. A bake whose render only a test
    /// holds has no work in flight, as the render has none.
    pub(super) fn freezes_agenda(&self) -> crate::clock::Agenda {
        if self.render_bake_held() {
            return crate::clock::Agenda::default();
        }
        self.freezes.agenda(self.rendering(), self.clock.now)
    }

    /// Take in the bakes of freezes: start the renders that they asked
    /// for, one at a time, and put the files of those that ended into the
    /// media folder, with `bake.rendered`. Gives true when a bake ended.
    pub(super) fn poll_freezes(&mut self) -> bool {
        let news = self.freezes.poll(self.clock.now);
        if !self.rendering()
            && let Some(start) = self.freezes.next_render()
        {
            self.start_freeze_render(start);
        }
        for Ended { key, made } in self.freezes.ended() {
            let result = made.and_then(|(baked, name)| self.keep_freeze(baked, &name));
            let event = match result {
                Ok(file) => {
                    self.freezes.made(&key, file.clone());
                    BakeRendered { key: key.to_string(), file: Some(file), error: None }
                }
                Err(err) => {
                    let why = format!("{err:#}");
                    self.freezes.fail(key, why.clone());
                    BakeRendered { key: key.to_string(), file: None, error: Some(why) }
                }
            };
            self.doc.emit(E::BakeRendered(event));
        }
        news
    }

    /// Put the file that a bake made into the media folder as `name`, and
    /// give where. A file with the same name is the same render: it stays.
    /// It is a copy, not a link: a file of the project that is changed in
    /// place must not change the entry of the bake cache.
    fn keep_freeze(&mut self, baked: Baked, name: &str) -> Result<PathBuf> {
        match baked {
            Baked::Entry(sound) => {
                let kept = self.media_dir().join(name);
                if kept.exists() {
                    return Ok(kept);
                }
                let path = self.media_new_path(name)?;
                self.files_watch
                    .own()
                    .copy(&sound, &path)
                    .with_context(|| format!("copying the freeze to {}", path.display()))?;
                Ok(path)
            }
            Baked::File(path) => Ok(path),
        }
    }

    /// Run the render that a bake asked for, on the render of the session.
    fn start_freeze_render(&mut self, start: RenderStart) {
        let RenderStart { task, target, project, opts, name } = start;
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
        let started = self.render_snapshot(project, &target.path(), &opts, false);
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
        let taken = self.freezes.take(&key).context("no freeze is made with that key")?;
        let file = taken.file.context("the file of the freeze is not made yet")?;
        let plan = taken.plan;
        let project = &self.doc.project;
        let registry = &self.host.registry;
        let now = Plan::of(project, registry, plan.replaces, plan.part, &plan.opts.through, plan.opts.tail)
            .and_then(|now| now.stamps(project, registry, &now.opts.through));
        let gone = match plan.replaces {
            Replaces::Part => project.part(plan.part).is_none(),
            Replaces::Block(block) => project.find_clip(block).is_none(),
        };
        match now {
            Err(_) if gone => return Ok(Applied::Gone),
            Err(why) => return Err(why.context(REFUSED)),
            Ok(now) if now != taken.stamps => return Ok(Applied::Changed),
            Ok(_) => {}
        }
        if plan.replaces == Replaces::Part {
            freeze::whole::check(project, plan.part).context(REFUSED)?;
        }
        let source = SourceHash::from(blake3::Hash::from_bytes(key.0));
        let made = freeze::provenance(plan.replaces, plan.params, source);
        self.doc.freeze_put(plan.part, plan.replaces, file, plan.spot, made)?;
        Ok(Applied::Frozen)
    }

    /// Another project is open: the freezes of the one before stop, and
    /// none of their files goes into the new project.
    pub(super) fn freezes_forget(&mut self) {
        self.freezes.forget();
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
        let mut state = compare(project, &self.host.registry, row, replaces, &made.params);
        if let ClipContent::Audio { file, .. } = &clip.content {
            state.file = Some(file.clone());
        }
        Ok(Some(state))
    }

    /// The names of the subprojects that have a frozen block that is
    /// stale, for the status line. Kept until the project changes.
    pub(crate) fn freeze_stale(&self) -> Rc<Vec<String>> {
        self.freezes.stale(self.doc.changes(), || {
            let project = &self.doc.project;
            let mut names = Vec::new();
            for t in project.all_parts() {
                for c in t.clips.iter().filter(|c| t.plays(c)) {
                    let Some(made) = freeze::freeze_of(c) else { continue };
                    let Some(Replaces::Block(block)) = freeze::replaces(c) else { continue };
                    if compare(project, &self.host.registry, t.id(), Replaces::Block(block), &made.params).changed.is_empty() {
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
            names
        })
    }

    /// The parts whose freeze rests: the file has the part at other places
    /// than the blocks of now, so the part plays live.
    pub(crate) fn freeze_resting(&self) -> Vec<Id> {
        let states = self.freezes.states(self.doc.changes(), || States::of(&self.doc.project));
        states.resting.clone()
    }

    /// How part or block `id` plays when it is not live: `frozen`, or
    /// `held` for a part whose sound is in a frozen part that it feeds.
    pub(crate) fn freeze_played(&self, id: Id) -> Option<&'static str> {
        let states = self.freezes.states(self.doc.changes(), || States::of(&self.doc.project));
        states.parts.get(&id).copied().or_else(|| states.blocks.contains(&id).then_some("frozen"))
    }
}

/// The word of the scope of a freeze, as its job and provenance say it.
fn scope_word(replaces: Replaces) -> &'static str {
    match replaces {
        Replaces::Part => "part",
        Replaces::Block(_) => "block",
    }
}
