//! Property tests of compose: on random projects it agrees with today's
//! routing, schedule and faders, and a compose that keeps the pieces of
//! `was` gives the graph that a compose from nothing gives.
#![expect(clippy::struct_excessive_bools, reason = "debt: pay down")]

use std::sync::Arc;

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;
use serde_json::{Value, json};

use super::tests::agrees;
use super::*;
use crate::model::{DeviceInst, Send};
use crate::props::config;

/// Pans that an `f32` holds exactly, so that the pan that today's sync
/// sends compares with the model's.
const PANS: [f64; 5] = [0.0, -1.0, -0.25, 0.5, 1.0];

/// Where a part plays.
#[derive(Clone, Debug)]
enum Output {
    Default,
    Parent,
    Other(Index),
}

#[derive(Clone, Debug)]
struct DevicePlan {
    sidechain: Option<(Index, bool)>,
    outs: Vec<(u32, Index)>,
}

#[derive(Clone, Debug)]
struct PartPlan {
    vca: bool,
    group: bool,
    volume: i8,
    pan: usize,
    mute: bool,
    solo: bool,
    parent: Option<Index>,
    output: Output,
    sends: Vec<(Index, i8, bool)>,
    devices: Vec<DevicePlan>,
    vcas: Vec<Index>,
    lost_vca: bool,
    screen: u32,
}

fn device_plan() -> impl Strategy<Value = DevicePlan> {
    (proptest::option::weighted(0.4, (any::<Index>(), any::<bool>())), vec((2u32..=4, any::<Index>()), 0..2))
        .prop_map(|(sidechain, outs)| DevicePlan { sidechain, outs })
}

fn part_plan() -> impl Strategy<Value = PartPlan> {
    let output = prop_oneof![Just(Output::Default), Just(Output::Parent), any::<Index>().prop_map(Output::Other)];
    (
        (proptest::bool::weighted(0.15), proptest::bool::weighted(0.2), -24i8..=6, 0..PANS.len()),
        (proptest::bool::weighted(0.2), proptest::bool::weighted(0.15), proptest::option::weighted(0.5, any::<Index>()), output),
        (vec((any::<Index>(), -30i8..=0, any::<bool>()), 0..3), vec(device_plan(), 0..3)),
        (vec(any::<Index>(), 0..3), proptest::bool::weighted(0.1), any::<u32>()),
    )
        .prop_map(|((vca, group, volume, pan), (mute, solo, parent, output), (sends, devices), (vcas, lost_vca, screen))| {
            PartPlan { vca, group, volume, pan, mute, solo, parent, output, sends, devices, vcas, lost_vca, screen }
        })
}

/// A valid project of a few parts: groups, outputs, sends, side-chains,
/// further outputs, VCAs, solos and mutes. A signal goes only to a part
/// later in `plans`, so the routing makes no loop; the screen shows the
/// parts in another order.
fn project_of(plans: &[PartPlan], master: (i8, usize, bool)) -> Project {
    let id = |rank: usize| rank as u64 + 1;
    let audio = |rank: usize| !plans[rank].vca;
    let pick = |index: &Index, ranks: Vec<usize>| (!ranks.is_empty()).then(|| ranks[index.index(ranks.len())]);
    let later = |rank: usize| (rank + 1..plans.len()).filter(|r| audio(*r)).collect::<Vec<_>>();
    let earlier = |rank: usize| (0..rank).filter(|r| audio(*r)).collect::<Vec<_>>();
    let vcas: Vec<usize> = (0..plans.len()).filter(|r| plans[*r].vca).collect();
    let mut next_device = 1000;
    let mut parts: Vec<(u32, Part)> = Vec::new();
    for (rank, plan) in plans.iter().enumerate() {
        let mut part = Part::new(id(rank));
        part.name = format!("Part {}", id(rank));
        part.set_volume(f64::from(plan.volume));
        part.set_pan(PANS[plan.pan]);
        part.set_mute(plan.mute);
        part.set_solo(plan.solo);
        part.parent = plan.parent.as_ref().and_then(|i| pick(i, later(rank))).map(id);
        let mut meta = serde_json::Map::new();
        if plan.vca {
            meta.insert("vca".into(), json!(true));
        } else {
            if plan.group {
                meta.insert("group_head".into(), json!(true));
            }
            part.output = match &plan.output {
                Output::Default => None,
                Output::Parent => part.parent,
                Output::Other(i) => pick(i, later(rank)).map(id),
            };
            part.sends = plan
                .sends
                .iter()
                .filter_map(|(i, level, pre)| Some(Send { target: id(pick(i, later(rank))?), level: f64::from(*level), pre: *pre }))
                .collect();
            for device in &plan.devices {
                let mut d: DeviceInst =
                    serde_json::from_value(json!({ "id": next_device, "kind": "compressor", "bypass": false, "params": {} }))
                        .expect("a device");
                next_device += 1;
                if let Some((i, pre)) = &device.sidechain {
                    d.sidechain = pick(i, earlier(rank)).map(id);
                    d.sidechain_pre = *pre;
                }
                for (pair, i) in &device.outs {
                    if let Some(target) = pick(i, later(rank)) {
                        d.outputs.insert(*pair, id(target));
                    }
                }
                part.devices_mut().unwrap().push(Arc::new(d));
            }
            let mut members: Vec<Value> = plan.vcas.iter().filter_map(|i| pick(i, vcas.clone())).map(|r| json!(id(r))).collect();
            if plan.lost_vca {
                members.push(json!(999));
            }
            if !members.is_empty() {
                meta.insert("vcas".into(), Value::Array(members));
            }
        }
        part.meta = meta;
        parts.push((plan.screen, part));
    }
    parts.sort_by_key(|(screen, part)| (*screen, part.id()));
    let mut project = Project::default();
    project.parts.extend(parts.into_iter().map(|(_, part)| Arc::new(part)));
    let master_part = Arc::make_mut(&mut project.master);
    master_part.set_volume(f64::from(master.0));
    master_part.set_pan(PANS[master.1]);
    master_part.set_mute(master.2);
    project
}

fn project() -> impl Strategy<Value = Project> {
    (vec(part_plan(), 1..12), (-12i8..=6, 0..PANS.len(), proptest::bool::weighted(0.1)))
        .prop_map(|(plans, master)| project_of(&plans, master))
}

/// One edit of a project, by the places of the parts it names.
#[derive(Clone, Debug)]
enum Edit {
    Volume(Index, i8),
    Pan(Index, usize),
    Mute(Index),
    Solo(Index),
    Output(Index, Option<Index>),
    Parent(Index, Option<Index>),
    Group(Index),
    Vca(Index),
    Member(Index, Index),
    AddSend(Index, Index, i8, bool),
    SendLevel(Index, i8),
    SendPre(Index),
    RemoveSend(Index),
    Sidechain(Index, Option<(Index, bool)>),
    DeviceOut(Index, u32, Option<Index>),
    AddPart,
    RemovePart(Index),
    MovePart(Index, Index),
    MasterVolume(i8),
}

fn edit() -> impl Strategy<Value = Edit> {
    let index = any::<Index>;
    prop_oneof![
        (index(), -24i8..=6).prop_map(|(p, v)| Edit::Volume(p, v)),
        (index(), 0..PANS.len()).prop_map(|(p, v)| Edit::Pan(p, v)),
        index().prop_map(Edit::Mute),
        index().prop_map(Edit::Solo),
        (index(), proptest::option::of(index())).prop_map(|(p, t)| Edit::Output(p, t)),
        (index(), proptest::option::of(index())).prop_map(|(p, t)| Edit::Parent(p, t)),
        index().prop_map(Edit::Group),
        index().prop_map(Edit::Vca),
        (index(), index()).prop_map(|(p, v)| Edit::Member(p, v)),
        (index(), index(), -30i8..=0, any::<bool>()).prop_map(|(p, t, l, pre)| Edit::AddSend(p, t, l, pre)),
        (index(), -30i8..=0).prop_map(|(p, l)| Edit::SendLevel(p, l)),
        index().prop_map(Edit::SendPre),
        index().prop_map(Edit::RemoveSend),
        (index(), proptest::option::of((index(), any::<bool>()))).prop_map(|(p, s)| Edit::Sidechain(p, s)),
        (index(), 2u32..=4, proptest::option::of(index())).prop_map(|(p, pair, t)| Edit::DeviceOut(p, pair, t)),
        Just(Edit::AddPart),
        index().prop_map(Edit::RemovePart),
        (index(), index()).prop_map(|(p, to)| Edit::MovePart(p, to)),
        (-12i8..=6).prop_map(Edit::MasterVolume),
    ]
}

/// The part at place `index` of the screen, to edit.
fn at<'p>(project: &'p mut Project, index: &Index) -> Option<&'p mut Part> {
    let len = project.parts.len();
    (len > 0).then(|| Arc::make_mut(&mut project.parts[index.index(len)]))
}

/// The id of the part at place `index`.
fn id_at(project: &Project, index: &Index) -> Option<Id> {
    (!project.parts.is_empty()).then(|| project.parts[index.index(project.parts.len())].id())
}

fn toggle(meta: &mut serde_json::Map<String, Value>, key: &str) {
    if meta.remove(key).is_none() {
        meta.insert(key.into(), json!(true));
    }
}

/// Apply `edit` to `project`, as an edit of the session does: each part
/// that changes is a new `Arc`, the others are shared.
fn apply(project: &mut Project, edit: &Edit, next_id: &mut Id) {
    match edit {
        Edit::Volume(p, v) => at(project, p).into_iter().for_each(|t| t.set_volume(f64::from(*v))),
        Edit::Pan(p, v) => at(project, p).into_iter().for_each(|t| t.set_pan(PANS[*v])),
        Edit::Mute(p) => at(project, p).into_iter().for_each(|t| t.set_mute(!t.is_muted())),
        Edit::Solo(p) => at(project, p).into_iter().for_each(|t| t.set_solo(!t.solo())),
        Edit::Output(p, to) => {
            let to = to.as_ref().and_then(|i| id_at(project, i));
            at(project, p).into_iter().for_each(|t| t.output = to.filter(|to| *to != t.id()));
        }
        Edit::Parent(p, to) => {
            let to = to.as_ref().and_then(|i| id_at(project, i));
            at(project, p).into_iter().for_each(|t| t.parent = to.filter(|to| *to != t.id()));
        }
        Edit::Group(p) => at(project, p).into_iter().for_each(|t| toggle(&mut t.meta, "group_head")),
        Edit::Vca(p) => at(project, p).into_iter().for_each(|t| toggle(&mut t.meta, "vca")),
        Edit::Member(p, v) => {
            let Some(vca) = id_at(project, v) else { return };
            if let Some(t) = at(project, p) {
                let mut list = t.meta.get("vcas").and_then(Value::as_array).cloned().unwrap_or_default();
                match list.iter().position(|id| id.as_u64() == Some(vca)) {
                    Some(place) => {
                        list.remove(place);
                    }
                    None => list.push(json!(vca)),
                }
                t.meta.insert("vcas".into(), Value::Array(list));
            }
        }
        Edit::AddSend(p, to, level, pre) => {
            let Some(target) = id_at(project, to) else { return };
            at(project, p).into_iter().filter(|t| t.id() != target).for_each(|t| {
                t.sends.push(Send { target, level: f64::from(*level), pre: *pre });
            });
        }
        Edit::SendLevel(p, level) => {
            at(project, p).into_iter().flat_map(|t| t.sends.first_mut()).for_each(|s| s.level = f64::from(*level));
        }
        Edit::SendPre(p) => at(project, p).into_iter().flat_map(|t| t.sends.first_mut()).for_each(|s| s.pre = !s.pre),
        Edit::RemoveSend(p) => at(project, p).into_iter().for_each(|t| {
            t.sends.pop();
        }),
        Edit::Sidechain(p, source) => {
            let source = source.as_ref().and_then(|(i, pre)| Some((id_at(project, i)?, *pre)));
            let id = *next_id;
            *next_id += 1;
            let Some(t) = at(project, p) else { return };
            let own = t.id();
            let device = device_of(t, id);
            device.sidechain = source.map(|(s, _)| s).filter(|s| *s != own);
            device.sidechain_pre = source.is_some_and(|(_, pre)| pre);
        }
        Edit::DeviceOut(p, pair, to) => {
            let to = to.as_ref().and_then(|i| id_at(project, i));
            let id = *next_id;
            *next_id += 1;
            let Some(t) = at(project, p) else { return };
            let own = t.id();
            let device = device_of(t, id);
            match to.filter(|to| *to != own) {
                Some(to) => device.outputs.insert(*pair, to),
                None => device.outputs.remove(pair),
            };
        }
        Edit::AddPart => {
            let mut part = Part::new(*next_id);
            *next_id += 1;
            part.name = format!("Part {}", part.id());
            project.parts.push(Arc::new(part));
        }
        Edit::RemovePart(p) => {
            if !project.parts.is_empty() {
                let place = p.index(project.parts.len());
                project.parts.remove(place);
            }
        }
        Edit::MovePart(p, to) => {
            if !project.parts.is_empty() {
                let part = project.parts.remove(p.index(project.parts.len()));
                let place = to.index(project.parts.len() + 1);
                project.parts.insert(place, part);
            }
        }
        Edit::MasterVolume(v) => Arc::make_mut(&mut project.master).set_volume(f64::from(*v)),
    }
}

/// The first device of `part`, made with id `id` when it has none.
fn device_of(part: &mut Part, id: Id) -> &mut DeviceInst {
    if part.devices().is_empty() {
        let device = json!({ "id": id, "kind": "compressor", "bypass": false, "params": {} });
        part.devices_mut().unwrap().push(Arc::new(serde_json::from_value(device).expect("a device")));
    }
    Arc::make_mut(&mut part.devices_mut().unwrap()[0])
}

proptest! {
    #![proptest_config(config())]

    #[test]
    fn the_composed_edges_order_and_gains_agree_with_todays_routing_schedule_and_mix(project in project()) {
        prop_assert!(project.validate().is_ok(), "{:?}", project.validate());
        let graph = compose(&project, None);
        if let Err(difference) = agrees(&project, &graph) {
            return Err(TestCaseError::fail(difference));
        }
    }

    #[test]
    fn a_compose_that_keeps_the_pieces_of_was_gives_the_graph_of_a_compose_from_nothing(
        start in project(),
        edits in vec(edit(), 1..8),
    ) {
        let mut project = start;
        let mut next_id = 5000;
        let mut kept = compose(&project, None);
        for edit in &edits {
            apply(&mut project, edit, &mut next_id);
            kept = compose(&project, Some(&kept));
            prop_assert_eq!(&kept, &compose(&project, None), "after {:?}", edit);
        }
    }
}
