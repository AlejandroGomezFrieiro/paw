use super::*;

fn tone(pitch: u8, start: f64, length: f64) -> Tone {
    Tone { pitch, start, length }
}

/// The name of a chord kind as the seam gives it.
fn kind_name(kind: Kind) -> String {
    serde_json::to_value(kind).expect("a kind is a word").as_str().expect("a kind is a word").to_string()
}

/// Each chord as `at+length root quality/bass`.
fn names(chords: &[Chord]) -> Vec<String> {
    chords.iter().map(|c| format!("{}+{} {} {}/{}", c.at, c.length, c.root, kind_name(c.quality), c.bass)).collect()
}

/// Four bars of whole-note triads: A minor, F, C, E.
fn progression() -> Vec<Tone> {
    let mut notes = Vec::new();
    for (bar, triad) in [[57, 60, 64], [53, 57, 60], [48, 52, 55], [52, 56, 59]].iter().enumerate() {
        for &pitch in triad {
            notes.push(tone(pitch, bar as f64 * 4.0, 4.0));
        }
    }
    notes
}

#[test]
fn held_triads_read_as_one_chord_each() {
    let chords = song_chords(&progression(), 0.5, 4.0);
    assert_eq!(names(&chords), ["0+4 9 min/9", "4+4 5 maj/5", "8+4 0 maj/0", "12+4 4 maj/4"]);
}

#[test]
fn a_bar_of_silence_ends_a_chord() {
    let notes = [tone(60, 0.0, 2.0), tone(64, 0.0, 2.0), tone(67, 0.0, 2.0), tone(60, 8.0, 2.0), tone(64, 8.0, 2.0), tone(67, 8.0, 2.0)];
    let chords = song_chords(&notes, 0.5, 4.0);
    assert_eq!(chords.len(), 2, "{:?}", names(&chords));
    assert!(chords[0].at + chords[0].length <= 8.0, "the first ends before the second: {:?}", names(&chords));
}

#[test]
fn a_range_reads_only_the_windows_in_it() {
    let opts = ChordOptions { step: None, from: Some(4.0), to: Some(8.0), bar: None };
    assert_eq!(names(&chords(&progression(), &opts)), ["4+4 5 maj/5"]);
}

#[test]
fn the_key_of_a_minor_progression_is_its_minor_key() {
    let notes = progression();
    let chords = song_chords(&notes, 0.5, 4.0);
    let times: Vec<ChordTime> = chords.iter().map(ChordTime::from).collect();
    let keys = keys(&notes, &[0.0, 4.0, 8.0, 12.0, 16.0], &times);
    assert_eq!(keys.iter().map(|k| (k.tonic, k.mode)).collect::<Vec<_>>(), [(9, Mode::Minor)]);
}
