//! The engine's copy of the project, and what a sync reads beside it.
//!
//! Each engine has one [`Mirror`]: the project as the engine plays it and
//! the slots of its parts and devices. The live engine and each offline
//! render bring their mirror to a project through [`Mirror::bring`], with
//! a [`SyncCtx`] that [`SyncCtx::new`] builds from the session's
//! [`World`] and the [`SyncTarget`] engine.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use paw_engine::{ClipSet, Msg, Registry};

use super::{AudioCache, LiveDevices, Mapper, ModelEvent, Results, Settings, SyncCtx, clips, sync};
use crate::model::{Clip, ClipContent, DeviceInst, Id, Part, Project};

/// The project as one engine plays it, and the slots of its things. The
/// session reads the [`Mapper`] and changes it only through the methods
/// here, so that each change that the engine must hear again goes with the
/// edit of the engine's copy that makes the next sync send it.
#[derive(Default)]
pub struct Mirror {
    project: Project,
    map: Mapper,
}

impl Mirror {
    /// A mirror of an engine that plays `project` already.
    pub(crate) fn starting_at(project: Project) -> Self {
        Self { project, map: Mapper::new() }
    }

    /// A mirror of an empty project for an offline render, with the kept
    /// results of the stacks of `live` (see [`Mapper::rendering`]).
    pub(crate) fn rendering(live: &Mirror) -> Self {
        Self { project: Project::default(), map: Mapper::rendering(&live.map) }
    }

    /// The project as the engine plays it.
    pub(crate) fn project(&self) -> &Project {
        &self.project
    }

    /// The slots, the caches and the settings of the last sync.
    pub(crate) fn map(&self) -> &Mapper {
        &self.map
    }

    /// The notes that each part played from a frozen file has in the
    /// project, as the part would play them live: the engine gets only the
    /// file.
    pub(crate) fn frozen_notes(&mut self, ctx: &mut SyncCtx) -> HashMap<Id, ClipSet> {
        clips::frozen_notes(&self.project, &mut self.map.ledger, ctx)
    }

    /// What the session sets beside the project. The next sync sends a
    /// change of it.
    pub(crate) fn settings_mut(&mut self) -> &mut Settings {
        &mut self.map.settings
    }

    /// Bring the engine from the project it plays to `to`, and keep `to`
    /// as what it plays.
    pub(crate) fn bring(
        &mut self,
        to: Project,
        ctx: &mut SyncCtx,
        send: &mut dyn FnMut(Msg),
        events: &mut Vec<ModelEvent>,
    ) {
        sync(&self.project, &to, &mut self.map, ctx, send, events);
        self.project = to;
    }

    /// Take `project` as what the engine plays, with no message: the engine
    /// already has each change from the project it plays (a state that a
    /// plugin gave back, for example).
    pub(crate) fn already_has(&mut self, project: &Project) {
        self.project = project.clone();
    }

    /// Take `device` as the engine's copy of that device, with no message.
    pub(crate) fn already_has_device(&mut self, device: &DeviceInst) {
        if let Some(copy) = self.project.device_mut(device.id) {
            *copy = device.clone();
        }
    }

    /// Change the engine's copy with `change`, with no message: the change
    /// is bookkeeping that the engine has already.
    pub(crate) fn rewrite(&mut self, change: impl FnOnce(&mut Project) -> bool) {
        change(&mut self.project);
    }

    /// Change the engine's copy of device `id` in place, with no message.
    pub(crate) fn edit_device(&mut self, id: Id, edit: impl FnOnce(&mut DeviceInst)) {
        if let Some(device) = self.project.device_mut(id) {
            edit(device);
        }
    }

    /// Make the next sync build again each clip that `touched` takes, on
    /// the timeline or off it. The engine builds a clip again when its copy
    /// differs from the one that it last saw, so each such clip gets a new
    /// `Arc`. Its new regions take the place of its old ones (those of a
    /// preview, for example) at a block boundary.
    pub(crate) fn resend_clips(&mut self, touched: impl Fn(&Arc<Clip>) -> bool) {
        for part in parts_mut(&mut self.project) {
            if part.clips.iter().chain(part.cues.iter()).any(&touched) {
                let part = Arc::make_mut(part);
                for clip in part.clips.iter_mut().chain(part.cues.iter_mut()) {
                    if touched(clip) {
                        *clip = Arc::new((**clip).clone());
                    }
                }
            }
        }
    }

    /// Make the next sync build again each clip of each part that `frozen`
    /// takes: a frozen part plays its file in place of its clips, and a
    /// clip that the engine builds again reads the file again.
    pub(crate) fn resend_frozen(&mut self, frozen: impl Fn(&Part) -> bool) {
        for part in parts_mut(&mut self.project) {
            if frozen(part) {
                let part = Arc::make_mut(part);
                for clip in part.clips.iter_mut().chain(part.cues.iter_mut()) {
                    *clip = Arc::new((**clip).clone());
                }
            }
        }
    }

    /// Make the next sync play `files` again as they are on the disk now:
    /// each clip that plays one, and each part that plays one in place of
    /// its clips (frozen, or held from a file).
    pub(crate) fn resend_files(&mut self, files: &[PathBuf]) {
        self.resend_clips(|clip| matches!(clip.playable(), Some(ClipContent::Audio { file, .. }) if files.contains(file)));
        self.map.replay_files(files);
    }

    /// Measure the loudness of the chain of `part` and of its devices, or
    /// stop (see [`Mapper::measure_loudness`]).
    pub(crate) fn measure_loudness(&mut self, part: Id, on: bool) {
        self.map.measure_loudness(part, on);
    }

    /// Make devices apart from the sync from now on, or stop.
    pub(crate) fn set_defer(&mut self, on: bool) {
        self.map.set_defer(on);
    }

    /// The devices given a stand-in since the last call.
    pub(crate) fn take_deferred(&mut self) -> Vec<Id> {
        self.map.take_deferred()
    }

    /// The devices that could not be made since the last call, with why.
    pub(crate) fn take_failed(&mut self) -> Vec<(Id, paw_engine::device::LoadFailure)> {
        self.map.take_failed()
    }

    /// Give the devices of part `part` that read whole clips the clips of
    /// the part at the next sync.
    pub(crate) fn deliver_clips_to(&mut self, part: Id) {
        self.map.deliver_clips_to(part);
    }

    /// The results of the modifier stacks, to keep the result of a job
    /// that ran or to mark the stacks again.
    pub(crate) fn stacks_mut(&mut self) -> &mut Results {
        self.map.stacks_mut()
    }

    /// Forget all that the engine was told, for a new engine: the session's
    /// own settings stay.
    pub(crate) fn restart(&mut self, defer: bool) {
        let settings = std::mem::take(&mut self.map.settings);
        self.map = Mapper::with_settings(settings);
        self.map.set_defer(defer);
        self.project = Project::default();
    }
}

/// The master and each part of `project`, to change in place.
fn parts_mut(project: &mut Project) -> impl Iterator<Item = &mut Arc<Part>> {
    std::iter::once(&mut project.master).chain(project.parts.iter_mut())
}

/// What a sync reads and writes of the session beside the projects: the
/// factories of devices, the files and their sound, the warnings, the
/// time of the turn, and the kinds of split and modifier.
pub(crate) struct World<'a> {
    pub registry: &'a Registry,
    pub sources: &'a crate::media::Sources,
    pub audio: &'a mut AudioCache,
    pub warnings: &'a mut Vec<String>,
    pub now: crate::clock::ScheduleTime,
    pub kinds: &'a crate::model::chain::SplitKinds,
    pub modifiers: &'a crate::model::modifiers::ModKinds,
}

/// The engine that a sync brings to the project.
#[derive(Clone)]
pub(crate) struct SyncTarget {
    pub sample_rate: f32,
    /// It renders to a file.
    pub offline: bool,
    pub waker: paw_engine::Waker,
    pub bell: paw_engine::Bell,
}

impl<'a> SyncCtx<'a> {
    /// The context of a sync into `target`, whose live devices are `live`.
    pub(crate) fn new(world: World<'a>, live: &'a mut LiveDevices, target: SyncTarget) -> Self {
        let World { registry, sources, audio, warnings, now, kinds, modifiers } = world;
        let SyncTarget { sample_rate, offline, waker, bell } = target;
        Self { registry, sources, audio, live, sample_rate, warnings, offline, waker, bell, now, kinds, modifiers }
    }
}
