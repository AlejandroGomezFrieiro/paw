use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::model::graph::{PartGraph, Role};
use crate::model::nest::tests::{add_nest, nest_clip};

/// A song: the folder Kit (1) holds Snare (2) and the bus Toms (3), which
/// holds Floor (4). Fader (5) is a VCA. Ballad (6) plays the subproject 10
/// in two blocks, at beat 96 and at beat 32. Lead (7) has a clip of three
/// takes. The subproject 10 holds Keys (12).
fn song() -> Project {
    let mut project = Project::default();
    for (id, parent) in [(1, None), (2, Some(1)), (3, Some(1)), (4, Some(3)), (5, None), (6, None), (7, None)] {
        let mut part = Part::new(id);
        part.parent = parent;
        match id {
            1 => part.graph = Arc::new(PartGraph::default()),
            3 => drop(part.set_role(Role::Bus).expect("a bus")),
            5 => drop(part.set_role(Role::Vca).expect("a VCA")),
            6 => part.clips = vec![nest_clip(61, 10, 96.0, json!("master")), nest_clip(60, 10, 32.0, json!("master"))].into(),
            7 => part.clips = vec![Arc::new(taken_clip(70))].into(),
            _ => {}
        }
        project.parts.push(Arc::new(part));
    }
    add_nest(&mut project, 10, "Bridge", Vec::new());
    project
}

/// A MIDI clip with three takes.
fn taken_clip(id: Id) -> Clip {
    let mut clip: Clip = serde_json::from_value(json!({
        "id": id, "name": "c", "start": 0.0, "length": 4.0, "muted": false, "content": { "kind": "midi", "notes": [] },
    }))
    .expect("a clip");
    clip.new_take("take 1", "take 2");
    clip.new_take("take 1", "take 3");
    clip
}

fn level(kind: ScopeKind, id: Id) -> ScopeLevel {
    ScopeLevel { kind, id: Some(id), parts: None, from: None, to: None, name: None, clip: None }
}

fn fold(kind: ScopeKind, id: Option<Id>, parts: Option<&[Id]>) -> Fold {
    Fold { kind, id, parts: parts.map(<[Id]>::to_vec), from: None, to: None, name: None, closed: Some(true) }
}

/// The view state of one window: its scope, its folds and the open rows.
#[derive(Default)]
struct View {
    levels: Vec<ScopeLevel>,
    folds: Option<WindowFolds>,
    open: OpenRows,
}

impl View {
    fn folded(folds: Vec<Fold>) -> Self {
        Self { folds: Some(WindowFolds { folds, level: None }), ..Self::default() }
    }

    fn inputs<'a>(&'a self, project: &'a Project) -> Inputs<'a> {
        Inputs { project, levels: &self.levels, folds: self.folds.as_ref(), open: &self.open }
    }
}

/// Each row of a map as text: the part, and the lane row under it.
fn rows_text(map: &RowMap) -> Vec<String> {
    map.rows
        .iter()
        .map(|row| match row.kind {
            RowKind::Part => row.part.to_string(),
            RowKind::Source { lane } => format!("{} source {lane}", row.part),
            RowKind::Take { n } => format!("{} take {n}", row.part),
            RowKind::Lane { lane } => format!("{} lane {lane}", row.part),
        })
        .collect()
}

/// Each row is a view state of the window, the rows that the map gives,
/// and the blocks of the parts open in place as (part, from, shift).
#[test]
fn a_row_map_shows_what_each_row_of_the_window_shows() {
    type Case = (&'static str, fn() -> View, &'static [&'static str], &'static [(Id, f64, f64)]);
    let cases: [Case; 9] = [
        ("the song: the VCA after the parts", View::default, &["1", "2", "3", "4", "6", "7", "5"], &[]),
        ("a closed group hides its parts", || View::folded(vec![fold(ScopeKind::Group, Some(3), None)]), &["1", "2", "3", "6", "7", "5"], &[]),
        ("a closed folder hides each depth inside it", || View::folded(vec![fold(ScopeKind::Group, Some(1), None)]), &["1", "6", "7", "5"], &[]),
        (
            "inside a group, a closed group above it hides nothing",
            || View { levels: vec![level(ScopeKind::Group, 3)], ..View::folded(vec![fold(ScopeKind::Group, Some(1), None)]) },
            &["3", "4"],
            &[],
        ),
        (
            "a closed fold of parts keeps its first row",
            || View::folded(vec![fold(ScopeKind::Parts, None, Some(&[4, 2]))]),
            &["1", "2", "3", "6", "7", "5"],
            &[],
        ),
        (
            "a fold of parts that holds the whole scope is open",
            || View { levels: vec![ScopeLevel { parts: Some(vec![2, 4]), ..level(ScopeKind::Parts, 0) }], ..View::folded(vec![fold(ScopeKind::Parts, None, Some(&[2, 4]))]) },
            &["2", "4"],
            &[],
        ),
        (
            "a return row open in place shows its subproject under it, in each block",
            || View { open: OpenRows { in_place: [(6, 10)].into(), ..OpenRows::default() }, ..View::default() },
            &["1", "2", "3", "4", "6", "12", "7", "5"],
            &[(12, 32.0, 32.0), (12, 96.0, 96.0)],
        ),
        (
            "a window inside the subproject shows no row open in place",
            || View { levels: vec![level(ScopeKind::Nest, 10)], open: OpenRows { in_place: [(6, 10)].into(), ..OpenRows::default() }, ..View::default() },
            &["12"],
            &[],
        ),
        (
            "open take lanes give a row for each take",
            || View { open: OpenRows { takes: [7].into(), ..OpenRows::default() }, ..View::default() },
            &["1", "2", "3", "4", "6", "7", "7 take 1", "7 take 2", "7 take 3", "5"],
            &[],
        ),
    ];
    let project = song();
    for (name, view, rows, places) in cases {
        let view = view();
        let map = build(&view.inputs(&project));
        let blocks: Vec<(Id, f64, f64)> = map.places.iter().map(|place| (place.part, place.from, place.shift)).collect();
        assert_eq!((rows_text(&map), blocks), (rows.iter().map(|row| (*row).to_owned()).collect(), places.to_vec()), "{name}");
        assert_eq!(map.master, Some(project.master.id()), "{name}: the master after the rows");
    }
}

#[test]
fn a_window_inside_a_block_counts_from_the_song_beat_where_the_block_starts() {
    let project = song();
    let view = View { levels: vec![ScopeLevel { clip: Some(60), ..level(ScopeKind::Nest, 10) }], ..View::default() };
    let time = build(&view.inputs(&project)).time;
    assert_eq!((time.clip, time.origin, time.folds), (None, 32.0, false));
}

/// A part of `project` changed by `change`, as an edit makes it: a new `Arc`.
fn edit(project: &mut Project, id: Id, change: impl FnOnce(&mut Part)) {
    let at = project.parts.iter().position(|part| part.id() == id).expect("the part");
    change(Arc::make_mut(&mut project.parts[at]));
}

/// Each row is a change after a first read, and whether the next read
/// builds the map again. Ballad (6) is open in place and Lead (7) shows
/// its take lanes.
#[test]
fn the_map_is_built_again_only_when_its_inputs_change() {
    type Change = fn(&mut Project, &mut View, &mut u64);
    let cases: [(&str, Change, bool); 8] = [
        ("nothing", |_, _, _| {}, false),
        ("an edit of a clip of a plain part", |p, _, _| edit(p, 2, |part| part.clips = vec![Arc::new(taken_clip(20))].into()), false),
        ("a new name of a part", |p, _, _| edit(p, 4, |part| part.name = "Low".into()), false),
        ("a closed fold", |_, v, revision| {
            v.folds = Some(WindowFolds { folds: vec![fold(ScopeKind::Group, Some(1), None)], level: None });
            *revision += 1;
        }, true),
        ("a part that goes into another group", |p, _, _| edit(p, 2, |part| part.parent = Some(3)), true),
        ("an edit of the return row open in place", |p, _, _| edit(p, 6, |part| part.clips = Vec::new().into()), true),
        ("an edit of a part that shows its take lanes", |p, _, _| edit(p, 7, |part| part.name = "Solo".into()), true),
        ("a new part", |p, _, _| p.parts.push(Arc::new(Part::new(8))), true),
    ];
    for (name, change, built) in cases {
        let mut project = song();
        let mut view = View { open: OpenRows { in_place: [(6, 10)].into(), takes: [7].into(), ..OpenRows::default() }, ..View::default() };
        let mut revision = 1;
        let mut maps = RowMaps::default();
        assert!(maps.read(0, 1, revision, &view.inputs(&project)).built, "{name}: the first read builds");
        change(&mut project, &mut view, &mut revision);
        assert_eq!(maps.read(0, 1, revision, &view.inputs(&project)).built, built, "{name}");
        assert!(!maps.read(0, 1, revision, &view.inputs(&project)).built, "{name}: a read after it keeps the map");
    }
}

#[test]
fn each_seat_keeps_the_map_of_its_own_window() {
    let project = song();
    let view = View::default();
    let mut maps = RowMaps::default();
    let reads: Vec<bool> = [(0, 1), (1, 1), (0, 1), (0, 2), (1, 1)].iter().map(|&(seat, window)| maps.read(seat, window, 1, &view.inputs(&project)).built).collect();
    assert_eq!(reads, [true, true, false, true, false], "a seat or a window that reads first builds; a read again keeps its map");
    maps.close(1);
    assert!(maps.read(1, 1, 1, &view.inputs(&project)).built, "a seat that closed forgets its maps");
}
