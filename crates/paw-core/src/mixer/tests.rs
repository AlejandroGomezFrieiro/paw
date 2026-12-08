use super::rows::{Here, RowKind, StripRow, index_on, is_key, moved};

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
