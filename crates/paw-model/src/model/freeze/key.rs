//! The key of a freeze: what its file was made from, as one stamp for each
//! group of what the render plays. The key of a freeze is kept with its
//! clip (`rendered.params.key`). `K` makes the key again and names the
//! groups that differ: they are the reason that the freeze is stale.
//!
//! The stamps hash what plays, not ids or counters that a load gives
//! anew: the notes without their ids, the devices with the versions of
//! their plugins and their saved states, the edit lists of audio clips.
//! An undo gives the old key back. The input key of the bake of a freeze
//! is a hash of the stamps (`session/freezing.rs`), so a change of a stamp
//! is a new bake and a new entry of the bake cache.

use std::collections::{BTreeSet, HashSet};

use blake3::Hasher;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::places::{live, steps};
use crate::model::nest::{Blocks, Place};
use crate::model::provenance::hash_content;
use crate::model::{ClipContent, Id, NestPlay, Part, Project};

/// The groups of a key, in the order that `K` names them.
pub(crate) const GROUPS: [&str; 6] = ["clips", "devices", "automation", "mix", "tempo", "blocks"];

/// What a freeze was made from: a stamp of 16 hexadecimal digits for each
/// group.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "FreezeKey")]
pub struct Stamps {
    /// The clips that play, with their content and how they play it.
    pub clips: String,
    /// The devices, with their values, saved states and plugin versions.
    pub devices: String,
    /// The automation and state lanes.
    pub automation: String,
    /// The faders, pans, mutes and outputs of the parts that play, and
    /// their lane strips.
    pub mix: String,
    /// The tempo and the meter over what the freeze plays.
    pub tempo: String,
    /// For a part inside a subproject: the beats of the song at which live
    /// blocks play it, and its own beats there. Empty for a part of the
    /// song and for a block.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub blocks: String,
}

/// What a render of a freeze plays, to make its key.
pub enum Scope<'a> {
    /// A part, with the parts that feed it.
    Part(Id),
    /// A block: the blocks of its path, from the song down to the block,
    /// and the song's beats from its start to the end of its tail.
    Block { path: &'a [Id], from: f64, to: f64 },
}

impl Stamps {
    /// The key of what `snapshot` (the project as the render of the freeze
    /// plays it) plays for `scope`. `project` is the project before the
    /// render cut it down: it says which parts play. `version` gives the
    /// version of the plugin of a kind of device.
    pub fn of(project: &Project, snapshot: &Project, scope: &Scope<'_>, version: &dyn Fn(&str) -> Option<String>) -> Self {
        let mut clips = Hasher::new();
        let mut devices = Hasher::new();
        let mut automation = Hasher::new();
        let mut mix = Hasher::new();
        for part in heard(project, scope).iter().filter_map(|id| snapshot.part(*id)) {
            for hasher in [&mut clips, &mut devices, &mut automation, &mut mix] {
                hasher.update(&part.id().to_le_bytes());
            }
            clips_of(part, &mut clips);
            devices_of(part, version, &mut devices);
            automation.update(&json_without(serde_json::to_value(part.curve_lanes().collect::<Vec<_>>()).ok(), &[]));
            let lane_strips = part.lane_strip_records();
            if !lane_strips.is_empty() {
                mix.update(&serde_json::to_vec(&lane_strips).unwrap_or_default());
            }
            if !matches!(scope, Scope::Part(id) if *id == part.id()) {
                let routes = (part.volume(), part.pan(), part.is_muted(), snapshot.output(part.id()));
                mix.update(&serde_json::to_vec(&routes).unwrap_or_default());
            }
        }
        if let Scope::Block { path, .. } = scope {
            places_of(project, path, &mut clips);
        }
        Self {
            clips: short(&clips),
            devices: short(&devices),
            automation: short(&automation),
            mix: short(&mix),
            tempo: tempo_of(project, scope),
            blocks: blocks_of(project, scope),
        }
    }

    /// The groups of `now` that differ from `self`, in the order of
    /// [`GROUPS`]. Empty when the freeze is up to date.
    pub fn changed(&self, now: &Self) -> Vec<&'static str> {
        let pairs = [
            (&self.clips, &now.clips),
            (&self.devices, &now.devices),
            (&self.automation, &now.automation),
            (&self.mix, &now.mix),
            (&self.tempo, &now.tempo),
            (&self.blocks, &now.blocks),
        ];
        GROUPS.iter().zip(pairs).filter(|(_, (a, b))| a != b).map(|(name, _)| *name).collect()
    }
}

/// The first 16 hexadecimal digits of what `hasher` holds.
pub(super) fn short(hasher: &Hasher) -> String {
    let mut text = hasher.finalize().to_hex().to_string();
    text.truncate(16);
    text
}

/// The parts that a freeze of `scope` plays: where it starts, and the
/// parts of each subproject that a block of one of them places, at any
/// depth. In the order of their ids.
fn heard(project: &Project, scope: &Scope<'_>) -> BTreeSet<Id> {
    let mut stack: Vec<Id> = match scope {
        Scope::Part(id) => std::iter::once(*id).chain(super::feeders(project, *id)).collect(),
        Scope::Block { path, .. } => path
            .last()
            .and_then(|block| project.clip(*block))
            .map(|c| placed(project, &c.content))
            .unwrap_or_default(),
    };
    let mut out = BTreeSet::new();
    while let Some(id) = stack.pop() {
        if !out.insert(id) {
            continue;
        }
        let Some(part) = project.part(id) else { continue };
        for c in part.clips.iter().filter(|c| !c.muted && part.plays(c)) {
            stack.extend(placed(project, &c.content));
        }
    }
    out
}

/// The parts that a block with `content` places: the parts of its
/// subproject and the master of it, or the one part of a stem. None for a
/// clip that is not a block.
fn placed(project: &Project, content: &ClipContent) -> Vec<Id> {
    match content {
        ClipContent::Nest { play: NestPlay::Part(stem), .. } => vec![*stem],
        ClipContent::Nest { nest, play: NestPlay::Master, .. } => project
            .all_parts()
            .filter(|t| t.nest == Some(*nest))
            .map(|t| t.id())
            .chain(project.nest(*nest).map(|n| n.master))
            .collect(),
        _ => Vec::new(),
    }
}

/// The fields of a clip that are not how it plays: names, ids, links and
/// the data of extensions. `content` goes into the hash apart, with no
/// ids of notes.
const NOT_PLAYED: [&str; 10] = ["id", "name", "content", "takes", "take", "comp", "meta", "link", "source", "origin"];

/// Add the clips of `part` that play to `hasher`: each with its content
/// and the fields of how it plays.
fn clips_of(part: &Part, hasher: &mut Hasher) {
    for c in part.clips.iter().filter(|c| part.plays(c)) {
        hasher.update(&json_without(serde_json::to_value(&**c).ok(), &NOT_PLAYED));
        hash_content(hasher, &c.content);
    }
}

/// Add the blocks of `path` to `hasher`: what each plays of its
/// subproject, with no start. Two blocks at two places of the song with
/// the same content and tempo have the same key, and share one file.
fn places_of(project: &Project, path: &[Id], hasher: &mut Hasher) {
    let mut skip = NOT_PLAYED.to_vec();
    skip.extend(["start", "muted"]);
    for c in path.iter().filter_map(|id| project.clip(*id)) {
        hasher.update(&json_without(serde_json::to_value(&**c).ok(), &skip));
        hash_content(hasher, &c.content);
    }
}

/// The fields of a device that are not how it sounds.
const NOT_SOUNDED: [&str; 5] = ["id", "meta", "name", "loaded", "param_ids"];

/// Add the devices of `part` to `hasher`, in order: each with its values,
/// its saved state and the version of its plugin.
fn devices_of(part: &Part, version: &dyn Fn(&str) -> Option<String>, hasher: &mut Hasher) {
    for device in part.devices() {
        hasher.update(&json_without(serde_json::to_value(&**device).ok(), &NOT_SOUNDED));
        hasher.update(version(&device.kind).unwrap_or_default().as_bytes());
        hasher.update(&[0]);
    }
}

/// The tempo and meter that a freeze of `scope` plays in. A part plays
/// from the start of the song: all the points, and the own tempo and meter
/// of each subproject around it. A block plays from its
/// start: the points from there, counted from there, and the own tempo
/// and meter of each subproject of its path.
fn tempo_of(project: &Project, scope: &Scope<'_>) -> String {
    let mut hasher = Hasher::new();
    match scope {
        Scope::Part(id) => {
            hasher.update(&project.tempo_stamp().to_le_bytes());
            let blocks: Vec<Id> = live(&Blocks::of(project), *id).into_iter().flat_map(|place| place.path).collect();
            times_of(project, &blocks, &mut hasher);
        }
        Scope::Block { path, from, to } => {
            let map = project.tempo_map();
            let (num, den) = map.signature(*from);
            for x in [map.tempo(*from), map.tempo(*to), to - from, f64::from(num), f64::from(den)] {
                hasher.update(&x.to_le_bytes());
            }
            for p in map.tempos().filter(|p| p.beat > *from && p.beat < *to) {
                hasher.update(&[(p.beat - from).to_bits(), p.bpm.to_bits(), u64::from(p.ramp)].map(u64::to_le_bytes).concat());
            }
            for s in map.signatures().filter(|s| s.beat > *from && s.beat < *to) {
                hasher.update(&[(s.beat - from).to_bits(), u64::from(s.num), u64::from(s.den)].map(u64::to_le_bytes).concat());
            }
            times_of(project, path, &mut hasher);
        }
    }
    short(&hasher)
}

/// Add the own tempo and meter of each subproject that `blocks` play to
/// `hasher`, one time each.
fn times_of(project: &Project, blocks: &[Id], hasher: &mut Hasher) {
    let mut seen = HashSet::new();
    let nests = blocks.iter().filter_map(|id| match project.clip(*id)?.content {
        ClipContent::Nest { nest, .. } => project.nest(nest),
        _ => None,
    });
    for nest in nests.filter(|nest| seen.insert(nest.id)) {
        hasher.update(&serde_json::to_vec(&(&nest.tempo, &nest.meter)).unwrap_or_default());
    }
}

/// The blocks that play the part of `scope`, by the beats: a tempo of the
/// song over them does not change this stamp.
fn blocks_of(project: &Project, scope: &Scope<'_>) -> String {
    let Scope::Part(id) = scope else { return String::new() };
    if project.part(*id).is_none_or(|part| part.nest.is_none()) {
        return String::new();
    }
    let beats = |place: Place| [place.from, place.to, place.beat(place.from), place.beat(place.to)].map(steps);
    let mut places: Vec<_> = live(&Blocks::of(project), *id).into_iter().map(beats).collect();
    places.sort_unstable();
    let mut hasher = Hasher::new();
    for beat in places.iter().flatten() {
        hasher.update(&beat.to_le_bytes());
    }
    short(&hasher)
}

/// `value` as JSON bytes with the keys `skip` of its top object left out.
fn json_without(value: Option<Value>, skip: &[&str]) -> Vec<u8> {
    let Some(mut value) = value else { return Vec::new() };
    if let Value::Object(map) = &mut value {
        for key in skip {
            map.remove(*key);
        }
    }
    serde_json::to_vec(&value).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;
    use crate::model::{Clip, DeviceInst};

    /// A part with a plugin and an audio clip, as a freeze of it plays it.
    fn song() -> Project {
        let mut part = Part::new(1);
        let device: DeviceInst =
            serde_json::from_value(json!({ "id": 5, "kind": "clap:synth", "bypass": false, "params": { "cutoff": 0.5 } }))
                .expect("a device");
        part.devices_mut().expect("a part has devices").push(Arc::new(device));
        let clip: Clip = serde_json::from_value(json!({ "id": 7, "name": "take", "start": 0.0, "length": 4.0,
            "muted": false, "content": { "kind": "audio", "file": "/m/a.wav", "offset": 0.0, "gain": 0.0, "edits": [] } }))
        .expect("a clip");
        part.clips.push(Arc::new(clip));
        Project { parts: vec![Arc::new(part)], ..Project::default() }
    }

    /// The groups that differ between the key of `before` and of `after`,
    /// with the plugin versions of each.
    fn changed(before: (&Project, &str), after: (&Project, &str)) -> Vec<&'static str> {
        let key = |(project, version): (&Project, &str)| {
            let version = |_: &str| Some(version.to_owned());
            Stamps::of(project, project, &Scope::Part(1), &version)
        };
        key(before).changed(&key(after))
    }

    fn edit(project: &Project, change: impl FnOnce(&mut Part)) -> Project {
        let mut project = project.clone();
        change(Arc::make_mut(&mut project.parts[0]));
        project
    }

    #[test]
    fn a_plugin_update_makes_the_devices_stale() {
        let song = song();
        assert_eq!(changed((&song, "1.0.0"), (&song, "1.1.0")), ["devices"]);
        assert_eq!(changed((&song, "1.0.0"), (&song, "1.0.0")), Vec::<&str>::new(), "the same version");
    }

    #[test]
    fn a_saved_state_or_an_audio_edit_makes_its_group_stale_and_a_name_or_its_fader_does_not() {
        let song = song();
        type Case = (&'static str, fn(&mut Part), &'static [&'static str]);
        let cases: [Case; 4] = [
            ("a saved state", |t| Arc::make_mut(&mut t.devices_mut().expect("devices")[0]).state = Some("b64".into()), &["devices"]),
            (
                "an audio edit",
                |t| {
                    let clip = Arc::make_mut(t.clips.get_mut(0).expect("a clip"));
                    if let ClipContent::Audio { edits, .. } = &mut clip.content {
                        edits.push(crate::model::AudioEdit::Reverse);
                    }
                },
                &["clips"],
            ),
            ("a name", |t| Arc::make_mut(t.clips.get_mut(0).expect("a clip")).name = "other".into(), &[]),
            ("its own fader, which comes after the freeze", |t| t.set_volume(-12.0), &[]),
        ];
        for (what, change, want) in cases {
            assert_eq!(changed((&song, "1"), (&edit(&song, change), "1")), want, "{what}");
        }
    }

    #[test]
    fn a_lane_strip_of_the_frozen_part_comes_before_the_freeze_and_makes_its_mix_stale() {
        let strip = edit(&song(), |t| {
            let lane = t.lane_for(crate::model::arm::Records::Audio, &mut || 90).0.id;
            t.give_lane_strip(lane).expect("a place");
        });
        type Case = (&'static str, fn(&mut Part));
        let cases: [Case; 2] = [
            ("its gain", |t| {
                let node = t.lane_strips().next().expect("a lane strip").id;
                let node = Arc::make_mut(&mut t.graph).nodes.get_mut(&node).expect("the node");
                node.body.strip_mut().expect("a strip").gain_db = -6.0;
            }),
            ("the lane back into the head", |t| {
                let lane = t.clip_lanes().next().expect("a lane").id;
                t.take_lane_strip(lane);
            }),
        ];
        for (what, change) in cases {
            assert_eq!(changed((&strip, "1"), (&edit(&strip, change), "1")), ["mix"], "{what}");
        }
    }
}
