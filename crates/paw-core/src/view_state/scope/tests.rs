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
                format!("seat {} window {} group {:?} levels {}", changed.seat, changed.window, changed.group, changed.levels.len())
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
        ("the changes of one turn give one event with the last scope and its innermost group", |s| {
            s.listen("scope.changed", true);
            s.set_scope(1, vec![level(ScopeKind::Region, 7)]);
            s.set_scope(1, bridge_strings());
        }, &["seat 0 window 1 group Some(3) levels 3"]),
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
        }, &["seat 0 window 2 group None levels 0"]),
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
fn each_seat_keeps_the_scopes_of_its_own_windows() {
    let mut states = ViewStates::default();
    states.set_scope(1, bridge_strings());
    states.enter(5);
    assert!(states.scope(1).is_empty(), "window 1 of seat 5 shows the song");
    states.set_scope(1, vec![level(ScopeKind::Nest, 9)]);
    states.enter(0);
    assert_eq!(states.scope(1), bridge_strings().as_slice(), "the scope of the instance");
}

#[test]
fn a_change_of_scope_moves_the_revision_and_the_same_scope_does_not() {
    let mut states = ViewStates::default();
    let start = states.scope_revision();
    states.set_scope(1, bridge_strings());
    let changed = states.scope_revision();
    states.set_scope(1, bridge_strings());
    assert_eq!((start == changed, states.scope_revision()), (false, changed), "a change, then the same scope");
}
