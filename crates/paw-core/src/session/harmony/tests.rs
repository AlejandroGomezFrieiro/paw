use std::sync::Arc;

use super::*;
use crate::model::{Part, Project};

fn project(parts: Vec<Part>) -> Project {
    let mut project = Project::default();
    project.parts.extend(parts.into_iter().map(Arc::new));
    project
}

fn heard(project: &Project) -> Option<Vec<Id>> {
    heard_parts(project).map(|set| {
        let mut ids: Vec<Id> = set.into_iter().collect();
        ids.sort_unstable();
        ids
    })
}

#[test]
fn no_solo_leaves_every_part_audible() {
    assert_eq!(heard(&project(vec![Part::new(1), Part::new(2)])), None);
}

#[test]
fn a_solo_on_a_part_keeps_it_and_the_parts_that_play_into_it() {
    let mut p = project(vec![Part::new(1).with_solo(true), Part::new(2), Part::new(3), Part::new(4)]);
    p.set_output(2, Some(1));
    p.set_output(3, Some(2));
    assert_eq!(heard(&p), Some(vec![1, 2, 3]), "the child, and the child of the child, with the soloed part");
}

#[test]
fn a_cycle_of_outputs_that_does_not_reach_the_solo_ends_and_stays_silent() {
    let mut p = project(vec![Part::new(1).with_solo(true), Part::new(2), Part::new(3)]);
    p.set_output(2, Some(3));
    p.set_output(3, Some(2));
    assert_eq!(heard(&p), Some(vec![1]));
}
