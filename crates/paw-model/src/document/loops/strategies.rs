//! Random edits of the routes between parts, for the property tests of
//! this crate and of the crates that keep a project.

use std::collections::BTreeMap;

use paw_types::schedule::ScheduleTime;
use proptest::collection::vec;
use proptest::prelude::*;
use serde_json::json;

use crate::document::{Document, PartChange, PartOpts};
use crate::model::nest::fixtures::{add_nest, nest_clip};
use crate::model::{DeviceInst, Id, NestId, Project, Send};

const PARTS: usize = 6;

/// An edit of the parts by their place in the project.
#[derive(Clone, Debug)]
pub enum Edit {
    Add,
    Delete(usize),
    Group(usize, Option<usize>),
    Role(usize, &'static str),
    Output(usize, Option<usize>),
    Send(usize, usize),
    SideChain(usize, usize),
    Pair(usize, usize),
    EndStep,
}

fn edit() -> impl Strategy<Value = Edit> {
    let part = || 0..PARTS + 2;
    let role = prop_oneof![Just("bus"), Just("strip"), Just("folder"), Just("vca")];
    prop_oneof![
        1 => Just(Edit::Add),
        3 => part().prop_map(Edit::Delete),
        4 => (part(), proptest::option::weighted(0.8, part())).prop_map(|(part, group)| Edit::Group(part, group)),
        2 => (part(), role).prop_map(|(part, role)| Edit::Role(part, role)),
        4 => (part(), proptest::option::weighted(0.8, part())).prop_map(|(part, to)| Edit::Output(part, to)),
        4 => (part(), part()).prop_map(|(part, to)| Edit::Send(part, to)),
        2 => (part(), part()).prop_map(|(part, source)| Edit::SideChain(part, source)),
        2 => (part(), part()).prop_map(|(part, to)| Edit::Pair(part, to)),
        2 => Just(Edit::EndStep),
    ]
}

/// Edits, the last one an [`Edit::EndStep`].
pub fn edits() -> impl Strategy<Value = Vec<Edit>> {
    vec(edit(), 1..40).prop_map(|mut edits| {
        edits.push(Edit::EndStep);
        edits
    })
}

/// Six parts, each with a device: of the song, or of a subproject that the
/// song plays. An edit can then name the master of the subproject too.
pub fn start(doc: &mut Document, in_subproject: bool) {
    let nest = in_subproject.then(|| {
        let ids: Vec<Id> = (0..5).map(|_| doc.new_id()).collect();
        let mut project = doc.project.clone();
        let mut row = crate::model::Part::new(ids[0]);
        row.clips.push(nest_clip(ids[1], ids[2], 0.0, json!("master")));
        project.parts.push(std::sync::Arc::new(row));
        add_nest(&mut project, ids[2], "Verse", Vec::new());
        doc.replace(project).expect("a song with a subproject");
        doc.part_remove(ids[4]).expect("the part Keys");
        NestId(ids[2])
    });
    (0..PARTS).for_each(|_| add(doc, nest));
    doc.checkpoint(ScheduleTime::ZERO, 0.0);
}

fn add(doc: &mut Document, nest: Option<NestId>) {
    let id = doc.part_add(PartOpts { nest, ..PartOpts::default() }).expect("a part");
    let device = doc.new_id();
    let device = serde_json::from_value(json!({ "id": device, "kind": "synth", "name": "synth", "params": {}, "bypass": false })).expect("a device");
    doc.edit(|p| {
        p.part_in(id)?.devices_mut()?.push(device);
        Ok(())
    })
    .expect("a new device");
}

/// Make `edit` on a document that [`start`] made. The document can refuse a
/// route that makes a loop, but not a delete.
///
/// # Errors
///
/// The refusal of a delete.
pub fn make(doc: &mut Document, edit: &Edit) -> anyhow::Result<()> {
    let nest = doc.project.nests.keys().next().copied();
    let ids: Vec<Id> = doc.project.parts.iter().filter(|part| part.nest == nest).map(|part| part.id()).collect();
    let id = |at: usize| ids[at % ids.len()];
    let first_device = |doc: &Document, part: Id| doc.project.part(part)?.devices().first().map(|device| device.id);
    let on_device = |doc: &mut Document, part: Id, change: &dyn Fn(&mut DeviceInst)| {
        first_device(doc, part).map_or(Ok(()), |device| doc.edit(|p| p.device_in(device).map(change)))
    };
    let made = match *edit {
        Edit::Add => {
            add(doc, nest);
            Ok(())
        }
        Edit::Delete(part) if ids.len() < 4 || doc.project.is_root(id(part)) => Ok(()),
        Edit::Delete(part) => return doc.part_remove(id(part)),
        Edit::Group(part, group) => doc.part_set(id(part), PartChange::Parent(group.map(id))).map(drop),
        Edit::Role(part, role) => doc.node_set(id(part), serde_json::from_value(json!({ "role": role })).expect("a patch")),
        Edit::Output(part, to) => doc.part_set(id(part), PartChange::Output(to.map(id))).map(drop),
        Edit::Send(part, to) => {
            let mut sends = doc.project.sends(id(part));
            sends.push(Send { target: id(to), level: 0.0, pre: false });
            doc.part_set(id(part), PartChange::Sends(sends)).map(drop)
        }
        Edit::SideChain(part, source) if id(part) != id(source) => on_device(doc, id(part), &|device| device.sidechain = Some(id(source))),
        Edit::Pair(part, to) if id(part) != id(to) => on_device(doc, id(part), &|device| {
            device.outputs.insert(2, id(to));
        }),
        Edit::SideChain(..) | Edit::Pair(..) => Ok(()),
        Edit::EndStep => {
            doc.checkpoint(ScheduleTime::ZERO, 0.0);
            Ok(())
        }
    };
    drop(made);
    Ok(())
}

/// The group, the output, the sends and the links of the devices of each
/// part, in words.
pub fn routes(project: &Project) -> BTreeMap<Id, String> {
    let of_part = |part: &std::sync::Arc<crate::model::Part>| {
        let id = part.id();
        let sends: Vec<Id> = project.sends(id).iter().map(|send| send.target).collect();
        let devices: Vec<_> = part.devices().iter().map(|device| (device.id, device.sidechain, &device.outputs)).collect();
        (id, format!("{:?} in {:?} into {:?}, sends {sends:?}, devices {devices:?}", part.role(), part.parent, project.output(id)))
    };
    project.all_parts().map(of_part).collect()
}
