//! A move of a section of whole bars, then the move back, gives the old
//! song: its tempo, meter, key changes, marks, regions and lanes.

use proptest::collection::vec;
use proptest::prelude::*;

use super::*;
use crate::model::LaneBase;
use crate::model::ripple::Ripple;

const METERS: [(u32, u32); 4] = [(4, 4), (3, 4), (6, 8), (5, 4)];
const KEYS: [&str; 3] = ["C major", "A minor", "E minor"];

/// One section of the song: its meter, its bars, and the things inside it
/// as parts of its length, 0 to 1.
#[derive(Clone, Debug)]
struct Section {
    meter: (u32, u32),
    bars: u32,
    tempos: Vec<(f64, u32)>,
    keys: Vec<(f64, usize)>,
    marks: Vec<f64>,
    inner: Option<(f64, f64)>,
    lane: Vec<(f64, i32)>,
}

fn section() -> impl Strategy<Value = Section> {
    let part = 0.0..1.0f64;
    (
        prop::sample::select(METERS.to_vec()),
        1u32..4,
        vec((part.clone(), 60u32..180), 0..3),
        vec((part.clone(), 0..KEYS.len()), 0..2),
        vec(part.clone(), 0..3),
        prop::option::of((part.clone(), part.clone())),
        vec((part, -60i32..6), 0..4),
    )
        .prop_map(|(meter, bars, tempos, keys, marks, inner, lane)| Section { meter, bars, tempos, keys, marks, inner, lane })
}

/// A beat on a grid of a sixteenth, so that the beats add up with no
/// error of rounding.
fn grid(beat: f64) -> f64 {
    (beat * 4.0).floor() / 4.0
}

struct Song {
    project: Project,
    lane: Lane,
    starts: Vec<f64>,
    end: f64,
}

/// A song of the sections. A list keeps no point that repeats the one
/// before it, because a rearrange drops such a point that it makes.
fn song(sections: &[Section]) -> Song {
    let mut p = Project { key: Some(KEYS[0].into()), ..Project::default() };
    let (mut tempos, mut sigs, mut keys) = (vec![TempoChange { beat: 0.0, bpm: 120.0, ramp: false }], vec![], vec![]);
    let (mut lane, mut starts, mut beat) = (Vec::new(), Vec::new(), 0.0);
    for (n, s) in sections.iter().enumerate() {
        let length = f64::from(s.bars * s.meter.0) * 4.0 / f64::from(s.meter.1);
        let at = |part: f64| grid(beat + part * length);
        starts.push(beat);
        sigs.push(SigChange { beat, num: s.meter.0, den: s.meter.1 });
        tempos.extend(s.tempos.iter().map(|&(part, bpm)| TempoChange { beat: at(part), bpm: f64::from(bpm), ramp: false }));
        keys.extend(s.keys.iter().map(|&(part, key)| KeyChange { beat: at(part), key: KEYS[key].into() }));
        let id = |i: usize| Id::try_from(10 * n + i + 1).unwrap();
        p.markings.marks.extend(s.marks.iter().enumerate().map(|(i, &part)| Mark { seconds: (i == 0).then_some(0.0), ..Mark::new(id(i), at(part)) }));
        p.markings.regions.push(Region { id: id(0), beat, length, name: Some(format!("S{n}")), color: None, key: None });
        if let Some((a, b)) = s.inner {
            let (a, b) = (at(a.min(b)), at(a.max(b)));
            if b - a > EPS {
                p.markings.regions.push(Region { id: id(1), beat: a, length: b - a, name: None, color: None, key: None });
            }
        }
        lane.extend(s.lane.iter().map(|&(part, value)| (at(part), f64::from(value))));
        beat += length;
    }
    tempos.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    keys.sort_by(|a, b| a.beat.total_cmp(&b.beat));
    lane.sort_by(|a, b| a.0.total_cmp(&b.0));
    let tempos = without_repeats(tempos, None);
    let sigs = without_repeats(sigs, None);
    p.markings.key_changes = without_repeats(keys, p.key.clone());
    p.markings.regions.push(Region { id: 1000, beat: 0.0, length: beat, name: Some("Song".into()), color: None, key: None });
    let points: Vec<TempoPoint> = tempos.iter().map(|t| TempoPoint { beat: t.beat, bpm: t.bpm, ramp: false }).collect();
    let sigs: Vec<SigPoint> = sigs.iter().map(|s| SigPoint { beat: s.beat, num: s.num, den: s.den }).collect();
    p.set_tempo_map(TempoMap::new(&points, &sigs));
    let map = p.tempo_map().clone();
    p.markings.keep_seconds(&map);
    Song { project: p, lane: Lane { points: lane, ..Lane::new(1, LaneBase::Curve) }, starts, end: beat }
}

fn without_repeats<P: Held>(points: Vec<P>, first: Option<P::Value>) -> Vec<P> {
    let mut kept: Vec<P> = Vec::new();
    for p in points {
        if kept.last().is_some_and(|b| (b.beat() - p.beat()).abs() < EPS) {
            kept.pop();
        }
        let repeats = kept.last().map_or_else(|| first.as_ref().is_some_and(|f| P::same(f, &p.value())), |b| p.repeats(b));
        if !repeats {
            kept.push(p);
        }
    }
    kept
}

/// The things of a song to compare, with the beats rounded to a millionth
/// of a beat, far under a tick.
fn facts(p: &Project, lane: &Lane, end: f64) -> String {
    let r = |b: f64| (b * 1e6).round() / 1e6;
    let tempos: Vec<(f64, f64)> = p.tempo_points().iter().map(|t| (r(t.beat), r(t.bpm))).collect();
    let sigs: Vec<(f64, u32, u32)> = p.sig_points().iter().map(|s| (r(s.beat), s.num, s.den)).collect();
    let keys: Vec<(f64, &str)> = p.markings.key_changes.iter().map(|k| (r(k.beat), k.key.as_str())).collect();
    let mut marks: Vec<(Id, f64, Option<f64>)> = p.markings.marks.iter().map(|m| (m.id, r(m.beat), m.seconds.map(r))).collect();
    marks.sort_by_key(|m| m.0);
    let mut regions: Vec<(Id, f64, f64)> = p.markings.regions.iter().map(|g| (g.id, r(g.beat), r(g.length))).collect();
    regions.sort_by_key(|g| g.0);
    let values: Vec<f64> = (0..).map(|i| f64::from(i) / 8.0 + 1.0 / 16.0).take_while(|&b| b < end).map(|b| r(lane.value_at(b))).collect();
    format!("tempo {tempos:?}\nmeter {sigs:?}\nkeys {keys:?}\nmarks {marks:?}\nregions {regions:?}\nlane {values:?}")
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn a_move_of_a_section_and_the_move_back_give_the_old_song(sections in vec(section(), 2..5), pick in any::<prop::sample::Index>()) {
        let Song { mut project, mut lane, starts, end } = song(&sections);
        let before = facts(&project, &lane, end);
        let i = pick.index(starts.len() - 1);
        let (a, b) = (starts[i], starts[i + 1]);
        let c = starts.get(i + 2).copied().unwrap_or(end);
        let there = Plan::new(a, c, vec![Piece { from: b, to: c }, Piece { from: a, to: b }]).unwrap();
        let back = Plan::new(a, c, vec![Piece { from: a + c - b, to: c }, Piece { from: a, to: a + c - b }]).unwrap();

        for plan in [&there, &back] {
            project.rearrange_time(plan).expect("each region is inside one section");
            lane.rearrange(plan);
        }

        prop_assert_eq!(facts(&project, &lane, end), before);
    }
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn a_span_of_two_marks_goes_where_a_region_does(
        (start, length) in (0u32..32, 1u32..16),
        (from, goes) in (0u32..32, 0u32..16),
        pieces in vec((0u32..32, 1u32..16), 0..4),
    ) {
        let piece = |&(from, length): &(u32, u32)| Piece { from: from.into(), to: (from + length).into() };
        prop_assume!(goes > 0 || !pieces.is_empty());
        let plan = Plan::new(from.into(), (from + goes).into(), pieces.iter().map(piece).collect()).unwrap();
        let (start, end) = (f64::from(start), f64::from(start + length));
        let marks = vec![Mark { pair: Some(2), ..Mark::new(1, start) }, Mark { pair: Some(1), ..Mark::new(2, end) }];
        let regions = vec![Region { id: 1, beat: start, length: end - start, name: None, color: None, key: None }];

        let (got, _) = Markings { marks, ..Markings::default() }.rearranged(&plan, None).expect("a mark stops no plan");
        let spans: Vec<(f64, f64)> = got.pairs().iter().map(|&(a, b)| (got.marks[a].beat, got.marks[b].beat)).collect();

        prop_assert_eq!(got.marks.len(), 2 * spans.len(), "an end is alone");
        if let Ok((region, _)) = (Markings { regions, ..Markings::default() }).rearranged(&plan, None) {
            prop_assert_eq!(spans, region.regions.iter().map(|r| (r.beat, r.beat + r.length)).collect::<Vec<_>>());
        }
    }
}

/// Changes of the tempo on a grid of a beat, one for each beat, with ramps.
fn tempos() -> impl Strategy<Value = Vec<TempoPoint>> {
    prop::collection::btree_map(0u32..32, (60u32..180, any::<bool>()), 1..8)
        .prop_map(|points| points.into_iter().map(|(beat, (bpm, ramp))| TempoPoint { beat: f64::from(beat), bpm: f64::from(bpm), ramp }).collect())
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn each_beat_keeps_its_tempo_when_a_cut_goes_through_a_ramp(points in tempos(), mut edges in vec(1u32..32, 3)) {
        edges.sort_unstable();
        edges.dedup();
        prop_assume!(edges.len() == 3);
        let [a, b, c] = [f64::from(edges[0]), f64::from(edges[1]), f64::from(edges[2])];
        let first = (0.0, a, 0.0);
        let rearranged = [
            ("move", Plan::new(a, c, vec![Piece { from: b, to: c }, Piece { from: a, to: b }]), vec![first, (b, c, a), (a, b, a + c - b), (c, 40.0, c)]),
            ("copy", Plan::new(a, a, vec![Piece { from: b, to: c }]), vec![first, (b, c, a), (a, 40.0, a + c - b)]),
            ("delete", Plan::new(a, b, vec![]), vec![first, (b, 40.0, a)]),
        ];
        let rippled = [("ripple a delete", Ripple { from: b, by: a - b }, a), ("ripple time in", Ripple { from: b, by: 4.0 }, b + 4.0)];
        let mut song = Project::default();
        song.set_tempo_map(TempoMap::new(&points, &[]));
        let mut rows = Vec::new();
        for (name, plan, spans) in rearranged {
            let mut p = song.clone();
            p.rearrange_time(&plan.unwrap()).expect("no region");
            rows.push((name, p, spans));
        }
        for (name, ripple, at) in rippled {
            let mut p = song.clone();
            p.ripple_tempo(ripple);
            rows.push((name, p, vec![(0.0, b.min(at), 0.0), (b, 40.0, at)]));
        }
        for (name, p, spans) in rows {
            for (from, to, at) in spans {
                for beat in (0..).map(|i| from + f64::from(i) * 0.5 + 0.25).take_while(|&beat| beat < to) {
                    let (old, new) = (song.tempo_map().tempo(beat), p.tempo_map().tempo(beat - from + at));
                    prop_assert!((old - new).abs() < 0.01, "{name}: beat {beat} had {old} and has {new}: {:?}", p.tempo_points());
                }
            }
        }
    }
}

/// The section of `beat` among the spans.
fn section_of(spans: &[(f64, f64)], beat: f64) -> usize {
    spans.iter().position(|&(a, b)| beat >= a - EPS && beat < b - EPS).unwrap_or(spans.len() - 1)
}

/// The points of a lane strictly inside the spans, and the beats of the
/// marks, each at the new places of its section: `places[i]` holds each
/// new start of section `i`.
fn expected(song: &Song, spans: &[(f64, f64)], places: &[Vec<f64>]) -> (Vec<(f64, f64)>, Vec<f64>) {
    let r = |b: f64| (b * 1e6).round() / 1e6;
    let inner = |b: f64| spans.iter().any(|&(a, e)| b > a + EPS && b < e - EPS);
    let mut points = Vec::new();
    for &(beat, value) in song.lane.points.iter().filter(|p| inner(p.0)) {
        let i = section_of(spans, beat);
        points.extend(places[i].iter().map(|at| (r(beat - spans[i].0 + at), value)));
    }
    let mut marks = Vec::new();
    for mark in &song.project.markings.marks {
        let i = section_of(spans, mark.beat);
        marks.extend(places[i].iter().map(|at| r(mark.beat - spans[i].0 + at)));
    }
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    marks.sort_by(f64::total_cmp);
    (points, marks)
}

/// The points of a lane strictly inside the new spans, and the beats of
/// the marks.
fn found(project: &Project, lane: &Lane, spans: &[(f64, f64)]) -> (Vec<(f64, f64)>, Vec<f64>) {
    let r = |b: f64| (b * 1e6).round() / 1e6;
    let inner = |b: f64| spans.iter().any(|&(a, e)| b > a + EPS && b < e - EPS);
    let mut points: Vec<(f64, f64)> = lane.points.iter().filter(|p| inner(p.0)).map(|&(b, v)| (r(b), v)).collect();
    let mut marks: Vec<f64> = project.markings.marks.iter().map(|m| r(m.beat)).collect();
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    marks.sort_by(f64::total_cmp);
    (points, marks)
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn a_permutation_of_sections_keeps_each_lane_point_and_mark_once(
        sections in vec(section(), 2..5),
        order in Just((0..4usize).collect::<Vec<_>>()).prop_shuffle(),
        pick in any::<prop::sample::Index>(),
    ) {
        let song = song(&sections);
        let ends = song.starts.iter().skip(1).copied().chain([song.end]);
        let spans: Vec<(f64, f64)> = song.starts.iter().copied().zip(ends).collect();
        let order: Vec<usize> = order.into_iter().filter(|&i| i < spans.len()).collect();
        let plan = Plan::new(0.0, song.end, order.iter().map(|&i| Piece { from: spans[i].0, to: spans[i].1 }).collect()).unwrap();
        let mut places = vec![Vec::new(); spans.len()];
        for placed in plan.placed() {
            places[section_of(&spans, placed.piece.from)].push(placed.at);
        }
        let new_spans: Vec<(f64, f64)> = plan.placed().map(|p| (p.at, p.end())).collect();
        let i = pick.index(spans.len());
        let (from, to) = spans[i];
        let mut rows = vec![(plan, places, new_spans)];
        for copies in [2usize, 0] {
            let plan = if copies == 2 { Plan::new(to, to, vec![Piece { from, to }]).unwrap() } else { Plan::new(from, to, vec![]).unwrap() };
            let mut places: Vec<Vec<f64>> = spans.iter().map(|s| vec![s.0]).collect();
            for place in places.iter_mut().skip(i + 1) {
                place[0] += plan.by();
            }
            places[i] = [from, to].into_iter().take(copies).collect();
            let new_spans = places.iter().zip(&spans).flat_map(|(at, s)| at.iter().map(move |&a| (a, a + s.1 - s.0))).collect();
            rows.push((plan, places, new_spans));
        }
        for (plan, places, new_spans) in rows {
            let Song { mut project, mut lane, .. } = self::song(&sections);
            project.rearrange_time(&plan).expect("each region is inside one section");
            lane.rearrange(&plan);
            prop_assert_eq!(found(&project, &lane, &new_spans), expected(&song, &spans, &places));
        }
    }
}
