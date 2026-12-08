use super::{VoiceNote, voice};

fn note(start: f64, length: f64, pitch: i64) -> VoiceNote {
    VoiceNote { start, length, pitch }
}

#[test]
fn a_note_is_in_the_voice_of_its_place_in_the_texture() {
    let chords = [note(0.0, 1.0, 48), note(0.0, 1.0, 60), note(0.0, 1.0, 64), note(1.0, 1.0, 50), note(1.0, 1.0, 62), note(1.0, 1.0, 65)];
    let legato = [note(0.0, 1.05, 60), note(1.0, 1.0, 64)];
    let held = [note(0.0, 2.0, 60), note(0.0, 2.0, 72), note(1.0, 1.0, 64)];
    let rows: [(&str, &[VoiceNote], usize, &[usize]); 7] = [
        ("the top voice", &chords, 2, &[2, 5]),
        ("the line between", &chords, 1, &[1, 4]),
        ("the bass", &chords, 0, &[0, 3]),
        ("a note alone is in the bass", &[note(0.0, 1.0, 60), note(1.0, 1.0, 48), note(1.0, 1.0, 55)], 1, &[0, 1]),
        ("a legato note is no second voice", &legato, 1, &[0, 1]),
        ("a note between notes that still sound is a voice between them", &held, 2, &[2]),
        ("no such note", &chords, 9, &[]),
    ];
    for (what, notes, of, want) in rows {
        assert_eq!(voice(notes, of), want, "{what}");
    }
}
