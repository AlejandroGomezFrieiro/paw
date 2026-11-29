use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use paw_engine::{Msg, PartSlot, Registry, SchedEntry, Schedule, db_to_gain};
use serde_json::{Value, json};

use super::*;
use crate::model::chain::SplitRegistry as _;
use crate::model::graph::{Arrow, End, PortRef, Wire};
use crate::model::nest::tests::{add_nest, nest_clip, song};
use crate::model::{DeviceInst, Send};
use crate::sync::{AudioCache, LiveDevices, Mapper, SyncCtx, sync};

/// What the engine was sent when it was brought from an empty project to
/// `project` by today's sync: the slots, the last schedule and the last
/// fader of each slot.
pub(super) struct Sent {
    map: Mapper,
    schedule: Option<Schedule>,
    mix: HashMap<PartSlot, (f32, f32, bool, bool)>,
}

pub(super) fn sent(project: &Project) -> Sent {
    let registry = Registry::with_builtins();
    let sources = crate::media::Sources::default();
    let (mut audio, mut live, mut warnings) = (AudioCache::default(), LiveDevices::new(), Vec::new());
    let mut ctx = SyncCtx {
        registry: &registry,
        sources: &sources,
        audio: &mut audio,
        live: &mut live,
        sample_rate: 48000.0,
        warnings: &mut warnings,
        offline: true,
        waker: Default::default(),
        bell: paw_engine::Bell::none(),
        now: crate::clock::ScheduleTime::ZERO,
        kinds: &crate::model::chain::SplitKinds::builtin(),
        modifiers: &crate::model::modifiers::builtin_kinds(),
    };
    let mut map = Mapper::new();
    let mut messages = Vec::new();
    sync(&Project::default(), project, &mut map, &mut ctx, &mut |m| messages.push(m), &mut Vec::new());
    let mut schedule = None;
    let mut mix = HashMap::new();
    for message in messages {
        match message {
            Msg::SetSchedule(s) => schedule = Some(*s),
            Msg::SetMix { slot, gain, pan, mute, quiet } => {
                mix.insert(slot, (gain, pan, mute, quiet));
            }
            _ => {}
        }
    }
    Sent { map, schedule, mix }
}

/// One entry of a schedule, by the ids of the parts and devices.
#[derive(Debug, PartialEq)]
pub(super) struct Entry {
    part: Id,
    output: Option<Id>,
    sends: Vec<(Id, f32, bool)>,
    keys: Vec<(Id, Id, bool)>,
    outs: Vec<(Id, usize, Id)>,
}

impl Sent {
    fn part(&self, slot: PartSlot) -> Option<Id> {
        self.map.parts.iter().find(|(_, s)| **s == slot).map(|(id, _)| *id)
    }

    fn device(&self, slot: paw_engine::DeviceSlot) -> Option<Id> {
        self.map.devices.iter().find(|(_, s)| **s == slot).map(|(id, _)| *id)
    }

    /// The entries of `schedule` by ids, without those of the parts that
    /// `skip` names.
    fn entries(&self, schedule: &Schedule, skip: &dyn Fn(Id) -> bool) -> Vec<Entry> {
        schedule
            .entries
            .iter()
            .filter_map(|e| {
                let part = self.part(e.slot)?;
                (!skip(part)).then(|| Entry {
                    part,
                    output: self.part(e.output),
                    sends: e.sends.iter().filter_map(|s| Some((self.part(s.target)?, s.gain, s.pre))).collect(),
                    keys: e.keys.iter().filter_map(|k| Some((self.device(k.device)?, self.part(k.part)?, k.pre))).collect(),
                    outs: e.outs.iter().filter_map(|o| Some((self.device(o.device)?, o.pair, self.part(o.target)?))).collect(),
                })
            })
            .collect()
    }

    /// The schedule that the composed graph gives, in the slots of today's
    /// sync: an entry for each node of the order, with its edges.
    fn composed(&self, graph: &ProjectGraph) -> Schedule {
        let slot = |node: NodeId| graph.part_of(node).and_then(|part| self.map.parts.get(&part).copied());
        let device = |node: NodeId| self.map.devices.get(&node.get()).copied();
        let entries = graph
            .order()
            .iter()
            .filter_map(|node| {
                let mut entry = SchedEntry::new(slot(*node)?, PartSlot::NONE);
                for edge in graph.edges().iter().filter(|e| e.from() == *node) {
                    match edge {
                        Edge::Output { to, .. } => entry.output = to.and_then(slot).unwrap_or(PartSlot::NONE),
                        Edge::Send { to, level_db, pre, .. } => {
                            let mut send = paw_engine::SendRt::new(slot(*to)?, db_to_gain(*level_db));
                            send.pre = *pre;
                            entry.sends.push(send);
                        }
                        Edge::Key { device: d, to, pre, .. } => entry.keys.push(paw_engine::KeyRt {
                            device: device(*d)?,
                            part: slot(*to)?,
                            pre: *pre,
                            delay: Default::default(),
                        }),
                        Edge::Out { device: d, pair, to, .. } => entry.outs.push(paw_engine::OutRt {
                            device: device(*d)?,
                            pair: usize::try_from(pair - 2).ok()?,
                            target: slot(*to)?,
                            delay: Default::default(),
                        }),
                    }
                }
                Some(entry)
            })
            .collect();
        Schedule::new(entries, 0)
    }
}

/// Whether part `id` of `project` is a VCA: today each VCA has a slot
/// that plays nothing, and the composed graph gives it none.
fn is_vca(project: &Project, id: Id) -> bool {
    project.part(id).is_some_and(|t| crate::sync::automation::is_vca(t))
}

/// Whether the composed graph of `project` gives the edges, the order and
/// the faders that today's sync sends: `Err` names the first difference.
pub(super) fn agrees(project: &Project, graph: &ProjectGraph) -> Result<(), String> {
    let sent = sent(project);
    let skip = |id: Id| is_vca(project, id);
    let old = sent.entries(sent.schedule.as_ref().ok_or("no schedule was sent")?, &skip);
    let parts = project.all_parts().filter(|t| !skip(t.id)).count();
    if old.len() != parts {
        return Err(format!("today's schedule has {} entries for {parts} parts", old.len()));
    }
    let new = sent.entries(&sent.composed(graph), &skip);
    if old != new {
        return Err(format!("the schedules differ:\ntoday    {old:?}\ncomposed {new:?}"));
    }
    let mut old_mix = BTreeMap::new();
    let mut new_mix = BTreeMap::new();
    for part in project.all_parts().filter(|t| !skip(t.id)) {
        let slot = sent.map.parts[&part.id];
        old_mix.insert(part.id, sent.mix.get(&slot).map(|(gain, pan, mute, quiet)| (*gain, f64::from(*pan), *mute, *quiet)));
        let mix = graph.head_of(part.id).and_then(|head| graph.mix().get(&head));
        new_mix.insert(part.id, mix.map(|m| (db_to_gain(m.gain_db), m.pan, m.mute, m.quiet)));
    }
    if old_mix != new_mix {
        return Err(format!("the faders differ:\ntoday    {old_mix:?}\ncomposed {new_mix:?}"));
    }
    Ok(())
}

fn part(id: Id, name: &str) -> Part {
    Part { name: name.into(), ..Part::new(id) }
}

fn meta(value: Value) -> serde_json::Map<String, Value> {
    value.as_object().cloned().unwrap_or_default()
}

/// A song of 200 parts: 20 groups of 8 parts, 10 returns that the first
/// part of each group sends to, and 10 VCAs over the second part of each
/// group.
fn big_song() -> Project {
    let mut parts = Vec::new();
    for g in 0..20u64 {
        let group = 1000 + g;
        parts.push(Part { meta: meta(json!({ "group_head": true })), ..part(group, "Group") });
        for m in 0..8u64 {
            let id = group * 10 + m;
            let mut member = Part { parent: Some(group), output: Some(group), volume: -3.0, ..part(id, "Member") };
            if m == 0 {
                member.sends.push(Send { target: 3000 + g % 10, level: -9.0, pre: g % 2 == 0 });
            }
            if m == 1 {
                member.meta = meta(json!({ "vcas": [4000 + g % 10] }));
            }
            parts.push(member);
        }
    }
    parts.extend((0..10).map(|r| part(3000 + r, "Return")));
    parts.extend((0..10).map(|v| Part { meta: meta(json!({ "vca": true })), ..part(4000 + v, "VCA") }));
    project(parts)
}

fn project(parts: Vec<Part>) -> Project {
    let mut project = Project::default();
    project.parts.extend(parts.into_iter().map(Arc::new));
    project
}

#[test]
fn on_200_parts_compose_reads_only_the_parts_that_changed() {
    let mut song = big_song();
    assert_eq!(song.parts.len(), 200);
    let first = compose(&song, None);
    assert_eq!(first.stats(), ComposeStats { parts: 201, order: true, mix: true }, "the first compose reads all");

    let same = compose(&song, Some(&first));
    assert_eq!(same.stats(), ComposeStats { parts: 0, order: false, mix: false }, "no change");

    song.part_mut(10_001).unwrap().volume = -6.0;
    let fader = compose(&song, Some(&same));
    assert_eq!(fader.stats(), ComposeStats { parts: 1, order: false, mix: true }, "a fader");

    song.part_mut(10_002).unwrap().output = Some(3005);
    let output = compose(&song, Some(&fader));
    assert_eq!(output.stats(), ComposeStats { parts: 2, order: true, mix: true }, "an output: the part and its target");
    assert_eq!(output, compose(&song, None), "and the same graph as one composed from nothing");
}

#[test]
fn the_composed_graph_of_a_song_with_groups_returns_and_vcas_agrees_with_todays_sync() {
    let song = big_song();
    assert_eq!(agrees(&song, &compose(&song, None)), Ok(()));
}

#[test]
fn a_nest_feeds_the_part_that_places_it_and_a_stem_its_own_row_as_today() {
    let mut p = song(10);
    add_nest(&mut p, 10, "Ballad", Vec::new());
    let mut stems = part(2, "Stems");
    stems.clips.push(nest_clip(3, 10, 32.0, json!({ "part": 12 })));
    p.parts.push(Arc::new(stems));
    let mut lost = part(20, "Lost");
    lost.nest = Some(NestId(10));
    lost.output = Some(1);
    p.parts.push(Arc::new(lost));
    let graph = compose(&p, None);
    let output_of = |part: Id| {
        graph.edges().iter().find_map(|e| match e {
            Edge::Output { from, to } if graph.part_of(*from) == Some(part) => Some(to.and_then(|n| graph.part_of(n))),
            _ => None,
        })
    };
    assert_eq!(output_of(11), Some(Some(1)), "the master of the nest plays into the row of its clip");
    assert_eq!(output_of(12), Some(Some(2)), "the stem plays into the row of its stem clip");
    assert_eq!(output_of(20), Some(Some(1)), "a nest part may play into a part of the song");
    assert_eq!(agrees(&p, &graph), Ok(()));
}

#[test]
fn a_wire_that_a_lane_keeps_plays_nothing() {
    let p = project(vec![part(1, "Bass"), part(2, "Pad")]);
    let graph = compose(&p, None);
    let mut piece = graph.pieces[&2].clone();
    let mut pad = (*piece.graph).clone();
    let head = |id: Id| PortRef { end: End::Node(graph.head_of(id).unwrap()), port: None };
    pad.wires.push(Wire { from: head(1), to: head(2), arrow: Arrow::Store });
    piece.read = Arc::new(Read::of(&piece.part, &pad));
    let mut pieces = graph.pieces.clone();
    pieces.insert(2, piece);
    let resolver = Resolver::new(&pieces, &graph.screen, &graph.placements);
    let bass = graph.head_of(1).unwrap();
    let to_master = Edge::Output { from: bass, to: graph.head_of(0) };
    assert!(resolver.edges().contains(&to_master), "Bass still plays into the master: {:?}", resolver.edges());
}

#[test]
fn a_side_chain_and_a_further_output_are_edges_of_the_strips_of_their_devices() {
    let device = |id: Id, change: &dyn Fn(&mut DeviceInst)| {
        let mut d: DeviceInst =
            serde_json::from_value(json!({ "id": id, "kind": "compressor", "bypass": false, "params": {} })).unwrap();
        change(&mut d);
        Arc::new(d)
    };
    let p = project(vec![
        Part { devices: vec![device(10, &|d| d.sidechain = Some(2))], ..part(1, "Bass") },
        Part { devices: vec![device(20, &|d| { d.outputs.insert(2, 3); })], ..part(2, "Kit") },
        part(3, "Toms"),
    ]);
    let graph = compose(&p, None);
    let head = |id: Id| graph.head_of(id).unwrap();
    let edges = graph.edges();
    assert!(edges.contains(&Edge::Key { from: head(2), device: NodeId::new(10), to: head(1), pre: false }), "{edges:?}");
    assert!(edges.contains(&Edge::Out { from: head(2), device: NodeId::new(20), pair: 2, to: head(3) }), "{edges:?}");
    assert_eq!(agrees(&p, &graph), Ok(()));
}
