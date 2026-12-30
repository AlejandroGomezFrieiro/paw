//! Property test of the written time: no change makes one that no page can
//! show, and a note is where the changes that said so put it.

use proptest::prelude::*;
use serde_json::{Map, json};

use super::tests::book;
use super::{WrittenChange, on_a_line};

/// What a command does with a note.
#[derive(Clone, Debug)]
enum Step {
    /// It plays so much later, for so many times its length.
    Play(f64, f64),
    /// It goes so many 16ths on.
    Go(i32),
    /// It ends so many 16ths later.
    End(i32),
    /// It ends so many beats later, off any grid.
    Draw(f64),
    /// Something moves it and says nothing.
    Silent(f64),
}

fn step() -> impl Strategy<Value = Step> {
    prop_oneof![
        (-0.2..0.2, 0.8..1.2).prop_map(|(by, times)| Step::Play(by, times)),
        (-8..8i32).prop_map(Step::Go),
        (-8..8i32).prop_map(Step::End),
        (-0.4..0.4).prop_map(Step::Draw),
        (-0.4..0.4).prop_map(Step::Silent),
    ]
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn a_written_length_is_a_value_and_a_place_goes_only_where_it_is_told(steps in prop::collection::vec(step(), 1..12)) {
        let book = book();
        let mut meta = json!({ "page": { "at": 8.0, "len": 1.0 } }).as_object().cloned().unwrap_or_else(Map::new);
        let (mut start, mut length) = (8.0, 1.0);
        let mut place = Some(8.0);
        for step in steps {
            let mut change = WrittenChange::plays(start, length);
            match step {
                Step::Play(by, times) => (change.start, change.length) = (start + by, length * times),
                Step::Go(count) => {
                    let by = f64::from(count) / 4.0;
                    (change.start, change.by) = (start + by, Some(by));
                    place = place.map(|place| place + by);
                }
                Step::End(count) => {
                    let longer = (f64::from(count) / 4.0).max(0.25 - length);
                    (change.length, change.longer) = (length + longer, Some(longer));
                }
                Step::Draw(longer) => {
                    let longer = longer.max(0.05 - length);
                    (change.length, change.longer) = (length + longer, Some(longer));
                }
                Step::Silent(by) => {
                    start += by;
                    place = None;
                    continue;
                }
            }
            book.retime(&mut meta, (start, length), &change);
            (start, length) = (change.start, change.length);
            let time = book.written_time(&meta, start).expect("a written time");
            if let Some(len) = time.length {
                prop_assert!(len > 0.0 && on_a_line(len) == Some(len), "written {len} beats long after {step:?}");
            }
            if let Some(told) = place.as_mut().filter(|told| (time.place - **told).abs() > 1e-6) {
                let late = start - *told;
                prop_assert!(matches!(step, Step::Play(..)) && late.abs() >= 1.0, "{step:?} moved it from {told} to {}", time.place);
                prop_assert!((start - time.place).abs() < 0.251, "it plays at {start}, and is written at {}", time.place);
                *told = time.place;
            }
        }
    }
}
