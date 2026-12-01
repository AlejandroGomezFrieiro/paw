use serde_json::json;

use super::*;
use crate::model::{ControlKind, Note};

fn entry(value: Value) -> Modifier {
    serde_json::from_value(value).expect("an entry")
}

fn note(pitch: u8, start: f64) -> Note {
    serde_json::from_value(json!({ "start": start, "length": 1.0, "pitch": pitch, "velocity": 100 })).unwrap()
}

fn midi(notes: Vec<Note>, controls: Vec<Control>) -> Midi {
    Midi { notes: notes.into(), controls: controls.into() }
}

/// The result of `stack` over `input`, and what it skipped.
fn run(kinds: &ModKinds, stack: &[Modifier], input: Midi) -> (Midi, Vec<(usize, Skipped)>) {
    let mut skipped = Vec::new();
    let key = input.source_key();
    match evaluate(kinds, stack, 0..stack.len(), key, input, &mut skipped) {
        Progress::Done { result, .. } => (result, skipped),
        Progress::Needs(job) => panic!("an extension kind at {:?}", job.rest),
    }
}

fn extern_kind() -> ExternKind {
    ExternKind { version: Version::ONE, title: String::new(), schema: None, main: None, stamp: 0 }
}

/// The notes of `stack` over `notes`, each as `pitch@start+length`.
fn timeline(stack: &[Modifier], notes: Vec<Note>) -> Vec<String> {
    let (result, skipped) = run(&builtin_kinds(), stack, midi(notes, vec![]));
    assert!(skipped.is_empty(), "{skipped:?}");
    result.notes.iter().map(|n| format!("{}@{}+{}", n.pitch, n.start, n.length)).collect()
}

fn one(kind: &str, params: Value) -> [Modifier; 1] {
    [entry(json!({ "kind": kind, "params": params }))]
}

fn long(pitch: u8, start: f64, length: f64) -> Note {
    Note { length, ..note(pitch, start) }
}

fn played(result: &Midi) -> Vec<(u8, u8)> {
    result.notes.iter().map(|n| (n.pitch, n.velocity.0)).collect()
}

#[test]
fn an_empty_table_is_an_empty_stack_and_an_entry_keeps_what_paw_does_not_read() {
    let empty: Stack = serde_json::from_value(json!({})).unwrap();
    assert!(empty.is_empty(), "an empty table of Lua");
    assert!(serde_json::from_value::<Stack>(json!({ "transpose": 3 })).is_err(), "a table that is no list");
    // An entry keeps what paw does not read, and leaves out the defaults.
    let off = entry(json!({ "kind": "arp.up", "off": true, "params": { "rate": [1, 2] }, "version": 3 }));
    assert_eq!(serde_json::to_value(&off).unwrap()["params"], json!({ "rate": [1, 2] }));
    assert_eq!(serde_json::to_value(entry(json!({ "kind": "transpose" }))).unwrap(), json!({ "kind": "transpose" }));
}

#[test]
fn transpose_and_velocity_change_what_plays_in_the_midi_range() {
    let kinds = crate::model::modifiers::builtin_kinds();
    let bend = |key: u8| Control { start: 0.0, what: ControlKind::Bend, value: 0.5, key: Some(key) };
    let wheel = Control { start: 0.0, what: ControlKind::Cc { number: 1 }, value: 0.5, key: None };
    let input = midi(vec![note(60, 0.0), note(125, 1.0)], vec![bend(60), bend(125), wheel.clone()]);
    let stack = [
        entry(json!({ "kind": "transpose", "params": { "semitones": 3 } })),
        entry(json!({ "kind": "velocity", "params": { "add": 30 } })),
    ];
    let (result, skipped) = run(&kinds, &stack, input);
    assert!(skipped.is_empty());
    assert_eq!(played(&result), [(63, 127)], "125 + 3 does not play, and 130 stays at 127");
    assert_eq!(&*result.controls, [bend(63), wheel], "a note's bend follows it, or goes with it");
    let down = [entry(json!({ "kind": "velocity", "params": { "add": -120 } }))];
    assert_eq!(played(&run(&kinds, &down, midi(vec![note(60, 0.0)], vec![])).0), [(60, 1)], "at least 1");
}

#[test]
fn a_scope_changes_only_the_notes_that_start_in_it() {
    let kinds = crate::model::modifiers::builtin_kinds();
    let stack = [entry(json!({ "kind": "transpose", "params": { "semitones": 12 }, "scope": { "from": 1.0, "to": 2.0 } }))];
    let input = midi(vec![note(60, 0.0), note(60, 1.0), note(60, 2.0)], vec![]);
    assert_eq!(played(&run(&kinds, &stack, input).0), [(60, 100), (72, 100), (60, 100)]);
}

#[test]
fn an_entry_that_cannot_run_passes_its_input_through() {
    let kinds = crate::model::modifiers::builtin_kinds();
    let stack = [
        entry(json!({ "kind": "arp.up", "params": {} })),
        entry(json!({ "kind": "transpose", "params": { "semitones": 2 }, "version": 2 })),
        entry(json!({ "kind": "velocity", "params": { "add": 500 } })),
        entry(json!({ "kind": "transpose", "params": { "semitones": 1 } })),
    ];
    let (result, skipped) = run(&kinds, &stack, midi(vec![note(60, 0.0)], vec![]));
    assert_eq!(played(&result), [(61, 100)], "only the last entry ran");
    let skipped: Vec<String> = skipped.iter().map(|(at, why)| format!("{at}: {why}")).collect();
    assert_eq!(
        skipped,
        [
            "0: `arp.up` waits: no extension that is loaded defines it",
            "1: `transpose` is of a newer version than this paw reads",
            "2: velocity: add is a whole number from -127 to 127, not 500",
        ]
    );
}

#[test]
fn evaluation_stops_at_an_extension_kind_with_the_entries_after_it() {
    let mut kinds = crate::model::modifiers::builtin_kinds();
    kinds.define("arp.up".parse().unwrap(), extern_kind(), Owner::User).unwrap();
    let stack = [
        entry(json!({ "kind": "transpose", "params": { "semitones": 1 } })),
        entry(json!({ "kind": "arp.up", "params": {} })),
        entry(json!({ "kind": "velocity", "params": { "add": 1 } })),
    ];
    let input = midi(vec![note(60, 0.0)], vec![]);
    let key = input.source_key();
    let Progress::Needs(job) = evaluate(&kinds, &stack, 0..3, key, input, &mut Vec::new()) else {
        panic!("the job of the extension kind");
    };
    assert_eq!(played(&job.input), [(61, 100)], "the input is the result of the entries before it");
    assert_eq!((job.entry.kind.as_str(), job.rest), ("arp.up", 2..3));
    assert_eq!(job.key, key.then(&stack[0], &kinds).then(&stack[1], &kinds));
}

#[test]
fn a_key_names_the_entries_that_are_on_and_their_values() {
    let kinds = crate::model::modifiers::builtin_kinds();
    let a = entry(json!({ "kind": "transpose", "params": { "semitones": 1 } }));
    let source = ChainKey::source(b"notes");
    assert_eq!(source.then(&a, &kinds), ChainKey::source(b"notes").then(&a, &kinds), "the same input and entry");
    let changed = entry(json!({ "kind": "transpose", "params": { "semitones": 2 } }));
    assert_ne!(source.then(&a, &kinds), source.then(&changed, &kinds));
    let scoped = Modifier { scope: Some(Scope { from: 0.0, to: 1.0 }), ..a.clone() };
    assert_ne!(source.then(&a, &kinds), source.then(&scoped, &kinds));
    let off = Modifier { off: true, ..changed };
    let input = midi(vec![note(60, 0.0)], vec![]);
    let done = |stack: &[Modifier]| match evaluate(&kinds, stack, 0..stack.len(), source, input.clone(), &mut Vec::new()) {
        Progress::Done { key, .. } => key,
        Progress::Needs(_) => unreachable!(),
    };
    assert_eq!(done(&[a.clone(), off]), done(&[a]));
}

#[test]
fn check_refuses_the_bad_values_of_a_built_in_kind_and_lets_an_unknown_kind_wait() {
    let kinds = crate::model::modifiers::builtin_kinds();
    let refused = |value: Value| check(&kinds, Stack(vec![entry(value)])).unwrap_err().to_string();
    assert_eq!(
        refused(json!({ "kind": "transpose", "params": { "semitones": 200 } })),
        "transpose: semitones is a whole number from -127 to 127, not 200"
    );
    // A float far out of range saturates to i64::MIN, which has no
    // absolute value: it gets the same message.
    assert_eq!(
        refused(json!({ "kind": "transpose", "params": { "semitones": -1e300 } })),
        "transpose: semitones is a whole number from -127 to 127, not -1e+300"
    );
    assert!(refused(json!({ "kind": "velocity", "params": { "add": i64::MIN } })).starts_with("velocity: add is a whole"));
    for (from, to) in [(-1.0, 2.0), (2.0, 2.0), (3.0, 1.0)] {
        assert_eq!(
            refused(json!({ "kind": "transpose", "scope": { "from": from, "to": to } })),
            format!("transpose: its scope is from {from} to {to}: it starts at 0 or later, and ends after its start")
        );
    }
    assert_eq!(
        refused(json!({ "kind": "velocity", "params": { "by": 2 } })),
        "velocity: it has no value `by`: say `add`, `scale`, `curve`, `fixed`"
    );
    assert_eq!(
        refused(json!({ "kind": "range", "params": { "low": 70, "high": 60 } })),
        "range: its low pitch 70 is above its high pitch 60"
    );
    assert_eq!(
        refused(json!({ "kind": "arpeggiate", "params": { "mode": "sideways" } })),
        "arpeggiate: mode is one of up, down, updown, played, not \"sideways\""
    );
    assert_eq!(
        refused(json!({ "kind": "velocity", "params": {}, "version": 2 })),
        "velocity: this paw reads version 1, not 2"
    );
    let waits = Stack(vec![entry(json!({ "kind": "arp.up", "params": { "any": 1.0 } }))]);
    assert_eq!(check(&kinds, waits.clone()), Ok(waits), "kept as it was given");
    let from_lua = Stack(vec![entry(json!({ "kind": "transpose", "params": { "semitones": 3.0 } }))]);
    let written = serde_json::to_value(check(&kinds, from_lua).unwrap()).unwrap();
    assert_eq!(written, json!([{ "kind": "transpose", "params": { "semitones": 3 } }]), "a whole number");
}

#[test]
fn quantize_in_a_stack_moves_the_starts_in_its_scope_by_the_rule_of_paw_notes_quantize() {
    let even = vec![note(60, 0.0), note(62, 0.5), note(64, 1.0), note(65, 1.5)];
    let stack = [entry(json!({ "kind": "quantize", "params": { "grid": 0.5, "swing": 0.5 }, "scope": { "from": 0.0, "to": 1.0 } }))];
    assert_eq!(timeline(&stack, even), ["60@0+1", "62@0.75+1", "64@1+1", "65@1.5+1"], "the second line is late, in the scope only");
}

/// What `paw.notes.quantize` gives notes of `(start, length)` with
/// `opts`, each note as `start+length`.
fn quantized(notes: &[(f64, f64)], opts: Value) -> Result<Vec<String>, ModError> {
    let placed = Placed { start: notes.iter().map(|n| n.0).collect(), length: notes.iter().map(|n| n.1).collect(), offset: vec![] };
    let after = quantize(&placed, serde_json::from_value(opts).expect("options"))?;
    Ok(after.start.iter().zip(&after.length).map(|(s, l)| format!("{s}+{l}")).collect())
}

#[test]
fn quantize_on_the_lines_of_the_song_obeys_them_and_not_the_step() {
    let seven_eighths = json!([0.0, 1.0, 2.0, 3.0, 3.5, 4.5, 5.5]);
    let check = |notes: &[(f64, f64)], opts: Value, want: &[&str], what: &str| {
        assert_eq!(quantized(notes, opts).unwrap(), want, "{what}");
    };
    check(&[(3.3, 0.5), (4.4, 0.5)], json!({ "lines": seven_eighths, "grid": 1.0 }), &["3.5+0.5", "4.5+0.5"], "the short last cell of a bar");
    check(&[(2.4, 0.5)], json!({ "lines": seven_eighths, "offset": 1.0 }), &["2.5+0.5"], "an offset finds the place on the song's lines");
    check(&[(3.1, 0.2)], json!({ "lines": seven_eighths, "lengths": true }), &["3+0.5"], "a short note ends one line after its start");
    check(&[(1.1, 2.0)], json!({ "lines": seven_eighths, "lengths": true }), &["1+2"], "an end goes to the nearest line");
    check(&[(5.4, 1.0)], json!({ "lines": seven_eighths, "within": 4.0 }), &["3.5+0.5"], "a note starts before the end of its clip");
}

#[test]
fn quantize_with_swing_moves_a_note_to_the_nearest_late_line() {
    let swung = json!({ "grid": 0.5, "swing": 0.5 });
    assert_eq!(quantized(&[(0.3, 1.0), (0.45, 1.0)], swung).unwrap(), ["0+1", "0.75+1"], "the late line is at 0.75");
}

#[test]
fn quantize_refuses_lines_out_of_order() {
    let Err(error) = quantized(&[(1.0, 1.0)], json!({ "lines": [0.0, 2.0, 1.0] })) else { panic!("lines out of order were taken") };
    assert_eq!(error.to_string(), "quantize: its lines are not numbers in order");
}

#[test]
fn quantize_refuses_lines_that_are_not_numbers() {
    let placed = Placed { start: vec![1.0], length: vec![1.0], offset: vec![] };
    let options = QuantizeOptions { lines: vec![0.0, f64::NAN, 2.0], ..QuantizeOptions::default() };
    let Err(error) = quantize(&placed, options) else { panic!("a line that is not a number was taken") };
    assert_eq!(error.to_string(), "quantize: its lines are not numbers in order");
}

#[test]
fn quantize_inside_a_clip_keeps_a_note_shorter_than_a_64th_as_short() {
    let notes = [(1.1, 0.01)];
    let opts = json!({ "lines": [0.0, 1.0, 2.0], "within": 4.0 });
    assert_eq!(quantized(&notes, opts).unwrap(), ["1+0.01"], "the short note keeps its length");
}

#[test]
fn quantize_inside_a_clip_with_no_line_before_its_end_keeps_the_note_inside() {
    let notes = [(0.5, 1.0)];
    let opts = json!({ "lines": [2.0, 3.0], "within": 1.5 });
    assert_eq!(quantized(&notes, opts).unwrap(), ["0.5+1"], "the note does not move past the end of its clip");
}

#[test]
fn velocity_scales_curves_or_fixes_before_it_adds() {
    let kinds = builtin_kinds();
    let velocity = |params: Value| played(&run(&kinds, &one("velocity", params), midi(vec![note(60, 0.0)], vec![])).0)[0].1;
    assert_eq!(velocity(json!({ "scale": 50 })), 50);
    assert_eq!(velocity(json!({ "scale": 50, "add": 5 })), 55);
    assert_eq!(velocity(json!({ "curve": 50 })), 113, "a curve above 0 lifts a note under 127");
    assert_eq!(velocity(json!({ "curve": -50 })), 79);
    assert_eq!(velocity(json!({ "fixed": 64, "add": 30 })), 64, "a fixed velocity is the velocity");
}

#[test]
fn length_delay_and_range_change_each_note_by_their_rule() {
    let spaced = || vec![long(60, 0.0, 0.25), long(64, 0.0, 0.5), long(62, 1.0, 0.5), long(65, 1.5, 1.0)];
    assert_eq!(
        timeline(&one("length", json!({ "legato": true })), spaced()),
        ["60@0+1", "64@0+1", "62@1+0.5", "65@1.5+1"],
        "each held to the next start, the last as it was"
    );
    assert_eq!(timeline(&one("length", json!({ "factor": 0.5 })), spaced())[1], "64@0+0.25");
    assert_eq!(timeline(&one("delay", json!({ "beats": -0.5 })), vec![note(60, 1.0)]), ["60@0.5+1"]);
    let wide = || vec![note(30, 0.0), note(60, 1.0), note(90, 2.0)];
    assert_eq!(
        timeline(&one("range", json!({ "low": 48, "high": 72 })), wide()),
        ["54@0+1", "60@1+1", "66@2+1"],
        "folded in by octaves"
    );
    assert_eq!(timeline(&one("range", json!({ "low": 48, "high": 72, "mode": "drop" })), wide()), ["60@1+1"]);
}

#[test]
fn humanize_and_chance_draw_the_same_numbers_from_the_same_seed() {
    let kinds = builtin_kinds();
    let line = || midi(vec![note(60, 0.0), note(62, 1.0), note(64, 2.0)], vec![]);
    let stack = one("humanize", json!({ "time": 0.25, "velocity": 10, "length": 0.5, "seed": 7 }));
    let (a, _) = run(&kinds, &stack, line());
    assert_eq!(a, run(&kinds, &stack, line()).0, "the same notes each time");
    assert_eq!(played(&a), [(60, 91), (62, 95), (64, 99)], "Park and Miller's numbers from 7");
    assert_eq!(a.notes.iter().next().map(|n| n.start), Some(0.0), "a start stays at 0 or later");
    let other = one("humanize", json!({ "time": 0.25, "velocity": 10, "length": 0.5, "seed": 8 }));
    assert_ne!(a, run(&kinds, &other, line()).0, "another seed");

    let eight: Vec<Note> = (0..8).map(|i| note(60, f64::from(i))).collect();
    let starts = |params: Value| -> Vec<f64> {
        run(&kinds, &one("chance", params), midi(eight.clone(), vec![])).0.notes.iter().map(|n| n.start).collect()
    };
    assert_eq!(starts(json!({ "percent": 50, "seed": 42 })), [0.0, 2.0, 5.0, 6.0, 7.0]);
    assert_eq!(starts(json!({ "percent": 0 })), Vec::<f64>::new());
    assert_eq!(starts(json!({})).len(), 8, "100% by default");
}

#[test]
fn arpeggiate_breaks_each_chord_and_leaves_a_lone_note() {
    let chord = || vec![long(60, 0.0, 1.0), long(64, 0.0, 1.0), long(67, 0.0, 1.0), long(72, 2.0, 0.5)];
    assert_eq!(
        timeline(&one("arpeggiate", json!({ "mode": "updown", "gate": 0.5 })), chord()),
        ["60@0+0.125", "64@0.25+0.125", "67@0.5+0.125", "64@0.75+0.125", "72@2+0.5"]
    );
}

#[test]
fn the_built_in_kinds_and_the_arpeggio_modes_keep_the_names_that_projects_save() {
    let kinds: Vec<String> = builtin_kinds().iter().map(|(kind, _)| kind.to_string()).collect();
    assert_eq!(
        kinds,
        ["arpeggiate", "chance", "delay", "humanize", "length", "quantize", "range", "transpose", "velocity"]
    );
    let entry = |mode: &str| Builtin::read(BuiltinKind::Arpeggiate, &json!({ "mode": mode })).unwrap().long();
    assert_eq!(
        ["up", "down", "updown", "played"].map(entry),
        ["up", "down", "updown", "played"].map(|mode| format!("arpeggiate {mode} 1/16 gate 100%"))
    );
}

#[test]
fn a_kind_over_columns_names_the_note_that_each_note_comes_from() {
    let notes = [long(67, 0.0, 1.0), long(60, 0.0, 1.0)];
    let columns = Columns::of(notes.iter());
    let out = super::run(BuiltinKind::Arpeggiate, &json!({ "step": 0.5 }), &columns).unwrap();
    assert_eq!((out.pitch, out.start, out.from), (vec![60.0, 67.0], vec![0.0, 0.5], vec![2.0, 1.0]));
    let bad = Columns { pitch: vec![60.5], ..Columns::of([note(60, 0.0)].iter()) };
    assert_eq!(
        super::run(BuiltinKind::Transpose, &json!({}), &bad).unwrap_err().to_string(),
        "transpose: note 1 has the pitch 60.5, not 0 to 127"
    );
}

#[test]
fn a_kind_that_is_defined_changes_the_key_and_a_built_in_kind_is_not_defined_again() {
    let mut kinds = builtin_kinds();
    let entry = entry(json!({ "kind": "arp.up" }));
    let source = ChainKey::source(b"notes");
    let waits = source.then(&entry, &kinds);
    kinds.define("arp.up".parse().unwrap(), extern_kind(), Owner::User).unwrap();
    let first = source.then(&entry, &kinds);
    kinds.define("arp.up".parse().unwrap(), extern_kind(), Owner::User).unwrap();
    assert_ne!(waits, first, "a kind defined later gives another key");
    assert_ne!(first, source.then(&entry, &kinds), "each definition gives another key");
    assert_eq!(
        kinds.define("quantize".parse().unwrap(), extern_kind(), Owner::User).unwrap_err().to_string(),
        "`quantize` is a built-in kind of modifier: it is not defined again"
    );
}
