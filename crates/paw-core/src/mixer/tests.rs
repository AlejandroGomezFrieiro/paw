use paw_scene::cells::{Cells, Rect, Style};

use super::live::{StripLevels, StripLive, StripPiece};
use super::rows::{Here, RowKind, StripRow, index_on, is_key, moved};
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
fn a_meter_lights_its_cells_from_the_bottom_over_60_db() {
    let cases = [
        (8, levels(1.0, 0.0, 0.0, false), "HMLLLLLL|........", "full scale lights each cell, the top ones in the louder colors"),
        (8, levels(0.03, 0.0, 0.0, false), "....8LLL|........", "-30 dB reaches 0.49 of the height; the last cell is eight eighths"),
        (8, levels(0.013_804, 0.0, 0.0, false), ".....LLL|........", "a cell with 0.04 of a cell lit stays unlit"),
        (8, levels(0.03, 0.0, 0.3, false), ".^..8LLL|.^......", "the loudest of late shows over the lit cells"),
        (8, levels(0.0, 0.0, 0.3, false), ".^......|.^......", "also on a meter with nothing lit"),
        (8, levels(0.0, 0.0, 0.0, true), "U.......|U.......", "the clip light is on the top cell of both sides"),
        (25, levels(1.0, 0.0, 0.0, false), &format!("HHMMMMM{}|{}", "L".repeat(18), ".".repeat(25)), "a cell at 0.92 of the height is not the loudest color; at 0.76 it is the middle one"),
        (20, levels(1.0, 0.0, 0.0, false), &format!("HHMMM{}|{}", "L".repeat(15), ".".repeat(20)), "a cell at 0.75 of the height is not the middle color"),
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
        (0.000_99, false, "  -inf", INDEX, "below -60 dB"),
        (0.0, false, "  -inf", INDEX, "no sound"),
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
