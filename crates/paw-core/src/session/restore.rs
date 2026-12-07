//! A part, a device or a clip made again from its snapshot
//! (`session/snapshot.rs`): `paw.restore_part`, `paw.restore_device` and
//! `paw.restore_clip`, and the paste of the kernel. What a snapshot names
//! that the project no longer has (a part that a send fed, a side-chain)
//! is left out, and a device that loses a route says so.

use anyhow::{Context, Result};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::snapshot::Fields;
use super::{ClipOpts, DeviceOpts, TakesData, DevicePatch, LaneOpts, PartListOpts, PartOpts, PartPatch, Session, WireEnd};
use crate::model::{Id, NestId};

/// What a restore made, and what it says of the routes that it could not
/// keep.
#[derive(Debug, Default)]
pub(crate) struct Restored {
    pub id: Id,
    pub warnings: Vec<String>,
}

/// The fields of a clip snapshot that are lists.
const CLIP_LISTS: [&str; 4] = ["notes", "controls", "warp", "media"];

/// The fields of a lane snapshot that are lists.
const LANE_LISTS: [&str; 1] = ["points"];

/// Make each field of `keys` in `fields` that is an empty table an empty
/// list. Lua has one empty table, and it crosses to JSON as `{}`.
fn as_lists(fields: &mut Fields, keys: &[&str]) {
    for key in keys {
        if let Some(value) = fields.get_mut(*key)
            && value.as_object().is_some_and(Map::is_empty)
        {
            *value = json!([]);
        }
    }
}

/// The value of the field `key` of `snap` as a `T`, or none when it is not
/// there.
fn field<T: DeserializeOwned>(snap: &Fields, key: &str) -> Result<Option<T>> {
    snap.get(key)
        .filter(|value| !value.is_null())
        .map(|value| serde_json::from_value(value.clone()).with_context(|| format!("the field {key} of a snapshot")))
        .transpose()
}

/// A patch of one field, as `paw.api.part_set(id, key, value)` makes it.
fn one<T: DeserializeOwned>(key: &str, value: &Value) -> Result<T> {
    Ok(serde_json::from_value(json!({ key: value }))?)
}

/// The places of the send nodes of the part `view` (a `part_get` view), as
/// a lane of a send names them: the node of place N is at index N - 1.
fn send_nodes(view: &Fields) -> Vec<Id> {
    let nodes = view.get("graph").and_then(|graph| graph.get("nodes")).and_then(Value::as_array);
    nodes
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter(|node| node.get("level").is_some_and(|level| !level.is_null()))
        .filter_map(|node| node.get("id").and_then(Value::as_u64))
        .collect()
}

impl Session {
    /// True when the project has the part `id`.
    fn part_exists(&self, id: Option<Id>) -> bool {
        id.is_some_and(|id| self.doc.part_view(id).is_ok())
    }

    /// Add a clip to `part` from a snapshot as JSON (a piece, a register,
    /// the clips of a part snapshot).
    pub(crate) fn clip_restore(&mut self, snap: &Fields, part: Id) -> Result<Id> {
        let mut opts = snap.clone();
        as_lists(&mut opts, &CLIP_LISTS);
        let muted = opts.remove("muted").and_then(|muted| muted.as_bool()) == Some(true);
        let takes = opts.remove("takes").filter(|takes| !takes.is_null()).map(serde_json::from_value).transpose()?;
        self.clip_put(part, serde_json::from_value(Value::Object(opts))?, muted, takes)
    }

    /// Add a clip to `part` from its snapshot (`paw.restore_clip`): the
    /// fields of `clip_add`, then `muted` and the takes.
    pub(crate) fn clip_put(&mut self, part: Id, opts: ClipOpts, muted: bool, takes: Option<TakesData>) -> Result<Id> {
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
    pub(crate) fn device_restore(&mut self, snap: &Fields, part: Id, index: Option<usize>) -> Result<Restored> {
        let kind: String = field(snap, "kind")?.context("a device snapshot has a kind")?;
        let opts = DeviceOpts { index, params: field(snap, "params")?.unwrap_or_default(), state: field(snap, "state")? };
        let id = self.device_add(part, &kind, opts)?;
        let mut restored = Restored { id, warnings: Vec::new() };
        if snap.get("bypass").and_then(Value::as_bool) == Some(true) {
            self.doc.device_patch(id, one("bypass", &json!(true))?)?;
        }
        if let Some(meta) = snap.get("meta").filter(|meta| !meta.is_null()) {
            self.doc.device_patch(id, one("meta", meta)?)?;
        }
        if let Some(sidechain) = field::<Id>(snap, "sidechain")? {
            let pre = snap.get("sidechain_pre").and_then(Value::as_bool) == Some(true);
            if self.set_sidechain(id, sidechain, pre).is_err() {
                restored.warnings.push(format!(
                    "{} no longer has its side-chain: part {sidechain} is gone or would make a loop",
                    self.name_of_device(id)?
                ));
            }
        }
        let outputs: Fields = field(snap, "outputs")?.unwrap_or_default();
        for (pair, target) in outputs {
            if self.set_output(id, &pair, &target).is_err() {
                restored.warnings.push(format!(
                    "{} output pair {pair} no longer plays anywhere: part {} is gone or would make a loop",
                    self.name_of_device(id)?,
                    target.as_u64().map_or_else(|| target.to_string(), |part| part.to_string())
                ));
            }
        }
        Ok(restored)
    }

    /// The name of the device `id`.
    fn name_of_device(&self, id: Id) -> Result<String> {
        let view = serde_json::to_value(self.device_view(id)?)?;
        Ok(view.get("name").and_then(Value::as_str).unwrap_or_default().to_owned())
    }

    /// Give the device `id` the side-chain of `part` (`Device:set_sidechain`).
    fn set_sidechain(&mut self, id: Id, part: Id, pre: bool) -> Result<()> {
        self.doc.device_patch(id, one("sidechain", &json!(part))?)?;
        self.doc.device_patch(id, one("sidechain_pre", &json!(pre))?)
    }

    /// Send the output pair `pair` of the device `id` to `target`, a part
    /// (`paw.routes.set_output`).
    fn set_output(&mut self, id: Id, pair: &str, target: &Value) -> Result<()> {
        let number: u32 = pair.parse().context("an output pair is a number")?;
        anyhow::ensure!(number >= 2, "output pairs from 2 on can be routed; the first plays on the device's part");
        let view = serde_json::to_value(self.device_view(id)?)?;
        let mut outputs: Fields = view.get("outputs").and_then(Value::as_object).cloned().unwrap_or_default();
        outputs.insert(pair.to_owned(), target.clone());
        let patch: DevicePatch = one("outputs", &Value::Object(outputs))?;
        self.check_pairs(id, patch.pairs())?;
        self.doc.device_patch(id, patch)
    }

    /// Make a part from its snapshot at `index` (from 1) among the parts of
    /// its place, in the subproject `nest` or the song (`paw.restore_part`):
    /// its settings, its devices, its clips and its automation. What it fed
    /// and what fed it are kept while they exist.
    pub(crate) fn part_restore(&mut self, snap: &Fields, index: Option<usize>, nest: Option<NestId>) -> Result<Restored> {
        let output = field::<Id>(snap, "output")?.filter(|&output| self.part_exists(Some(output)));
        let opts = PartOpts {
            name: field(snap, "name")?,
            index,
            volume: field(snap, "volume")?,
            pan: field(snap, "pan")?,
            output,
            color: field(snap, "color")?,
            nest,
        };
        let id = self.doc.part_add(opts)?;
        self.restore_settings(id, snap)?;
        let view = serde_json::to_value(self.doc.part_view(id)?)?;
        let head = view.get("graph").and_then(|graph| graph.get("head")).and_then(Value::as_u64);
        if let Some(head) = head {
            self.restore_head(head, snap)?;
        }
        if let Some(parent) = field::<Id>(snap, "parent")?
            && self.doc.part_ids(&PartListOpts { all: true, ..PartListOpts::default() }).contains(&parent)
        {
            self.part_patch(id, one("parent", &json!(parent))?)?;
        }
        let mut restored = Restored { id, warnings: Vec::new() };
        let mut devices = Vec::new();
        for device in snap.get("devices").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() {
            let device = self.device_restore(device.as_object().context("a device snapshot is a table")?, id, None)?;
            devices.push(device.id);
            restored.warnings.extend(device.warnings);
        }
        for clip in snap.get("clips").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() {
            self.clip_restore(clip.as_object().context("a clip snapshot is a table")?, id)?;
        }
        let view = serde_json::to_value(self.doc.part_view(id)?)?;
        let sends = send_nodes(view.as_object().context("a part view is a table")?);
        for lane in snap.get("lanes").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() {
            self.restore_lane(id, lane, &devices, &sends)?;
        }
        Ok(restored)
    }

    /// The settings of the snapshot `snap` on the new part `id`, each as
    /// one change, in the order of `paw.restore_part`.
    fn restore_settings(&mut self, id: Id, snap: &Fields) -> Result<()> {
        if snap.get("mute").and_then(Value::as_bool) == Some(true) {
            self.part_patch(id, one("mute", &json!(true))?)?;
        }
        let sends: Vec<Value> = snap
            .get("sends")
            .and_then(Value::as_array)
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter(|send| self.part_exists(send.get("target").and_then(Value::as_u64)))
            .cloned()
            .collect();
        if !sends.is_empty() {
            self.part_patch(id, one("sends", &Value::Array(sends))?)?;
        }
        for key in ["input", "monitor", "midi_input", "midi_output", "attr_map", "height", "meta", "kind"] {
            let Some(value) = snap.get(key).filter(|value| !value.is_null() && value != &&Value::Bool(false)) else { continue };
            let patch: PartPatch = one(key, value)?;
            self.part_patch(id, patch)?;
        }
        Ok(())
    }

    /// The role of the head `head` of a new part, and the control wires of
    /// the VCAs of the snapshot `snap` that are still VCAs.
    fn restore_head(&mut self, head: Id, snap: &Fields) -> Result<()> {
        let role = snap.get("role").and_then(Value::as_str);
        if let Some(role @ ("bus" | "vca" | "folder")) = role {
            self.doc.node_set(head, serde_json::from_value(json!({ "role": role }))?)?;
        }
        for vca in snap.get("vcas").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default() {
            let Some(vca) = vca.as_u64() else { continue };
            if self.is_vca_node(vca) {
                let from: WireEnd = serde_json::from_value(json!({ "node": vca }))?;
                let to: WireEnd = serde_json::from_value(json!({ "node": head, "param": "gain" }))?;
                self.doc.wire_add(&from, &to)?;
            }
        }
        Ok(())
    }

    /// True when the node `id` is on a part whose head is a VCA.
    fn is_vca_node(&self, id: Id) -> bool {
        let part = self.doc.node_view(id).ok().and_then(|node| serde_json::to_value(node).ok()).and_then(|node| node.get("part")?.as_u64());
        let Some(Ok(view)) = part.map(|part| self.doc.part_view(part).and_then(|view| Ok(serde_json::to_value(view)?))) else { return false };
        let Some(graph) = view.get("graph") else { return false };
        let head = graph.get("head");
        let nodes = graph.get("nodes").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        nodes.iter().any(|node| node.get("id") == head && node.get("role") == Some(&json!("vca")))
    }

    /// A lane of a part snapshot on the new part `id`: `devices` are the new
    /// devices in the order of the snapshot, `sends` the send nodes of the
    /// part. A lane of a send that is gone is left out.
    fn restore_lane(&mut self, id: Id, lane: &Value, devices: &[Id], sends: &[Id]) -> Result<()> {
        let place = |key: &str| lane.get(key).and_then(Value::as_u64).and_then(|n| usize::try_from(n).ok()).and_then(|n| n.checked_sub(1));
        let send = place("send").and_then(|n| sends.get(n).copied());
        if lane.get("target") == Some(&json!("send")) && send.is_none() {
            return Ok(());
        }
        let mut opts = Fields::new();
        for key in ["target", "param", "enabled", "points"] {
            if let Some(value) = lane.get(key).filter(|value| !value.is_null()) {
                opts.insert(key.to_owned(), value.clone());
            }
        }
        if let Some(device) = place("device").and_then(|n| devices.get(n)) {
            opts.insert("device".into(), json!(device));
        }
        if let Some(node) = send {
            opts.insert("node".into(), json!(node));
        }
        as_lists(&mut opts, &LANE_LISTS);
        let opts: LaneOpts = serde_json::from_value(Value::Object(opts))?;
        self.lane_add(id, opts)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::{BackendChoice, BackendOptions};

    use super::*;

    fn session() -> Session {
        let backend = BackendOptions { backend: BackendChoice::Null, ..Default::default() };
        Session::new(&backend, Registry::with_builtins()).unwrap()
    }

    #[test]
    fn an_empty_table_of_lua_restores_as_an_empty_list() {
        let mut session = session();
        let Value::Object(part) = json!({ "name": "P", "clips": [{ "name": "c", "length": 4.0, "notes": {}, "controls": {} }], "lanes": [{ "target": "volume", "points": {} }] }) else {
            unreachable!()
        };
        let restored = session.part_restore(&part, None, None).unwrap();
        let clips = session.doc.project.part(restored.id).unwrap().clips.len();
        assert_eq!(clips, 1, "the clip with no notes and no moves is there");
    }
}
