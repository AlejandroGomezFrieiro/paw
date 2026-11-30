//! The work of the sync for each kind of edit on a song of 200 parts: how
//! many parts compose reads again, whether it orders the graph again, and
//! the messages that the engine gets.

use std::collections::BTreeMap;
use std::sync::Arc;

use paw_engine::{Msg, Registry};
use serde_json::json;

use super::compose::ComposeStats;
use super::{AudioCache, LiveDevices, Mapper, SyncCtx, sync};
use crate::model::graph::Role;
use crate::model::{Part, Project, Send};

/// The parts of the song: 20 buses of 8 strips each, the first strip of a
/// bus sends to one of 10 returns, the second is in one of 10 VCAs, and the
/// third has a short MIDI clip. VCA 4000 has three members.
fn song() -> Project {
    let mut project = Project::default();
    let mut parts = Vec::new();
    for g in 0..20u64 {
        let bus = 1000 + g;
        parts.push(Part::new(bus).with_role(Role::Bus));
        for m in 0..8u64 {
            let mut strip = Part::new(bus * 10 + m);
            strip.parent = Some(bus);
            match m {
                0 => strip.hold_routes(None, &[Send { target: 3000 + g % 10, level: -9.0, pre: false }]),
                1 => strip = strip.with_vcas(&[4000 + g % 10]),
                2 => strip.clips.push(Arc::new(serde_json::from_value(json!({
                    "id": 50_000 + g, "name": "", "start": 0.0, "length": 4.0, "muted": false,
                    "content": { "kind": "midi", "notes": [{ "start": 0.0, "length": 1.0, "pitch": 60, "velocity": 90 }] },
                })).unwrap())),
                7 if g == 0 => strip = strip.with_vcas(&[4000]),
                _ => {}
            }
            parts.push(strip);
        }
    }
    parts.extend((0..10).map(|r| Part::new(3000 + r)));
    parts.extend((0..10).map(|v| Part::new(4000 + v).with_role(Role::Vca)));
    project.parts.extend(parts.into_iter().map(Arc::new));
    project.settle_routes();
    project
}

/// A song that the sync brought to the engine, to edit.
struct Rig {
    project: Project,
    map: Mapper,
    registry: Registry,
    audio: AudioCache,
    live: LiveDevices,
}

/// What one sync did: what compose read, and the kinds of message.
#[derive(Debug, PartialEq)]
struct Work {
    stats: ComposeStats,
    mix: usize,
    others: BTreeMap<&'static str, usize>,
}

impl Rig {
    fn new() -> Self {
        let mut rig = Self {
            project: Project::default(),
            map: Mapper::new(),
            registry: Registry::with_builtins(),
            audio: AudioCache::default(),
            live: LiveDevices::new(),
        };
        rig.edit(|p| *p = song());
        rig
    }

    /// Edit the song with `edit` and sync the engine to it.
    fn edit(&mut self, edit: impl FnOnce(&mut Project)) -> Work {
        let mut new = self.project.clone();
        edit(&mut new);
        let sources = crate::media::Sources::default();
        let mut warnings = Vec::new();
        let mut ctx = SyncCtx {
            registry: &self.registry,
            sources: &sources,
            audio: &mut self.audio,
            live: &mut self.live,
            sample_rate: 48000.0,
            warnings: &mut warnings,
            offline: true,
            waker: Default::default(),
            bell: paw_engine::Bell::none(),
            now: crate::clock::ScheduleTime::ZERO,
            kinds: &crate::model::chain::SplitKinds::builtin(),
            modifiers: &crate::model::modifiers::builtin_kinds(),
        };
        let mut mix = 0;
        let mut others = BTreeMap::new();
        sync(&self.project, &new, &mut self.map, &mut ctx, &mut |msg| match name(&msg) {
            "mix" => mix += 1,
            other => *others.entry(other).or_default() += 1,
        }, &mut Vec::new());
        self.project = new;
        let stats = self.map.ledger.graph.as_ref().map(super::compose::ProjectGraph::stats).unwrap_or_default();
        Work { stats, mix, others }
    }
}

fn name(msg: &Msg) -> &'static str {
    match msg {
        Msg::SetMix { .. } => "mix",
        Msg::SetSchedule(_) => "schedule",
        Msg::SetInput { .. } => "input",
        Msg::SetMidiInput { .. } => "midi input",
        Msg::SetMidiOutput { .. } => "midi output",
        Msg::SetClips { .. } => "clips",
        Msg::EditClips { .. } => "edit clips",
        Msg::SetAutomation { .. } => "automation",
        Msg::SetGraph { .. } => "graph",
        Msg::InsertPart { .. } => "insert part",
        Msg::RemovePart { .. } => "remove part",
        Msg::InsertDevice { .. } => "insert device",
        Msg::RemoveDevice { .. } => "remove device",
        _ => "other",
    }
}

fn part(project: &mut Project, id: u64) -> &mut Part {
    project.part_mut(id).unwrap()
}

#[test]
fn the_first_sync_gives_a_slot_to_each_strip_bus_and_master_and_none_to_a_vca() {
    let rig = Rig::new();
    assert_eq!(rig.project.parts.len(), 200);
    assert_eq!(rig.map.ledger.parts.len(), 191, "190 parts and the master: the 10 VCAs have no slot");
    assert_eq!(rig.map.part_slot(rig.project.master.id()), Some(paw_engine::PartSlot::MASTER));
}

#[test]
fn a_sync_with_no_change_does_no_work() {
    let mut rig = Rig::new();
    assert_eq!(rig.edit(|_| {}), Work { stats: ComposeStats::default(), mix: 0, others: BTreeMap::new() });
}

#[test]
fn a_fader_of_a_strip_sends_one_mix() {
    let mut rig = Rig::new();
    let w = rig.edit(|p| {
        let t = part(p, 10_003);
        t.set_volume(t.volume() + 1.0);
    });
    assert_eq!((w.stats.parts, w.stats.order, w.mix, w.others), (1, false, 1, BTreeMap::new()));
}

#[test]
fn a_fader_of_a_vca_of_three_members_sends_the_mix_of_each() {
    let mut rig = Rig::new();
    let w = rig.edit(|p| {
        let t = part(p, 4000);
        t.set_volume(t.volume() - 3.0);
    });
    assert_eq!((w.stats.parts, w.stats.order, w.mix, w.others), (1, false, 3, BTreeMap::new()));
}

#[test]
fn a_solo_sends_the_mix_of_each_slot_whose_audibility_changed() {
    let mut rig = Rig::new();
    let w = rig.edit(|p| part(p, 10_003).set_solo(true));
    assert_eq!((w.stats.parts, w.stats.order, w.others), (1, false, BTreeMap::new()));
    assert_eq!(w.mix, 191 - 3, "all but the soloed strip, its bus and the master");
}

#[test]
fn a_new_output_and_a_new_send_send_one_schedule() {
    let mut rig = Rig::new();
    let w = rig.edit(|p| p.set_output(10_004, Some(1001)));
    assert_eq!((w.stats.order, w.mix, w.others), (true, 0, BTreeMap::from([("schedule", 1)])));
    let w = rig.edit(|p| p.set_sends(10_005, &[Send { target: 3001, level: -6.0, pre: false }]));
    assert_eq!((w.stats.parts, w.stats.order, w.mix, w.others), (2, true, 0, BTreeMap::from([("schedule", 1)])), "the strip and the return");
}

#[test]
fn a_part_that_joins_another_group_reads_only_itself() {
    let mut rig = Rig::new();
    let into = |to: u64| move |p: &mut Project| {
        part(p, 10_004).parent = Some(to);
        p.set_output(10_004, Some(to));
    };
    let w = rig.edit(into(10_003));
    assert_eq!(w.stats.parts, 1, "the strip: the strip that it plays into keeps its graph");
    let w = rig.edit(into(10_005));
    assert_eq!((w.stats.parts, w.stats.order, w.others), (1, true, BTreeMap::from([("schedule", 1)])), "the strip, in a new order");
    let w = rig.edit(into(1001));
    assert_eq!(w.stats.parts, 1, "into a bus that has other parts");
}

#[test]
fn arming_a_part_sends_its_input() {
    let mut rig = Rig::new();
    let mut ids = 90_000..;
    let w = rig.edit(|p| {
        part(p, 10_006).lane_for(crate::model::arm::Records::Audio, &mut || ids.next().unwrap()).0.arm.input =
            Some(crate::model::arm::LaneInput::Audio("1".parse().unwrap()));
    });
    assert_eq!(w.others.get("input"), Some(&1), "a new input");
    let w = rig.edit(|p| {
        part(p, 10_006).arm_all(true, &mut || unreachable!("the part has a lane that records"));
    });
    assert_eq!((w.stats.parts, w.stats.order, w.mix, w.others), (1, false, 0, BTreeMap::from([("input", 1)])));
}

#[test]
fn a_clip_edit_sends_the_clips_of_its_part() {
    let mut rig = Rig::new();
    let w = rig.edit(|p| Arc::make_mut(part(p, 10_002).clips.get_mut(0).unwrap()).start = 1.0);
    assert_eq!(w.stats.parts, 1);
    assert_eq!(w.mix, 0);
    let clips = w.others.get("clips").copied().unwrap_or(0) + w.others.get("edit clips").copied().unwrap_or(0);
    assert_eq!((clips, w.others.len()), (1, 1), "{:?}", w.others);
}

/// The ids of the clips of part 10 002 that the engine has notes of.
fn sounding(rig: &Rig) -> Vec<u64> {
    let kept = &rig.map.ledger.pieces[&10_002];
    let mut ids: Vec<u64> = kept.clips.iter().filter(|(_, sent)| sent.pieces.iter().any(|p| !p.is_empty())).map(|(id, _)| *id).collect();
    ids.sort_unstable();
    ids
}

#[test]
fn a_lane_with_two_takes_plays_only_the_take_that_plays() {
    let mut rig = Rig::new();
    let take = |id: u64, take: u64| -> Arc<crate::model::Clip> {
        Arc::new(serde_json::from_value(json!({
            "id": id, "name": "", "start": 8.0, "length": 4.0, "muted": false, "take": take,
            "content": { "kind": "midi", "notes": [{ "start": 0.0, "length": 1.0, "pitch": 64, "velocity": 90 }] },
        })).unwrap())
    };
    let lane = |active: u64| -> Arc<crate::model::ClipLane> {
        Arc::new(serde_json::from_value(json!({
            "id": 7, "name": "Takes", "kind": "midi", "active": active,
            "takes": [{ "id": 70, "name": "1" }, { "id": 71, "name": "2" }],
        })).unwrap())
    };
    rig.edit(|p| {
        let strip = part(p, 10_002);
        strip.clips.push(take(60_000, 70));
        strip.clips.push(take(60_001, 71));
        strip.lanes.push(crate::model::PartLane::Clips(lane(70)));
    });
    assert_eq!(sounding(&rig), [50_000, 60_000], "the clip on no lane and the clip of take 1");

    let w = rig.edit(|p| *part(p, 10_002).clip_lanes_mut().next().expect("a lane") = lane(71));
    assert_eq!(w.others.get("clips"), Some(&1), "a switch of the take sends the clips again");
    assert_eq!(sounding(&rig), [50_000, 60_001], "the clip of take 2");
}

#[test]
fn a_part_deleted_removes_its_slot_and_sends_one_schedule() {
    let mut rig = Rig::new();
    let w = rig.edit(|p| p.parts.retain(|t| t.id() != 10_006));
    assert_eq!(w.mix, 0);
    assert_eq!(w.others, BTreeMap::from([("remove part", 1), ("schedule", 1)]));
    assert_eq!(rig.map.ledger.parts.len(), 190);
}

#[test]
fn a_strip_that_becomes_a_vca_gives_back_its_slot_and_the_slots_of_its_devices() {
    let mut rig = Rig::new();
    let synth: crate::model::DeviceInst =
        serde_json::from_value(json!({ "id": 77, "kind": "synth", "bypass": false, "params": {} })).unwrap();
    let synth = Arc::new(synth);
    let w = rig.edit(|p| part(p, 10_007).devices_mut().unwrap().push(synth.clone()));
    assert_eq!(w.others.get("insert device"), Some(&1));
    let devices = rig.map.ledger.devices.len();

    let vca = |on: bool| {
        let synth = synth.clone();
        move |p: &mut Project| {
            let t = part(p, 10_007);
            if on {
                t.retain_devices(|_| false);
                t.leave_vcas();
                t.set_role(Role::Vca).unwrap();
            } else {
                t.set_role(Role::Strip).unwrap();
                t.devices_mut().unwrap().push(synth.clone());
            }
        }
    };
    let w = rig.edit(vca(true));
    assert_eq!(
        (w.others.get("remove part"), w.others.get("remove device"), w.others.get("schedule")),
        (Some(&1), Some(&1), Some(&1)),
        "{:?}",
        w.others
    );
    assert_eq!(rig.map.ledger.devices.len(), devices - 1, "the device has no slot");
    assert!(!rig.live.contains_key(&77), "nor a live instance");

    let w = rig.edit(vca(false));
    assert_eq!((w.others.get("insert part"), w.others.get("insert device")), (Some(&1), Some(&1)), "{:?}", w.others);
    assert_eq!(rig.map.ledger.devices.len(), devices, "the same count of device slots: none leaked");
    assert!(rig.map.ledger.free_devices.is_empty(), "the slot given back is taken again");
}
