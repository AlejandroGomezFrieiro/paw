use paw_engine::Registry;
use paw_engine::backend::BackendChoice;
use serde_json::{Value, json};

use super::*;
use crate::model::ControlKind;
use crate::rows::RowMap;
use crate::session::{ClipOpts, PasteMove, PastePlace};
use crate::document::PartOpts;

/// The clip `a` (0+4: C4 at 0, E4 at 1, G4 at 2.5, each 1 beat) and the
/// clip `b` (4+4: D4 at 0) of one part.
struct Song {
    session: Session,
    part: Id,
    a: Id,
    b: Id,
}

fn note(pitch: u8, start: f64) -> Value {
    json!({ "start": start, "length": 1.0, "pitch": pitch, "velocity": 100 })
}

fn short(pitch: u8, start: f64) -> Value {
    json!({ "start": start, "length": 0.5, "pitch": pitch, "velocity": 100 })
}

fn song() -> Song {
    let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
    let part = session.doc.part_add(PartOpts { name: Some("Keys".into()), ..PartOpts::default() }).expect("a part");
    let mut clip = |start: f64, notes: Value| {
        let opts: ClipOpts = serde_json::from_value(json!({ "start": start, "length": 4.0, "notes": notes })).expect("clip options");
        session.doc.clip_add(part, opts, None, |_| Ok(0.0)).expect("a clip")
    };
    let a = clip(0.0, json!([note(60, 0.0), note(64, 1.0), note(67, 2.5)]));
    let b = clip(4.0, json!([note(62, 0.0)]));
    session.flush();
    Song { session, part, a, b }
}

impl Song {
    /// The clips `a` and `b` as the roll edits them, `b` shifted by `shift`.
    fn both(&self, shift: i32) -> Vec<RollClip> {
        vec![RollClip { clip: self.a, ..RollClip::default() }, RollClip { clip: self.b, offset: 4.0, shift, ..RollClip::default() }]
    }

    fn only_a(&self) -> Vec<RollClip> {
        vec![RollClip { clip: self.a, ..RollClip::default() }]
    }

    /// The notes of `clip` as "pitch@start+length".
    fn notes(&self, clip: Id) -> String {
        let notes = self.session.doc.clip_notes(clip).expect("notes");
        notes.iter().map(|n| format!("{}@{}+{}", n.pitch, n.start, n.length)).collect::<Vec<_>>().join(" ")
    }

    fn length(&self, clip: Id) -> f64 {
        self.session.doc.project.clip(clip).expect("the clip").length
    }

    fn id_of(&self, clip: Id, pitch: u8) -> u64 {
        self.session.doc.clip_notes(clip).expect("notes").iter().find(|n| n.pitch == pitch).expect("the note").id
    }
}

fn region(kind: NoteShape, rows: (f64, f64), time: (f64, f64)) -> NoteRegion {
    NoteRegion { kind, r0: Some(rows.0), r1: Some(rows.1), c0: time.0, c1: time.1 }
}

fn held(value: Value) -> Held {
    Held::of(Some(&value)).expect("a register value")
}

#[test]
fn a_region_holds_the_notes_that_start_in_it_in_the_beats_of_the_roll() {
    use NoteShape::{Block, Char, Line};
    let song = song();
    let rows: [(&str, NoteRegion, i32, &str); 7] = [
        ("a stretch of time at every pitch", region(Char, (0.0, 0.0), (0.0, 2.0)), 0, "60@0 64@1"),
        ("a note that starts before the stretch is not in it", region(Char, (0.0, 127.0), (0.5, 2.0)), 0, "64@1"),
        ("a block between two pitches", region(Block, (63.0, 70.0), (0.0, 8.0)), 0, "64@1 67@2.5"),
        ("whole pitches have no time", region(Line, (62.0, 62.0), (0.0, 0.0)), 0, "62@0"),
        ("the second clip counts from its offset", region(Char, (0.0, 127.0), (4.0, 5.0)), 0, "62@0"),
        ("a shifted clip shows its pitches up", region(Block, (74.0, 74.0), (0.0, 8.0)), 12, "74@0"),
        ("a shift past 127 leaves the note out", region(Char, (0.0, 127.0), (0.0, 8.0)), 70, "60@0 64@1 67@2.5"),
    ];
    for (what, region, shift, want) in rows {
        let mut got = Vec::new();
        for clip in song.both(shift) {
            let shown = song.session.roll_notes(&clip, region, None).expect("notes");
            got.extend(shown.iter().map(|s| format!("{}@{}", s.note.pitch, s.note.start)));
        }
        assert_eq!(got.join(" "), want, "{what}");
    }
}

#[test]
fn a_selection_of_notes_keeps_only_its_notes() {
    let song = song();
    let chosen = Chosen::of(&[ChosenNotes { clip: song.a, notes: vec![song.id_of(song.a, 64)] }]);
    let all = region(NoteShape::Char, (0.0, 0.0), (0.0, 4.0));
    let shown = song.session.roll_notes(&song.only_a()[0], all, Some(&chosen)).expect("notes");
    assert_eq!(shown.iter().map(|s| (s.place, s.note.pitch)).collect::<Vec<_>>(), [(1, 64)]);
}

#[test]
fn a_yank_of_several_clips_names_the_clip_of_each_note_in_the_order_of_their_start() {
    let song = song();
    let active_b = [RollClip { clip: song.b, shift: 12, ..RollClip::default() }, RollClip { clip: song.a, offset: -4.0, ..RollClip::default() }];
    let value = song.session.roll_yank(&active_b, region(NoteShape::Block, (60.0, 80.0), (-2.0, 4.0)), None).expect("a yank");
    let notes: Vec<(f64, u64, u64)> = value["notes"]
        .as_array()
        .expect("notes")
        .iter()
        .map(|n| (n["start"].as_f64().unwrap_or(-1.0), n["pitch"].as_u64().unwrap_or(0), n["clip"].as_u64().unwrap_or(0)))
        .collect();
    assert_eq!(notes, [(0.5, 67, song.a), (2.0, 74, song.b)], "from the start of the region, at the pitch shown");
    let head = (&value["kind"], &value["shape"], &value["top"], &value["length"]);
    assert_eq!(head, (&json!("notes"), &json!("block"), &json!(80.0), &json!(6.0)));
}

#[test]
fn a_note_carries_the_moves_that_it_owns_through_the_register() {
    let mut song = song();
    let later: Note = serde_json::from_value(short(60, 0.5)).expect("a note");
    song.session.doc.clip_notes_edit(song.a, NotesEdit { set: Vec::new(), remove: Vec::new(), add: vec![Note { length: 1.0, ..later }] }).expect("a second C4");
    let moves: Vec<Control> = serde_json::from_value(json!([
        { "start": 0.25, "type": "bend", "value": 0.5, "key": 60 },
        { "start": 0.5, "type": "cc", "number": 1, "value": 0.5 },
        { "start": 0.75, "type": "pressure", "value": 0.25, "key": 60 },
        { "start": 0.9, "type": "pressure", "value": 0.5, "key": 64 },
        { "start": 1.0, "type": "assignable", "bank": 2, "index": 5, "value": 0.5, "key": 60 },
        { "start": 1.6, "type": "pressure", "value": 0.75, "key": 60 },
    ]))
    .expect("moves");
    song.session.doc.clip_set_controls(song.a, moves).expect("the moves");
    let shifted = vec![RollClip { clip: song.a, shift: 12, ..RollClip::default() }];
    let value = song.session.roll_yank(&shifted, region(NoteShape::Char, (0.0, 0.0), (0.0, 2.0)), None).expect("a yank");
    let own: Vec<&Value> = (0..3).map(|i| &value["notes"][i]["controls"]).collect();
    let bend = json!([{ "start": 0.25, "type": "bend", "value": 0.5 }]);
    let pressure = json!([
        { "start": 0.25, "type": "pressure", "value": 0.25 },
        { "start": 0.5, "type": "assignable", "bank": 2, "index": 5, "value": 0.5 },
    ]);
    assert_eq!(own, [&bend, &pressure, &Value::Null], "each note its own moves, from its start; of two C4 the later owns the move in both");
    let put = song.session.roll_put(&shifted, &held(value), NoteSpot { pitch: 0, beat: 2.0 }, None, 1.0).expect("a paste");
    assert!(matches!(put, Edited::Done(NotesPut { pasted: 3, .. })), "{put:?}");
    let keyed: Vec<(f64, Option<u8>)> = song.session.doc.clip_controls(song.a).expect("moves").iter().map(|c| (c.start, c.key)).collect();
    let want = [(0.25, Some(60)), (0.5, None), (0.75, Some(60)), (0.9, Some(64)), (1.0, Some(60)), (1.6, Some(60)), (2.25, Some(60)), (2.75, Some(60)), (3.0, Some(60))];
    assert_eq!(keyed, want, "the moves again, on the stored key");
    let pasted = song.session.doc.clip_controls(song.a).expect("moves").last().map(|c| c.what);
    assert_eq!(pasted, Some(ControlKind::Assignable { bank: 2, index: 5 }), "an assignable move keeps its bank and index");
}

#[test]
fn a_paste_puts_each_note_back_into_the_clip_it_came_from() {
    let mut song = song();
    let clips = song.both(0);
    let all = region(NoteShape::Char, (0.0, 0.0), (0.0, 8.0));
    let Edited::Done(value) = song.session.roll_delete(&clips, all, None).expect("a delete") else { panic!("refused") };
    assert_eq!((song.notes(song.a), song.notes(song.b)), (String::new(), String::new()), "the delete empties both");
    song.session.roll_put(&clips, &held(value), NoteSpot { pitch: 0, beat: 0.0 }, Some(song.a), 1.0).expect("a paste");
    assert_eq!((song.notes(song.a), song.notes(song.b)), ("60@0+1 64@1+1 67@2.5+1".to_owned(), "62@0+1".to_owned()));
}

#[test]
fn a_paste_of_notes_lands_by_the_shape_of_the_register() {
    let rows: [(&str, Value, NoteSpot, &str, f64, &str); 6] = [
        (
            "a stretch of time keeps its pitches and grows the clip by whole steps",
            json!({ "kind": "notes", "shape": "char", "length": 1.0, "notes": [note(70, 0.5)] }),
            NoteSpot { pitch: 0, beat: 3.25 },
            "60@0+1 64@1+1 67@2.5+1 70@3.75+1",
            5.0,
            "pasted 1 note",
        ),
        (
            "a note on its pitch that already sounds there gives way",
            json!({ "kind": "notes", "shape": "char", "length": 1.0, "notes": [note(64, 0.0)] }),
            NoteSpot { pitch: 0, beat: 1.5 },
            "60@0+1 64@1.5+1 67@2.5+1",
            4.0,
            "pasted 1 note",
        ),
        (
            "a block goes with its top at the pitch",
            json!({ "kind": "notes", "shape": "block", "top": 64, "length": 1.0, "notes": [note(64, 0.0), note(60, 0.0)] }),
            NoteSpot { pitch: 72, beat: 3.0 },
            "60@0+1 64@1+1 67@2.5+1 68@3+1 72@3+1",
            4.0,
            "pasted 2 notes",
        ),
        (
            "whole pitches keep their beats",
            json!({ "kind": "notes", "shape": "line", "top": 60, "length": 0.0, "notes": [note(60, 3.0)] }),
            NoteSpot { pitch: 50, beat: 99.0 },
            "60@0+1 64@1+1 67@2.5+1 50@3+1",
            4.0,
            "pasted 1 note",
        ),
        (
            "a note out of the MIDI range is left out",
            json!({ "kind": "notes", "shape": "block", "top": 60, "length": 1.0, "notes": [note(60, 0.0), note(50, 0.0)] }),
            NoteSpot { pitch: 130, beat: 0.0 },
            "60@0+1 120@0+1 64@1+1 67@2.5+1",
            4.0,
            "pasted 1 note",
        ),
        (
            "the clip grows to hold the whole stretch that was yanked",
            json!({ "kind": "notes", "shape": "char", "length": 2.5, "notes": [short(70, 0.0)] }),
            NoteSpot { pitch: 0, beat: 3.25 },
            "60@0+1 64@1+1 67@2.5+1 70@3.25+0.5",
            6.0,
            "pasted 1 note",
        ),
    ];
    for (what, value, at, want, length, said) in rows {
        let mut song = song();
        let clips = song.only_a();
        let Edited::Done(put) = song.session.roll_put(&clips, &held(value), at, None, 1.0).expect("a paste") else { panic!("{what}: refused") };
        assert_eq!((song.notes(song.a).as_str(), song.length(song.a), put.said.text.as_str()), (want, length, said), "{what}");
    }
}

#[test]
fn a_clip_that_refuses_an_edit_keeps_its_notes() {
    let mut song = song();
    let mut clips = song.both(0);
    clips[1].refusal = Some("s1 is a derived take".into());
    let all = region(NoteShape::Char, (0.0, 0.0), (0.0, 8.0));
    let deleted = song.session.roll_delete(&clips, all, None).expect("a delete");
    assert_eq!(deleted, Edited::Refused("s1 is a derived take".into()), "the delete");
    let into_b = held(json!({ "kind": "notes", "shape": "char", "length": 1.0, "notes": [note(70, 0.0)] }));
    let put = song.session.roll_put(&clips, &into_b, NoteSpot { pitch: 0, beat: 4.0 }, Some(song.b), 1.0).expect("a paste");
    assert_eq!(put, Edited::Refused("s1 is a derived take".into()), "the paste");
    let unchanged = ("60@0+1 64@1+1 67@2.5+1".to_owned(), "62@0+1".to_owned());
    assert_eq!((song.notes(song.a), song.notes(song.b)), unchanged, "nothing changes");
    let into_a = song.session.roll_put(&clips, &into_b, NoteSpot { pitch: 0, beat: 3.0 }, Some(song.a), 1.0).expect("a paste");
    assert!(matches!(into_a, Edited::Done(NotesPut { pasted: 1, .. })), "a paste into the clip that takes edits: {into_a:?}");
}

/// The cursor of the roll on `clips`, at `pitch` and `beat`.
fn spot(clips: Vec<RollClip>, pitch: i32, beat: f64) -> RollPasteSpot {
    RollPasteSpot { clips, beat, pitch, step: 1.0 }
}

fn pasted(song: &mut Song, value: Value, before: bool, count: u32, at: &RollPasteSpot, last: Option<LastPaste>) -> RollPasted {
    match song.session.roll_paste(&held(value), before, count, at, last).expect("a paste") {
        Edited::Done(pasted) => pasted,
        Edited::Refused(refusal) => panic!("refused: {refusal}"),
    }
}

#[test]
fn a_paste_in_the_roll_starts_after_the_note_under_the_cursor_or_at_it() {
    let one = || json!({ "kind": "notes", "shape": "block", "top": 64, "length": 0.5, "notes": [short(64, 0.0)] });
    let rows: [(&str, bool, u32, f64, &str, f64); 3] = [
        ("p after the note under the cursor", false, 1, 1.25, "60@0+1 64@1+1 64@2+0.5 67@2.5+1", 2.0),
        ("P at the cursor", true, 1, 3.0, "60@0+1 64@1+1 67@2.5+1 64@3+0.5", 3.0),
        ("a count pastes one after another", true, 2, 3.0, "60@0+1 64@1+1 67@2.5+1 64@3+0.5 64@3.5+0.5", 3.5),
    ];
    for (what, before, count, beat, want, cursor) in rows {
        let mut song = song();
        let at = spot(song.only_a(), 64, beat);
        let done = pasted(&mut song, one(), before, count, &at, None);
        assert_eq!((song.notes(song.a).as_str(), done.beat), (want, Some(cursor)), "{what}");
    }
}

#[test]
fn a_paste_right_after_a_paste_goes_on_from_its_end() {
    let mut song = song();
    let value = json!({ "kind": "notes", "shape": "char", "length": 0.5, "notes": [short(72, 0.0)] });
    let at = spot(song.only_a(), 72, 3.0);
    let first = pasted(&mut song, value.clone(), false, 1, &at, None);
    assert_eq!(first.last.map(|last| (last.on, last.beat, last.finish)), Some((PastedOn::Clip(song.a), 3.0, 3.5)));
    let second = pasted(&mut song, value.clone(), false, 1, &at, first.last);
    assert_eq!(song.notes(song.a), "60@0+1 64@1+1 67@2.5+1 72@3+0.5 72@3.5+0.5", "the second paste starts where the first ended");
    let stale = second.last.map(|last| LastPaste { edits: last.edits.saturating_sub(1), ..last });
    let moved = spot(song.only_a(), 60, 3.5);
    let third = pasted(&mut song, value.clone(), false, 1, &moved, stale);
    assert_eq!(third.beat, Some(3.5), "after another edit, the paste is at the cursor, not where the last paste ended");
    let off_tick = Some(LastPaste { on: PastedOn::Clip(song.a), beat: 0.5 + 1e-7, finish: 4.5, page: None, edits: song.session.doc.changes() });
    let on_tick = spot(song.only_a(), 72, 0.5);
    let fourth = pasted(&mut song, value, false, 1, &on_tick, off_tick);
    assert_eq!(fourth.beat, Some(4.5), "a last paste that started off the tick of the cursor still goes on");
}

#[test]
fn a_paste_in_one_view_does_not_go_on_from_a_paste_in_the_other() {
    let mut song = song();
    let part = song.part;
    let map = RowMap { parts: vec![part], scope_parts: vec![part], ..RowMap::default() };
    let range = json!({ "kind": "range", "length": 1.0, "rows": [[]] });
    let place = |last: Option<LastPaste>| PastePlace { map: &map, part: Some(part), on_master: false, beat: 12.0, ripple: crate::session::RippleMode::Off, last };
    let arranged = song.session.arrange_paste(Some(&range), false, 1, &place(None)).expect("a paste in the arrange view");
    assert_eq!(arranged.last.map(|last| (last.on, last.finish)), Some((PastedOn::Row(1), 13.0)), "the arrange paste");
    let notes = json!({ "kind": "notes", "shape": "block", "top": 72, "length": 0.5, "notes": [short(72, 0.0)] });
    let in_b = spot(vec![RollClip { clip: song.b, offset: 4.0, ..RollClip::default() }], 72, 12.0);
    let rolled = pasted(&mut song, notes, false, 1, &in_b, arranged.last);
    assert_eq!(rolled.beat, Some(12.0), "p in the roll at the cursor, not where the arrange paste ended");
    let again = song.session.arrange_paste(Some(&range), false, 1, &place(rolled.last)).expect("a paste in the arrange view");
    assert_eq!(again.moved, Some(PasteMove::Beat(13.0)), "p in the arrange view after the clip under the cursor, not where the roll paste ended");
}

#[test]
fn a_paste_that_reaches_a_clip_that_refuses_edits_changes_nothing() {
    let piece = |beat: f64, pitch: u8| {
        json!({ "beat": beat, "row": 0, "value": { "kind": "notes", "shape": "block", "top": pitch, "length": 1.0, "notes": [note(pitch, 0.0)] } })
    };
    let rows = [
        ("the second piece lands in the locked clip", json!({ "kind": "pieces", "pieces": [piece(0.0, 64), piece(4.0, 62)] }), 1, 0.0),
        ("the second round of 3p lands in the locked clip", json!({ "kind": "notes", "shape": "block", "top": 70, "length": 2.0, "notes": [note(70, 0.0)] }), 3, 2.0),
    ];
    for (what, value, count, beat) in rows {
        let mut song = song();
        let mut clips = song.both(0);
        clips[1].refusal = Some("s1 is a derived take".into());
        let done = song.session.roll_paste(&held(value), true, count, &spot(clips, 70, beat), None).expect("a paste");
        assert_eq!(done, Edited::Refused("s1 is a derived take".into()), "{what}");
        let unchanged = ("60@0+1 64@1+1 67@2.5+1", "62@0+1", 4.0);
        assert_eq!((song.notes(song.a).as_str(), song.notes(song.b).as_str(), song.length(song.a)), unchanged, "{what}: nothing changes");
    }
}

#[test]
fn a_register_of_pieces_puts_each_piece_where_it_was_from_the_first() {
    let mut song = song();
    let piece = |beat: f64, pitch: u8| {
        json!({ "beat": beat, "row": 0, "value": { "kind": "notes", "shape": "block", "top": pitch, "length": 1.0, "notes": [note(pitch, 0.0)] } })
    };
    let pieces = json!({ "kind": "pieces", "pieces": [piece(0.0, 64), piece(2.0, 62)] });
    let at = spot(song.both(0), 70, 4.0);
    let done = pasted(&mut song, pieces, true, 1, &at, None);
    assert_eq!(song.notes(song.b), "62@0+1 70@0+1 68@2+1", "the second piece two beats on and two pitches down");
    assert_eq!(done.said.last().map(|said| said.text.as_str()), Some("pasted 2 pieces over 3 beats"));
}

#[test]
fn a_register_of_pieces_has_one_span_for_every_kind_of_piece() {
    let piece = |beat: f64, value: Value| json!({ "beat": beat, "value": value });
    let notes = json!({ "kind": "notes", "shape": "char", "length": 1.0, "notes": [] });
    let clip = json!({ "kind": "clip", "length": 2.5 });
    let pieces = [piece(0.0, notes.clone()), piece(3.0, clip), piece(1.0, notes)];
    let Held::Pieces(held) = held(json!({ "kind": "pieces", "pieces": pieces })) else { panic!("pieces") };
    assert_eq!(held.span.to_bits(), 5.5_f64.to_bits(), "the end of the last piece, whatever its kind: {}", held.span);
    let pieces: Vec<crate::session::register::Piece> = pieces.into_iter().map(|piece| serde_json::from_value(piece).unwrap()).collect();
    assert_eq!(held.span.to_bits(), crate::session::pieces_span(&pieces).to_bits(), "the span of the value is the span that the paste reads");
}

#[test]
fn a_note_is_picked_by_its_region_and_its_selection() {
    use NoteShape::{Block, Char, Line};
    let chosen = Chosen::of(&[ChosenNotes { clip: 3, notes: vec![7] }]);
    let rows: [(&str, NoteRegion, Option<Id>, bool, bool); 6] = [
        ("a note of the clip in the selection", region(Char, (0.0, 0.0), (0.0, 4.0)), Some(3), true, true),
        ("a note of another clip", region(Char, (0.0, 0.0), (0.0, 4.0)), Some(4), true, false),
        ("without a clip, a note of any clip", region(Char, (0.0, 0.0), (0.0, 4.0)), None, true, true),
        ("a note outside the region", region(Block, (61.0, 70.0), (0.0, 4.0)), Some(3), true, false),
        ("the pitches of a line", region(Line, (60.0, 60.0), (9.0, 9.0)), Some(3), true, true),
        ("no selection", region(Char, (0.0, 0.0), (0.0, 4.0)), Some(4), false, true),
    ];
    for (what, region, clip, selected, want) in rows {
        assert_eq!(region.picks(selected.then_some(&chosen), clip, 7, 60, 1.0), want, "{what}");
    }
}

#[test]
fn a_change_of_the_value_of_a_note_finds_the_note_in_the_clips_of_the_roll_and_keeps_its_range() {
    let rows: [(i64, f64, NoteValue, i32, &str, &str); 10] = [
        (60, 0.5, NoteValue::Pitch(2), 0, "62@0+1 64@1+1 67@2.5+1", "62@0+1"),
        (64, 1.0, NoteValue::Pitch(100), 0, "60@0+1 127@1+1 67@2.5+1", "62@0+1"),
        (60, 0.0, NoteValue::Pitch(-100), 0, "0@0+1 64@1+1 67@2.5+1", "62@0+1"),
        (65, 4.0, NoteValue::Pitch(1), 3, "60@0+1 64@1+1 67@2.5+1", "63@0+1"),
        (62, 4.0, NoteValue::Pitch(1), 3, "60@0+1 64@1+1 67@2.5+1", "62@0+1"),
        (61, 0.0, NoteValue::Pitch(1), 0, "60@0+1 64@1+1 67@2.5+1", "62@0+1"),
        (67, 3.4, NoteValue::Pitch(-1), 0, "60@0+1 64@1+1 66@2.5+1", "62@0+1"),
        (60, 0.0, NoteValue::Pitch(i32::MAX), 0, "127@0+1 64@1+1 67@2.5+1", "62@0+1"),
        (65, 4.0, NoteValue::Pitch(-100), 3, "60@0+1 64@1+1 67@2.5+1", "0@0+1"),
        (65, 4.0, NoteValue::Pitch(100), 3, "60@0+1 64@1+1 67@2.5+1", "127@0+1"),
    ];
    for (pitch, beat, change, shift, a, b) in rows {
        let mut song = song();
        let clips = song.both(shift);
        let changed = song.session.roll_note_value(&clips, pitch, beat, change).expect("the change");
        assert_eq!((song.notes(song.a), song.notes(song.b)), (a.to_owned(), b.to_owned()), "{change:?} on {pitch} at {beat}, b shifted by {shift}");
        assert_eq!(changed, a != "60@0+1 64@1+1 67@2.5+1" || b != "62@0+1", "whether a note changed: {change:?} on {pitch} at {beat}");
    }
}

#[test]
fn a_change_of_the_velocity_of_a_note_stays_from_1_to_127() {
    for (by, want) in [(10, 110), (100, 127), (-99, 1), (-200, 1), (i32::MAX, 127), (i32::MIN, 1)] {
        let mut song = song();
        let clips = song.only_a();
        assert!(song.session.roll_note_value(&clips, 60, 0.0, NoteValue::Velocity(by)).expect("the change"), "a note changed");
        let velocity = song.session.doc.clip_notes(song.a).expect("notes")[0].velocity.0;
        assert_eq!(velocity, want, "the velocity after {by}");
    }
}

#[test]
fn a_step_moves_the_notes_of_each_clip_and_stops_at_the_limits() {
    let all = region(NoteShape::Char, (0.0, 0.0), (0.0, 8.0));
    let rows: [(&str, NoteStep, &str, &str); 3] = [
        ("later", NoteStep { by: 0.5, ..NoteStep::default() }, "60@0.5+1 v100, 64@1.5+1 v100, 67@3+1 v100", "62@0.5+1 v100"),
        ("no note goes before its clip", NoteStep { by: -1.0, ..NoteStep::default() }, "60@0+1 v100, 64@0+1 v100, 67@1.5+1 v100", "62@0+1 v100"),
        ("as loud as a note can be", NoteStep { louder: 40, ..NoteStep::default() }, "60@0+1 v127, 64@1+1 v127, 67@2.5+1 v127", "62@0+1 v127"),
    ];
    for (what, step, a, b) in rows {
        let mut song = song();
        let clips = song.both(0);
        let Edited::Done(count) = song.session.roll_step(&clips, all, step, None).expect("a step") else { panic!("{what}: refused") };
        let notes = |clip: Id| {
            let notes = song.session.doc.clip_notes(clip).expect("notes");
            notes.iter().map(|n| format!("{}@{}+{} v{}", n.pitch, n.start, n.length, n.velocity.0)).collect::<Vec<_>>().join(", ")
        };
        assert_eq!((count, notes(song.a).as_str(), notes(song.b).as_str()), (4, a, b), "{what}");
    }
    let mut song = song();
    let mut clips = song.both(0);
    clips[1].refusal = Some("s1 is a derived take".into());
    let before = song.notes(song.a);
    assert!(matches!(song.session.roll_step(&clips, all, NoteStep { by: 1.0, ..NoteStep::default() }, None), Ok(Edited::Refused(_))));
    assert_eq!(song.notes(song.a), before, "no clip changes when one refuses");
    assert_eq!(song.session.roll_first(&clips, region(NoteShape::Char, (0.0, 0.0), (0.5, 8.0)), None).expect("the first"), Some((1.0, 1.0)));
}
