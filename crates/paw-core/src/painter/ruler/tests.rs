use paw_types::TempoMap;

use super::*;
use crate::model::nest::Timing;

/// The text of one line of a ruler after its paint.
fn text_of(composition: &Composition, y: i32) -> String {
    let mut cells = vec![' '; usize::try_from(composition.width).unwrap_or(0)];
    for op in composition.paint() {
        if let RulerOp::Text { x, y: line, text, .. } = op
            && line == y
        {
            for (at, ch) in (x..).zip(text.chars()) {
                if let Some(cell) = usize::try_from(at).ok().and_then(|at| cells.get_mut(at)) {
                    *cell = ch;
                }
            }
        }
    }
    cells.into_iter().collect::<String>().trim_end().to_owned()
}

/// A mark at `beat` with a sign or a label of `priority`, changed by
/// `with`.
fn mark(beat: f64, sign: Option<&str>, label: Option<&str>, priority: f64, with: fn(&mut RulerMark)) -> RulerMark {
    let mut mark = RulerMark { beat, sign: sign.map(str::to_owned), label: label.map(str::to_owned), priority, ..RulerMark::default() };
    with(&mut mark);
    mark
}

fn plain(_: &mut RulerMark) {}

fn soft(mark: &mut RulerMark) {
    mark.soft = true;
}

fn edge(mark: &mut RulerMark) {
    mark.soft = true;
    mark.edge = true;
}

fn whole(mark: &mut RulerMark) {
    mark.whole = true;
}

fn of_a(mark: &mut RulerMark) {
    mark.ns = Some("a".to_owned());
}

fn of_b(mark: &mut RulerMark) {
    mark.ns = Some("b".to_owned());
}

fn id_2(mark: &mut RulerMark) {
    mark.ns = Some("a".to_owned());
    mark.id = Some(2.0);
}

/// The 4/4 map of the song from beat 0.
fn song() -> TempoMap {
    TempoMap::constant(120.0, 4, 4)
}

/// The marks on line 0 of a ruler `width` columns wide, one column a
/// beat, with the scope's end at `to`.
fn compose(marks: Vec<RulerMark>, width: i32, to: Option<f64>) -> Composition {
    let song = song();
    let clock = Clock { bars: (&song, 0.0), timing: Timing::Shift(0.0), song: &song };
    let lines = vec![0; marks.len()];
    let ask = RulerAsk { width, zoom: 1.0, to, marks, lines, ..RulerAsk::default() };
    Composition::compose(&ask, &TimeAxis::plain(0.0, 1.0), &clock)
}

/// A row of the compositor: what it shows, the marks, the width, the end
/// of the scope and the text of the line.
type Row = (&'static str, Vec<RulerMark>, i32, Option<f64>, &'static str);

#[test]
fn the_compositor_places_signs_and_labels_by_their_priority() {
    let rows: Vec<Row> = vec![
        ("a label follows its sign", vec![mark(2.0, Some("▾"), Some("100"), 40.0, plain)], 12, None, "  ▾100"),
        (
            "the higher sign takes the column, the lower shows before its label",
            vec![mark(2.0, Some("▾"), Some("100"), 40.0, plain), mark(2.0, Some("‖"), Some("6/8"), 50.0, plain)],
            16,
            None,
            "  ‖6/8 ▾100",
        ),
        ("a label covers a soft sign of a lower priority", vec![mark(2.0, None, Some("12345"), 10.0, plain), mark(4.0, Some("·"), None, 1.0, soft)], 12, None, "  12345"),
        ("a name stops before a hard sign, cut", vec![mark(2.0, None, Some("12345"), 10.0, plain), mark(4.0, Some("|"), None, 15.0, plain)], 12, None, "  1…|"),
        ("a whole label that has no room is not shown", vec![mark(2.0, None, Some("12345"), 10.0, whole), mark(4.0, Some("|"), None, 15.0, plain)], 12, None, "    |"),
        ("a label keeps a free cell before a label of a higher priority", vec![mark(0.0, None, Some("abcd"), 10.0, plain), mark(4.0, None, Some("x"), 20.0, plain)], 12, None, "ab… x"),
        ("a label is cut at the end of the ruler", vec![mark(5.0, None, Some("abcdef"), 10.0, plain)], 8, None, "     ab…"),
        ("the free cell after a label hides a tick", vec![mark(0.0, None, Some("ab"), 10.0, plain), mark(2.0, Some("·"), None, 5.0, soft)], 12, None, "ab"),
        ("an edge in the free cell after a label stays", vec![mark(0.0, None, Some("ab"), 10.0, plain), mark(3.0, Some("["), None, 5.0, edge)], 12, None, "ab["),
        ("a label is cut a free cell before the end of the scope", vec![mark(2.0, None, Some("abcdef"), 10.0, plain)], 12, Some(5.0), "  a…"),
        ("of two signs of one priority, the namespace first by name takes the column", vec![mark(2.0, Some("b"), None, 10.0, of_b), mark(2.0, Some("a"), None, 10.0, of_a)], 12, None, "  a"),
        ("of two signs of one priority and namespace, the lower id takes the column", vec![mark(2.0, Some("2"), None, 10.0, id_2), mark(2.0, Some("a"), None, 10.0, of_a)], 12, None, "  a"),
        ("a mark a rounding short of the end of the scope is at its end", vec![mark(2.0, Some("a"), None, 10.0, plain), mark(6.0 - 1e-12, Some("b"), None, 10.0, plain)], 12, Some(6.0), "  a"),
        ("an edge a rounding after the end of the scope closes it", vec![mark(2.0, Some("a"), None, 10.0, plain), mark(6.0 + 1e-12, Some("]"), None, 10.0, edge)], 12, Some(6.0), "  a  ]"),
        ("a mark at the end of the scope is not there", vec![mark(2.0, Some("a"), None, 10.0, plain), mark(6.0, Some("b"), None, 10.0, plain)], 12, Some(6.0), "  a"),
    ];
    for (what, marks, width, to, want) in rows {
        assert_eq!(text_of(&compose(marks, width, to), 0), want, "{what}");
    }
}

#[test]
fn a_stretch_colors_its_cells_and_restyles_the_text_over_it() {
    let styled = |mark: RulerMark| RulerMark { style: Some("Bar".to_owned()), ..mark };
    let stretch = RulerMark {
        to: Some(6.0),
        style: Some("Loop".to_owned()),
        restyle: Some(HashMap::from([("Bar".to_owned(), "LoopBar".to_owned())])),
        ..mark(2.0, None, None, 2.0, plain)
    };
    let marks = vec![stretch, styled(mark(4.0, None, Some("2"), 10.0, plain)), styled(mark(8.0, None, Some("3"), 10.0, plain))];
    let want = [
        RulerOp::Fill { x: 2, y: 0, w: 4, style: Some("Loop".to_owned()) },
        RulerOp::Text { x: 4, y: 0, text: "2".to_owned(), style: Some("LoopBar".to_owned()) },
        RulerOp::Text { x: 8, y: 0, text: "3".to_owned(), style: Some("Bar".to_owned()) },
    ];
    assert_eq!(compose(marks, 12, None).paint(), want, "the fill of the stretch, then the bar in it restyled and the bar after it not");
}

#[test]
fn the_bars_row_numbers_the_bars_that_have_room_for_a_number() {
    let song = song();
    let clock = Clock { bars: (&song, 0.0), timing: Timing::Shift(0.0), song: &song };
    let labels = |zoom: f64, bars: &BarsRow| -> Vec<String> { bars.marks(&TimeAxis::plain(0.0, zoom), 40, &clock).into_iter().filter_map(|(mark, _)| mark.label).collect() };
    let bars = BarsRow { cursor_beat: 9.0, ..BarsRow::default() };
    assert_eq!(labels(2.0, &bars), ["1", "2", "3", "4", "5", "6"], "a bar of 8 columns has room for each number");
    assert_eq!(labels(0.5, &bars), ["1", "4", "7", "10", "13", "16", "19"], "a bar of 2 columns numbers one bar in 3");
    let relative = BarsRow { relativebar: true, ahead: "+".to_owned(), behind: "-".to_owned(), ..bars };
    assert_eq!(labels(2.0, &relative), ["-3", "-2", "3", "+1", "+2", "+3"], "the counts from the cursor inside bar 3, which shows its own number");
}

#[test]
fn the_cells_of_a_label_are_the_cells_after_its_sign() {
    let marks = vec![mark(2.0, Some("▾"), Some("100"), 40.0, plain), mark(8.0, None, Some("ab"), 10.0, plain), mark(11.0, Some("·"), None, 1.0, soft)];
    assert_eq!(compose(marks, 14, None).label_spans(0), [[3, 6], [8, 10]], "the value after the sign of the tempo, the whole bar label, and no tick");
}

#[test]
fn an_ask_covers_a_sight_inside_its_range_and_no_sight_past_it() {
    let ask = RulerAsk { width: 10, range: Some([0.0, 30.0]), ..RulerAsk::default() };
    let rows = [
        ("the sight that the range was made for", 10.0, 1.0, true),
        ("a scroll to the left edge of the range", 0.0, 1.0, true),
        ("a scroll to the right edge of the range", 20.0, 1.0, true),
        ("a scroll one beat past the right edge", 21.0, 1.0, false),
        ("a scroll one beat past the left edge", -1.0, 1.0, false),
        ("a zoom out to two times the sight", 10.0, 0.5, true),
        ("a zoom out to four times the sight", 0.0, 0.25, false),
    ];
    for (what, left, zoom, covers) in rows {
        assert_eq!(ask.covers(&TimeAxis::plain(left, zoom)), covers, "{what}");
    }
    let sight = RulerAsk { width: 10, ..RulerAsk::default() };
    assert!(!sight.covers(&TimeAxis::plain(10.0, 1.0)), "an ask with no range: its marks are those of the sight only");
}

#[test]
fn a_mark_stays_at_the_left_edge_while_its_time_crosses_it() {
    let rows = [
        ("left of the edge, its time past it", 2.0, Some(12.0), (8.0, "‹", true)),
        ("its time ends at the edge", 2.0, Some(8.0), (2.0, "▍", false)),
        ("right of the edge", 9.0, Some(12.0), (9.0, "▍", false)),
        ("no time to stay for", 2.0, None, (2.0, "▍", false)),
    ];
    for (what, beat, stays_to, want) in rows {
        let mut mark = RulerMark { beat, sign: Some("▍".to_owned()), stays_to, stays_sign: Some("‹".to_owned()), ..RulerMark::default() };
        let moved = mark.stay_at(8.0);
        assert_eq!((mark.beat, mark.sign.as_deref().unwrap_or(""), moved), want, "{what}");
    }
}

#[test]
fn the_folds_of_an_ask_take_their_width_in_the_beats_of_the_zoom() {
    let ask = RulerAsk { folds: vec![[4.0, 8.0, 6.0], [16.0, 32.0, 1.0]], ..RulerAsk::default() };
    assert_eq!(ask.folds_at(2.0), [paw_scene::props::Jump(4.0, 8.0, 3.0), paw_scene::props::Jump(16.0, 32.0, 0.5)], "cells over columns a beat");
}
