use super::*;

fn level(kind: ScopeKind, id: Id) -> ScopeLevel {
    ScopeLevel { kind, id: Some(id), parts: None, from: None, to: None, name: None, clip: None }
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
    crate::model::nest::fixtures::add_nest(&mut project, 10, "Verse", Vec::new());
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

/// Verse (10) plays in the block 2 of the song at beat 0. Its part Keys
/// (12) plays Fill (20) in the block 5.
#[test]
fn a_subproject_entered_directly_is_inside_the_first_block_that_plays_the_one_around_it() {
    use crate::model::nest::fixtures::{add_nest, nest_clip, song};
    let mut project = song(10);
    add_nest(&mut project, 10, "Verse", vec![nest_clip(5, 20, 4.0, serde_json::json!("master"))]);
    add_nest(&mut project, 20, "Fill", Vec::new());
    let entered = |nest, clip| ScopeLevel { clip: Some(clip), ..level(ScopeKind::Nest, nest) };
    let rows: [(&str, Levels, &[Id]); 4] = [
        ("the song", vec![], &[]),
        ("each level", vec![entered(10, 2), entered(20, 5)], &[2, 5]),
        ("directly", vec![entered(20, 5)], &[2, 5]),
        ("through a block of another subproject", vec![entered(20, 2)], &[]),
    ];
    for (what, levels, want) in rows {
        assert_eq!(path_of(&levels, &project), want, "{what}");
    }
}
