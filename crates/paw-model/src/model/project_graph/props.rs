//! Property tests of compose: on random projects and random edits, a
//! compose that keeps the pieces of `was` gives the graph that a compose
//! from nothing gives. The golden snapshots of the corpus songs give what
//! the graph is (`project_graph/tests.rs`, `session/folder/corpus.rs`).
#![expect(clippy::struct_excessive_bools, reason = "debt: pay down")]

use std::sync::Arc;

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::Index;
use serde_json::json;

use super::*;
use crate::model::graph::Role;
use crate::model::nest::fixtures::{add_nest, nest_clip};
use crate::model::{DeviceInst, MidiOutput, Send};

/// Pans that an `f32` holds exactly.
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
    (proptest::option::weighted(0.4, (any::<Index>(), any::<bool>())), vec((2u32..=8, any::<Index>()), 0..2))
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
        if plan.vca {
            part = part.with_role(Role::Vca);
        } else {
            if plan.group {
                part = part.with_role(Role::Bus);
            }
            let output = match &plan.output {
                Output::Default => None,
                Output::Parent => part.parent,
                Output::Other(i) => pick(i, later(rank)).map(id),
            };
            let sends: Vec<Send> = plan
                .sends
                .iter()
                .filter_map(|(i, level, pre)| Some(Send { target: id(pick(i, later(rank))?), level: f64::from(*level), pre: *pre }))
                .collect();
            part.hold_routes(output, &sends);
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
            let mut members: Vec<Id> = plan.vcas.iter().filter_map(|i| pick(i, vcas.clone())).map(id).collect();
            if plan.lost_vca {
                members.push(999);
            }
            part = part.with_vcas(&members);
        }
        parts.push((plan.screen, part));
    }
    parts.sort_by_key(|(screen, part)| (*screen, part.id()));
    let mut project = Project::default();
    project.parts.extend(parts.into_iter().map(|(_, part)| Arc::new(part)));
    let master_part = Arc::make_mut(&mut project.master);
    master_part.set_volume(f64::from(master.0));
    master_part.set_pan(PANS[master.1]);
    master_part.set_mute(master.2);
    project.settle_routes();
    project
}

fn project() -> impl Strategy<Value = Project> {
    (vec(part_plan(), 1..12), (-12i8..=6, 0..PANS.len(), proptest::bool::weighted(0.1)))
        .prop_map(|(plans, master)| project_of(&plans, master))
}

/// One edit of the mix of a project (levels, routes, sends and parts), by
/// the places of the parts it names.
#[derive(Clone, Debug)]
enum MixEdit {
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
    MasterSolo,
    MidiOutput(Index),
    /// A new nest, placed on the part at the index (its master or one of
    /// its parts, by the flag) or on no part.
    AddNest(Option<(Index, bool)>),
}

fn edit() -> impl Strategy<Value = MixEdit> {
    let index = any::<Index>;
    prop_oneof![
        (index(), -24i8..=6).prop_map(|(p, v)| MixEdit::Volume(p, v)),
        (index(), 0..PANS.len()).prop_map(|(p, v)| MixEdit::Pan(p, v)),
        index().prop_map(MixEdit::Mute),
        index().prop_map(MixEdit::Solo),
        (index(), proptest::option::of(index())).prop_map(|(p, t)| MixEdit::Output(p, t)),
        (index(), proptest::option::of(index())).prop_map(|(p, t)| MixEdit::Parent(p, t)),
        index().prop_map(MixEdit::Group),
        index().prop_map(MixEdit::Vca),
        (index(), index()).prop_map(|(p, v)| MixEdit::Member(p, v)),
        (index(), index(), -30i8..=0, any::<bool>()).prop_map(|(p, t, l, pre)| MixEdit::AddSend(p, t, l, pre)),
        (index(), -30i8..=0).prop_map(|(p, l)| MixEdit::SendLevel(p, l)),
        index().prop_map(MixEdit::SendPre),
        index().prop_map(MixEdit::RemoveSend),
        (index(), proptest::option::of((index(), any::<bool>()))).prop_map(|(p, s)| MixEdit::Sidechain(p, s)),
        (index(), 2u32..=8, proptest::option::of(index())).prop_map(|(p, pair, t)| MixEdit::DeviceOut(p, pair, t)),
        Just(MixEdit::AddPart),
        index().prop_map(MixEdit::RemovePart),
        (index(), index()).prop_map(|(p, to)| MixEdit::MovePart(p, to)),
        (-12i8..=6).prop_map(MixEdit::MasterVolume),
        Just(MixEdit::MasterSolo),
        index().prop_map(MixEdit::MidiOutput),
        proptest::option::of((index(), any::<bool>())).prop_map(MixEdit::AddNest),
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

/// Give the head of `part` the role `role`, or back the role of a strip
/// when it has it. A change that the model refuses changes nothing.
fn toggle(project: &mut Project, index: &Index, role: Role) {
    let Some(id) = id_at(project, index) else { return };
    let to = if project.part(id).and_then(|t| t.role()) == Some(role) { Role::Strip } else { role };
    if project.check_role(id, to).is_ok()
        && let Some(part) = project.part_mut(id)
    {
        let _refused = part.set_role(to);
    }
}

/// Whether the part at place `index` is a VCA, which plays no sound.
fn is_vca(project: &Project, index: &Index) -> bool {
    id_at(project, index).and_then(|id| project.part(id)?.role()) == Some(Role::Vca)
}

/// Change the sends of the part at place `index` by `change`.
fn sends_at(project: &mut Project, index: &Index, change: impl FnOnce(&mut Vec<Send>)) {
    let Some(id) = id_at(project, index) else { return };
    let mut sends = project.sends(id);
    change(&mut sends);
    project.set_sends(id, &sends);
}

/// Apply `edit` to `project`, as an edit of the session does: each part
/// that changes is a new `Arc`, the others are shared.
fn apply(project: &mut Project, edit: &MixEdit, next_id: &mut Id) {
    match edit {
        MixEdit::Volume(p, v) => at(project, p).into_iter().for_each(|t| t.set_volume(f64::from(*v))),
        MixEdit::Pan(p, v) => at(project, p).into_iter().for_each(|t| t.set_pan(PANS[*v])),
        MixEdit::Mute(p) => at(project, p).into_iter().for_each(|t| t.set_mute(!t.is_muted())),
        MixEdit::Solo(p) => at(project, p).into_iter().for_each(|t| t.set_solo(!t.solo())),
        MixEdit::Output(p, to) => {
            let to = to.as_ref().and_then(|i| id_at(project, i));
            if let Some(id) = id_at(project, p).filter(|_| !is_vca(project, p)) {
                project.set_output(id, to.filter(|to| *to != id && project.check_feed(id, *to).is_ok()));
            }
        }
        MixEdit::Parent(p, to) => {
            let to = to.as_ref().and_then(|i| id_at(project, i));
            at(project, p).into_iter().for_each(|t| t.parent = to.filter(|to| *to != t.id()));
        }
        MixEdit::Group(p) => toggle(project, p, Role::Bus),
        MixEdit::Vca(p) => toggle(project, p, Role::Vca),
        MixEdit::Member(p, v) => {
            let Some(vca) = id_at(project, v) else { return };
            if let Some(t) = at(project, p)
                && !t.remove_vca(NodeId::new(vca))
            {
                let _refused = t.add_vca(NodeId::new(vca));
            }
        }
        MixEdit::AddSend(p, to, level, pre) => {
            let Some(target) = id_at(project, to) else { return };
            if id_at(project, p) == Some(target) || is_vca(project, p) || is_vca(project, to) {
                return;
            }
            sends_at(project, p, |sends| sends.push(Send { target, level: f64::from(*level), pre: *pre }));
        }
        MixEdit::SendLevel(p, level) => sends_at(project, p, |sends| sends.iter_mut().take(1).for_each(|s| s.level = f64::from(*level))),
        MixEdit::SendPre(p) => sends_at(project, p, |sends| sends.iter_mut().take(1).for_each(|s| s.pre = !s.pre)),
        MixEdit::RemoveSend(p) => sends_at(project, p, |sends| {
            sends.pop();
        }),
        MixEdit::Sidechain(p, source) => {
            let source = source.as_ref().and_then(|(i, pre)| Some((id_at(project, i)?, *pre)));
            let id = *next_id;
            *next_id += 1;
            let Some(t) = at(project, p) else { return };
            let own = t.id();
            let Some(device) = device_of(t, id) else { return };
            device.sidechain = source.map(|(s, _)| s).filter(|s| *s != own);
            device.sidechain_pre = source.is_some_and(|(_, pre)| pre);
        }
        MixEdit::DeviceOut(p, pair, to) => {
            let to = to.as_ref().and_then(|i| id_at(project, i));
            let id = *next_id;
            *next_id += 1;
            let Some(t) = at(project, p) else { return };
            let own = t.id();
            let Some(device) = device_of(t, id) else { return };
            match to.filter(|to| *to != own) {
                Some(to) => device.outputs.insert(*pair, to),
                None => device.outputs.remove(pair),
            };
        }
        MixEdit::AddPart => {
            let mut part = Part::new(*next_id);
            *next_id += 1;
            part.name = format!("Part {}", part.id());
            project.parts.push(Arc::new(part));
        }
        MixEdit::RemovePart(p) => {
            if !project.parts.is_empty() {
                let place = p.index(project.parts.len());
                let gone = project.parts.remove(place);
                project.forget_wires_of(gone.id());
            }
        }
        MixEdit::MovePart(p, to) => {
            if !project.parts.is_empty() {
                let part = project.parts.remove(p.index(project.parts.len()));
                let place = to.index(project.parts.len() + 1);
                project.parts.insert(place, part);
            }
        }
        MixEdit::MasterVolume(v) => Arc::make_mut(&mut project.master).set_volume(f64::from(*v)),
        MixEdit::MasterSolo => {
            let master = Arc::make_mut(&mut project.master);
            master.set_solo(!master.solo());
        }
        MixEdit::MidiOutput(p) => at(project, p).into_iter().for_each(|t| {
            let out = MidiOutput { port: "Synth".into(), channel: Some(1), form: Default::default(), members: None };
            t.set_midi_output(t.midi_output().is_none().then_some(out));
        }),
        MixEdit::AddNest(placed) => {
            let nest = *next_id;
            *next_id += 4;
            add_nest(project, nest, "Nest", Vec::new());
            let Some((p, stem)) = placed else { return };
            let play = if *stem { json!({ "part": nest + 2 }) } else { json!("master") };
            if let Some(t) = at(project, p).filter(|t| t.role() != Some(Role::Vca) && t.nest.is_none()) {
                t.clips.push(nest_clip(nest + 3, nest, 0.0, play));
            }
        }
    }
}

/// The first device of `part`, made with id `id` when it has none:
/// `None` for a head that has no inserts.
fn device_of(part: &mut Part, id: Id) -> Option<&mut DeviceInst> {
    let devices = part.devices_mut().ok()?;
    if devices.is_empty() {
        let device = json!({ "id": id, "kind": "compressor", "bypass": false, "params": {} });
        devices.push(Arc::new(serde_json::from_value(device).expect("a device")));
    }
    Some(Arc::make_mut(&mut devices[0]))
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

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
