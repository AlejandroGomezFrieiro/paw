//! The needs of an offline span (ADR 0228): what a render or a
//! measurement must have before it plays. They are the devices that start
//! apart from the kernel thread, the sound files that it plays at its rate,
//! and the versions of its stretched clips.
//!
//! The kernel turn that starts a span builds its engine with a stand-in
//! for each device that starts apart, and returns. The span makes its own
//! instance of each such device through the jobs beside the kernel thread
//! ([`DeviceFactory::start`]), as the live engine does, with its own limits:
//! a device whose live load failed is made again. The turns of the session
//! look at the needs (`session/preparing.rs`). When each need is met, the
//! thread of the span gets the devices and the sounds, and plays. A need
//! that failed stops the span before it plays, unless the span was asked to
//! play without it (`missing=skip`).
//!
//! [`DeviceFactory::start`]: paw_engine::DeviceFactory::start

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use anyhow::Result;
use paw_engine::device::{Instance, LoadCause, LoadFailure, LoadStep, MissingFiles, Starting};
use paw_engine::Msg;
use serde::Deserialize;
use serde_json::{Value, json};

use super::scope::Scope;
use super::{RenderOpts, Work};
use crate::doorbell::Woken;
use crate::model::{Id, Project};
use crate::sync::{Mirror, SyncTarget};

/// How many devices of a span are made at the same time.
const AT_ONCE: usize = 4;

/// What a span does when one of its needs failed (`missing=`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
#[schemars(rename = "RenderMissing")]
pub(crate) enum Missing {
    /// It does not play, and says which needs failed.
    #[default]
    Stop,
    /// It plays without them, and its result names them in `left_out` and
    /// `skipped`.
    Skip,
    /// It stops for a need that failed, and plays with a device that lacks
    /// files, and says so: for a glue and a measurement, which have no
    /// option to choose. A freeze stops ([`Self::Stop`]): its file stays in
    /// the bake cache under a key that knows nothing of the missing files.
    #[serde(skip)]
    #[schemars(skip)]
    Tell,
}

/// One thing that a span must have before it plays.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Need {
    /// A device of the span's engine, made apart from the kernel thread.
    Device(Id),
    /// A sound file that the span plays, decoded at the span's rate.
    Sound(PathBuf),
    /// The version of a stretched or edited clip of this file.
    Stretch(PathBuf),
}

/// How far a need is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum State {
    /// Its work did not start: it waits for room.
    Waiting,
    Working,
    Met,
    /// The device plays, without some of its files.
    Partial(String),
    Failed(String),
}

impl State {
    fn open(&self) -> bool {
        matches!(self, Self::Waiting | Self::Working)
    }
}

/// A need of a span, with its state and its words for the user.
#[derive(Clone, Debug)]
struct Entry {
    need: Need,
    state: State,
    /// What the user reads: `paw sampler on Vln II`, `drums.wav`.
    what: String,
    part: Option<Id>,
}

/// A need that failed, as the end of a render tells it.
#[derive(Clone, Debug)]
pub(crate) struct Failed {
    /// The need and why it failed, in words: `paw sampler on Vln II did
    /// not load (it took more than 45 s)`.
    pub(crate) sentence: String,
    pub(crate) what: String,
    pub(crate) why: String,
    pub(crate) part: Option<Id>,
    pub(crate) device: Option<Id>,
    pub(crate) file: Option<PathBuf>,
    /// The device plays, without some of its files.
    pub(crate) plays: bool,
}

impl Failed {
    /// What a span of `work` that plays without the need says of it.
    pub(crate) fn left_out(&self, work: Work) -> String {
        let how = if self.plays { "plays the rest" } else { "leaves it out" };
        format!("{}: the {} {how}", self.sentence, work.noun())
    }

    /// The need as the event `render.failed` names it.
    pub(crate) fn to_event(&self) -> crate::events::NeedFailed {
        crate::events::NeedFailed {
            what: self.what.clone(),
            why: self.why.clone(),
            part: self.part,
            device: self.device,
            file: self.file.clone(),
            plays: self.plays,
        }
    }
}

/// Why a span did not play: one message, and each need that failed.
#[derive(Clone, Debug)]
pub(crate) struct Refusal {
    pub(crate) message: String,
    pub(crate) failed: Vec<Failed>,
}

/// A device of the span that is made apart.
pub(crate) enum Load {
    Queued,
    Starting(Box<dyn Starting>),
    Made,
    Failed(LoadFailure),
}

impl Load {
    fn state(&self) -> State {
        match self {
            Self::Queued => State::Waiting,
            Self::Starting(_) => State::Working,
            Self::Made => State::Met,
            Self::Failed(failure) => State::Failed(failure.words.clone()),
        }
    }
}

/// What a look at a preparation found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Look {
    /// Work goes on.
    Working,
    /// Only devices that a test holds keep it back: no work goes on.
    Held,
    /// Each need is met, or one failed: the preparation ended.
    Ended,
}

/// The needs of one kind that a wait can run out on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Devices,
    Sounds,
}

/// The work that meets the needs of a span: its copy of the project, the
/// engine's copy of it, and the devices that it makes apart. The span's
/// devices are in its `Waits`.
pub(crate) struct Preparation {
    pub(crate) project: Project,
    /// The copy of `project` with only the sounds that the span plays: the
    /// sound needs come from it.
    pub(crate) heard: Project,
    pub(crate) mirror: Mirror,
    pub(crate) opts: RenderOpts,
    pub(crate) work: Work,
    pub(crate) sample_rate: u32,
    pub(crate) target: SyncTarget,
    pub(crate) bell: Woken,
    /// What the span hears.
    scope: Scope,
    loads: BTreeMap<Id, Load>,
    needs: Vec<Entry>,
    /// The span waited for a sound: the clips that play sound files are
    /// built again when the preparation ends.
    pub(crate) sounds_waited: bool,
    /// The messages that put the devices made in place of their stand-ins.
    pub(crate) msgs: Vec<Msg>,
    /// The last look found that only devices that a test holds keep the
    /// span back.
    held: bool,
    /// The wait for the sounds ran out, for this reason: each sound that
    /// is not ready failed.
    sounds_late: Option<String>,
    /// The check of the extent of the span, at its rate.
    pub(crate) fits: Box<dyn Fn(u32, usize) -> Result<()>>,
}

/// What a preparation starts from.
pub(super) struct PreparationStart {
    pub(super) project: Project,
    pub(super) mirror: Mirror,
    pub(super) opts: RenderOpts,
    pub(super) work: Work,
    pub(super) sample_rate: u32,
    pub(super) target: SyncTarget,
    pub(super) bell: Woken,
    /// The devices that the sync gave a stand-in, to make apart.
    pub(super) deferred: Vec<Id>,
    /// The devices that the span cannot make, with why.
    pub(super) unmade: Vec<(Id, LoadFailure)>,
    /// What the span hears.
    pub(super) scope: Scope,
    pub(super) fits: Box<dyn Fn(u32, usize) -> Result<()>>,
}

impl Preparation {
    pub(super) fn new(start: PreparationStart) -> Self {
        let PreparationStart { project, mirror, opts, work, sample_rate, target, bell, deferred, unmade, scope, fits } = start;
        let made = deferred.into_iter().filter(|id| scope.hears_device(&project, *id)).map(|id| (id, Load::Queued));
        let unmade = unmade.into_iter().filter(|(id, _)| scope.hears_device(&project, *id)).map(|(id, failure)| (id, Load::Failed(failure)));
        let loads: BTreeMap<Id, Load> = made.chain(unmade).collect();
        let needs = loads.iter().map(|(id, load)| Entry { need: Need::Device(*id), state: load.state(), what: String::new(), part: None }).collect();
        Self {
            heard: scope.heard(&project),
            project,
            mirror,
            opts,
            work,
            sample_rate,
            target,
            bell,
            scope,
            loads,
            needs,
            sounds_waited: false,
            msgs: Vec::new(),
            held: false,
            sounds_late: None,
            fits,
        }
    }

    /// The needs as `render_status` gives them: `{ met, total, waiting =
    /// { { what, part, kind } } }`, the waiting ones in the order of the
    /// span.
    pub(crate) fn status(&self) -> Value {
        let met = self.needs.iter().filter(|entry| entry.state == State::Met).count();
        let waiting: Vec<Value> = self
            .needs
            .iter()
            .filter(|entry| entry.state.open())
            .map(|entry| json!({ "what": entry.what, "part": entry.part, "kind": entry.kind() }))
            .collect();
        json!({ "met": met, "total": self.needs.len(), "waiting": waiting })
    }

    /// Whether only devices that a test holds keep the span back: no work
    /// goes on.
    pub(crate) fn held(&self) -> bool {
        self.held
    }

    /// Give each device need its words and its part, from the span's copy
    /// of the project. `name` gives the name of a kind of device.
    pub(crate) fn name_devices(&mut self, name: impl Fn(&str) -> String) {
        for entry in &mut self.needs {
            if let Need::Device(id) = entry.need {
                let device = self.project.device(id);
                let device_name = device.and_then(|d| d.name.clone()).unwrap_or_else(|| name(device.map_or("", |d| d.kind.as_str())));
                let part = self.project.find_device(id).map(|(part, _)| part);
                let part_name = part.and_then(|part| self.project.part(part)).map_or("", |p| p.name.as_str());
                entry.what = format!("{device_name} on {part_name}");
                entry.part = part;
            }
        }
    }

    /// The devices of the span, by id.
    pub(crate) fn devices(&self) -> impl Iterator<Item = Id> + '_ {
        self.loads.keys().copied()
    }

    /// Take in the start of each device that ended, past those of `held`:
    /// gives the devices made, to put in place of their stand-ins.
    pub(crate) fn take_made(&mut self, held: &[Id]) -> Vec<(Id, Instance)> {
        let mut made = Vec::new();
        for (id, load) in &mut self.loads {
            if held.contains(id) {
                continue;
            }
            if let Load::Starting(starting) = load
                && let Some(outcome) = starting.poll()
            {
                match outcome {
                    Ok(instance) => {
                        made.push((*id, instance));
                        *load = Load::Made;
                    }
                    Err(failure) => *load = Load::Failed(failure),
                }
            }
        }
        made
    }

    /// The devices to start now, past those of `held`, while there is room.
    pub(crate) fn to_start(&self, held: &[Id]) -> Vec<Id> {
        let running = self.loads.values().filter(|load| matches!(load, Load::Starting(_))).count();
        self.loads
            .iter()
            .filter(|(id, load)| matches!(load, Load::Queued) && !held.contains(id))
            .map(|(id, _)| *id)
            .take(AT_ONCE.saturating_sub(running))
            .collect()
    }

    /// Set how the load of device `id` goes.
    pub(crate) fn set_load(&mut self, id: Id, load: Load) {
        let state = load.state();
        self.loads.insert(id, load);
        if let Some(entry) = self.needs.iter_mut().find(|entry| entry.need == Need::Device(id)) {
            entry.state = state;
        }
    }

    /// Whether the span plays the sound of device `id`: it hears the device,
    /// which is not bypassed.
    pub(crate) fn plays_device(&self, id: Id) -> bool {
        self.scope.hears_device(&self.project, id) && self.project.device(id).is_some_and(|device| !device.bypass)
    }

    /// Set what device `id` answered of the files that it plays without. A
    /// device that did not answer cannot play, and its need fails. A device
    /// that was not made apart has no need until here.
    pub(crate) fn set_files(&mut self, id: Id, files: &anyhow::Result<Option<MissingFiles>>) {
        let state = match files {
            Ok(None) => return,
            Ok(Some(MissingFiles { count, why })) => State::Partial(format!("plays without {count} of its files ({why})")),
            Err(err) => State::Failed(format!("{err:#}")),
        };
        match self.needs.iter_mut().find(|entry| entry.need == Need::Device(id)) {
            Some(entry) => entry.state = state,
            None => self.needs.push(Entry { need: Need::Device(id), state, what: String::new(), part: None }),
        }
    }

    /// Set the states of the needs of the sounds to `sounds`, in place of
    /// what they were, and look at the needs: `held` are the devices that a
    /// test holds.
    pub(crate) fn look(&mut self, mut sounds: Vec<(Need, State)>, held: &[Id]) -> Look {
        self.sounds_waited |= sounds.iter().any(|(_, state)| *state != State::Met);
        if let Some(why) = &self.sounds_late {
            for (_, state) in sounds.iter_mut().filter(|(_, state)| *state != State::Met) {
                *state = State::Failed(why.clone());
            }
        }
        self.needs.retain(|entry| matches!(entry.need, Need::Device(_)));
        let heard = &self.heard;
        self.needs.extend(sounds.into_iter().map(|(need, state)| {
            let (what, part) = match &need {
                Need::Sound(file) | Need::Stretch(file) => sound_words(heard, file, matches!(state, State::Failed(_))),
                Need::Device(_) => (String::new(), None),
            };
            Entry { need, state, what, part }
        }));
        let states: Vec<(Id, State)> = self.loads.iter().map(|(id, load)| (*id, load.state())).collect();
        for (id, state) in states {
            if let Some(entry) = self.needs.iter_mut().find(|entry| entry.need == Need::Device(id)) {
                entry.state = state;
            }
        }
        let mut open = self.needs.iter().filter(|entry| entry.state.open()).peekable();
        if open.peek().is_none() {
            return Look::Ended;
        }
        self.held = open.all(|entry| matches!(entry.need, Need::Device(id) if held.contains(&id)));
        if self.held { Look::Held } else { Look::Working }
    }

    /// Wait at most `limit` for the start of the first device that runs,
    /// past those of `held`. Gives false when no device starts.
    pub(crate) fn wait_for_a_load(&mut self, held: &[Id], limit: Duration) -> bool {
        let starting = self.loads.iter_mut().find(|(id, load)| matches!(load, Load::Starting(_)) && !held.contains(id));
        if let Some((_, Load::Starting(starting))) = starting {
            starting.wait(limit);
            return true;
        }
        false
    }

    /// Whether a sound or a stretch is not ready yet.
    pub(crate) fn sounds_open(&self) -> bool {
        self.needs.iter().any(|entry| !matches!(entry.need, Need::Device(_)) && entry.state.open())
    }

    /// Fail each open need of `kind`: the wait for it was longer than
    /// `limit`.
    pub(crate) fn fail_open(&mut self, kind: Kind, limit: Duration) {
        let why = format!("it took more than {} s", limit.as_secs());
        if kind == Kind::Sounds {
            self.sounds_late = Some(why.clone());
        }
        for entry in &mut self.needs {
            let of_kind = match kind {
                Kind::Devices => matches!(entry.need, Need::Device(_)),
                Kind::Sounds => !matches!(entry.need, Need::Device(_)),
            };
            if of_kind && entry.state.open() {
                entry.state = State::Failed(why.clone());
                if let Need::Device(id) = entry.need {
                    let cause = LoadCause::Hung { step: LoadStep::Make };
                    self.loads.insert(id, Load::Failed(LoadFailure { cause, words: why.clone() }));
                }
            }
        }
    }

    /// Stop the span for the needs that are not met, or give each of them
    /// that the span plays without, as `missing` says ([`Missing`]).
    pub(crate) fn refuse_or_skip(&self) -> std::result::Result<Vec<Failed>, Refusal> {
        let failed: Vec<Failed> = self.needs.iter().filter_map(Entry::failed).collect();
        let goes_on = match self.opts.missing {
            Missing::Stop => failed.is_empty(),
            Missing::Skip => true,
            Missing::Tell => failed.iter().all(|need| need.plays),
        };
        if goes_on {
            return Ok(failed);
        }
        let work = self.work;
        let first = failed.first().map_or("", |need| need.sentence.as_str());
        let more = match failed.len() {
            1 => String::new(),
            n => format!(", and {} more", n - 1),
        };
        let skip = match self.opts.missing {
            Missing::Stop if self.opts.freeze.is_some() => ": `:bounce missing=skip` renders the part without them",
            Missing::Stop if self.opts.block.is_none() => ": missing=skip renders without them",
            _ => "",
        };
        Err(Refusal {
            message: format!("{} not started: {first}{more}{skip}", work.noun()),
            failed,
        })
    }
}

/// The words of the need of a sound file, and its part. A need that
/// failed names the first part that plays the file: the user goes there.
fn sound_words(project: &Project, file: &std::path::Path, failed: bool) -> (String, Option<Id>) {
    let name = file.file_name().unwrap_or(file.as_os_str()).to_string_lossy().into_owned();
    let player = failed.then(|| project.parts.iter().find(|part| part.clips.iter().chain(part.cues.iter()).any(|clip| clip_plays(clip, file)))).flatten();
    match player {
        Some(part) => (format!("{name} on {}", part.name), Some(part.id())),
        None => (name, None),
    }
}

fn clip_plays(clip: &crate::model::Clip, file: &std::path::Path) -> bool {
    matches!(clip.playable(), Some(crate::model::ClipContent::Audio { file: played, .. }) if played == file)
}

impl Entry {
    fn kind(&self) -> &'static str {
        match self.need {
            Need::Device(_) => "device",
            Need::Sound(_) => "sound",
            Need::Stretch(_) => "stretch",
        }
    }

    /// What the end of a span tells of the need, when it is not met.
    fn failed(&self) -> Option<Failed> {
        let (why, plays) = match &self.state {
            State::Failed(why) => (why, false),
            State::Partial(why) => (why, true),
            State::Waiting | State::Working | State::Met => return None,
        };
        let (device, file) = match &self.need {
            Need::Device(id) => (Some(*id), None),
            Need::Sound(file) | Need::Stretch(file) => (None, Some(file.clone())),
        };
        let sentence = if plays { format!("{} {why}", self.what) } else { self.sentence(why) };
        Some(Failed { sentence, what: self.what.clone(), why: why.clone(), part: self.part, device, file, plays })
    }

    /// The need and why it failed, in words: `paw sampler on Vln II did not
    /// load (it took more than 45 s)`.
    fn sentence(&self, why: &str) -> String {
        match self.need {
            Need::Device(_) => format!("{} did not load ({why})", self.what),
            Need::Sound(_) | Need::Stretch(_) => format!("{} is not ready ({why})", self.what),
        }
    }
}
