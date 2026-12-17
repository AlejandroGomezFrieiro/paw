use std::collections::{BTreeMap, HashMap};

use paw_scene::description::{Rows, ViewDescription, WaveScale};

use super::*;
use super::lane::{LaneCell, LaneLevels, LaneLit, LaneMark, LaneSpan};

/// The look in plain text.
fn look() -> RollLook {
    let glyphs = [("bar", "|"), ("beat", ":"), ("step", "."), ("gap", "~"), ("clip_start", "["), ("late_start", "("), ("key_line", "_"), ("ellipsis", "~"), ("playhead", "|"), ("cap", "v"), ("context", "-"), ("ghost", ":"), ("take", "-"), ("derived", "#"), ("bend_up", "/"), ("bend_down", "\\"), ("dropped", "x"), ("tick", "-"), ("pitch_line", "~"), ("eighths", "12345678")];
    let glyphs: BTreeMap<String, String> = glyphs.into_iter().map(|(name, glyph)| (name.to_owned(), glyph.to_owned())).collect();
    let description = ViewDescription { rows: Rows::Pitches, columns: Vec::new(), layers: Vec::new(), status: Vec::new(), glyphs, hues: Vec::new(), ascii: true, wave_scale: WaveScale::Linear, bands: Vec::new() };
    RollLook::of(&description).expect("a look")
}

/// Each highlight group as a colour of its own: the cells then name their
/// group.
fn styles(name: &str) -> Style {
    let index = ["RollRow", "RollRowBlack", "RollOutside", "RollOutsideBlack", "RollStep", "RollStepBlack", "RollBar", "RollBeat", "note", "PianoWhite", "PianoBlack", "PianoC", "PianoCursor", "VelocityLane", "RollKeyCursor", "Visual", "Bright", "fg", "body", "Faint", "Comment", "Normal"]
        .iter()
        .position(|known| *known == name)
        .map_or(99, |at| u8::try_from(at).unwrap_or(99));
    Style { fg: Some(paw_scene::cells::Color::Indexed(index)), ..Style::default() }
}

/// The text of `cells`, a line for each row.
fn text(cells: &Cells) -> Vec<String> {
    cells.cells.chunks(usize::from(cells.width)).map(|row| row.iter().map(|cell| cell.ch).collect()).collect()
}

/// The rows from pitch 62 down to 59, with 61 and 60 folded into a gap
/// row.
const ROWS: [PitchRow; 3] = [PitchRow { pitch: 62, count: 1 }, PitchRow { pitch: 61, count: 2 }, PitchRow { pitch: 59, count: 1 }];

/// What a grid shows with no notice.
fn shows<'a>(behind: &'a [BehindNote], notes: &'a [PlacedNote]) -> GridShows<'a> {
    GridShows { behind, notice: None, notes }
}

fn grid<'a>(bars: &'a [(i32, bool)], steps: Option<&'a [i32]>) -> RollGrid<'a> {
    RollGrid { rows: &ROWS, per: 1, width: 12, lines: 3, axis: TimeAxis::plain(0.0, 2.0), bars, steps, clips: (2, 10) }
}

#[test]
fn each_row_of_the_grid_draws_as_the_roll_draws_it() {
    let note = |x: i32, w: i32, late: bool, label: &str| PlacedNote { x, y: 0, w, label: label.into(), late, style: "note".into(), clip: 1, place: 1, bend: None, dropped: false };
    let bars = [(0, true), (4, false)];
    let steps = [2, 6];
    let behind = [BehindNote { x: 1, y: 2, w: 9, glyph: '-', style: "body".into(), label: None }, BehindNote { x: 3, y: 0, w: 4, glyph: '-', style: "body".into(), label: None }];
    let cells = grid(&bars, Some(&steps)).cells(shows(&behind, &[note(5, 6, false, "D4"), note(11, 2, true, "D4")]), &look(), &styles);
    let want = ["| .--[D4   (", "~ ~ ~ ~ ~ ~ ", "|---------  "];
    let got = text(&cells);
    assert_eq!(got[1], want[1], "a gap row: dots every two columns, no lines");
    assert_eq!(got[2], want[2], "a note of another part over the steps and the lines of a white row");
    assert_eq!(got[0], want[0], "a note of six cells with its name over a note of another part, and a late note cut at the edge");
    let fg = |x: usize, y: usize| cells.cells[y * 12 + x].fg;
    let index = |name: &str| styles(name).fg.expect("a colour");
    let rows = [(0, 2, "RollOutside"), (10, 2, "RollOutside"), (2, 2, "body"), (11, 2, "RollOutside"), (5, 0, "note"), (4, 0, "body")];
    for (x, y, group) in rows {
        assert_eq!(fg(x, y), index(group), "the group of the cell {x},{y}");
    }
    let plain = grid(&bars, None).cells(shows(&[], &[]), &look(), &styles);
    assert_eq!(text(&plain)[2], "|   :       ", "no steps at a coarse zoom");
    let notice = Notice { y: 1, lines: vec!["kept".into(), "past the end".into()] };
    let noted = grid(&bars, None).cells(GridShows { notice: Some(&notice), ..shows(&behind, &[note(5, 6, false, "D4")]) }, &look(), &styles);
    assert_eq!(text(&noted), ["|  --[D4    ", " kept       ", " past the en"], "the lines of a notice over the notes behind, from the second column");
    assert_eq!((noted.cells[12 + 1].fg, noted.cells[24 + 3].fg), (index("Comment"), index("Comment")), "the words of a notice");
    assert_eq!(noted.cells[24].fg, index("Normal"), "the line of a notice");
    let tall = RollGrid { lines: 5, ..grid(&bars, None) }.cells(shows(&[], &[]), &look(), &styles);
    assert_eq!(tall.height, 3, "no cells under the last row: the view filled them");
}

#[test]
fn a_note_goes_to_the_cells_of_its_edges_on_its_row() {
    let grid = RollGrid { per: 2, ..grid(&[], None) };
    let cases = [
        (0.5, 1.0, 62, Spot::On(1, 0, 2), "a note on the top row"),
        (0.0, 0.1, 59, Spot::On(0, 4, 1), "a short note takes one cell"),
        (1.0, 1.0, 60, Spot::Folded, "a note in the gap row"),
        (1.0, 1.0, 63, Spot::Off, "a note over the rows that show"),
    ];
    for (start, length, pitch, want, what) in cases {
        assert_eq!(grid.spot(start, length, pitch), want, "{what}");
    }
    assert_eq!([0.25, 0.2].map(|start| grid.late(start)), [true, false], "a start in the second half of its cell is late");
}

#[test]
fn each_line_of_the_keys_shows_its_key_as_the_keyboard_role_does() {
    let rows = [PitchRow { pitch: 61, count: 1 }, PitchRow { pitch: 60, count: 1 }, PitchRow { pitch: 59, count: 1 }, PitchRow { pitch: 57, count: 2 }];
    let names = HashMap::from([(59, "Kick drum".to_owned())]);
    let keys = RollKeys { rows: &rows, per: 1, width: 6, lines: 4, cursor: 61, names: &names, sounding: &[60] };
    let got = text(&keys.cells(&look(), &styles));
    assert_eq!(got, ["C#4   ", "_C4__\u{2022}", "Kick~ ", "~2    "], "the cursor, a C with its line and a dot, a name, a gap row");
}

#[test]
fn the_stamp_of_a_grid_changes_with_each_thing_that_it_shows() {
    let bars = [(0, true)];
    let notes = [PlacedNote { x: 0, y: 0, w: 4, label: "D4".into(), late: false, style: "note".into(), clip: 1, place: 1, bend: None, dropped: false }];
    let behind = [BehindNote { x: 0, y: 0, w: 2, glyph: ':', style: "body".into(), label: None }];
    let base = grid(&bars, None);
    let at = |grid: &RollGrid<'_>, notes: &[PlacedNote], look: &RollLook, revision: u64, full: bool| stamp(grid, shows(&behind, notes), look, revision, full);
    let notice = Notice { y: 0, lines: vec!["kept".into()] };
    let other_notice = Notice { y: 1, ..notice.clone() };
    let first = at(&base, &notes, &look(), 1, false);
    let other_rows = [PitchRow { pitch: 62, count: 1 }];
    let other_bars = [(1, true)];
    let moved = [PlacedNote { x: 1, ..notes[0].clone() }];
    let restyled = [PlacedNote { style: "Visual".into(), ..notes[0].clone() }];
    let relabeled = [PlacedNote { label: "lo".into(), ..notes[0].clone() }];
    let late = [PlacedNote { late: true, ..notes[0].clone() }];
    let bent = [PlacedNote { bend: Some(true), ..notes[0].clone() }];
    let dropped = [PlacedNote { dropped: true, ..notes[0].clone() }];
    let labeled = [BehindNote { label: Some("D4".into()), ..behind[0].clone() }];
    let changes = [
        (at(&RollGrid { rows: &other_rows, ..base }, &notes, &look(), 1, false), "the rows"),
        (at(&RollGrid { per: 2, ..base }, &notes, &look(), 1, false), "the lines of a row"),
        (at(&RollGrid { width: 13, ..base }, &notes, &look(), 1, false), "the width"),
        (at(&RollGrid { lines: 2, ..base }, &notes, &look(), 1, false), "the lines"),
        (at(&RollGrid { axis: TimeAxis::plain(1.0, 2.0), ..base }, &notes, &look(), 1, false), "the scroll"),
        (at(&RollGrid { axis: TimeAxis::plain(0.0, 4.0), ..base }, &notes, &look(), 1, false), "the zoom"),
        (at(&RollGrid { bars: &other_bars, ..base }, &notes, &look(), 1, false), "the bar lines"),
        (at(&RollGrid { steps: Some(&[]), ..base }, &notes, &look(), 1, false), "the steps"),
        (at(&RollGrid { clips: (0, 10), ..base }, &notes, &look(), 1, false), "the span of the clips"),
        (at(&base, &moved, &look(), 1, false), "a note moved"),
        (at(&base, &restyled, &look(), 1, false), "the style of a note"),
        (at(&base, &relabeled, &look(), 1, false), "the label of a note"),
        (at(&base, &late, &look(), 1, false), "a late start"),
        (at(&base, &[], &look(), 1, false), "no notes"),
        (at(&base, &notes, &RollLook { bar: "#".into(), ..look() }, 1, false), "a glyph"),
        (at(&base, &notes, &look(), 2, false), "the revision of the look"),
        (at(&base, &notes, &look(), 1, true), "24-bit colour"),
        (at(&base, &bent, &look(), 1, false), "the bend of a note"),
        (at(&base, &dropped, &look(), 1, false), "a dropped note"),
        (stamp(&base, shows(&labeled, &notes), &look(), 1, false), "the name of a note behind"),
        (stamp(&base, shows(&[], &notes), &look(), 1, false), "no notes behind"),
        (stamp(&base, GridShows { notice: Some(&notice), ..shows(&behind, &notes) }, &look(), 1, false), "a notice"),
        (stamp(&base, GridShows { notice: Some(&other_notice), ..shows(&behind, &notes) }, &look(), 1, false), "the line of a notice"),
    ];
    for (changed, what) in changes {
        assert_ne!(changed, first, "the stamp changes with {what}");
    }
    let mut painter = RollPainter::default();
    let kept = [first, first, at(&base, &moved, &look(), 1, false), first];
    for stamp in kept {
        painter.grid(1, stamp, || base.cells(shows(&[], &notes), &look(), &styles));
    }
    assert_eq!(painter.made, 3, "a grid is made again only when its stamp changes");
    painter.forget();
    painter.grid(1, first, || base.cells(shows(&[], &notes), &look(), &styles));
    assert_eq!(painter.made, 4, "a change of the colors takes each grid");
}

/// A lane of two rows under a grid of 9 columns at 2 columns a beat, with
/// its name in 4 columns, that has the keys.
fn lane<'a>(bars: &'a [(i32, bool)], body: LaneBody<'a>) -> RollLaneCells<'a> {
    RollLaneCells { names: 4, width: 9, total: 14, rows: 2, bars, axis: TimeAxis::plain(0.0, 2.0), cursor: 0.0, name: "vel>", focused: true, body }
}

#[test]
fn the_lane_of_velocity_draws_a_bar_for_each_column_of_a_start() {
    let note = |x: i32, velocity: u8| LaneNote { x, velocity, style: "fg".into(), chosen: false, under: false, plays: None };
    let notes = [note(1, 127), note(1, 40), note(3, 64), LaneNote { style: "note".into(), ..note(3, 64) }, LaneNote { chosen: true, ..note(5, 100) }, LaneNote { under: true, ..note(7, 16) }, note(-2, 127), note(12, 127)];
    let bars = [(0, true), (4, false), (6, true)];
    let lane = lane(&bars, LaneBody::Velocity { notes: &notes, ticks: &[], chosen: None });
    let cells = lane.cells(&look(), &styles);
    assert_eq!(text(&cells), ["vel>|8   4v16 ", "    |8 8 8|2  "], "the tallest bar of a chord, a bar cut at the edges, the velocity at the cursor");
    let fg = |x: usize, y: usize| cells.cells[y * 14 + x].fg;
    let index = |name: &str| styles(name).fg.expect("a colour");
    let rows = [(0, 0, "RollKeyCursor"), (5, 1, "fg"), (9, 1, "Visual"), (11, 1, "Bright"), (12, 0, "Bright"), (4, 0, "RollBar"), (6, 0, "VelocityLane")];
    for (x, y, group) in rows {
        assert_eq!(fg(x, y), index(group), "the group of the cell {x},{y}");
    }
    assert_eq!(fg(7, 1), index("fg"), "of two bars of one height in a column, the first stays");
    let chosen = RollLaneCells { focused: false, body: LaneBody::Velocity { notes: &notes, ticks: &[], chosen: Some("v1-9") }, ..lane }.cells(&look(), &styles);
    assert_eq!(text(&chosen)[0], "vel>|8   v1-9 ", "the velocities of the chosen notes, in place of the one at the cursor");
}

/// A row of the lanes of a controller: the lane, the beat of the cursor,
/// its text, three cells with their highlight group, and what it shows.
type LaneRow<'a> = (LaneBody<'a>, f64, [&'a str; 2], [(usize, usize, &'a str); 3], &'a str);

/// A lane of the controller `controller` over the moves `moves` of a clip
/// of four beats.
fn control<'a>(controller: Controller, moves: &'a [ControlMove], cursor: Option<CurveCursor<'a>>, pictured: bool) -> LaneBody<'a> {
    LaneBody::Control { controller, moves, length: 4.0, style: "fg", cursor, pictured }
}

#[test]
fn a_lane_of_a_controller_or_of_the_program_draws_each_column_as_the_view_draws_it() {
    let moves = [ControlMove { start: 0.5, value: 1.0, chosen: false }, ControlMove { start: 2.0, value: 0.5, chosen: true }];
    let cursor = Some(CurveCursor { value: 1.0, style: "Visual" });
    let cases: [LaneRow<'_>; 4] = [
        (control(Controller::Cc(1), &moves, None, false), 2.0, ["vel> 88cc1 64 ", "     8888888  "], [(5, 1, "fg"), (6, 1, "Faint"), (8, 1, "Bright")], "a control change: nothing before its first move, the lit columns of a move, the value at the cursor"),
        (control(Controller::Bend, &[], None, false), 0.0, ["vel>      +0% ", "    88888888  "], [(4, 1, "Faint"), (11, 1, "Faint"), (12, 1, "VelocityLane")], "the pitch wheel rests at the middle up to the end of the clip"),
        (control(Controller::Pressure, &[], cursor, true), 0.0, ["vel>          ", "              "], [(4, 0, "Visual"), (5, 0, "VelocityLane"), (4, 1, "VelocityLane")], "in pixels: no bars, the cursor of the curve at its value"),
        (LaneBody::Program { changes: &[(0.5, 3), (3.0, 12)], style: "fg" }, 1.0, ["vel>       p3 ", "     3    12  "], [(5, 1, "fg"), (10, 1, "fg"), (11, 0, "Bright")], "the program: each change at its column, the program at the cursor"),
    ];
    for (body, at, want, groups, what) in cases {
        let cells = RollLaneCells { cursor: at, ..lane(&[], body) }.cells(&look(), &styles);
        assert_eq!(text(&cells), want, "{what}");
        for (x, y, group) in groups {
            assert_eq!(Some(cells.cells[y * 14 + x].fg), styles(group).fg, "{what}: the group of the cell {x},{y}");
        }
    }
}

#[test]
fn a_lane_that_lua_describes_draws_its_marks_levels_line_and_cell() {
    let mark = |beat: f64, text: &str, note: u64, index: u32| LaneMark { beat, text: text.into(), style: "fg".into(), note: Some(note), index: Some(index) };
    let marks = vec![mark(-1.0, "x", 4, 1), mark(0.0, "k", 1, 1), mark(0.0, "a", 1, 2), mark(2.0, "m", 2, 1), mark(5.0, "far", 3, 1)];
    let along = LaneAlong { marks, levels: Some(LaneLevels { columns: vec![1.0, -1.0, 0.5, 2.0], style: "Faint".into() }) };
    let lit = LaneLit { note: 1, index: 2, style: "Visual".into() };
    let cell = LaneCell { x: 6, row: 1, style: "Bright".into() };
    let line = vec![LaneSpan { x: 2, text: "po".into(), style: "Comment".into() }];
    let here = LaneHere { text: Some("v1".into()), line, lit: Some(lit), cell: Some(cell) };
    let cells = lane(&[], LaneBody::Described { along: Some(&along), here: Some(&here) }).cells(&look(), &styles);
    assert_eq!(text(&cells), ["vel>x poa mv1 ", "    8 88      "], "a mark before the left edge at the edge, a free cell after each mark, the mark past the right edge left out, a bar for each level, the line over the marks");
    let groups = [(4, 0, "fg"), (8, 0, "Visual"), (4, 1, "Faint"), (10, 1, "Bright"), (6, 0, "Comment"), (11, 0, "Bright")];
    for (x, y, group) in groups {
        assert_eq!(Some(cells.cells[y * 14 + x].fg), styles(group).fg, "the group of the cell {x},{y}");
    }
    let moved = LaneHere::default();
    let still = lane(&[], LaneBody::Described { along: Some(&along), here: Some(&moved) }).cells(&look(), &styles);
    assert_eq!(Some(still.cells[8].fg), styles("fg").fg, "no mark is lit when the cursor leaves the note");
}

#[test]
fn a_line_of_pitch_shows_the_pitch_of_the_point_before_the_end_of_each_column() {
    let rows = [PitchRow { pitch: 62, count: 1 }, PitchRow { pitch: 61, count: 1 }, PitchRow { pitch: 60, count: 1 }];
    let grid = RollGrid { rows: &rows, ..grid(&[], None) };
    let cases = [
        (vec![[0.5, 61.6], [2.0, 60.2], [3.0, 60.2]], [" ~~~        ", "            ", "    ~~~     "], "from the column of the first point to the column of the last"),
        (vec![[1.0, 70.0], [2.0, 61.0]], ["            ", "    ~       ", "            "], "a pitch that the rows do not show draws nothing"),
        (vec![[-4.0, 60.0], [9.0, 60.0]], ["            ", "            ", "~~~~~~~~~~~~"], "a line cut at the edges"),
    ];
    for (points, want, what) in cases {
        let mut cells = Cells::new(12, 3);
        grid.pitch_line(&mut cells, &PitchLine { points, style: "fg".into() }, &look(), styles("fg"));
        assert_eq!(text(&cells), want, "{what}");
    }
}

#[test]
fn the_pitch_wheel_at_a_scroll_rests_only_before_its_first_move() {
    let scrolled = |moves: &[ControlMove]| {
        let body = control(Controller::Bend, moves, None, false);
        let axis = TimeAxis::plain(2.0, 2.0);
        text(&RollLaneCells { axis, ..lane(&[], body) }.cells(&look(), &styles))
    };
    let before = [ControlMove { start: 1.0, value: 1.0, chosen: false }];
    assert_eq!(scrolled(&before), ["vel>8888  +0% ", "    8888      "], "the move before the left edge holds at the left edge");
    let after = [ControlMove { start: 3.0, value: 1.0, chosen: false }];
    assert_eq!(scrolled(&after), ["vel>  88  +0% ", "    8888      "], "no move before the left edge: the wheel rests until the move");
}

#[test]
fn the_last_cell_of_a_note_shows_its_bend_or_its_drop() {
    let grid = RollGrid { rows: &ROWS[..1], lines: 1, ..grid(&[], None) };
    let note = |x: i32, w: i32, bend: Option<bool>, dropped: bool| PlacedNote { x, y: 0, w, label: "lalala".into(), late: false, style: "note".into(), clip: 1, place: 1, bend, dropped };
    let wide = |w: i32, bend: Option<bool>, dropped: bool| PlacedNote { label: "あい".into(), ..note(0, w, bend, dropped) };
    let cases = [
        (note(0, 6, Some(true), false), "[lala/      ", "a bend up in the last cell"),
        (note(0, 6, Some(false), false), "[lala\\      ", "a bend down"),
        (note(0, 2, Some(true), false), "[/          ", "a short note keeps its arrow"),
        (note(0, 1, Some(true), false), "[           ", "a note of one cell keeps its mark"),
        (note(0, 6, None, true), "[lalax      ", "a dropped note"),
        (note(0, 6, Some(true), true), "[lalax      ", "the cross over the arrow"),
        (wide(4, None, false), "[あ\0         ", "a wide label of two letters cut to the cells that fit"),
        (wide(5, None, false), "[あ\0い\0       ", "a wide label that fits whole"),
        (wide(5, Some(true), false), "[あ\0 /       ", "a wide letter that the arrow leaves no cell for"),
        (wide(6, Some(false), false), "[あ\0い\0\\      ", "a wide label that fits before the arrow"),
        (wide(5, None, true), "[あ\0 x       ", "a wide letter that the cross leaves no cell for"),
    ];
    for (placed, want, what) in cases {
        assert_eq!(text(&grid.cells(shows(&[], &[placed]), &look(), &styles))[0], want, "{what}");
    }
}

#[test]
fn the_legend_shows_the_entries_that_fit_whole() {
    let entry = |sample: &str, text: &str| LegendEntry { sample: sample.into(), style: "Bright".into(), text: text.into() };
    let entries = [entry("::", "plays"), entry("x", "dropped")];
    let cases = [(20, " :: plays  x dropped"), (19, " :: plays          "), (9, " :: plays"), (8, "        ")];
    for (width, want) in cases {
        assert_eq!(text(&legend_cells(width, &entries, &styles)).concat(), want, "a line of {width} columns");
    }
}
