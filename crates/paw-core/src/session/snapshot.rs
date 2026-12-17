//! A part, a device or a clip as plain data, as `paw.restore_part`,
//! `paw.restore_device` and `paw.restore_clip` take it back. `Part:snapshot`
//! and the others of runtime/lua/paw/objects.tl give these, and a built-in
//! operator puts them in a register with no call into Lua.
//!
//! Each snapshot is one type. A snapshot reads its fields from the views
//! that `paw.api` gives (`part_get`, `device_get`, `clip_get`) by their
//! names, so that a field has the same form in a snapshot as in a view.
//! The restore (`session/restore.rs`) gives them to `part_set`,
//! `clip_add` and the others by the same names. The schema of each type is
//! the Teal record `types.PartSnapshot` and the others. So a new setting of
//! a part is one field of [`PartSettings`].

use std::collections::BTreeMap;

use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use super::{LaneKind, Session, TakesData};
use crate::document::HeadRole;
use crate::model::modifiers::Modifier;
use crate::model::{Control, Id, MidiInput, MidiOutput, NestId, NestPlay, Note, Send, StretchMode, Timebase, WarpMarker};

/// A list, or an empty table of Lua. Lua has one empty table, and a value
/// that crosses to JSON before it is read (a register) has it as `{}`.
pub(crate) fn list<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Vec<T>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Given<T> {
        List(Vec<T>),
        Table(Map<String, Value>),
    }
    match Given::deserialize(deserializer)? {
        Given::List(list) => Ok(list),
        Given::Table(table) if table.is_empty() => Ok(Vec::new()),
        Given::Table(_) => Err(serde::de::Error::custom("a list")),
    }
}

/// [`list`] for a field that can be left out.
fn some_list<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Option<Vec<T>>, D::Error> {
    list(deserializer).map(Some)
}

/// A table, or an empty table of Lua that crossed as `[]`.
pub(crate) fn table<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Map<String, Value>, D::Error> {
    match Value::deserialize(deserializer)? {
        Value::Object(table) => Ok(table),
        Value::Array(list) if list.is_empty() => Ok(Map::new()),
        _ => Err(serde::de::Error::custom("a table")),
    }
}

/// The output pairs of a device, or an empty table of Lua that crossed as
/// `[]`.
fn pairs<'de, D: Deserializer<'de>>(deserializer: D) -> Result<BTreeMap<String, Id>, D::Error> {
    serde_json::from_value(Value::Object(table(deserializer)?)).map_err(serde::de::Error::custom)
}

/// `from` as the type `T` that takes the same fields by their names: the
/// fields of a view that a snapshot keeps, or the fields of a snapshot
/// that a change takes. `what` names `T` in the error.
pub(super) fn retyped<T: DeserializeOwned>(from: &impl Serialize, what: &str) -> Result<T> {
    serde_json::from_value(serde_json::to_value(from)?).with_context(|| format!("the fields of {what}"))
}

/// A part as plain data (`Part:snapshot`, `paw.restore_part`): its
/// settings, its devices with the state of their plugins, its clips and
/// its cues, and its automation.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
#[schemars(rename = "PartSnapshot")]
pub(crate) struct PartSnapshot {
    #[serde(flatten)]
    pub base: PartBase,
    #[serde(flatten)]
    pub settings: PartSettings,
    /// The role of its head node, `folder` for a part with no head
    /// (`paw.graph`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub role: Option<HeadRole>,
    /// The VCA heads whose control wires go to the gain of its head.
    #[serde(deserialize_with = "list")]
    pub vcas: Vec<Id>,
    #[serde(deserialize_with = "list")]
    pub devices: Vec<DeviceSnapshot>,
    /// Its clips in the order of their starts, then its cues.
    #[serde(deserialize_with = "list")]
    pub clips: Vec<ClipSnapshot>,
    #[serde(deserialize_with = "list")]
    pub lanes: Vec<LaneSnapshot>,
}

/// What a new part is made with (`paw.api.part_add`), and the group that
/// holds it, which a restore sets after its head has its role.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub(crate) struct PartBase {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub volume: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pan: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    /// The part that it feeds; left out for a folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<Id>,
    /// The group that holds it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<Id>,
}

/// The settings of a part that a snapshot keeps: each field as
/// `paw.api.part_get` gives it and `paw.api.part_set` takes it, by its
/// name. A restore sets them in one change of the new part.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub(crate) struct PartSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mute: Option<bool>,
    /// The sends. A restore keeps those whose parts are still there.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some_list")]
    pub sends: Option<Vec<Send>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub input: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monitor: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midi_input: Option<MidiInput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub midi_output: Option<MidiOutput>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-teal" = "AttrMap"))]
    pub attr_map: Option<Value>,
    /// Its kind (`paw.kinds.define("part", ...)`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Map::is_empty", deserialize_with = "table")]
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
}

/// A device as plain data (`Device:snapshot`, `paw.restore_device`): its
/// kind, the state of its plugin or else its parameters, and how it is
/// routed.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
#[schemars(rename = "DeviceSnapshot")]
pub(crate) struct DeviceSnapshot {
    pub kind: String,
    pub bypass: bool,
    /// The state of its plugin (`paw.api.device_state`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// The value of each parameter by its key, for a device with no state.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub params: Option<BTreeMap<String, f64>>,
    #[serde(skip_serializing_if = "Map::is_empty", deserialize_with = "table")]
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
    /// The part that it listens to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sidechain: Option<Id>,
    #[serde(skip_serializing_if = "crate::model::serde_util::is_default")]
    pub sidechain_pre: bool,
    /// The part that each further output pair plays into, by the number
    /// of the pair as text.
    #[serde(skip_serializing_if = "BTreeMap::is_empty", deserialize_with = "pairs")]
    pub outputs: BTreeMap<String, Id>,
}

/// An automation lane of a part snapshot.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
#[schemars(rename = "LaneSnapshot")]
pub(crate) struct LaneSnapshot {
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(with = "Option<String>", extend("x-teal" = "LaneTarget"))]
    pub target: Option<LaneKind>,
    /// The device of a parameter or state lane, by its place in the chain
    /// of the part, from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<usize>,
    /// The send node of a send lane, by its place among the send nodes of
    /// the part, from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub send: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub param: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    /// Each point as its beat and its value.
    #[serde(deserialize_with = "list")]
    pub points: Vec<(f64, f64)>,
}

/// A clip as plain data (`Clip:snapshot`, `paw.restore_clip`): what
/// `paw.api.clip_add` takes, whether it is muted, and its takes.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
#[schemars(rename = "ClipSnapshot")]
pub(crate) struct ClipSnapshot {
    #[serde(flatten)]
    pub fields: ClipFields,
    pub muted: bool,
    /// The takes of the clip, each with what it holds
    /// (`paw.api.clip_takes`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub takes: Option<TakesData>,
}

/// The fields of a clip that `paw.api.clip_add` takes, each as
/// `paw.api.clip_get` gives it, by its name.
#[derive(Clone, Debug, Default, Serialize, Deserialize, JsonSchema)]
#[serde(default)]
pub(crate) struct ClipFields {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schemars(extend("x-teal" = "ClipKind"))]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade_in: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade_out: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade_in_curve: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fade_out_curve: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub timebase: Option<Timebase>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stretch: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pitch: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stretch_mode: Option<StretchMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_tempo: Option<f64>,
    #[serde(rename = "loop", skip_serializing_if = "crate::model::serde_util::is_default")]
    pub looped: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loop_length: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loop_start: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "list")]
    #[schemars(with = "Vec<WarpMarkerShape>")]
    pub warp: Vec<WarpMarker>,
    #[serde(skip_serializing_if = "crate::model::serde_util::is_default")]
    pub formants: bool,
    /// The comp that a MIDI clip is a piece of (`paw.takes.comp`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub comp: Option<Id>,
    #[serde(skip_serializing_if = "Map::is_empty", deserialize_with = "table")]
    #[schemars(extend("x-teal" = "Meta"))]
    pub meta: Map<String, Value>,
    #[serde(skip_serializing_if = "crate::model::serde_util::is_default")]
    pub cue: bool,
    #[serde(skip_serializing_if = "Vec::is_empty", deserialize_with = "list")]
    pub modifiers: Vec<Modifier>,
    /// The notes of a MIDI clip.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some_list")]
    pub notes: Option<Vec<Note>>,
    /// The moves of the controllers of a MIDI clip.
    #[serde(skip_serializing_if = "Option::is_none", deserialize_with = "some_list")]
    pub controls: Option<Vec<Control>>,
    /// A block: the subproject that it places, and what it plays of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nest: Option<NestId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub play: Option<NestPlay>,
}

/// The schema of a warp marker of a snapshot.
#[derive(JsonSchema)]
#[expect(dead_code, reason = "a shape for the schema: the marker itself is a WarpMarker")]
struct WarpMarkerShape {
    source: f64,
    target: f64,
}

/// A lane as a part snapshot reads it from `paw.api.lane_list`.
#[derive(Deserialize)]
struct LaneOfView {
    id: Id,
    target: Option<LaneKind>,
    device: Option<Id>,
    node: Option<Id>,
    param: Option<String>,
    enabled: Option<bool>,
}

impl Session {
    /// The send nodes of the part `id`, in the order of its graph: a lane
    /// of a send in a snapshot names its send by its place in this list,
    /// from 1.
    pub(super) fn send_nodes(&self, id: Id) -> Vec<Id> {
        self.doc.project.part(id).map(|part| part.send_nodes().map(|(node, _)| node.get()).collect()).unwrap_or_default()
    }

    /// The clip `id` as plain data (`Clip:snapshot`).
    pub(crate) fn clip_snapshot(&self, id: Id) -> Result<ClipSnapshot> {
        let view = self.clip_view(id)?;
        let mut fields: ClipFields = retyped(&view, "a clip snapshot")?;
        let takes = if view.has_takes() { self.doc.clip_takes(id, None, None)? } else { None };
        if fields.kind.as_deref() == Some("midi") {
            fields.notes = Some(self.doc.clip_notes(id)?.to_vec());
            if view.has_controls() {
                fields.controls = Some(self.doc.clip_controls(id)?.to_vec());
            }
        }
        Ok(ClipSnapshot { fields, muted: view.is_muted(), takes })
    }

    /// The device `id` as plain data (`Device:snapshot`).
    pub(crate) fn device_snapshot(&mut self, id: Id) -> Result<DeviceSnapshot> {
        self.flush();
        let state = self.device_state(id)?;
        let mut snap: DeviceSnapshot = retyped(&self.device_view(id)?, "a device snapshot")?;
        if state.is_some() {
            snap.params = None;
        }
        snap.state = state;
        Ok(snap)
    }

    /// The part `id` as plain data (`Part:snapshot`).
    pub(crate) fn part_snapshot(&mut self, id: Id) -> Result<PartSnapshot> {
        let view = self.doc.part_view(id)?;
        let mut base: PartBase = retyped(&view, "a part snapshot")?;
        let settings: PartSettings = retyped(&view, "a part snapshot")?;
        let part = self.doc.project.part(id).with_context(|| format!("no part {id}"))?;
        let role = HeadRole::of(part.role());
        if role == HeadRole::Folder {
            base.output = None;
        }
        let vcas = part.vcas().collect();
        let device_ids: Vec<Id> = part.devices().iter().map(|device| device.id).collect();
        let cue_ids = part.cues.iter().map(|clip| clip.id);
        let clip_ids: Vec<Id> = self.doc.clips_in_order(id)?.iter().map(|clip| clip.id).chain(cue_ids).collect();
        let devices = device_ids.iter().map(|&device| self.device_snapshot(device)).collect::<Result<_>>()?;
        let clips = clip_ids.iter().map(|&clip| self.clip_snapshot(clip)).collect::<Result<_>>()?;
        let lanes = self.lane_snapshots(id, &device_ids)?;
        Ok(PartSnapshot { base, settings, role: Some(role), vcas, devices, clips, lanes })
    }

    /// The automation lanes of the part `id`, whose devices are
    /// `device_ids`, as a snapshot holds them.
    fn lane_snapshots(&self, id: Id, device_ids: &[Id]) -> Result<Vec<LaneSnapshot>> {
        let sends = self.send_nodes(id);
        let place = |ids: &[Id], id: Option<Id>| id.and_then(|id| ids.iter().position(|&other| other == id)).map(|index| index + 1);
        let mut lanes = Vec::new();
        for lane in self.lane_list(id)? {
            let lane: LaneOfView = retyped(&lane, "a lane")?;
            let send = if lane.target == Some(LaneKind::Send) { place(&sends, lane.node) } else { None };
            lanes.push(LaneSnapshot {
                target: lane.target,
                device: place(device_ids, lane.device),
                send,
                param: lane.param,
                enabled: lane.enabled,
                points: self.doc.lane_points(lane.id)?.to_vec(),
            });
        }
        Ok(lanes)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;
    use serde_json::json;

    use super::*;
    use crate::session::{PartOpts, PartPatch, PartView};

    fn session() -> Session {
        Session::for_test(BackendChoice::Null, Registry::with_builtins())
    }

    /// The names of the fields of the schema of `T`.
    fn fields_of<T: JsonSchema>() -> BTreeSet<String> {
        let schema = serde_json::to_value(schemars::schema_for!(T)).expect("a schema is JSON");
        schema["properties"].as_object().map(|fields| fields.keys().cloned().collect()).unwrap_or_default()
    }

    #[test]
    fn each_setting_of_a_part_snapshot_has_its_name_in_the_part_api() {
        let (view, change) = (fields_of::<PartView<'static>>(), fields_of::<PartPatch>());
        for field in fields_of::<PartSettings>() {
            assert!(view.contains(&field) && change.contains(&field), "`{field}` is read by part_get and set by part_set");
        }
    }

    #[test]
    fn a_restore_gives_back_each_setting_of_a_part_snapshot() {
        let mut session = session();
        let other = session.doc.part_add(PartOpts::default()).unwrap();
        let id = session.doc.part_add(PartOpts::default()).unwrap();
        let given = json!({
            "mute": true, "sends": [{ "target": other, "level": -6.0, "pre": true }], "input": "1/2", "monitor": true,
            "midi_input": { "port": "keys", "channel": 2 }, "midi_output": { "port": "synth", "channel": 3 }, "height": 2.0,
            "attr_map": { "delay": 5.0 }, "kind": "drums", "meta": { "tag": "x" },
        });
        let given_fields: BTreeSet<String> = given.as_object().unwrap().keys().cloned().collect();
        assert_eq!(given_fields, fields_of::<PartSettings>(), "the test gives each setting a value that a new part has not");
        session.part_patch(id, serde_json::from_value(given).unwrap()).unwrap();
        let snap = session.part_snapshot(id).unwrap();
        let taken = serde_json::to_value(&snap.settings).unwrap();
        let read: BTreeSet<String> = taken.as_object().unwrap().keys().cloned().collect();
        assert_eq!(read, given_fields, "the snapshot reads each setting");
        let restored = session.part_restore(&snap, None, None).unwrap();
        let again = session.part_snapshot(restored.id).unwrap();
        assert_eq!(serde_json::to_value(&again.settings).unwrap(), taken, "the restore sets each setting");
    }

    #[test]
    fn a_copy_of_a_block_places_the_same_subproject() {
        let mut session = session();
        let row = session.doc.part_add(PartOpts::default()).unwrap();
        let nest = session.doc.nest_add(crate::session::NestOpts::default()).unwrap();
        let block = session.clip_add(row, serde_json::from_value(json!({ "nest": nest, "start": 0.0 })).unwrap()).unwrap();
        let mut snap = session.clip_snapshot(block).unwrap();
        snap.fields.start = Some(64.0);
        let copy = session.clip_restore(snap, row).unwrap();
        let placed = |clip: Id| session.clip_snapshot(clip).unwrap().fields.nest;
        assert_eq!(placed(copy), Some(nest), "the copy places the subproject of the block");
    }
}
