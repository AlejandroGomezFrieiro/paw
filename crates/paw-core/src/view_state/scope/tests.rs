use super::super::ViewStates;
use super::*;
use crate::events::KernelEvent;

fn level(kind: ScopeKind, id: Id) -> ScopeLevel {
    ScopeLevel { kind, id: Some(id), parts: None, from: None, to: None, name: None, clip: None }
}

fn bridge_strings() -> Levels {
    vec![level(ScopeKind::Region, 7), level(ScopeKind::Group, 3), level(ScopeKind::Part, 4)]
}

fn told(events: &[KernelEvent]) -> Vec<String> {
    events
        .iter()
        .map(|event| match event {
            KernelEvent::ScopeChanged(changed) => {
                format!("seat {} window {} levels {}", changed.seat, changed.window, changed.levels.len())
            }
            other => format!("{other:?}"),
        })
        .collect()
}

/// Each row is the work of one turn, and the `scope.changed` events that
/// the turn gives. A second take after a row gives nothing.
#[test]
fn each_turn_of_scope_changes_gives_the_events_its_listeners_hear() {
    type Turn = fn(&mut ViewStates);
    let rows: [(&str, Turn, &[&str]); 7] = [
        ("no listener: no event", |s| {
            s.set_scope(1, bridge_strings());
        }, &[]),
        ("the changes of one turn give one event with the last scope", |s| {
            s.listen("scope.changed", true);
            s.set_scope(1, vec![level(ScopeKind::Region, 7)]);
            s.set_scope(1, bridge_strings());
        }, &["seat 0 window 1 levels 3"]),
        ("a window back at the scope of the start of the turn", |s| {
            s.listen("scope.changed", true);
            s.set_scope(1, bridge_strings());
            s.take_events();
            s.set_scope(1, Levels::new());
            s.set_scope(1, bridge_strings());
        }, &[]),
        ("back to the song", |s| {
            s.listen("scope.*", true);
            s.set_scope(2, bridge_strings());
            s.take_events();
            s.set_scope(2, Levels::new());
        }, &["seat 0 window 2 levels 0"]),
        ("a window that starts with a scope", |s| {
            s.listen("scope.changed", true);
            s.start_scope(3, bridge_strings());
        }, &[]),
        ("another project forgets the scopes", |s| {
            s.listen("scope.changed", true);
            s.set_scope(1, bridge_strings());
            s.project_loaded();
        }, &[]),
        ("a listener of every event hears no scope", |s| {
            s.listen("*", true);
            s.set_scope(1, bridge_strings());
        }, &[]),
    ];
    for (what, turn, want) in rows {
        let mut states = ViewStates::default();
        turn(&mut states);
        assert_eq!(told(&states.take_events()), want, "{what}");
        assert!(states.take_events().is_empty(), "{what}: told once");
    }
}

#[test]
fn a_new_seat_starts_with_the_scopes_of_the_instance_and_keeps_its_own() {
    let mut states = ViewStates::default();
    states.listen("scope.changed", true);
    states.set_scope(1, bridge_strings());
    states.take_events();
    states.enter(5);
    assert_eq!(states.scope(1), bridge_strings().as_slice(), "window 1 of seat 5 is a copy of the window of the instance");
    assert!(states.take_events().is_empty(), "the copy is no change");
    states.set_scope(1, vec![level(ScopeKind::Nest, 9)]);
    states.enter(0);
    assert_eq!(states.scope(1), bridge_strings().as_slice(), "the scope of the instance");
}

#[test]
fn the_group_of_an_event_is_the_innermost_group_that_exists() {
    let outer_and_inner = vec![level(ScopeKind::Group, 2), level(ScopeKind::Group, 3), level(ScopeKind::Part, 4)];
    let rows: [(&str, &[Id], Option<Id>); 3] = [
        ("both groups exist", &[2, 3, 4], Some(3)),
        ("the inner group is gone", &[2, 4], Some(2)),
        ("no group exists", &[4], None),
    ];
    for (what, parts, want) in rows {
        let mut changed = ScopeChanged::of(0, 1, outer_and_inner.clone());
        changed.find_group(|id| parts.contains(&id));
        assert_eq!(changed.group, want, "{what}");
    }
}

#[test]
fn the_revision_moves_only_when_a_scope_changes() {
    let mut states = ViewStates::default();
    let start = states.scope_revision();
    states.set_scope(1, bridge_strings());
    let changed = states.scope_revision();
    assert_ne!(changed, start, "a change of scope");
    states.set_scope(1, bridge_strings());
    assert_eq!(states.scope_revision(), changed, "the same scope again");
}

/// A song of groups: the folder Kit (1) holds Snare (2) and the bus Toms
/// (3), which holds Floor (4). Bass (5) is a strip, so Lead (6), whose
/// parent it is, is in no group. The subproject 10 holds Keys (12).
fn grouped_song() -> Project {
    use std::sync::Arc;

    use crate::model::Part;
    use crate::model::graph::PartGraph;
    let mut project = Project::default();
    for (id, parent) in [(1, None), (2, Some(1)), (3, Some(1)), (4, Some(3)), (5, None), (6, Some(5))] {
        let mut part = Part::new(id);
        part.parent = parent;
        if id == 1 {
            part.graph = Arc::new(PartGraph::default());
        }
        if id == 3 {
            part.set_role(Role::Bus).expect("a bus");
        }
        project.parts.push(Arc::new(part));
    }
    crate::model::nest::tests::add_nest(&mut project, 10, "Verse", Vec::new());
    project
}

fn listed(kind: ScopeKind, parts: &[Id]) -> ScopeLevel {
    ScopeLevel { parts: Some(parts.to_vec()), ..level(kind, 0) }
}

/// Each row is a scope, outermost first, and the parts that it shows.
#[test]
fn a_scope_shows_the_parts_of_its_place_that_each_level_inside_holds() {
    let all = [1, 2, 3, 4, 5, 6];
    let range = ScopeLevel { id: None, ..level(ScopeKind::Range, 0) };
    let rows: [(&str, Levels, &[Id]); 16] = [
        ("the song", vec![], &all),
        ("a folder and each depth of its groups", vec![level(ScopeKind::Group, 1)], &[1, 2, 3, 4]),
        ("a bus", vec![level(ScopeKind::Group, 3)], &[3, 4]),
        ("a strip is no group", vec![level(ScopeKind::Group, 5)], &all),
        ("a group that is gone", vec![level(ScopeKind::Group, 99)], &all),
        ("a part", vec![level(ScopeKind::Part, 2)], &[2]),
        ("a part that is gone", vec![level(ScopeKind::Part, 99)], &all),
        ("a list of parts", vec![listed(ScopeKind::Parts, &[5, 2])], &[2, 5]),
        ("a region", vec![level(ScopeKind::Region, 7)], &all),
        ("a range of time", vec![range], &all),
        ("a block", vec![listed(ScopeKind::Range, &[6, 4])], &[4, 6]),
        ("a part outside its group", vec![level(ScopeKind::Group, 1), level(ScopeKind::Part, 5)], &[]),
        ("a subproject under a group", vec![level(ScopeKind::Group, 1), level(ScopeKind::Nest, 10)], &[12]),
        ("a part of the song in a subproject", vec![level(ScopeKind::Nest, 10), level(ScopeKind::Part, 2)], &[]),
        ("a subproject that is gone", vec![level(ScopeKind::Nest, 99)], &all),
        ("a group above a subproject that is gone", vec![level(ScopeKind::Group, 1), level(ScopeKind::Nest, 99)], &[1, 2, 3, 4]),
    ];
    let project = grouped_song();
    for (what, levels, want) in rows {
        assert_eq!(parts_of(&levels, &project), want, "{what}");
    }
}
