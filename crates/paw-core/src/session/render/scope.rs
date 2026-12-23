//! What an offline span hears, so that it waits only for that: the parts
//! that sound in its file and the beats of its time. The devices of a part
//! that the span does not hear are not made, and a sound file that it does
//! not play is not a need.

use std::collections::HashSet;
use std::sync::Arc;

use paw_engine::device::LoadFailure;

use super::span::SpanPart;
use crate::model::freeze::{self, Played};
use crate::model::{DeviceInst, Id, Project};

/// The parts and the time that an offline span hears.
#[derive(Clone, Debug, Default)]
pub(crate) struct Scope {
    /// The parts that a solo of other parts or a mute leaves quiet, and
    /// whose sound reaches no device that the span hears.
    quiet: HashSet<Id>,
    /// The parts whose fader is muted.
    muted: HashSet<Id>,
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
        let muted = parts.iter().filter(|part| part.muted).map(|part| part.id).collect();
        let mut frozen = HashSet::new();
        let mut held = HashSet::new();
        for (id, played) in freeze::played(project, &std::collections::HashMap::new()) {
            match played {
                Played::Frozen(_) => frozen.insert(id),
                Played::Held => held.insert(id),
                Played::Live => false,
            };
        }
        let mut scope = Self { quiet, muted, frozen, held, start, end };
        scope.keep_keys(project);
        scope
    }

    /// Take out of the quiet parts each part whose sound reaches a device
    /// that the span hears, until no more changes. A side-chain from
    /// before the fader hears also a muted part; one from after the fader
    /// hears a part that a solo leaves quiet, but not a muted one. The
    /// further outputs of a device reach their part past the fader and
    /// the mute. A quiet part sends nothing through its output and its
    /// sends, so the parts that feed a kept part stay as they are.
    fn keep_keys(&mut self, project: &Project) {
        loop {
            let keys = project
                .all_parts()
                .filter(|part| self.hears_devices_of(part.id()))
                .flat_map(|part| part.devices())
                .filter(|device| plays(device))
                .filter_map(|device| device.sidechain.filter(|key| device.sidechain_pre || !self.muted.contains(key)));
            let outs = project
                .all_parts()
                .filter(|part| {
                    let mut targets = part.devices().iter().filter(|device| plays(device)).flat_map(|device| device.outputs.values());
                    targets.any(|to| self.hears_devices_of(*to))
                })
                .map(|part| part.id());
            let woken: Vec<Id> = keys.chain(outs).filter(|id| self.quiet.contains(id)).collect();
            if woken.is_empty() {
                return;
            }
            for id in woken {
                self.quiet.remove(&id);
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
            .filter(|device| plays(device))
            .filter_map(|device| failure(device).map(|why| (device.id, why)))
            .collect()
    }
}

/// Whether device `device` plays: it is made and not bypassed.
pub(in crate::session) fn plays(device: &DeviceInst) -> bool {
    !device.offline && !device.bypass
}

fn overlaps(clip_start: f64, clip_length: f64, start: f64, end: f64) -> bool {
    clip_start < end && clip_start + clip_length > start
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use paw_engine::PartSlot;
    use serde_json::{Value, json};

    use super::Scope;
    use crate::model::graph::Role;
    use crate::model::{Id, Part, Project};
    use crate::session::render::span::SpanPart;

    /// A part `id` whose devices are given as JSON, each with the id
    /// `id * 10 + n`.
    fn part(id: Id, devices: &[Value]) -> Part {
        let devices = devices
            .iter()
            .zip(1..)
            .map(|(device, n)| {
                let mut device = device.clone();
                device["id"] = json!(id * 10 + n);
                device["bypass"] = json!(false);
                device["params"] = json!({});
                Arc::new(serde_json::from_value(device).expect("a device"))
            })
            .collect();
        Part::new(id).with_devices(devices)
    }

    /// The parts of `project` whose devices a span of it hears, when the
    /// parts `muted` are muted and the parts `quiet` are left quiet by a
    /// solo elsewhere.
    fn heard(project: &Project, muted: &[Id], quiet: &[Id]) -> Vec<Id> {
        let parts: Vec<SpanPart> = project
            .all_parts()
            .zip(1..)
            .map(|(part, slot)| SpanPart {
                id: part.id(),
                slot: PartSlot(slot),
                heard: !muted.contains(&part.id()) && !quiet.contains(&part.id()),
                muted: muted.contains(&part.id()),
                frozen: None,
                instrument: None,
            })
            .collect();
        let scope = Scope::of(project, &parts, (0.0, 4.0));
        project.parts.iter().map(|part| part.id()).filter(|id| scope.hears_devices_of(*id)).collect()
    }

    fn project(parts: Vec<Part>) -> Project {
        let mut project = Project::default();
        project.parts.extend(parts.into_iter().map(Arc::new));
        project
    }

    #[test]
    fn a_quiet_part_is_heard_when_its_sound_reaches_a_device_that_the_span_hears() {
        let key = |from: Id, pre: bool| json!({ "kind": "compressor", "sidechain": from, "sidechain_pre": pre });
        type Row<'a> = (&'a str, Project, &'a [Id], &'a [Id], &'a [Id]);
        let rows: [Row; 5] = [
            (
                "A keys B before its fader, B keys the heard C: both are heard",
                project(vec![part(1, &[]), part(2, &[key(1, true)]), part(3, &[key(2, true)])]),
                &[1, 2],
                &[],
                &[1, 2, 3],
            ),
            (
                "a muted group keys C before its fader",
                project(vec![part(1, &[json!({ "kind": "gain" })]).with_role(Role::Bus), part(3, &[key(1, true)])]),
                &[1],
                &[],
                &[1, 3],
            ),
            (
                "a muted part that keys after its fader keys nothing",
                project(vec![part(1, &[]), part(3, &[key(1, false)])]),
                &[1],
                &[],
                &[3],
            ),
            (
                "a part that a solo leaves quiet keys after its fader",
                project(vec![part(1, &[]), part(3, &[key(1, false)])]),
                &[],
                &[1],
                &[1, 3],
            ),
            (
                "a further output of a device of a muted part plays into C",
                project(vec![part(1, &[json!({ "kind": "synth", "outputs": { "2": 3 } })]), part(3, &[])]),
                &[1],
                &[],
                &[1, 3],
            ),
        ];
        for (what, project, muted, quiet, want) in rows {
            assert_eq!(heard(&project, muted, quiet), want, "{what}");
        }
    }
}
