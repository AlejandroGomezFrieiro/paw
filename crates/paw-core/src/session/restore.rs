//! A part, a device or a clip made again from its snapshot
//! (`session/snapshot.rs`): `paw.restore_part`, `paw.restore_device` and
//! `paw.restore_clip`, and the paste of the kernel. What a snapshot names
//! that the project no longer has (a part that a send fed, a side-chain)
//! is left out, and a device that loses a route says so.

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

use super::snapshot::{ClipSnapshot, DeviceSnapshot, LaneSnapshot, PartSettings, PartSnapshot, retyped};
use super::{ClipOpts, DeviceOpts, DevicePatch, LaneOpts, PartListOpts, PartOpts, PartPatch, Session, TakesData, WireEnd};
use crate::document::{HeadRole, NodePatch};
use crate::model::graph::Role;
use crate::model::{Id, NestId};

/// What a restore made, and what it says of the routes that it could not
/// keep.
#[derive(Debug, Default)]
pub(crate) struct Restored {
    pub id: Id,
    pub warnings: Vec<String>,
}

/// A patch of one field, as `paw.api.part_set(id, key, value)` makes it.
fn one<T: DeserializeOwned>(key: &str, value: &Value) -> Result<T> {
    Ok(serde_json::from_value(json!({ key: value }))?)
}

/// The item at `place` (from 1) of `list`.
fn at_place(list: &[Id], place: Option<usize>) -> Option<Id> {
    list.get(place?.checked_sub(1)?).copied()
}

impl Session {
    /// True when the project has the part `id`.
    fn part_exists(&self, id: Id) -> bool {
        self.doc.project.part(id).is_some()
    }

    /// Add a clip to `part` from its snapshot (`paw.restore_clip`): the
    /// fields of `clip_add`, then `muted` and the takes.
    pub(crate) fn clip_restore(&mut self, snap: ClipSnapshot, part: Id) -> Result<Id> {
        let opts: ClipOpts = retyped(&snap.fields, "a clip snapshot")?;
        self.clip_put(part, opts, snap.muted, snap.takes)
    }

    /// Add a clip to `part` with the options `opts`, muted with `muted`,
    /// with the takes `takes`.
    fn clip_put(&mut self, part: Id, opts: ClipOpts, muted: bool, takes: Option<TakesData>) -> Result<Id> {
        let id = self.clip_add(part, opts)?;
        if muted {
            self.clip_patch(id, one("muted", &json!(true))?)?;
        }
        if takes.is_some() {
            self.doc.clip_takes_set(id, takes)?;
        }
        Ok(id)
    }

    /// Add a device to `part` from its snapshot, at the end of the chain or
    /// at `index` (from 1) (`paw.restore_device`). A side-chain or an output
    /// pair that cannot go where it went is left out with a warning.
    pub(crate) fn device_restore(&mut self, snap: &DeviceSnapshot, part: Id, index: Option<usize>) -> Result<Restored> {
        let opts = DeviceOpts { index, params: snap.params.clone().unwrap_or_default(), state: snap.state.clone() };
        let id = self.device_add(part, &snap.kind, opts)?;
        let mut restored = Restored { id, warnings: Vec::new() };
        if snap.bypass {
            self.doc.device_patch(id, one("bypass", &json!(true))?)?;
        }
        if !snap.meta.is_empty() {
            self.doc.device_patch(id, one("meta", &Value::Object(snap.meta.clone()))?)?;
        }
        if let Some(sidechain) = snap.sidechain
            && self.set_sidechain(id, sidechain, snap.sidechain_pre).is_err()
        {
            restored.warnings.push(format!(
                "{} no longer has its side-chain: part {sidechain} is gone or would make a loop",
                self.name_of_device(id)?
            ));
        }
        for (pair, &target) in &snap.outputs {
            if self.set_output(id, pair, target).is_err() {
                restored.warnings.push(format!(
                    "{} output pair {pair} no longer plays anywhere: part {target} is gone or would make a loop",
                    self.name_of_device(id)?
                ));
            }
        }
        Ok(restored)
    }

    /// The name of the device `id`.
    fn name_of_device(&self, id: Id) -> Result<String> {
        Ok(self.device_view(id)?.name.to_owned())
    }

    /// Give the device `id` the side-chain of `part` (`Device:set_sidechain`).
    fn set_sidechain(&mut self, id: Id, part: Id, pre: bool) -> Result<()> {
        self.doc.device_patch(id, one("sidechain", &json!(part))?)?;
        self.doc.device_patch(id, one("sidechain_pre", &json!(pre))?)
    }

    /// Send the output pair `pair` of the device `id` to the part `target`
    /// (`paw.routes.set_output`).
    fn set_output(&mut self, id: Id, pair: &str, target: Id) -> Result<()> {
        let number: u32 = pair.parse().context("an output pair is a number")?;
        anyhow::ensure!(number >= 2, "output pairs from 2 on can be routed; the first plays on the device's part");
        let mut device: DeviceSnapshot = retyped(&self.device_view(id)?, "a device")?;
        device.outputs.insert(pair.to_owned(), target);
        let patch: DevicePatch = one("outputs", &serde_json::to_value(&device.outputs)?)?;
        self.check_pairs(id, patch.pairs())?;
        self.doc.device_patch(id, patch)
    }

    /// Make a part from its snapshot at `index` (from 1) among the parts of
    /// its place, in the subproject `nest` or the song (`paw.restore_part`):
    /// its settings, its devices, its clips and its automation. What it fed
    /// and what fed it are kept while they exist.
    pub(crate) fn part_restore(&mut self, snap: &PartSnapshot, index: Option<usize>, nest: Option<NestId>) -> Result<Restored> {
        let base = &snap.base;
        let opts = PartOpts {
            name: base.name.clone(),
            index,
            volume: base.volume,
            pan: base.pan,
            output: base.output.filter(|&output| self.part_exists(output)),
            color: base.color.clone(),
            nest,
        };
        let id = self.doc.part_add(opts)?;
        self.restore_settings(id, &snap.settings)?;
        self.restore_head(id, snap)?;
        if let Some(parent) = base.parent
            && self.doc.part_ids(&PartListOpts { all: true, ..PartListOpts::default() }).contains(&parent)
        {
            self.part_patch(id, one("parent", &json!(parent))?)?;
        }
        let mut restored = Restored { id, warnings: Vec::new() };
        let mut devices = Vec::new();
        for device in &snap.devices {
            let device = self.device_restore(device, id, None)?;
            devices.push(device.id);
            restored.warnings.extend(device.warnings);
        }
        for clip in &snap.clips {
            self.clip_restore(clip.clone(), id)?;
        }
        let sends = self.send_nodes(id);
        for lane in &snap.lanes {
            self.restore_lane(id, lane, &devices, &sends)?;
        }
        Ok(restored)
    }

    /// The settings `settings` of a snapshot on the new part `id`, in one
    /// change. A send to a part that is gone is left out.
    fn restore_settings(&mut self, id: Id, settings: &PartSettings) -> Result<()> {
        let mut settings = settings.clone();
        if let Some(sends) = &mut settings.sends {
            sends.retain(|send| self.doc.project.part(send.target).is_some());
        }
        let patch: PartPatch = retyped(&settings, "a part snapshot")?;
        self.part_patch(id, patch)
    }

    /// The role of the head of the new part `id`, and the control wires of
    /// the VCAs of the snapshot `snap` that are still VCAs.
    fn restore_head(&mut self, id: Id, snap: &PartSnapshot) -> Result<()> {
        let Some(head) = self.doc.project.part(id).and_then(|part| part.head()).map(|node| node.id.get()) else { return Ok(()) };
        if let Some(role @ (HeadRole::Bus | HeadRole::Vca | HeadRole::Folder)) = snap.role {
            self.doc.node_set(head, NodePatch::role(role))?;
        }
        for &vca in &snap.vcas {
            if self.is_vca_head(vca) {
                self.doc.wire_add(&WireEnd::node(vca), &WireEnd::gain(head))?;
            }
        }
        Ok(())
    }

    /// True when the node `id` is the head of a VCA.
    fn is_vca_head(&self, id: Id) -> bool {
        let project = &self.doc.project;
        std::iter::once(&project.master)
            .chain(&project.parts)
            .any(|part| part.head().is_some_and(|head| head.id.get() == id) && part.role() == Some(Role::Vca))
    }

    /// A lane of a part snapshot on the new part `id`: `devices` are the new
    /// devices in the order of the snapshot, `sends` the send nodes of the
    /// part. A lane of a send that is gone is left out.
    fn restore_lane(&mut self, id: Id, lane: &LaneSnapshot, devices: &[Id], sends: &[Id]) -> Result<()> {
        let node = at_place(sends, lane.send);
        if lane.target == Some(super::LaneKind::Send) && node.is_none() {
            return Ok(());
        }
        let opts = LaneOpts {
            target: lane.target,
            device: at_place(devices, lane.device),
            param: lane.param.clone(),
            enabled: lane.enabled,
            points: lane.points.clone(),
            node,
            ..LaneOpts::default()
        };
        self.lane_add(id, opts)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;

    use super::*;

    fn session() -> Session {
        Session::for_test(BackendChoice::Null, Registry::with_builtins())
    }

    #[test]
    fn an_empty_table_of_lua_restores_as_an_empty_list() {
        let mut session = session();
        let part: PartSnapshot = serde_json::from_value(json!({ "name": "P", "clips": [{ "name": "c", "length": 4.0, "notes": {}, "controls": {} }], "lanes": [{ "target": "volume", "points": {} }] })).unwrap();
        let restored = session.part_restore(&part, None, None).unwrap();
        let clips = session.doc.project.part(restored.id).unwrap().clips.len();
        assert_eq!(clips, 1, "the clip with no notes and no moves is there");
    }
}
