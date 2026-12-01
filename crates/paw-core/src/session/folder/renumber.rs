//! The ids of a part from outside the project: what it gives out, and new
//! ids for those that the project has already.

use super::*;

/// The ids that a part's JSON gives to the part, its clips, devices and
/// lanes.
pub(super) fn ids_in(part: &Value, used: &mut BTreeSet<u64>) {
    let id = |v: &Value| v.get("id").and_then(Value::as_u64);
    used.extend(id(part));
    let chain = if part.get("chain_source").is_some() { "" } else { "devices" };
    for key in ["clips", "cues", chain, "lanes"] {
        if let Some(Value::Array(list)) = part.get(key) {
            used.extend(list.iter().filter_map(id));
        }
    }
    if let Some(chain) = part
        .get("graph")
        .and_then(|g| serde_json::from_value::<Chain>(g.clone()).ok())
    {
        used.extend(chain.root.ids().into_iter().map(|id| id.get()));
    }
    for lane in part.get("lanes").and_then(Value::as_array).into_iter().flatten() {
        used.extend(lane.get("takes").and_then(Value::as_array).into_iter().flatten().filter_map(id));
    }
}

/// Whether `lane`, a lane of a part record, is a curve or state lane.
pub(super) fn is_curve_lane(lane: &Value) -> bool {
    !PartLane::is_clip_record(lane)
}

/// Give a new id to each thing of a part from outside (its devices alone
/// with `devices_only`) whose id a part of the project has, and take the
/// ids. The chain follows its devices, and its own ids that the project
/// has get new ones. A lane follows its device or its macro, the wire of a
/// lane follows its lane, and its node to its new id. The ids of a chain
/// from a file outside are not in [`ids_in`]: it is numbered after the rest.
pub(super) fn renumber(part: &mut Value, used: &mut BTreeSet<u64>, devices_only: bool) {
    let fresh = |v: &mut Value, used: &mut BTreeSet<u64>| -> Option<(u64, u64)> {
        let old = v.get("id").and_then(Value::as_u64)?;
        if used.insert(old) {
            return None;
        }
        let new = used.iter().next_back().map_or(1, |m| m + 1);
        used.insert(new);
        v["id"] = json!(new);
        Some((old, new))
    };
    let mut devices = HashMap::new();
    let mut device_ids = BTreeSet::new();
    if let Some(Value::Array(list)) = part.get_mut("devices") {
        for d in list {
            device_ids.extend(d.get("id").and_then(Value::as_u64));
            devices.extend(fresh(d, used));
        }
    }
    let mut nodes = HashMap::new();
    if let Some(value) = part.get_mut("graph")
        && let Ok(mut chain) = serde_json::from_value::<Chain>(value.clone())
    {
        let own: BTreeSet<u64> = chain
            .root
            .ids()
            .into_iter()
            .map(|id| id.get())
            .filter(|id| !device_ids.contains(id))
            .collect();
        let mut mapped: HashMap<u64, u64> = HashMap::new();
        for id in own {
            let new = if used.insert(id) {
                id
            } else {
                used.iter().next_back().map_or(1, |m| m + 1)
            };
            used.insert(new);
            mapped.insert(id, new);
        }
        chain.map_ids(&mut |id| {
            let id = id.get();
            devices
                .get(&id)
                .or_else(|| mapped.get(&id))
                .copied()
                .unwrap_or(id)
                .into()
        });
        *value = serde_json::to_value(&chain).unwrap_or(Value::Null);
        nodes = mapped;
    }
    let mut lanes = HashMap::new();
    if let Some(Value::Array(list)) = part.get_mut("lanes")
        && !devices_only
    {
        for lane in list.iter_mut().filter(|lane| is_curve_lane(lane)) {
            lanes.extend(fresh(lane, used));
        }
    }
    let moved_part = if devices_only { None } else { fresh(part, used) };
    let node = |id: u64| devices.get(&id).or_else(|| nodes.get(&id)).copied().or_else(|| moved_part.filter(|(old, _)| *old == id).map(|(_, new)| new));
    for wire in part.get_mut(chain_file::LANE_WIRES).and_then(Value::as_array_mut).into_iter().flatten() {
        if let Some(new) = wire.get("lane").and_then(Value::as_u64).and_then(|l| lanes.get(&l)) {
            wire["lane"] = json!(new);
        }
        let moved = wire.get("to").and_then(Value::as_str).and_then(|to| {
            let (word, key) = to.split_once('.')?;
            Some(format!("{}.{key}", node(word.parse().ok()?)?))
        });
        if let Some(to) = moved {
            wire["to"] = json!(to);
        }
    }
    if devices_only {
        return;
    }
    let mut takes = HashMap::new();
    for lane in part.get_mut("lanes").and_then(Value::as_array_mut).into_iter().flatten().filter(|lane| !is_curve_lane(lane)) {
        fresh(lane, used);
        for take in lane.get_mut("takes").and_then(Value::as_array_mut).into_iter().flatten() {
            takes.extend(fresh(take, used));
        }
        if let Some(new) = lane.get("active").and_then(Value::as_u64).and_then(|t| takes.get(&t)) {
            lane["active"] = json!(new);
        }
    }
    for key in ["clips", "cues"] {
        if let Some(Value::Array(clips)) = part.get_mut(key) {
            for clip in clips {
                fresh(clip, used);
                if let Some(new) = clip.get("take").and_then(Value::as_u64).and_then(|t| takes.get(&t)) {
                    clip["take"] = json!(new);
                }
            }
        }
    }
}
