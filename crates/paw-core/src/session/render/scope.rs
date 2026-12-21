//! What an offline span hears, so that it waits only for that: the parts
//! that sound in its file and the beats of its time. The devices of a part
//! that the span does not hear are not made, and a sound file that it does
//! not play is not a need.

use std::collections::HashSet;
use std::sync::Arc;

use paw_engine::device::LoadFailure;

use super::span::SpanPart;
use crate::model::freeze::{self, Played};
use crate::model::graph::Routes;
use crate::model::{DeviceInst, Id, Project};

/// The parts and the time that an offline span hears.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scope {
    /// The parts that a solo of other parts or a mute leaves quiet, and
    /// that key no device that the span hears.
    quiet: HashSet<Id>,
    /// The parts that play a frozen file: their devices rest.
    frozen: HashSet<Id>,
    /// The parts whose sound is in a frozen part that they feed: they play
    /// nothing of their own.
    held: HashSet<Id>,
    start: f64,
    end: f64,
}

impl Scope {
    /// The scope of a span of `project` from beat `start` to beat `end`,
    /// with `parts` as the sync of its engine found them.
    pub(crate) fn of(project: &Project, parts: &[SpanPart], (start, end): (f64, f64)) -> Self {
        let quiet: HashSet<Id> = parts.iter().filter(|part| !part.heard).map(|part| part.id).collect();
        let mut frozen = HashSet::new();
        let mut held = HashSet::new();
        for (id, played) in freeze::played(project, &std::collections::HashMap::new()) {
            match played {
                Played::Frozen(_) => frozen.insert(id),
                Played::Held => held.insert(id),
                Played::Live => false,
            };
        }
        let mut scope = Self { quiet, frozen, held, start, end };
        scope.keep_keys(project);
        scope
    }

    /// Take out of the quiet parts each part that keys a device that the
    /// span hears, and each quiet part that feeds such a part: a muted part
    /// still keys a side-chain, before its fader and its mute.
    fn keep_keys(&mut self, project: &Project) {
        let routes = Routes::of(project);
        let mut keyers: HashSet<Id> = HashSet::new();
        loop {
            let keys = project
                .all_parts()
                .filter(|part| self.hears_devices_of(part.id()))
                .flat_map(|part| part.devices())
                .filter(|device| !device.offline && !device.bypass)
                .filter_map(|device| device.sidechain);
            let feeders = project.all_parts().filter(|part| {
                let mut into = project.output_with(&routes, part.id()).into_iter().chain(routes.sends(part).into_iter().map(|send| send.target));
                into.any(|to| keyers.contains(&to))
            });
            let woken: Vec<Id> = keys.chain(feeders.map(|part| part.id())).filter(|id| self.quiet.contains(id)).collect();
            if woken.is_empty() {
                return;
            }
            for id in woken {
                self.quiet.remove(&id);
                keyers.insert(id);
            }
        }
    }

    /// Whether the span hears the devices of part `part`.
    pub(crate) fn hears_devices_of(&self, part: Id) -> bool {
        !(self.quiet.contains(&part) || self.frozen.contains(&part) || self.held.contains(&part))
    }

    /// Whether the span hears the device `id` of `project`. A device that is
    /// not on a part (of a lane strip, of a rack) is heard.
    pub(crate) fn hears_device(&self, project: &Project, id: Id) -> bool {
        project.find_device(id).is_none_or(|(part, _)| self.hears_devices_of(part))
    }

    /// Whether the span plays the sound of part `part`: its clips or its
    /// frozen file.
    fn hears_sound_of(&self, part: Id) -> bool {
        !(self.quiet.contains(&part) || self.held.contains(&part))
    }

    /// A copy of `project` with only the sounds that the span plays: the
    /// parts that it hears, with the clips that overlap its time.
    pub(crate) fn heard(&self, project: &Project) -> Project {
        let mut out = project.clone();
        out.parts.retain(|part| self.hears_sound_of(part.id()));
        let (start, end) = (self.start, self.end);
        for part in &mut out.parts {
            if part.clips.iter().any(|clip| !overlaps(clip.start, clip.length, start, end)) {
                Arc::make_mut(part).clips.retain(|clip| overlaps(clip.start, clip.length, start, end));
            }
        }
        out
    }

    /// The devices of the parts that the span hears that cannot play:
    /// each device that `failure` gives a failure, and why. The devices of
    /// a rack are devices of its part (`model/racks.rs`), and a lane strip
    /// has no devices (`model/graph/lane_strips.rs`).
    pub(crate) fn failed_devices(
        &self,
        project: &Project,
        failure: impl Fn(&DeviceInst) -> Option<LoadFailure>,
    ) -> Vec<(Id, LoadFailure)> {
        project
            .all_parts()
            .filter(|part| self.hears_devices_of(part.id()))
            .flat_map(|part| part.devices())
            .filter(|device| !device.offline && !device.bypass)
            .filter_map(|device| failure(device).map(|why| (device.id, why)))
            .collect()
    }
}

fn overlaps(clip_start: f64, clip_length: f64, start: f64, end: f64) -> bool {
    clip_start < end && clip_start + clip_length > start
}
