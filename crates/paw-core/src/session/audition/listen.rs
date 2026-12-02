//! The state of what is tried and heard before it is chosen: the trial
//! under way, and the sound file heard on its own with its level. The glue
//! in `session/audition.rs` puts the project back, starts the read of a
//! file and sends the preview to the engine. `heard` is what the engine
//! plays now (`EngineShared::preview`): the id of the preview and its
//! position in seconds.

use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;
use paw_engine::AudioData;
use serde::Serialize;

use crate::clock::{Agenda, ScheduleTime};
use crate::jobs::Handle;
use crate::model::Id;

/// Points in a file's outline, for drawing it beside a picker.
const OUTLINE: usize = 256;

/// The lowest and the highest level of the preview, in dB.
const LEVELS: (f64, f64) = (-120.0, 12.0);

/// The read of a file to hear on its own.
pub(in crate::session) type Read = Handle<Result<Arc<AudioData>>>;

/// The edits under way that may yet be thrown away.
#[derive(Default)]
struct Trial {
    /// Devices a preset was loaded into during the trial: their state
    /// before it is the one the step before holds.
    loaded: HashSet<Id>,
}

/// What is being tried and heard before it is chosen: the trial under way
/// and the sound file heard on its own, with the level it plays at.
pub(in crate::session) struct Audition {
    trial: Option<Trial>,
    preview: Option<Previewing>,
    /// The last preview's id, so that the engine's reports of an older one
    /// are told apart.
    preview_ids: u32,
    /// The level of the preview in dB.
    preview_level: f64,
}

impl Default for Audition {
    fn default() -> Self {
        Self {
            trial: None,
            preview: None,
            preview_ids: 0,
            preview_level: -12.0,
        }
    }
}

/// The sound file heard on its own.
struct Previewing {
    file: PathBuf,
    id: u32,
    stage: Stage,
}

enum Stage {
    Loading(Read),
    Playing {
        data: Arc<AudioData>,
        outline: Vec<f32>,
        /// When it was sent, and whether the engine has been seen playing
        /// it: until then it is starting, not over.
        since: ScheduleTime,
        heard: bool,
    },
    Failed(String),
}

/// What a look at the preview found.
pub(in crate::session) enum Polled {
    /// Nothing that the loop waits for.
    Nothing,
    /// The file could not be read.
    Failed,
    /// The file of preview `id` is read: the glue sends it to the engine.
    Read(u32, Arc<AudioData>),
}

impl Audition {
    /// Whether a trial is under way.
    pub(in crate::session) fn in_trial(&self) -> bool {
        self.trial.is_some()
    }

    /// Start a trial.
    pub(in crate::session) fn begin_trial(&mut self) {
        self.trial = Some(Trial::default());
    }

    /// End the trial. Gives the devices that a preset was loaded into
    /// during it, or `None` when no trial was under way.
    pub(in crate::session) fn end_trial(&mut self) -> Option<HashSet<Id>> {
        self.trial.take().map(|trial| trial.loaded)
    }

    /// A preset is about to be loaded into device `id`. Gives false when a
    /// trial already loaded one into it: its state before the first is the
    /// one to come back to.
    pub(in crate::session) fn trial_loads(&mut self, id: Id) -> bool {
        match &mut self.trial {
            Some(trial) => trial.loaded.insert(id),
            None => true,
        }
    }

    /// The level of the preview, as a gain.
    pub(in crate::session) fn gain(&self) -> f32 {
        paw_engine::db_to_gain(self.preview_level)
    }

    /// Set the level of the preview to `db`, within its range.
    pub(in crate::session) fn set_level(&mut self, db: f64) {
        self.preview_level = db.clamp(LEVELS.0, LEVELS.1);
    }

    /// Stop the preview. Gives whether one was heard.
    pub(in crate::session) fn stop(&mut self) -> bool {
        self.preview.take().is_some()
    }

    /// The id of the next preview.
    pub(in crate::session) fn next_id(&mut self) -> u32 {
        self.preview_ids += 1;
        self.preview_ids
    }

    /// Preview `id` of `file` waits for `read`.
    pub(in crate::session) fn loading(&mut self, file: PathBuf, id: u32, read: Read) {
        self.preview = Some(Previewing { file, id, stage: Stage::Loading(read) });
    }

    /// Preview `id` of `file` plays `data` from `now`: the engine has it.
    pub(in crate::session) fn playing(&mut self, file: PathBuf, id: u32, data: Arc<AudioData>, now: ScheduleTime) {
        self.preview = Some(Previewing { file, id, stage: playing(data, now) });
    }

    /// The file of the preview that was read plays `data` from `now`.
    pub(in crate::session) fn read_plays(&mut self, data: Arc<AudioData>, now: ScheduleTime) {
        if let Some(preview) = &mut self.preview {
            preview.stage = playing(data, now);
        }
    }

    /// Take up a file read since the last look, and ask for what is played
    /// next to be read in from the disk.
    pub(in crate::session) fn poll(&mut self, heard: Option<(u32, f64)>) -> Polled {
        let Some(preview) = &mut self.preview else {
            return Polled::Nothing;
        };
        match &mut preview.stage {
            Stage::Loading(read) => match read.take() {
                Some(Ok(Ok(data))) => return Polled::Read(preview.id, data),
                Some(Ok(Err(err))) => {
                    preview.stage = Stage::Failed(format!("{err:#}"));
                    return Polled::Failed;
                }
                Some(Err(_)) => {
                    preview.stage = Stage::Failed("it could not be read".into());
                    return Polled::Failed;
                }
                None => {}
            },
            Stage::Playing { data, heard: seen, .. } => {
                if let Some((playing, at)) = heard
                    && playing == preview.id
                {
                    *seen = true;
                    data.advise(at, at + 4.0);
                }
            }
            Stage::Failed(_) => {}
        }
        Polled::Nothing
    }

    /// What the preview leaves for the loop: the thread that reads it is in
    /// flight, and while the engine plays it the loop looks now and then
    /// to ask for what comes next to be read in.
    pub(in crate::session) fn agenda(&self, heard: Option<(u32, f64)>) -> Agenda {
        let Some(preview) = &self.preview else {
            return Agenda::default();
        };
        let plays = heard.is_some_and(|(id, _)| id == preview.id);
        match preview.stage {
            Stage::Loading(_) => Agenda { in_flight: 1, ..Agenda::default() },
            Stage::Playing { .. } if plays => Agenda { tick: Some(super::super::upkeep::READ_AHEAD), ..Agenda::default() },
            _ => Agenda::default(),
        }
    }

    /// What is heard on its own at `now`, as `preview_view` gives it.
    pub(in crate::session) fn view(&self, heard: Option<(u32, f64)>, now: ScheduleTime) -> Option<PreviewView> {
        let preview = self.preview.as_ref()?;
        let mut view = PreviewView {
            file: preview.file.clone(),
            level: self.preview_level,
            state: PreviewState::Loading,
            error: None,
            position: None,
            length: None,
            outline: None,
        };
        match &preview.stage {
            Stage::Loading(_) => {}
            Stage::Failed(why) => {
                view.state = PreviewState::Failed;
                view.error = Some(why.clone());
            }
            Stage::Playing {
                data,
                outline,
                since,
                heard: seen,
            } => {
                let at = heard.filter(|(id, _)| *id == preview.id);
                // Sent but not yet taken up by the engine, it is starting
                // rather than over (unless it has had time to play whole).
                let starting = at.is_none()
                    && !*seen
                    && now - *since < Duration::from_secs_f64(data.seconds() + 1.0);
                view.state = if at.is_some() || starting { PreviewState::Playing } else { PreviewState::Ended };
                view.position = Some(match at {
                    Some((_, at)) => at,
                    None if starting => 0.0,
                    None => data.seconds(),
                });
                view.length = Some(data.seconds());
                view.outline = Some(outline.clone());
            }
        }
        Some(view)
    }
}

/// What a preview does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PreviewState {
    Loading,
    Playing,
    Ended,
    Failed,
}

/// A sound file heard on its own (`paw.api.preview_get`): times in
/// seconds, `outline` the loudest sample of each of 256 stretches of the
/// file.
#[derive(Clone, Debug, Serialize, schemars::JsonSchema)]
#[schemars(rename = "Preview")]
pub(crate) struct PreviewView {
    pub file: PathBuf,
    pub level: f64,
    pub state: PreviewState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outline: Option<Vec<f32>>,
}

/// The stage of a preview that plays `data` from `now`.
fn playing(data: Arc<AudioData>, now: ScheduleTime) -> Stage {
    Stage::Playing { outline: outline(&data, OUTLINE), data, since: now, heard: false }
}

/// The loudest sample of each of `n` equal stretches of the sound.
fn outline(data: &AudioData, n: usize) -> Vec<f32> {
    let (l, r) = (&*data.channels[0], &*data.channels[1]);
    let len = l.len().min(r.len());
    if len == 0 {
        return Vec::new();
    }
    (0..n)
        .map(|i| {
            let (from, to) = (i * len / n, ((i + 1) * len / n).max(i * len / n + 1).min(len));
            l[from..to]
                .iter()
                .chain(&r[from..to])
                .fold(0.0f32, |m, s| m.max(s.abs()))
        })
        .collect()
}
