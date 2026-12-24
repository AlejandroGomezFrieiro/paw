//! Property test of the routes between parts: no edit leaves a loop.

use std::collections::BTreeMap;

use proptest::prelude::*;

use super::strategies::{Edit, edits, make, start};
use crate::document::Document;
use crate::model::{Id, Project};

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
    fn no_edit_leaves_a_loop_and_undo_gives_the_routes_back(edits in edits(), in_subproject in any::<bool>()) {
        let mut doc = Document::default();
        start(&mut doc, in_subproject);
        let mut states = vec![text(&doc.project)];
        for edit in &edits {
            let before = sends(&doc.project);
            let made = make(&mut doc, edit);
            prop_assert!(made.is_ok(), "a delete works: {:?}", made);
            prop_assert_eq!(doc.project.feeds().find_loop(), None, "{:?}", edit);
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
