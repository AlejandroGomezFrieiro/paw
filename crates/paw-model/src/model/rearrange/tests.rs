use super::*;
use crate::model::Shape;

/// A row of a table: its name, the plan, and what it gives.
type Row<'a, T> = (&'a str, Plan, T);
type Points<'a> = &'a [(f64, f64)];
type Places<'a> = &'a [(Id, f64, f64)];

fn plan(from: f64, to: f64, pieces: &[(f64, f64)]) -> Plan {
    Plan::new(from, to, pieces.iter().map(|&(from, to)| Piece { from, to }).collect()).expect("a valid plan")
}

/// The sections of the examples: A 0 to 8, B 8 to 16, C 16 to 24, D 24
/// to 32.
fn move_c_before_b() -> Plan {
    plan(8.0, 24.0, &[(16.0, 24.0), (8.0, 16.0)])
}

fn repeat_b() -> Plan {
    plan(8.0, 16.0, &[(8.0, 16.0), (8.0, 16.0)])
}

fn delete_b() -> Plan {
    plan(8.0, 16.0, &[])
}

fn copy_a_before_d() -> Plan {
    plan(24.0, 24.0, &[(0.0, 8.0)])
}

fn region(id: Id, beat: f64, length: f64, name: &str) -> Region {
    Region { id, beat, length, name: Some(name.into()), color: None, key: None }
}

fn keys(changes: &[(f64, &str)]) -> Vec<KeyChange> {
    changes.iter().map(|&(beat, key)| KeyChange { beat, key: key.into() }).collect()
}

#[test]
fn a_key_change_starts_each_piece_and_the_key_after_the_plan_stays() {
    let song = keys(&[(16.0, "A minor"), (24.0, "C major")]);
    let rows: [Row<&[(f64, &str)]>; 4] = [
        ("move", move_c_before_b(), &[(8.0, "A minor"), (16.0, "C major")]),
        ("repeat", plan(16.0, 24.0, &[(16.0, 24.0), (16.0, 24.0)]), &[(16.0, "A minor"), (32.0, "C major")]),
        ("delete", plan(16.0, 24.0, &[]), &[]),
        ("copy", copy_a_before_d(), &[(16.0, "A minor"), (24.0, "C major")]),
    ];
    let first = "C major".to_owned();
    for (name, plan, want) in rows {
        let got = rearrange_held(&song, Some(&first), &plan);
        assert_eq!(got, keys(want), "{name}");
    }
}

/// The stretch of a refusal for no key: its start, and its end if any.
type NoKey = Option<(f64, Option<f64>)>;

#[test]
fn a_stretch_with_no_key_that_would_take_one_stops_the_plan() {
    let song = keys(&[(16.0, "A minor"), (24.0, "C major")]);
    let rows: [Row<(Option<&str>, NoKey)>; 4] = [
        ("bars 1 to 4 after bar 8", plan(0.0, 32.0, &[(16.0, 32.0), (0.0, 16.0)]), (None, Some((0.0, Some(16.0))))),
        ("the same with a key of the song", plan(0.0, 32.0, &[(16.0, 32.0), (0.0, 16.0)]), (Some("C major"), None)),
        ("a move that keeps bars 1 to 4 first", plan(16.0, 32.0, &[(24.0, 32.0), (16.0, 24.0)]), (None, None)),
        ("a copy of bar 5 to the start", plan(0.0, 0.0, &[(16.0, 20.0)]), (None, Some((0.0, Some(16.0))))),
    ];
    for (name, plan, (key, want)) in rows {
        let markings = Markings { key_changes: song.clone(), ..Markings::default() };
        let got = match markings.refusal(&plan, key.map(str::to_owned).as_ref()) {
            Ok(()) => None,
            Err(Refusal::NoKey { from, to }) => Some((from, to)),
            Err(other) => panic!("{name}: {other}"),
        };
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn a_clip_is_cut_only_where_the_time_changes() {
    let rows: [Row<&[f64]>; 5] = [
        ("move", move_c_before_b(), &[8.0, 16.0, 24.0]),
        ("repeat in place", repeat_b(), &[8.0, 16.0]),
        ("delete", delete_b(), &[8.0, 16.0]),
        ("a copy put at 24: the time goes on at 16", copy_a_before_d(), &[24.0]),
        ("a cut of beats 16 to 20: the ends of the plan go on", plan(8.0, 24.0, &[(8.0, 16.0), (20.0, 24.0)]), &[16.0, 20.0]),
    ];
    for (name, plan, want) in rows {
        assert_eq!(plan.cuts(), want, "{name}");
    }
}

/// The song of the review: the bridge C is 78 bpm in 6/8 and A minor,
/// two bars of 6/8, between sections of 100 bpm in 4/4 and C major.
fn song_with_a_bridge() -> Project {
    let mut p = Project { tempo: 100.0, key: Some("C major".into()), ..Project::default() };
    p.tempo_changes = vec![TempoChange { beat: 16.0, bpm: 78.0, ramp: false }, TempoChange { beat: 22.0, bpm: 100.0, ramp: false }];
    p.sig_changes = vec![SigChange { beat: 16.0, num: 6, den: 8 }, SigChange { beat: 22.0, num: 4, den: 4 }];
    p.markings.key_changes = keys(&[(16.0, "A minor"), (22.0, "C major")]);
    p.markings.regions = vec![region(1, 8.0, 8.0, "Breakdown"), region(2, 16.0, 6.0, "Bridge"), region(3, 0.0, 30.0, "Song")];
    p.markings.marks = vec![Mark { seconds: Some(10.2), ..Mark::new(1, 17.0) }, Mark::new(2, 26.0)];
    p.refresh_tempo();
    p
}

#[test]
fn the_bridge_brings_its_tempo_meter_key_and_region_to_its_new_place() {
    let mut p = song_with_a_bridge();

    let carried = p.rearrange_time(&plan(8.0, 22.0, &[(16.0, 22.0), (8.0, 16.0)])).expect("no region is cut");

    let tempos: Vec<(f64, f64)> = p.tempo_points().iter().map(|t| (t.beat, t.bpm)).collect();
    assert_eq!(tempos, [(0.0, 100.0), (8.0, 78.0), (14.0, 100.0)]);
    let sigs: Vec<(f64, u32, u32)> = p.sig_points().iter().map(|s| (s.beat, s.num, s.den)).collect();
    assert_eq!(sigs, [(0.0, 4, 4), (8.0, 6, 8), (14.0, 4, 4)]);
    assert_eq!(p.markings.key_changes, keys(&[(8.0, "A minor"), (14.0, "C major")]));
    let regions: Vec<(Id, f64, f64)> = p.markings.regions.iter().map(|r| (r.id, r.beat, r.length)).collect();
    assert_eq!(regions, [(1, 14.0, 8.0), (2, 8.0, 6.0), (3, 0.0, 30.0)], "the regions move with their pieces, and Song holds them");
    let bridge = Carried { marks: 1, regions: 1, tempo: Some(78.0), meter: Some((6, 8)), key: Some("A minor".into()) };
    let breakdown = Carried { marks: 0, regions: 1, tempo: None, meter: None, key: None };
    assert_eq!(carried, [bridge, breakdown]);
    let held = &p.markings.marks[0];
    assert_eq!(held.beat, 9.0);
    assert!((held.seconds.unwrap() - p.tempo_map().seconds(9.0)).abs() < 1e-9, "a held mark gets the time of its new beat");
}

#[test]
fn a_piece_that_is_not_whole_bars_long_makes_a_bar_start_at_its_end() {
    let rows: [(&str, Plan, &[f64]); 2] = [
        ("whole bars", plan(8.0, 48.0, &[(8.0, 40.0)]), &[0.0]),
        ("9 bars and 2 beats", plan(8.0, 48.0, &[(10.0, 48.0)]), &[0.0, 46.0]),
    ];
    for (name, plan, want) in rows {
        let mut p = Project::default();
        p.rearrange_time(&plan).expect("no region");
        let sigs: Vec<f64> = p.sig_points().iter().map(|s| s.beat).collect();
        assert_eq!(sigs, want, "{name}");
    }
}

/// A mark's id, beat, and whether it has a letter.
type MarkPlace = (Id, f64, bool);

#[test]
fn a_mark_moves_with_its_piece_and_a_copy_has_no_letter() {
    let letter = |c: &str| Some(crate::model::marks::Letter::try_from(c.to_owned()).unwrap());
    let marks = vec![Mark { letter: letter("a"), ..Mark::new(1, 2.0) }, Mark::new(2, 10.0), Mark::new(3, 20.0), Mark::new(4, 28.0)];
    let rows: [Row<&[MarkPlace]>; 4] = [
        ("move", move_c_before_b(), &[(1, 2.0, true), (2, 18.0, false), (3, 12.0, false), (4, 28.0, false)]),
        ("repeat", repeat_b(), &[(1, 2.0, true), (2, 10.0, false), (3, 28.0, false), (4, 36.0, false), (5, 18.0, false)]),
        ("delete", delete_b(), &[(1, 2.0, true), (3, 12.0, false), (4, 20.0, false)]),
        ("copy", copy_a_before_d(), &[(1, 2.0, true), (2, 10.0, false), (3, 20.0, false), (4, 36.0, false), (5, 26.0, false)]),
    ];
    for (name, plan, want) in rows {
        let markings = Markings { marks: marks.clone(), ..Markings::default() };
        let (got, _) = markings.rearranged(&plan, None).expect("no region");
        let got: Vec<(Id, f64, bool)> = got.marks.iter().map(|m| (m.id, m.beat, m.letter.is_some())).collect();
        assert_eq!(got, want, "{name}");
    }
}

/// The two marks of a span that name each other, as a list of marks.
fn span(first: Id, start: f64, end: f64) -> [Mark; 2] {
    [Mark { pair: Some(first + 1), ..Mark::new(first, start) }, Mark { pair: Some(first), ..Mark::new(first + 1, end) }]
}

/// The first and the last beat of each span of two marks.
fn spans(markings: &Markings) -> Vec<(f64, f64)> {
    markings.pairs().iter().map(|&(first, last)| (markings.marks[first].beat, markings.marks[last].beat)).collect()
}

#[test]
fn the_two_marks_of_a_span_stay_together_and_an_end_that_goes_goes_to_the_cut() {
    let rows: [Row<&[(f64, f64)]>; 9] = [
        ("it is whole in the time that moves", move_c_before_b(), &[(16.0, 24.0)]),
        ("it is copied as a span of its own", repeat_b(), &[(8.0, 16.0), (16.0, 24.0)]),
        ("a copy with no end of it leaves it", copy_a_before_d(), &[(8.0, 16.0)]),
        ("it is all in the time that goes", delete_b(), &[]),
        ("its start goes", plan(4.0, 12.0, &[]), &[(4.0, 8.0)]),
        ("its end goes", plan(12.0, 20.0, &[]), &[(8.0, 12.0)]),
        ("beats inside it go", plan(10.0, 12.0, &[]), &[(8.0, 14.0)]),
        ("beats come inside it", plan(10.0, 10.0, &[(0.0, 4.0)]), &[(8.0, 20.0)]),
        ("the longer of its two stretches", plan(8.0, 24.0, &[(8.0, 10.0), (16.0, 24.0), (10.0, 16.0)]), &[(18.0, 24.0)]),
    ];
    for (name, plan, want) in rows {
        let markings = Markings { marks: span(1, 8.0, 16.0).to_vec(), ..Markings::default() };
        let (got, _) = markings.rearranged(&plan, None).expect("a mark stops no plan");
        assert_eq!(spans(&got), want, "{name}");
        assert_eq!(got.marks.len(), 2 * want.len(), "{name}: no end is alone");
    }
}

#[test]
fn a_region_moves_with_its_piece_a_parent_changes_its_length_and_a_cut_one_stops_the_plan() {
    let regions = vec![region(1, 8.0, 8.0, "B"), region(2, 10.0, 2.0, "B inner"), region(3, 0.0, 32.0, "Song"), region(4, 24.0, 8.0, "D")];
    let rows: [Row<Result<Places, (&str, f64)>>; 6] = [
        ("move", move_c_before_b(), Ok(&[(1, 16.0, 8.0), (2, 18.0, 2.0), (3, 0.0, 32.0), (4, 24.0, 8.0)])),
        ("repeat the last section: Song grows, D stays", plan(32.0, 32.0, &[(24.0, 32.0)]), Ok(&[(1, 8.0, 8.0), (2, 10.0, 2.0), (3, 0.0, 40.0), (4, 24.0, 8.0), (5, 32.0, 8.0)])),
        ("repeat", repeat_b(), Ok(&[(1, 8.0, 8.0), (2, 10.0, 2.0), (3, 0.0, 40.0), (4, 32.0, 8.0), (5, 16.0, 8.0), (6, 18.0, 2.0)])),
        ("delete", delete_b(), Ok(&[(3, 0.0, 24.0), (4, 16.0, 8.0)])),
        ("copy", copy_a_before_d(), Ok(&[(1, 8.0, 8.0), (2, 10.0, 2.0), (3, 0.0, 40.0), (4, 32.0, 8.0)])),
        ("cut", plan(8.0, 11.0, &[]), Err(("B inner", 11.0))),
    ];
    for (name, plan, want) in rows {
        let markings = Markings { regions: regions.clone(), ..Markings::default() };
        let got = markings.rearranged(&plan, None);
        let got = got.map(|(m, _)| m.regions.iter().map(|r| (r.id, r.beat, r.length)).collect::<Vec<_>>());
        let got = got.as_ref().map(Vec::as_slice).map_err(|refusal| match refusal {
            Refusal::CutRegion { region, edge } => (region.name.as_deref().unwrap_or_default(), *edge),
            Refusal::NoKey { .. } => panic!("{name}: no key change, so no key refusal"),
        });
        assert_eq!(got, want, "{name}");
    }
}

#[test]
fn a_region_that_a_move_cuts_loses_the_beats_that_leave_and_gets_those_that_land_inside() {
    let later = |taken: (f64, f64), place: f64| plan(taken.0, place, &[(taken.1, place), taken]).taking(Piece { from: taken.0, to: taken.1 });
    let earlier = |taken: (f64, f64), place: f64| plan(place, taken.1, &[taken, (place, taken.0)]).taking(Piece { from: taken.0, to: taken.1 });
    let rows = [
        ("beats leave its start", later((4.0, 10.0), 16.0), (8.0, 12.0), (4.0, 6.0)),
        ("beats leave its middle", later((4.0, 8.0), 16.0), (2.0, 12.0), (2.0, 8.0)),
        ("beats leave its end", later((4.0, 8.0), 16.0), (0.0, 6.0), (0.0, 4.0)),
        ("beats land inside", later((4.0, 8.0), 16.0), (12.0, 20.0), (8.0, 20.0)),
        ("some leave and all land inside", later((4.0, 10.0), 16.0), (8.0, 20.0), (4.0, 20.0)),
        ("beats land inside from later", earlier((16.0, 24.0), 8.0), (4.0, 10.0), (4.0, 18.0)),
        ("beats leave its end to earlier", earlier((16.0, 24.0), 8.0), (12.0, 20.0), (20.0, 24.0)),
        ("it is whole in the beats", later((4.0, 10.0), 16.0), (4.0, 6.0), (10.0, 12.0)),
        ("it holds them and their place", later((4.0, 10.0), 16.0), (4.0, 16.0), (4.0, 16.0)),
        ("it is after their place", later((4.0, 10.0), 16.0), (16.0, 20.0), (16.0, 20.0)),
    ];
    for (name, plan, (start, end), want) in rows {
        let markings = Markings { regions: vec![region(1, start, end - start, "R")], ..Markings::default() };
        let (got, _) = markings.rearranged(&plan.expect(name), None).expect(name);
        let got: Vec<(f64, f64)> = got.regions.iter().map(|r| (r.beat, r.beat + r.length)).collect();
        assert_eq!(got, [want], "{name}");
    }
    let error = delete_b().taking(Piece { from: 8.0, to: 16.0 }).expect_err("a delete moves nothing");
    assert_eq!(error.to_string(), "a move takes one of two spans that change places, not beats 8 to 16");
}

fn lane(points: &[(f64, f64)]) -> Lane {
    Lane { points: points.to_vec(), ..Lane::new(1, crate::model::LaneBase::Curve) }
}

#[test]
fn a_lane_takes_its_values_at_the_piece_edges_and_keeps_only_the_points_that_change_something() {
    let ramp = [(0.0, -60.0), (16.0, 0.0), (24.0, -6.0)];
    let rows: [Row<(Points, Points)>; 5] = [
        ("move", move_c_before_b(), (&ramp, &[(0.0, -60.0), (8.0, -30.0), (8.0, 0.0), (16.0, -6.0), (16.0, -30.0), (24.0, 0.0), (24.0, -6.0)])),
        ("a jump at an edge", move_c_before_b(), (&[(8.0, 300.0), (16.0, 3000.0)], &[(8.0, 300.0), (8.0, 3000.0), (16.0, 3000.0), (16.0, 300.0), (24.0, 3000.0)])),
        ("repeat", plan(16.0, 24.0, &[(16.0, 24.0), (16.0, 24.0)]), (&ramp, &[(0.0, -60.0), (16.0, 0.0), (24.0, -6.0), (24.0, 0.0), (32.0, -6.0)])),
        ("delete", delete_b(), (&ramp, &[(0.0, -60.0), (8.0, -30.0), (8.0, 0.0), (16.0, -6.0)])),
        ("the move and its reverse", move_c_before_b(), (&ramp, &ramp)),
    ];
    for (name, plan, (points, want)) in rows {
        let mut lane = lane(points);
        lane.rearrange(&plan);
        if name == "the move and its reverse" {
            lane.rearrange(&plan);
        }
        assert_eq!(lane.points, want, "{name}");
    }
}

#[test]
fn a_shape_goes_with_the_point_that_it_leaves() {
    let mut lane = lane(&[(0.0, 0.0), (10.0, 1.0), (12.0, 0.0)]);
    lane.shapes = vec![Segment { beat: 10.0, shape: Shape::Hold, tension: 0.0 }];

    lane.rearrange(&plan(8.0, 16.0, &[(9.0, 16.0)]));

    assert_eq!(lane.points.iter().map(|p| p.0).collect::<Vec<_>>(), [0.0, 8.0, 8.0, 9.0, 11.0]);
    assert_eq!(lane.shapes.iter().map(|s| s.beat).collect::<Vec<_>>(), [9.0]);
}

#[test]
fn a_plan_that_is_not_a_plan_is_refused_with_its_fault() {
    let rows: [((f64, f64), Points, &str); 4] = [
        ((8.0, 4.0), &[], "a rearrange goes from a beat to a later beat, not from 8 to 4"),
        ((0.0, 4.0), &[(2.0, 2.0)], "a piece of a rearrange goes from a beat to a later beat, not from 2 to 2"),
        ((f64::NAN, 4.0), &[], "a rearrange goes from a beat to a later beat, not from NaN to 4"),
        ((4.0, 4.0), &[], "the rearrange changes nothing: it has no pieces and no time to delete"),
    ];
    for ((from, to), pieces, want) in rows {
        let pieces = pieces.iter().map(|&(from, to)| Piece { from, to }).collect();
        let Err(error) = Plan::new(from, to, pieces) else { panic!("{from} to {to} is a plan") };
        assert_eq!(error.to_string(), want);
    }
}

#[test]
fn a_nest_with_its_own_tempo_moves_it_with_its_piece() {
    let mut nest: Nest = serde_json::from_value(serde_json::json!({ "id": 5, "name": "N", "length": 32.0, "master": 6 })).unwrap();
    nest.tempo = NestTempo::Own { points: vec![TempoChange { beat: 0.0, bpm: 120.0, ramp: false }, TempoChange { beat: 16.0, bpm: 90.0, ramp: false }] };

    let carried = nest.rearrange(&move_c_before_b()).expect("no region");

    let NestTempo::Own { points } = &nest.tempo else { panic!("the nest keeps its own tempo") };
    let got: Vec<(f64, f64)> = points.iter().map(|p| (p.beat, p.bpm)).collect();
    assert_eq!(got, [(0.0, 120.0), (8.0, 90.0), (16.0, 120.0), (24.0, 90.0)]);
    assert_eq!(carried[0].tempo, Some(90.0));
}
