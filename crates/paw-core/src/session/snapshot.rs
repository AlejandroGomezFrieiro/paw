//! A part, a device or a clip as plain data, as `paw.restore_part`,
//! `paw.restore_device` and `paw.restore_clip` take it back. `Part:snapshot`
//! and the others of runtime/lua/paw/objects.tl give these, and a built-in
//! operator puts them in a register with no call into Lua.
//!
//! Each snapshot is made from the views that `paw.api` gives (`part_get`,
//! `device_get`, `clip_get`), so that a field has the same form in a
//! snapshot as in a view.

use std::collections::HashMap;

use anyhow::{Context, Result};
use serde_json::{Map, Value, json};

use super::Session;
use crate::model::Id;

/// A snapshot as a table of fields.
pub(crate) type Fields = Map<String, Value>;

/// The value of `view` as a table of fields.
fn fields<T: serde::Serialize>(view: &T) -> Result<Fields> {
    match serde_json::to_value(view)? {
        Value::Object(fields) => Ok(fields),
        other => anyhow::bail!("a view is a table, not {other}"),
    }
}

/// Copy the fields `keys` of `from` that are there into `to`.
fn copy(to: &mut Fields, from: &Fields, keys: &[&str]) {
    for key in keys {
        if let Some(value) = from.get(*key).filter(|value| !value.is_null()) {
            to.insert((*key).to_owned(), value.clone());
        }
    }
}

/// Copy the field `key` of `from` when it is true, as Lua's `x or nil`.
fn copy_true(to: &mut Fields, from: &Fields, key: &str) {
    if from.get(key).and_then(Value::as_bool) == Some(true) {
        to.insert(key.to_owned(), Value::Bool(true));
    }
}

/// Copy the field `key` of `from` when it is a table or a list that is not
/// empty.
fn copy_full(to: &mut Fields, from: &Fields, key: &str) {
    let full = match from.get(key) {
        Some(Value::Object(map)) => !map.is_empty(),
        Some(Value::Array(list)) => !list.is_empty(),
        _ => false,
    };
    if full {
        to.insert(key.to_owned(), from[key].clone());
    }
}

/// The places of the send nodes of a part's graph, from 1, in the order of
/// its nodes: a lane of a send names its send by this place.
fn send_places(graph: &Value) -> HashMap<u64, usize> {
    let nodes = graph.get("nodes").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    nodes
        .iter()
        .filter(|node| node.get("level").is_some_and(|level| !level.is_null()))
        .filter_map(|node| node.get("id").and_then(Value::as_u64))
        .zip(1..)
        .collect()
}

/// The role of the head of a part's graph, `folder` for a part with no
/// head, and the heads of the VCAs whose control wires go to its gain.
fn head_role(graph: &Value) -> (Option<Value>, Vec<Value>) {
    let Some(head) = graph.get("head").filter(|head| !head.is_null()) else {
        return (Some(json!("folder")), Vec::new());
    };
    let nodes = graph.get("nodes").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let role = nodes.iter().find(|node| node.get("id") == Some(head)).and_then(|node| node.get("role")).cloned();
    let wires = graph.get("wires").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    let vcas = wires
        .iter()
        .filter(|wire| wire["to"].get("node") == Some(head) && wire["to"].get("param") == Some(&json!("gain")))
        .filter_map(|wire| wire["from"].get("node").cloned())
        .collect();
    (role, vcas)
}

impl Session {
    /// The clip `id` as plain data (`Clip:snapshot`): what
    /// `paw.api.clip_add` takes, whether it is muted, its takes, and the
    /// notes and moves of a MIDI clip.
    pub(crate) fn clip_snapshot(&self, id: Id) -> Result<Fields> {
        let view = fields(&self.clip_view(id)?)?;
        let mut snap = Fields::new();
        copy(&mut snap, &view, &[
            "name", "start", "length", "kind", "muted", "file", "offset", "gain", "fade_in", "fade_out", "timebase",
            "stretch", "pitch", "stretch_mode", "source_tempo", "loop_length", "loop_start", "comp",
        ]);
        copy_true(&mut snap, &view, "loop");
        copy_true(&mut snap, &view, "formants");
        copy_true(&mut snap, &view, "cue");
        copy_full(&mut snap, &view, "meta");
        copy_full(&mut snap, &view, "modifiers");
        if let Some(Value::Array(warp)) = view.get("warp").filter(|warp| warp.as_array().is_some_and(|list| !list.is_empty())) {
            let markers = warp.iter().map(|m| json!({ "source": m["source"], "target": m["target"] })).collect();
            snap.insert("warp".into(), Value::Array(markers));
        }
        if view.contains_key("takes") {
            snap.insert("takes".into(), serde_json::to_value(self.doc.clip_takes(id, None, None)?)?);
        }
        if view.get("kind") == Some(&json!("midi")) {
            snap.insert("notes".into(), serde_json::to_value(self.doc.clip_notes(id)?)?);
            if view.get("control_count").and_then(Value::as_u64).is_some_and(|n| n > 0) {
                snap.insert("controls".into(), serde_json::to_value(self.doc.clip_controls(id)?)?);
            }
        }
        Ok(snap)
    }

    /// The device `id` as plain data (`Device:snapshot`): its kind, the
    /// state of its plugin or else its parameters, and how it is routed.
    pub(crate) fn device_snapshot(&mut self, id: Id) -> Result<Fields> {
        self.flush();
        let state = self.device_state(id)?;
        let view = fields(&self.device_view(id)?)?;
        let mut snap = Fields::new();
        copy(&mut snap, &view, &["kind", "bypass", "sidechain"]);
        match state {
            Some(state) => {
                snap.insert("state".into(), Value::String(state));
            }
            None => copy(&mut snap, &view, &["params"]),
        }
        copy_full(&mut snap, &view, "meta");
        copy_true(&mut snap, &view, "sidechain_pre");
        copy_full(&mut snap, &view, "outputs");
        Ok(snap)
    }

    /// The part `id` as plain data (`Part:snapshot`): its settings, its
    /// devices with the state of their plugins, its clips and its cues,
    /// and its automation.
    pub(crate) fn part_snapshot(&mut self, id: Id) -> Result<Fields> {
        let view = fields(&self.doc.part_view(id)?)?;
        let graph = view.get("graph").cloned().unwrap_or(Value::Null);
        let (role, vcas) = head_role(&graph);
        let folder = role.as_ref().is_some_and(|role| role == "folder");
        let mut snap = Fields::new();
        copy(&mut snap, &view, &[
            "name", "volume", "pan", "color", "mute", "sends", "input", "monitor", "midi_input", "height", "midi_output",
            "attr_map", "kind", "parent",
        ]);
        if !folder {
            copy(&mut snap, &view, &["output"]);
        }
        copy_full(&mut snap, &view, "meta");
        if let Some(role) = role {
            snap.insert("role".into(), role);
        }
        snap.insert("vcas".into(), Value::Array(vcas));
        let device_ids: Vec<Id> = serde_json::from_value(view.get("devices").cloned().unwrap_or(json!([])))?;
        let mut devices = Vec::with_capacity(device_ids.len());
        for &device in &device_ids {
            devices.push(Value::Object(self.device_snapshot(device)?));
        }
        snap.insert("devices".into(), Value::Array(devices));
        let clip_ids: Vec<Id> = self.clip_list_in(id, None)?.iter().map(|clip| clip.id).collect();
        let cue_ids: Vec<Id> = self.cue_list(id)?.iter().map(|clip| clip.id).collect();
        let clips = clip_ids.iter().chain(&cue_ids).map(|&clip| self.clip_snapshot(clip).map(Value::Object)).collect::<Result<_>>()?;
        snap.insert("clips".into(), Value::Array(clips));
        let sends = send_places(&graph);
        let mut lanes = Vec::new();
        for lane in self.lane_list(id)? {
            let lane = fields(&lane)?;
            let lane_id: Id = serde_json::from_value(lane.get("id").cloned().context("a lane has an id")?)?;
            let mut entry = Fields::new();
            copy(&mut entry, &lane, &["target", "param", "enabled"]);
            let device = lane.get("device").and_then(Value::as_u64);
            if let Some(place) = device.and_then(|device| device_ids.iter().position(|&d| d == device)) {
                entry.insert("device".into(), json!(place + 1));
            }
            if lane.get("target") == Some(&json!("send"))
                && let Some(place) = lane.get("node").and_then(Value::as_u64).and_then(|node| sends.get(&node))
            {
                entry.insert("send".into(), json!(place));
            }
            entry.insert("points".into(), serde_json::to_value(self.doc.lane_points(lane_id)?)?);
            lanes.push(Value::Object(entry));
        }
        snap.insert("lanes".into(), Value::Array(lanes));
        Ok(snap)
    }
}
