//! A project whose part `Full` gives each saved field of a part and of
//! its lanes a value that is not its default, for the tests that must
//! cover each field: the round trips of the files and the list of the
//! changed fields. The record and the lanes are struct literals, so a new
//! field does not compile until it has a value here.

use std::sync::Arc;

use serde_json::{Value, json};

use super::{LaneWireRecord, PartRecord};
use crate::model::arm::{Arm, LaneInput};
use crate::model::graph::{LaneName, LaneStripRecord, ProducerRecord, Role};
use crate::model::lanes::Take;
use crate::model::{ClipLane, Id, Lane, LaneBase, LaneId, NestId, Part, Project, TakeId};

/// The id of the part with each field.
pub const FULL: Id = 2;
/// The nest that the parts of the fixture are in.
const NEST: u64 = 60;

fn from<T: serde::de::DeserializeOwned>(value: Value) -> T {
    serde_json::from_value(value).expect("a value of the fixture")
}

/// A lane of clips of kind `kind` with every field.
fn clip_lane(id: u64, name: &str, kind: &str, input: LaneInput) -> ClipLane {
    ClipLane {
        id: LaneId::new(id),
        name: name.into(),
        kind: kind.parse().expect("a clip kind"),
        takes: vec![Take { id: TakeId::new(id + 1), name: "first".into() }, Take { id: TakeId::new(id + 2), name: "second".into() }],
        active: TakeId::new(id + 2),
        stack: from(json!([{ "kind": "transpose", "params": { "semitones": 2 } }])),
        mute: true,
        arm: Arm { armed: true, monitor: true, input: Some(input) },
        props: from(json!({ "lyrics": true })),
        meta: from(json!({ "lane_note": "kept" })),
    }
}

/// A curve or state lane with every field that its base has.
fn curve_lane(id: u64, name: &str, base: LaneBase, extra: Value) -> Lane {
    let mut lane: Lane = from(extra);
    lane.id = id;
    lane.name = name.into();
    lane.base = base;
    lane.enabled = false;
    lane.points = vec![(0.0, -6.0), (4.0, 0.0)];
    lane
}

/// The part `Full` as its record.
fn record() -> PartRecord {
    let notes = clip_lane(40, "Notes", "midi", LaneInput::Midi(from(json!({ "port": "Keys", "channel": 2 }))));
    let voicing = ClipLane { arm: Arm::default(), ..clip_lane(44, "Voicing", "midi", LaneInput::Midi(from(json!({})))) };
    let room = clip_lane(48, "Room", "audio", LaneInput::Audio("1/2".parse().expect("channels")));
    let volume = curve_lane(52, "Volume", LaneBase::Curve, json!({ "id": 0, "kind": "curve", "enabled": true, "points": [],
        "shapes": [{ "beat": 0.0, "shape": "smooth", "tension": 0.5 }] }));
    let scenes = curve_lane(53, "Scenes", LaneBase::State, json!({ "id": 0, "kind": "state", "enabled": true, "points": [],
        "states": [{ "name": "Soft", "params": { "gain": -3.0 } }] }));
    let lane = |name: &str| LaneName { lane: name.into(), port: None };
    PartRecord {
        id: FULL,
        name: "Full".into(),
        volume: -2.5,
        pan: -0.5,
        mute: true,
        solo: true,
        output: Some(3),
        sends: vec![crate::model::Send { target: 4, level: -9.0, pre: true }],
        devices: vec![
            Arc::new(from(json!({ "id": 20, "kind": "gain", "bypass": true, "params": { "gain": -2.0 }, "meta": { "colour": "red" } }))),
            Arc::new(from(json!({ "id": 21, "kind": "gain", "bypass": false, "params": { "gain": 1.0 } }))),
        ],
        chain: Some(Arc::new(from(json!({
            "root": { "id": 30, "kind": "chain", "branches": [{ "id": 31, "nodes": [{ "split": {
                "id": 32, "kind": "fan", "name": "Fan",
                "branches": [{ "id": 33, "nodes": [{ "device": 20 }] }, { "id": 34, "nodes": [{ "device": 21 }] }]
            } }] }] }
        })))),
        clips: from(json!([{ "id": 70, "name": "riff", "start": 0.0, "length": 4.0, "muted": false, "take": 42,
            "content": { "kind": "midi", "notes": [{ "id": 1, "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 100 }] } }])),
        lanes: vec![notes.into(), voicing.into(), room.into(), volume.into(), scenes.into()],
        lane_wires: vec![LaneWireRecord { lane: 52, to: "2.gain".into() }, LaneWireRecord { lane: 53, to: "20.state".into() }],
        color: Some("#ff8800".into()),
        meta: from(json!({ "vcas": [6], "user": "kept" })),
        unresolved: vec!["@\"Gone\" -> #2.gain".into()],
        producers: vec![ProducerRecord {
            place: 0,
            kind: "drop2".parse().expect("a kind"),
            params: from(json!({ "spread": 2 })),
            seed: Some(7),
            reads: vec![lane("Notes")],
            store: Some(lane("Voicing")),
        }],
        lane_strips: vec![LaneStripRecord { place: 0, lanes: vec!["Room".into()], gain: -3.0, pan: 0.25, mute: true, solo: true }],
        midi_output: Some(from(json!({ "port": "Out 1", "channel": 3, "form": "mpe", "members": 7 }))),
        height: Some(2.0),
        automation: crate::model::AutoMode::Touch,
        channels: from(json!(1)),
        cues: from(json!([{ "id": 72, "name": "cue", "start": 0.0, "length": 2.0, "muted": false,
            "content": { "kind": "midi", "notes": [] } }])),
        attr_map: Some(from(json!({ "chase": [1], "delay": 12.0 }))),
        source: Some("/elsewhere/Full".into()),
        origin: Some("/library/Full".into()),
        chain_source: Some("/elsewhere/chains/devices.json".into()),
        chain_origin: Some("/library/chains/devices.json".into()),
        nest: Some(NestId(NEST)),
        kind: Some("vocal".parse().expect("a kind")),
        parent: Some(3),
    }
}

/// A part of the fixture other than `Full`, in its nest.
fn other(id: Id, name: &str, role: Option<Role>) -> Arc<Part> {
    let mut part = Part::new(id);
    part.name = name.into();
    part.nest = Some(NestId(NEST));
    if let Some(role) = role {
        part = part.with_role(role);
    }
    Arc::new(part)
}

/// The project: `Full` in the nest `Bridge`, which a clip of the song
/// places, under the bus `Group` (3),
/// with a send to the bus `Hall` (4) and under the VCA `Rhythm` (6).
/// `source` and `chain_source` name folders outside the project when
/// `outside` is true.
pub fn project(outside: bool) -> Project {
    let mut record = record();
    if !outside {
        (record.source, record.chain_source) = (None, None);
    }
    let mut project = crate::model::nest::fixtures::song(NEST);
    crate::model::nest::fixtures::add_nest(&mut project, NEST, "Bridge", Vec::new());
    project.parts.extend([
        other(3, "Group", Some(Role::Bus)),
        other(4, "Hall", Some(Role::Bus)),
        other(6, "Rhythm", Some(Role::Vca)),
        Arc::new(Part::from(record)),
    ]);
    assert_eq!(project.settle_routes(), Vec::<String>::new(), "each route of the fixture has its target");
    project
}

/// The record of `Full` in `project` as JSON.
pub fn full_json(project: &Project) -> Value {
    serde_json::to_value(&**project.part(FULL).expect("the part Full")).expect("a record")
}

#[cfg(test)]
mod tests {
    use serde::de::{Deserialize, Deserializer, Visitor};
    use serde_json::Value;

    use super::*;

    /// The names of the fields of the struct `T` as serde reads them.
    fn field_names<'de, T: Deserialize<'de>>() -> &'static [&'static str] {
        struct Names(Option<&'static [&'static str]>);
        impl<'de> Deserializer<'de> for &mut Names {
            type Error = serde::de::value::Error;
            fn deserialize_any<V: Visitor<'de>>(self, _: V) -> Result<V::Value, Self::Error> {
                Err(serde::de::Error::custom("not a struct"))
            }
            fn deserialize_struct<V: Visitor<'de>>(
                self,
                _: &'static str,
                fields: &'static [&'static str],
                _: V,
            ) -> Result<V::Value, Self::Error> {
                self.0 = Some(fields);
                Err(serde::de::Error::custom("only the names"))
            }
            serde::forward_to_deserialize_any! {
                bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf option unit
                unit_struct newtype_struct seq tuple tuple_struct map enum identifier ignored_any
            }
        }
        let mut names = Names(None);
        let _ = T::deserialize(&mut names);
        names.0.expect("a struct with named fields")
    }

    #[test]
    fn the_fixture_gives_each_field_of_a_part_and_of_its_lanes_a_value() {
        let record = full_json(&project(true));
        let missing = |names: &[&str], values: &[&Value]| -> Vec<String> {
            names.iter().filter(|name| !values.iter().any(|v| v.get(**name).is_some())).map(|name| (*name).to_owned()).collect()
        };
        assert_eq!(missing(field_names::<PartRecord>(), &[&record]), Vec::<String>::new(), "the fields of the part");
        let lanes: Vec<&Value> = record["lanes"].as_array().expect("the lanes").iter().collect();
        assert_eq!(missing(field_names::<ClipLane>(), &lanes), Vec::<String>::new(), "the fields of a clip lane");
        assert_eq!(missing(field_names::<Lane>(), &lanes), Vec::<String>::new(), "the fields of a curve or state lane");
        let arms: Vec<&Value> = lanes.iter().filter_map(|lane| lane.get("arm")).collect();
        assert_eq!(missing(field_names::<Arm>(), &arms), Vec::<String>::new(), "the fields of an arm");
    }

    /// A part that differs from another in one saved field names a changed
    /// field, so that a new field cannot be left out of the list of changes.
    /// The two parts share their lanes and clips, which compare by identity.
    #[test]
    fn a_part_that_differs_in_one_saved_field_names_a_changed_field() {
        let full = full_json(&project(true));
        let mut base = serde_json::to_value(Part::new(FULL)).expect("a record");
        for key in ["lanes", "clips"] {
            base[key] = full[key].clone();
        }
        let part = |record: &Value| -> Part { from(record.clone()) };
        let before = part(&base);
        let silent: Vec<&String> = full
            .as_object()
            .expect("a record")
            .iter()
            .filter(|(key, value)| base.get(*key) != Some(*value))
            .filter(|(key, value)| {
                let mut one = base.clone();
                one[key.as_str()] = (*value).clone();
                let mut after = part(&one);
                (after.lanes, after.clips) = (before.lanes.clone(), before.clips.clone());
                after.changed_fields(&before).is_empty()
            })
            .map(|(key, _)| key)
            .collect();
        assert_eq!(silent, Vec::<&String>::new(), "the fields whose change names no field");
        let mut no_lanes = serde_json::to_value(Part::new(FULL)).expect("a record");
        no_lanes["clips"] = full["clips"].clone();
        assert!(part(&base).changed_fields(&part(&no_lanes)).contains(&"lanes"), "the lanes");
    }
}
