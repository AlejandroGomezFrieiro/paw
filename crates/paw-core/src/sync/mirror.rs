//! The engine's copy of the project, and what a sync reads beside it.
//!
//! Each engine has one [`Mirror`]: the project as the engine plays it and
//! the slots of its parts and devices. The live engine and each offline
//! render bring their mirror to a project through [`Mirror::bring`], with
//! a [`SyncCtx`] that [`SyncCtx::new`] builds from the session's
//! [`World`] and the [`SyncTarget`] engine.

use paw_engine::{Msg, Registry};

use super::{AudioCache, LiveDevices, Mapper, ModelEvent, SyncCtx, sync};
use crate::model::{DeviceInst, Id, Project};

/// The project as one engine plays it, and the slots of its things.
#[derive(Default)]
pub struct Mirror {
    project: Project,
    pub map: Mapper,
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

    /// Change the engine's copy of device `id` in place, with no message.
    pub(crate) fn edit_device(&mut self, id: Id, edit: impl FnOnce(&mut DeviceInst)) {
        if let Some(device) = self.project.device_mut(id) {
            edit(device);
        }
    }

    /// Edit the engine's copy of the project with no message, so that the
    /// next sync sends again what the edit changed (a cache that went
    /// stale, for example).
    pub(crate) fn forget(&mut self, edit: impl FnOnce(&mut Project)) {
        edit(&mut self.project);
    }

    /// Forget all that the engine was told, for a new engine: the session's
    /// own settings stay.
    pub(crate) fn restart(&mut self, defer: bool) {
        let old = std::mem::take(&mut self.map);
        self.map.held_files = old.held_files;
        self.map.audible = old.audible;
        self.map.follow = old.follow;
        self.map.measured = old.measured;
        self.map.set_defer(defer);
        self.project = Project::default();
    }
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
