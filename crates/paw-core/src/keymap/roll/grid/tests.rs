use super::*;

const BEAT: i64 = TPQ as i64;

fn notes(num: i64, den: i64, swing: i64, meter: &[Meter]) -> NoteGrid {
    NoteGrid { step: Some(Step { num, den }), bars: 1, swing, meter: meter.to_vec() }
}

#[test]
fn the_lines_of_a_note_grid_are_the_lines_of_paw_timegrid() {
    let seven_eight = [Meter { tick: 0, num: 7, den: 8 }, Meter { tick: 7 * BEAT, num: 4, den: 4 }];
    let bars = |count: i64, meter: &[Meter]| NoteGrid { step: None, bars: count, swing: 0, meter: meter.to_vec() };
    let rows: [(&str, NoteGrid, i64, (i64, i64)); 10] = [
        ("1/16 from a line", notes(BEAT / 4, 1, 0, &[]), BEAT / 4, (0, BEAT / 2)),
        ("1/16 from off the grid", notes(BEAT / 4, 1, 0, &[]), BEAT / 4 + 10, (BEAT / 4, BEAT / 2)),
        ("nothing before 0", notes(BEAT / 4, 1, 0, &[]), 0, (0, BEAT / 4)),
        ("1/7 of a beat rounds each line from the bar", notes(BEAT, 7, 0, &[]), 0, (0, 8777)),
        ("a swing of 75 % moves the second line of each pair", notes(BEAT / 2, 1, BEAT / 4, &[]), BEAT / 2 + BEAT / 4, (0, BEAT)),
        ("the bar lines alone", bars(1, &[]), 1, (0, 4 * BEAT)),
        ("a group of four bars", bars(4, &[]), 17 * BEAT, (16 * BEAT, 32 * BEAT)),
        ("a group of bars starts again at a meter change", bars(4, &seven_eight), 7 * BEAT + 1, (7 * BEAT, 23 * BEAT)),
        ("a bar of 7/8 has a short last cell", notes(BEAT, 1, 0, &seven_eight), 3 * BEAT, (2 * BEAT, 7 * BEAT / 2)),
        ("each bar after a meter change starts again", notes(BEAT, 1, 0, &seven_eight), 7 * BEAT, (13 * BEAT / 2, 8 * BEAT)),
    ];
    for (what, grid, from, want) in rows {
        assert_eq!((grid.prev(from), grid.next(from)), want, "{what}");
    }
}

#[test]
fn a_grid_of_more_than_sixteen_bars_or_of_no_step_is_not_valid() {
    let bars = |count: i64| NoteGrid { step: None, bars: count, swing: 0, meter: Vec::new() };
    assert!(bars(0).is_valid() && bars(16).is_valid(), "0 is one bar, and 16 the largest group");
    assert!(!bars(17).is_valid() && !bars(i64::MAX).is_valid() && !bars(-1).is_valid(), "a group out of 0 to 16");
    assert!(!notes(0, 1, 0, &[]).is_valid(), "a step of no ticks");
}

#[test]
fn a_line_of_a_grid_that_swings_is_the_same_line_of_the_straight_grid() {
    let meter = [Meter { tick: 0, num: 7, den: 8 }, Meter { tick: 7 * BEAT, num: 4, den: 4 }];
    for (step, den, swing) in [(BEAT / 4, 1, BEAT / 20), (BEAT / 2, 1, BEAT / 6), (BEAT, 7, BEAT / 50)] {
        let (swung, even) = (notes(step, den, swing, &meter), notes(step, den, 0, &meter));
        let (lines, page): (Vec<i64>, Vec<i64>) = (swung.lines(0, 16 * BEAT).collect(), even.lines(0, 16 * BEAT).collect());
        assert_eq!(lines.len(), page.len(), "{step}/{den}");
        for (&line, &at) in lines.iter().zip(&page) {
            assert_eq!((swung.swung(at), swung.straight(line)), (line, at), "{step}/{den}");
            assert_eq!(swung.straight(line + 7), line + 7, "beside a line of {step}/{den}");
        }
        assert!(lines != page, "{step}/{den} swings");
    }
}
