//! A cut and a join give the items of the start, a cut keeps what the clip
//! says at each place, and an edit that changes nothing of what a clip shows
//! changes nothing of what it keeps.

use proptest::collection::vec;
use proptest::prelude::*;
use proptest::sample::select;
use serde_json::{Map, Value, json};

use super::{KeyTimes, MetaTimes, same};

const LENGTH: f64 = 32.0;

fn times() -> MetaTimes {
    let score: KeyTimes = serde_json::from_value(json!({
        "marks": { "at": "at", "to": "to", "holds": { "items": { "kind": ["level"] }, "by": "staff" } },
        "bars": { "at": "at", "keeps": { "key": "whole", "clef": "each" } },
        "tuplets": { "at": "start", "length": "length" },
    }))
    .expect("the times");
    let mut times = MetaTimes::default();
    times.put("score", score);
    times
}

/// Beats on a grid of 1/16 from `from` quarters of the clip on, so that
/// some items start at the cut.
fn beat(from: i32, to: i32) -> impl Strategy<Value = f64> {
    (from * 16..=to * 16).prop_map(|n| f64::from(n) / 16.0)
}

fn mark(from: i32, to: i32) -> impl Strategy<Value = Value> {
    (beat(from, to), select(vec!["level", "text"]), select(vec!["p", "f"]), 1..3, any::<bool>())
        .prop_map(|(at, kind, value, staff, by_staff)| {
            if by_staff {
                json!({ "at": at, "kind": kind, "value": value, "staff": staff })
            } else {
                json!({ "at": at, "kind": kind, "value": value })
            }
        })
}

fn slur(from: i32, to: i32) -> impl Strategy<Value = Value> {
    (beat(from, to), beat(from, to)).prop_map(|(a, b)| json!({ "at": a.min(b), "to": a.max(b), "kind": "slur" }))
}

fn tuplet(from: i32, to: i32) -> impl Strategy<Value = Value> {
    (beat(from, to - 2), 1..3).prop_map(|(start, length)| json!({ "start": start, "length": length, "n": 3 }))
}

/// One bar for each place, as a clip has them.
fn bars(from: i32, to: i32) -> impl Strategy<Value = Vec<Value>> {
    let clef = || proptest::option::of(select(vec!["bass", "alto"]));
    vec((proptest::option::of(-3..3), clef(), clef(), any::<bool>()), 0..9).prop_map(move |bars| {
        let mut out = Vec::new();
        for (i, (key, high, low, line)) in bars.into_iter().enumerate() {
            let at = from + i32::try_from(i).expect("few bars") * 4;
            let clef: Map<String, Value> =
                [("1", high), ("2", low)].into_iter().filter_map(|(staff, clef)| Some((staff.to_owned(), clef?.into()))).collect();
            let mut bar = json!({ "at": at });
            if let Some(key) = key {
                bar["key"] = json!({ "fifths": key });
            }
            if !clef.is_empty() {
                bar["clef"] = clef.into();
            }
            if line {
                bar["barline"] = "||".into();
            }
            if at <= to && bar.as_object().is_some_and(|bar| bar.len() > 1) {
                out.push(bar);
            }
        }
        out
    })
}

fn score(from: i32, to: i32) -> impl Strategy<Value = Value> {
    let marks = vec(prop_oneof![3 => mark(from, to), 1 => slur(from, to)], 0..12);
    (marks, bars(from, to), vec(tuplet(from, to), 0..4))
        .prop_map(|(marks, bars, tuplets)| json!({ "marks": marks, "bars": bars, "tuplets": tuplets, "version": 1 }))
}

/// Whether two scores have the same items, in any order.
fn same_items(a: &Value, b: &Value) -> bool {
    ["marks", "bars", "tuplets"].into_iter().all(|list| {
        let items = |of: &Value| of[list].as_array().cloned().unwrap_or_default();
        let mut rest = items(b);
        items(a).iter().all(|item| rest.iter().position(|other| same(item, other)).map(|i| rest.remove(i)).is_some())
            && rest.is_empty()
    })
}

/// What each row of marks and each field of the bars says just after `at`.
fn says(score: &Value, at: f64) -> Vec<Value> {
    let last = |list: &str, of: &dyn Fn(&Value) -> Option<Value>| {
        let mut items: Vec<(f64, Value)> = score[list]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| Some((item["at"].as_f64().filter(|start| *start <= at + 1e-9)?, of(item)?)))
            .collect();
        items.sort_by(|a, b| a.0.total_cmp(&b.0));
        let top = items.last().map(|(start, _)| *start);
        let mut now: Vec<String> =
            items.iter().filter(|(start, _)| Some(*start) == top).map(|(_, value)| value.to_string()).collect();
        now.sort();
        now.dedup();
        json!(now)
    };
    let level = |staff: Value| {
        last("marks", &move |mark| (mark["kind"] == "level" && mark["staff"] == staff).then(|| mark["value"].clone()))
    };
    let clef = |staff: &'static str| last("bars", &move |bar| bar["clef"].get(staff).cloned());
    vec![level(Value::Null), level(json!(1)), level(json!(2)), last("bars", &|bar| bar.get("key").cloned()), clef("1"), clef("2")]
}

fn meta(score: Value) -> Map<String, Value> {
    Map::from_iter([("score".to_owned(), score)])
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn a_cut_and_a_join_give_the_items_of_the_start(score in score(0, 32), at in beat(1, 31)) {
        let times = times();
        let (mut left, mut right) = (meta(score.clone()), meta(score.clone()));
        times.cut(&mut left, (0.0, at), LENGTH);
        times.cut(&mut right, (at, LENGTH), LENGTH);
        prop_assert_eq!(says(&right["score"], 0.0), says(&score, at), "what holds at the cut, in the right piece");
        times.join(&mut left, at, &right, at);
        prop_assert!(same_items(&left["score"], &score), "joined: {:#}", left["score"]);
    }

    #[test]
    fn what_a_clip_shows_put_back_is_what_it_keeps(score in score(-16, 24), from in beat(-3, 0), length in beat(4, 20)) {
        let times = times();
        let times = times.get("score").expect("the times");
        let back = times.put_back(&score, times.shown(&score, from, length), from, length);
        prop_assert!(same_items(&back, &score), "put back: {back:#}");
    }
}
