//! Property test of the routes between parts: no edit leaves a loop.

use std::collections::BTreeMap;

use paw_types::schedule::ScheduleTime;
use proptest::collection::vec;
use proptest::prelude::*;
use serde_json::json;

use crate::document::{Document, PartChange, PartOpts};
use crate::model::{Id, Project, Send};

const PARTS: usize = 6;

/// An edit of the parts by their place in the project.
#[derive(Clone, Debug)]
enum Edit {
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
        1 => (part(), part()).prop_map(|(part, source)| Edit::SideChain(part, source)),
        1 => (part(), part()).prop_map(|(part, to)| Edit::Pair(part, to)),
        2 => Just(Edit::EndStep),
    ]
}

fn add(doc: &mut Document) {
    let id = doc.part_add(PartOpts::default()).expect("a part");
    let device = doc.new_id();
    let device = serde_json::from_value(json!({ "id": device, "kind": "synth", "name": "synth", "params": {}, "bypass": false })).expect("a device");
    doc.edit(|p| {
        p.part_in(id)?.devices_mut()?.push(device);
        Ok(())
    })
    .expect("a new device");
}

/// Make `edit`. The document can refuse a route that makes a loop, but not a
/// delete.
fn make(doc: &mut Document, edit: &Edit) -> Result<(), TestCaseError> {
    let ids: Vec<Id> = doc.project.parts.iter().map(|part| part.id()).collect();
    let id = |at: usize| ids[at % ids.len()];
    let link_device = |doc: &mut Document, part: Id, change: &dyn Fn(&mut crate::model::DeviceInst)| {
        let device = doc.project.part(part).and_then(|part| part.devices().first().map(|device| device.id));
        device.map_or(Ok(()), |device| doc.edit(|p| p.device_in(device).map(change)))
    };
    let made = match *edit {
        Edit::Add => {
            add(doc);
            Ok(())
        }
        Edit::Delete(_) if ids.len() < 3 => Ok(()),
        Edit::Delete(part) => {
            let deleted = doc.part_remove(id(part));
            prop_assert!(deleted.is_ok(), "{:?}", deleted);
            Ok(())
        }
        Edit::Group(part, group) => doc.part_set(id(part), PartChange::Parent(group.map(id))).map(drop),
        Edit::Role(part, role) => doc.node_set(id(part), serde_json::from_value(json!({ "role": role })).expect("a patch")),
        Edit::Output(part, to) => doc.part_set(id(part), PartChange::Output(to.map(id))).map(drop),
        Edit::Send(part, to) => {
            let mut sends = doc.project.sends(id(part));
            sends.push(Send { target: id(to), level: 0.0, pre: false });
            doc.part_set(id(part), PartChange::Sends(sends)).map(drop)
        }
        Edit::SideChain(part, source) if id(part) != id(source) => link_device(doc, id(part), &|device| device.sidechain = Some(id(source))),
        Edit::Pair(part, to) if id(part) != id(to) => link_device(doc, id(part), &|device| {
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

/// The targets of the sends of each part.
fn sends(project: &Project) -> BTreeMap<Id, Vec<Id>> {
    project.parts.iter().map(|part| (part.id(), project.sends(part.id()).iter().map(|send| send.target).collect())).collect()
}

/// The project as a file has it.
fn text(project: &Project) -> String {
    serde_json::to_string(project).expect("a project")
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    /// After each edit, no part feeds itself, and the sends that the edit
    /// does not name are there. The undo of each step gives the project
    /// before it, and the redo the project after it.
    #[test]
    fn no_edit_leaves_a_loop_and_undo_gives_the_routes_back(edits in vec(edit(), 1..40)) {
        let mut doc = Document::default();
        (0..PARTS).for_each(|_| add(&mut doc));
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let mut states = vec![text(&doc.project)];
        for edit in edits.iter().chain([&Edit::EndStep]) {
            let before = sends(&doc.project);
            make(&mut doc, edit)?;
            prop_assert_eq!(doc.project.found_loop(), None, "{:?}", edit);
            if !matches!(edit, Edit::Send(..) | Edit::Role(..)) {
                let now = sends(&doc.project);
                for (part, had) in before.iter().filter(|(part, _)| now.contains_key(part)) {
                    let kept: Vec<Id> = had.iter().copied().filter(|to| now.contains_key(to)).collect();
                    prop_assert_eq!(&now[part], &kept, "{:?}: the sends of {}", edit, part);
                }
            }
            if matches!(edit, Edit::EndStep) && states.last() != Some(&text(&doc.project)) {
                states.push(text(&doc.project));
            }
        }
        for state in states.iter().rev().skip(1) {
            while text(&doc.project) != *state {
                prop_assert!(doc.undo(), "an undo of each step");
            }
        }
        for state in &states[1..] {
            while text(&doc.project) != *state {
                prop_assert!(doc.redo(), "a redo of each step");
            }
        }
    }
}
