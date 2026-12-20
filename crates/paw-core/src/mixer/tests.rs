use paw_scene::cells::{Cells, Rect, Style};

use super::live::{StripLevels, StripLive, StripPiece};
use super::rows::{Here, RowKind, RowMark, StripRow, index_on, is_key, moved};
use super::frame::{fits, room, scrolled};
use super::strip::first_cells;

/// The rows of a strip with two inserts, one send, the fader, the pan and
/// two switches.
fn strip() -> Vec<StripRow> {
    let row = |key: &str, kind: RowKind, index: usize| StripRow { key: key.to_owned(), here: Here { kind, index, field: None } };
    vec![
        row("insert1", RowKind::Insert, 1),
        row("insert2", RowKind::Insert, 2),
        row("send1", RowKind::Send, 1),
        row("volume", RowKind::Volume, 0),
        row("pan", RowKind::Pan, 0),
        row("mute", RowKind::Toggle, 0),
        row("solo", RowKind::Toggle, 0),
    ]
}

#[test]
fn the_cursor_goes_to_the_row_of_its_key_or_the_nearest_of_its_kind() {
    let rows = strip();
    let cases = [
        ("insert2", 1, "the row of the key"),
        ("insert5", 1, "the last insert before the fifth"),
        ("send3", 2, "the last send before the third"),
        ("armed", 3, "a switch the strip lacks: the fader"),
        ("send0", 3, "no send at or before the place: the fader"),
    ];
    for (key, want, what) in cases {
        assert_eq!(index_on(&rows, key), want, "{what}");
    }
}

#[test]
fn a_move_along_a_strip_stops_at_its_ends() {
    let rows = strip();
    let cases = [
        ("volume", 1, Some("pan"), "one row down"),
        ("volume", -2, Some("insert2"), "two rows up"),
        ("solo", 3, Some("solo"), "down from the last row"),
        ("insert1", -1, Some("insert1"), "up from the first row"),
        ("insert7", 1, Some("send1"), "from the nearest insert"),
    ];
    for (key, steps, want, what) in cases {
        assert_eq!(moved(&rows, key, steps).as_deref(), want, "{what}");
    }
    assert_eq!(moved(&[], "volume", 1), None, "a strip with no rows");
}

#[test]
fn a_row_key_is_a_lower_case_word_and_a_place() {
    let cases = [("volume", true), ("insert12", true), ("", false), ("12", false), ("Volume", false), ("/tmp/boundary", false), ("a\0b", false), ("insertinsertinsert1", false)];
    for (key, want) in cases {
        assert_eq!(is_key(key), want, "{key:?}");
    }
}

const OFF: u8 = 1;
const LOW: u8 = 2;
const MID: u8 = 4;
const HIGH: u8 = 8;
const PEAK: u8 = 16;
const CLIP: u8 = 32;
const INDEX: u8 = 64;

/// Each highlight group of a meter as a bit, to read from a cell.
fn group(name: &str) -> Style {
    let on = match name {
        "MeterOff" => OFF,
        "MeterLow" => LOW,
        "MeterMid" => MID,
        "MeterHigh" => HIGH,
        "MeterPeak" => PEAK,
        "MeterClip" => CLIP,
        "PartIndex" => INDEX,
        other => panic!("a group that a meter does not use: {other}"),
    };
    Style { on, ..Style::default() }
}

fn draw(piece: StripPiece, w: i32, h: i32, levels: StripLevels) -> Cells {
    let mut cells = Cells::new(u16::try_from(w).expect("small"), u16::try_from(h).expect("small"));
    let rect = Rect { x: 0, y: 0, w, h };
    StripLive { rect, clip: rect, part: 1, piece }.draw(&mut cells, levels, &group);
    cells
}

fn meter() -> StripPiece {
    StripPiece::Meter {
        v: '.',
        full: "F".to_owned(),
        peak: "^".to_owned(),
        upper: "U".to_owned(),
        eighths: ["1", "2", "3", "4", "5", "6", "7", "8"].map(str::to_owned).to_vec(),
    }
}

/// The columns of a meter, top to bottom, side by side with `|`: `.` unlit,
/// `L`, `M` and `H` a full cell of that level, a digit an eighth, `^` the
/// held peak, `U` the clip light.
fn columns(cells: &Cells) -> String {
    let (w, h) = (usize::from(cells.width), usize::from(cells.height));
    let letter = |cell: &paw_scene::cells::Cell| match (cell.ch, cell.attrs) {
        ('F', LOW) => 'L',
        ('F', MID) => 'M',
        ('F', HIGH) => 'H',
        (ch, _) => ch,
    };
    (0..w).map(|x| (0..h).map(|y| letter(&cells.cells[y * w + x])).collect::<String>()).collect::<Vec<_>>().join("|")
}

fn levels(left: f32, right: f32, hold: f32, clipped: bool) -> StripLevels {
    StripLevels { left, right, hold, clipped }
}

#[test]
fn a_meter_lights_its_cells_from_the_bottom_on_the_scale_of_the_fader_marks() {
    let cases = [
        (8, levels(1.0, 0.0, 0.0, false), ".2LLLLLL|........", "0 dB reaches 0.79 of the height, under the +6 dB top"),
        (8, levels(0.03, 0.0, 0.0, false), "......1L|........", "-30 dB reaches 0.14 of the height: one eighth of the second cell"),
        (8, levels(0.0, 0.0, 0.3, false), "....^...|....^...", "-10 dB held is at 0.49 of the height, on a meter with nothing lit"),
        (8, levels(0.0, 0.0, 0.0, true), "U.......|U.......", "the clip light is on the top cell of both sides"),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(h, levels, want, what)| {
            let got = columns(&draw(meter(), 2, *h, *levels));
            (got != *want).then(|| format!("{what}: got {got}, want {want}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_peak_of_19_db_below_full_scale_stays_under_the_mark_of_minus_12() {
    let cells = draw(meter(), 1, 40, levels(0.105_925, 0.0, 0.0, false));
    let lit = f64::from(u16::try_from(columns(&cells).chars().filter(|&ch| ch != '.').count()).expect("small"));
    let mark_12 = crate::mixer::fader_position(-12.0) * 40.0;
    assert!(lit < mark_12, "{lit} cells are lit and the mark of -12 dB is at {mark_12}");
}

#[test]
fn a_meter_of_one_cell_wide_has_one_clip_light() {
    let cells = draw(meter(), 1, 4, levels(0.0, 0.0, 0.0, true));
    assert_eq!(columns(&cells), "U...");
    assert_eq!(cells.cells[0].attrs & CLIP, CLIP);
}

#[test]
fn the_peak_is_in_db_at_the_right_edge_and_red_when_it_clipped() {
    let cases = [
        (1.0, false, "   0.0", HIGH, "full scale"),
        (0.995_41, false, "  -0.0", HIGH, "just under full scale"),
        (0.989, false, "  -0.1", HIGH, "above -0.1 dB is the loud color"),
        (0.988, false, "  -0.1", INDEX, "below -0.1 dB is the plain color"),
        (0.977_24, false, "  -0.2", INDEX, "a quiet peak"),
        (0.001_01, false, " -59.9", INDEX, "above -60 dB"),
        (0.000_99, false, "      ", 0, "below -60 dB the cells stay empty"),
        (0.0, false, "      ", 0, "no sound: the cells stay empty"),
        (0.5, true, "  -6.0", CLIP, "a clipped part, red at any level"),
    ];
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|&(hold, clipped, want, style, what)| {
            let cells = draw(StripPiece::Peak, 6, 1, levels(0.0, 0.0, hold, clipped));
            let text: String = cells.cells.iter().map(|cell| cell.ch).collect();
            (text != want || cells.cells[5].attrs & style != style).then(|| format!("{what}: got {text:?} with attributes {}, want {want:?} with {style}", cells.cells[5].attrs))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_name_of_a_send_is_cut_to_three_cells_by_characters() {
    let cases = [("Reverb", "Rev"), ("Écho", "Éch"), ("éééé", "ééé"), ("ab", "ab"), ("日本語", "日"), ("a日b", "a日"), ("", "")];
    for (name, want) in cases {
        assert_eq!(first_cells(name, 3), want, "{name:?}");
    }
}

#[test]
fn columns_fit_with_the_master_and_a_sign_that_more_follow() {
    let cases = [
        (5, 1, 4, 47, 8, true, "four of five columns with the sign that more follow take 47 cells"),
        (5, 1, 4, 46, 8, false, "one cell less and the sign does not fit"),
        (4, 1, 4, 45, 8, true, "the last column needs no sign"),
        (4, 1, 4, 44, 8, false, "one cell less and the master does not fit"),
        (10, 7, 10, 45, 8, true, "the columns from the seventh"),
    ];
    let wrong: Vec<&str> = cases.iter().filter(|&&(count, first, last, w, sw, want, _)| fits(count, first, last, w, sw) != want).map(|case| case.6).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert_eq!(room(5, 1, 47, 8), 4, "how many of five columns show in 47 cells");
    assert_eq!(room(5, 1, 3, 8), 1, "one column at least");
}

#[test]
fn the_scroll_shows_the_cursor_and_goes_back_when_the_columns_fit() {
    let cases = [
        (10, 1, 5, 47, 8, 0, "the cursor on the first column: the scroll goes back to it"),
        (10, 10, 0, 47, 8, 6, "the cursor on the last column scrolls to it"),
        (10, 10, 6, 47, 8, 6, "a scroll that shows the cursor and ends at the last column stays"),
        (10, 10, 6, 120, 10, 0, "a wider body shows all the columns: the scroll goes back"),
        (10, 4, 6, 120, 10, 0, "a wider body, the cursor in the middle"),
        (3, 3, 0, 120, 10, 0, "few columns"),
    ];
    let wrong: Vec<&str> = cases.iter().filter(|&&(count, index, scroll, w, sw, want, _)| scrolled(count, index, scroll, w, sw) != want).map(|case| case.6).collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

/// The look of the strips with plain glyphs.
fn look() -> super::Look {
    let text = |s: &str| s.to_owned();
    super::Look {
        h: text("-"),
        tl: text("<"),
        tr: text(">"),
        more: text("+"),
        strip_sep: '|',
        closed: text("#"),
        out: text("o"),
        dot: text("."),
        send: text("s"),
        send_in: text("i"),
        bypass: text("x"),
        mark: text("*"),
        fader_rail: ':',
        zero: text("0"),
        fader: text("="),
        v: '!',
        full: text("F"),
        peak: text("^"),
        upper: text("U"),
        pan_rail: text("~"),
        pan_mark: text("P"),
        ellipsis: text("_"),
        eighths: ["1", "2", "3", "4", "5", "6", "7", "8"].map(str::to_owned).to_vec(),
        hues: vec![text("#336699")],
    }
}

/// A style of its own for each highlight group, so that a cell drawn in
/// another group differs.
fn style_of(name: &str) -> Style {
    let n = name.bytes().fold(7_u8, |h, b| h.wrapping_mul(31).wrapping_add(b));
    Style { fg: Some(paw_scene::cells::Color::Indexed(n)), bg: Some(paw_scene::cells::Color::Indexed(n ^ 0x55)), ..Style::default() }
}

const MASTER: crate::model::Id = 100;

/// What a frame of three columns and the master shows.
#[derive(Clone)]
struct Shown {
    facts: Vec<super::Facts>,
    folded: Vec<bool>,
    cursor_part: Option<crate::model::Id>,
    here: Option<Here>,
    row_mark: RowMark,
    chosen: Vec<usize>,
}

fn row_mark(line: &str, mark: &str, switch: &str) -> RowMark {
    RowMark { line: line.to_owned(), mark: mark.to_owned(), switch: switch.to_owned() }
}

fn facts_of(id: crate::model::Id, name: &str) -> super::Facts {
    super::Facts {
        id,
        name: name.to_owned(),
        master: id == MASTER,
        bus: false,
        volume: -6.0,
        pan: 0.0,
        driven: false,
        flags: if id == MASTER { Vec::new() } else { vec![("mute", false), ("solo", false)] },
        output: None,
        devices: vec![("EQ".to_owned(), false)],
        sends: vec![("Rev".to_owned(), -9.0)],
        sends_in: 0,
        plate: ("PlateA".to_owned(), "PlateB".to_owned()),
    }
}

fn shown() -> Shown {
    Shown {
        facts: vec![facts_of(1, "Kick"), facts_of(2, "Bass"), facts_of(3, "Pad"), facts_of(MASTER, "Master")],
        folded: vec![false; 3],
        cursor_part: Some(1),
        here: Some(Here { kind: RowKind::Volume, index: 0, field: None }),
        row_mark: row_mark("CursorLine", "CursorLineMark", "Cursor"),
        chosen: Vec::new(),
    }
}

const W: u16 = 120;
const H: u16 = 30;

/// Draw `shown` whole on `cells`, or over the cells of the frame of `kept`
/// with only the strips whose stamp changed. None when the repaint finds
/// the columns elsewhere.
fn draw_frame(shown: &Shown, cells: &mut Cells, kept: Option<&super::Kept>) -> Option<super::Kept> {
    let look = look();
    let entries: Vec<super::Entry> = shown.facts[..3]
        .iter()
        .zip(&shown.folded)
        .map(|(f, &folded)| super::Entry { id: f.id, name: f.name.clone(), around: Vec::new(), group: false, folded })
        .collect();
    let fact_of = |id: crate::model::Id| shown.facts.iter().find(|f| f.id == id).cloned().expect("a part of the frame");
    let frame = super::Frame { columns: &entries, master: MASTER, cursor_part: shown.cursor_part, here: shown.here.as_ref(), row_mark: &shown.row_mark, chosen: &shown.chosen, scroll: 0, facts: &fact_of };
    let rect = Rect { x: 0, y: 0, w: i32::from(W), h: i32::from(H) };
    let mut pen = super::Pen { canvas: crate::painter::canvas::Canvas { cells, styles: &style_of }, hits: Vec::new(), origin: (0, 0) };
    let body = super::Area::whole(rect);
    match kept {
        Some(kept) => super::repaint(&mut pen, &look, body, &frame, kept),
        None => Some(super::paint(&mut pen, &look, body, &frame).kept),
    }
}

/// The frame of `shown` drawn whole, and what it kept.
fn whole(shown: &Shown) -> (Cells, super::Kept) {
    let mut cells = Cells::new(W, H);
    let kept = draw_frame(shown, &mut cells, None).expect("a whole frame keeps its strips");
    (cells, kept)
}

#[test]
fn a_frame_that_keeps_the_strips_with_the_same_stamp_draws_the_cells_of_a_whole_frame() {
    type Change = fn(&mut Shown);
    let cases: [(&str, Change); 19] = [
        ("the name", |s| s.facts[1].name = "Bass 2".to_owned()),
        ("the master flag", |s| s.facts[1].master = true),
        ("a bus", |s| s.facts[1].bus = true),
        ("the volume", |s| s.facts[1].volume = 2.5),
        ("a lane that drives the volume", |s| s.facts[1].driven = true),
        ("the pan", |s| s.facts[1].pan = -0.5),
        ("a switch", |s| s.facts[1].flags[0].1 = true),
        ("the output", |s| s.facts[1].output = Some("Bus".to_owned())),
        ("a device", |s| s.facts[1].devices[0].1 = true),
        ("a send", |s| s.facts[1].sends[0].1 = -3.0),
        ("the sends into a bus", |s| (s.facts[1].bus, s.facts[1].sends_in) = (true, 2)),
        ("the plate", |s| s.facts[1].plate.0 = "PlateC".to_owned()),
        ("the cursor on the strip", |s| s.cursor_part = Some(2)),
        ("the strip in the set of visual mode", |s| s.chosen = vec![2]),
        ("the row of the cursor", |s| s.here = Some(Here { kind: RowKind::Pan, index: 0, field: None })),
        ("the switch of the cursor", |s| s.here = Some(Here { kind: RowKind::Toggle, index: 0, field: Some("solo".to_owned()) })),
        ("the row of the cursor in a window without the keys", |s| s.row_mark = row_mark("CursorHollow", "CursorHollow", "CursorHollow")),
        ("the mark of a folded group", |s| s.folded[1] = true),
        ("the master", |s| (s.facts[3].volume, s.cursor_part) = (0.0, Some(MASTER))),
    ];
    let before = shown();
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(what, change)| {
            let mut after = before.clone();
            change(&mut after);
            let (mut cells, kept) = whole(&before);
            draw_frame(&after, &mut cells, Some(&kept));
            let (want, _) = whole(&after);
            let differ = cells.cells.iter().zip(&want.cells).position(|(a, b)| a != b);
            differ.map(|at| format!("{what}: the cell at {}, {} is not the cell of a whole frame", at % usize::from(W), at / usize::from(W)))
        })
        .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_frame_draws_only_the_strips_whose_stamp_changed() {
    let before = shown();
    let (_, kept) = whole(&before);
    let mut blank = Cells::new(W, H);
    assert!(draw_frame(&before, &mut blank, Some(&kept)).is_some(), "the same columns");
    assert_eq!(blank, Cells::new(W, H), "no strip changed: no cell is drawn");
    let mut other = before;
    other.facts[0] = facts_of(5, "Keys");
    let mut cells = Cells::new(W, H);
    assert!(draw_frame(&other, &mut cells, Some(&kept)).is_none(), "another part in a column: the frame must be whole");
    assert_eq!(cells, Cells::new(W, H), "another part in a column: no cell is drawn");
}

