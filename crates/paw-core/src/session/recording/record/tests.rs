//! The tests of the record of a take: the passes, the notes, and a safety
//! copy of it.


use std::sync::Arc;

use paw_engine::PartSlot;
use paw_engine::record::{MidiCapture, TakeShared};
use paw_types::{Attr, Ctl, NoteCtl};
use rtrb::RingBuffer;

use super::super::take::{Take, TakeStart};
use super::*;

const RATE: f64 = 48000.0;
const PART: Id = 7;
const SLOT: PartSlot = PartSlot(3);

/// A take with no audio, and the producer ends that the engine fills.
struct Captured {
    take: Take,
    shared: Arc<TakeShared>,
    midi: rtrb::Producer<MidiCapture>,
    wraps: rtrb::Producer<u64>,
}

fn take(looped: Option<(f64, f64)>, punch: Option<(f64, f64)>) -> Captured {
    let (midi, midi_rx) = RingBuffer::new(64);
    let (wraps, wraps_rx) = RingBuffer::new(16);
    let shared = Arc::new(TakeShared::default());
    let take = Take::new(TakeStart {
        number: 1,
        rate: RATE,
        begins: 0.0,
        shared: shared.clone(),
        files: Vec::new(),
        midi: midi_rx,
        midi_lanes: BTreeMap::new(),
        looped,
        punch,
        wraps: wraps_rx,
        behind: Behind::default(),
        places: BTreeMap::new(),
    });
    Captured { take, shared, midi, wraps }
}

impl Captured {
    fn play(&mut self, beat: f64, pass: u32, kind: EventKind) {
        self.midi.push(MidiCapture { slot: SLOT, beat, kind, pass }).unwrap();
    }

    fn press(&mut self, key: u8, beat: f64, pass: u32) {
        self.play(beat, pass, EventKind::NoteOn { key, vel: 0.5, ch: 0, attr: Attr::NONE });
    }

    fn release(&mut self, key: u8, beat: f64, pass: u32) {
        self.play(beat, pass, EventKind::NoteOff { key, ch: 0 });
    }

    fn collect(&mut self) {
        self.take.collect(|slot| (slot == SLOT).then_some(PART));
    }

    /// The record of the take, which the engine let go of at `end`.
    fn finish(mut self, end: f64) -> TakeRecord {
        self.collect();
        self.shared.close(end);
        self.take.finish().0
    }

    /// The same, with a capture from `start`.
    fn ran(self, start: f64, end: f64) -> TakeRecord {
        TakeRecord { start: Some(start), ..self.finish(end) }
    }
}

/// (pass, start, length) of each note of `record`, by pass.
fn notes(record: &TakeRecord) -> Vec<(u32, f64, f64)> {
    let played = record.played();
    played.notes.iter().flat_map(|((_, pass), notes)| notes.iter().map(|n| (*pass, n.start, n.length))).collect()
}

fn pitches(record: &TakeRecord) -> Vec<u8> {
    record.played().notes[&(PART, 0)].iter().map(|n| n.pitch).collect()
}

fn pass(index: u32, start: f64, end: f64, seconds: f64) -> Pass {
    Pass { index, start, end, seconds }
}

#[test]
fn a_take_is_done_only_when_the_engine_has_let_go_of_it() {
    let captured = take(None, None);
    assert!(!captured.take.is_done(), "a take the engine still holds");
    captured.shared.close(4.0);
    assert!(captured.take.is_done(), "a take the engine let go of, with no files");
}

#[test]
fn a_take_that_never_went_round_is_one_pass() {
    let (passes, over) = take(Some((0.0, 8.0)), None).ran(1.0, 5.0).passes(&TempoMap::default());
    assert_eq!(passes, [pass(0, 1.0, 5.0, 0.0)]);
    assert_eq!(over, None, "a loop it never went round holds no takes");
}

#[test]
fn each_time_round_the_loop_is_a_pass_from_its_start() {
    let mut captured = take(Some((4.0, 8.0)), None);
    captured.wraps.push(96000 + 48000).unwrap();
    captured.wraps.push(2 * 96000 + 48000).unwrap();
    let (passes, over) = captured.ran(2.0, 6.0).passes(&TempoMap::default());
    assert_eq!(passes, [pass(0, 2.0, 8.0, 0.0), pass(1, 4.0, 8.0, 3.0), pass(2, 4.0, 6.0, 5.0)]);
    assert_eq!(over, Some((4.0, 8.0)));
}

#[test]
fn a_punched_take_keeps_only_the_rounds_that_captured() {
    let mut captured = take(Some((0.0, 8.0)), Some((2.0, 4.0)));
    // Round 0 captured 48000 frames, round 1 nothing, round 2 is the last.
    captured.wraps.push(48000).unwrap();
    captured.wraps.push(48000).unwrap();
    let (passes, over) = captured.ran(2.0, 3.0).passes(&TempoMap::default());
    assert_eq!(passes, [pass(0, 2.0, 4.0, 0.0), pass(2, 2.0, 3.0, 1.0)]);
    assert_eq!(over, Some((2.0, 4.0)), "two rounds are takes of one clip over the range");
}

#[test]
fn notes_held_at_the_end_are_ended_in_the_order_of_their_keys() {
    let mut captured = take(None, None);
    for key in (60..72).rev() {
        captured.press(key, 1.0, 0);
    }
    assert_eq!(pitches(&captured.finish(2.0)), (60..72).collect::<Vec<u8>>());
}

#[test]
fn all_notes_off_ends_the_held_notes_in_the_order_of_their_keys() {
    let mut captured = take(None, None);
    for key in (60..72).rev() {
        captured.press(key, 1.0, 0);
    }
    captured.play(2.0, 0, EventKind::AllNotesOff);
    assert_eq!(pitches(&captured.finish(4.0)), (60..72).collect::<Vec<u8>>());
}

#[test]
fn notes_are_collected_by_the_round_they_began_in() {
    let mut captured = take(Some((0.0, 4.0)), None);
    captured.press(60, 1.0, 0);
    captured.release(60, 2.0, 0);
    // Held across the jump back: it ends at the loop's end.
    captured.press(62, 3.0, 0);
    captured.wraps.push(96000).unwrap();
    captured.release(62, 0.5, 1);
    captured.press(99, 0.25, 1);
    // An all-notes-off of a slot with no part ends none of them.
    captured.midi.push(MidiCapture { slot: PartSlot(9), beat: 0.5, kind: EventKind::AllNotesOff, pass: 1 }).unwrap();
    captured.collect();
    captured.release(99, 1.25, 1);
    // Still held when the engine lets go of the take, at beat 1.5.
    captured.press(64, 1.0, 1);
    let record = captured.finish(1.5);
    assert_eq!(notes(&record), [(0, 1.0, 1.0), (0, 3.0, 1.0), (1, 0.25, 1.0), (1, 1.0, 0.5)]);
}

#[test]
fn a_record_read_from_a_safety_copy_plays_each_message_as_before() {
    let mut captured = take(Some((0.0, 4.0)), Some((1.0, f64::INFINITY)));
    let attr = Attr { kind: 3, data: 40960 };
    captured.play(1.1, 0, EventKind::NoteOn { key: 60, vel: 0.1, ch: 2, attr });
    captured.play(1.2, 0, EventKind::NoteControl { key: 60, ctl: NoteCtl::Bend, value: 1.0 / 3.0, ch: 2 });
    captured.play(1.3, 0, EventKind::NoteControl { key: 60, ctl: NoteCtl::Registered(74), value: 0.7, ch: 2 });
    captured.release(60, 1.4, 0);
    captured.play(1.5, 0, EventKind::Control { ctl: Ctl::Cc(64), value: 1.0, ch: 0 });
    captured.play(1.6, 0, EventKind::Control { ctl: Ctl::Bend, value: -0.123_456_789, ch: 0 });
    captured.play(1.7, 0, EventKind::Program { program: 5, bank: Some(1000), ch: 0 });
    captured.press(64, 3.5, 0);
    captured.wraps.push(72000).unwrap();
    let record = captured.ran(1.0, 2.0);

    let text = serde_json::to_string(&record).unwrap();
    let read: TakeRecord = serde_json::from_str(&text).unwrap();

    let (mut was, mut is) = (record.played(), read.played());
    assert_eq!(is.take(PART, 0), was.take(PART, 0));
    assert_eq!(read.passes(&TempoMap::default()), record.passes(&TempoMap::default()));
}

/// The record at the start of a take gives, with the length of its file, the
/// passes that the take had when the file got that long.
#[test]
fn a_record_from_the_start_of_a_take_finds_its_passes_from_the_length_of_the_file() {
    struct Row {
        what: &'static str,
        looped: Option<(f64, f64)>,
        punch: Option<(f64, f64)>,
        begins: f64,
        wrapped: &'static [u64],
        end: f64,
        frames: u64,
    }
    let rows = [
        Row { what: "no loop", looped: None, punch: None, begins: 2.0, wrapped: &[], end: 6.0, frames: 96000 },
        Row { what: "a lead-in", looped: Some((4.0, 8.0)), punch: None, begins: 2.0, wrapped: &[144_000, 240_000], end: 7.0, frames: 312_000 },
        Row { what: "after the loop", looped: Some((0.0, 4.0)), punch: None, begins: 6.0, wrapped: &[], end: 20.0, frames: 336_000 },
        Row { what: "a punch", looped: None, punch: Some((2.0, 4.0)), begins: 2.0, wrapped: &[], end: 4.0, frames: 48000 },
        Row { what: "a punch in a loop", looped: Some((0.0, 8.0)), punch: Some((2.0, 4.0)), begins: 2.0, wrapped: &[48000, 96000], end: 3.0, frames: 120_000 },
        Row { what: "a pre-roll into a loop", looped: Some((0.0, 4.0)), punch: Some((2.0, f64::INFINITY)), begins: 2.0, wrapped: &[48000, 144_000], end: 1.0, frames: 168_000 },
    ];
    let map = TempoMap::default();
    for Row { what, looped, punch, begins, wrapped, end, frames } in rows {
        let whole = TakeRecord { begins, wrapped: wrapped.to_vec(), ..take(looped, punch).ran(begins, end) };
        let first = TakeRecord { start: None, wrapped: Vec::new(), end: begins, ..whole.clone() };
        let seconds = frames as f64 / RATE;
        for (from, record) in [("its start", &first), ("its end", &whole)] {
            assert_eq!(record.at_seconds(seconds, &map).passes(&map), whole.passes(&map), "{what}, from the record of {from}");
        }
    }
}

#[test]
fn a_take_past_its_punch_range_finds_its_passes_from_the_next_time_round() {
    let map = TempoMap::default();
    let whole = TakeRecord { wrapped: vec![0, 48000], ..take(Some((0.0, 8.0)), Some((2.0, 4.0))).ran(2.0, 3.0) };
    let first = TakeRecord { start: None, begins: 6.0, wrapped: Vec::new(), ..whole.clone() };
    let places = |record: &TakeRecord| -> Vec<(f64, f64, f64)> {
        record.passes(&map).0.iter().map(|pass| (pass.start, pass.end, pass.seconds)).collect()
    };
    assert_eq!(places(&first.at_seconds(1.5, &map)), places(&whole));
}

#[test]
fn a_file_with_less_sound_than_the_record_ends_where_its_sound_ends() {
    let map = TempoMap::default();
    let record = TakeRecord { wrapped: vec![96000, 192_000], ..take(Some((0.0, 4.0)), None).ran(0.0, 2.0) };
    let (passes, _) = record.at_seconds(3.0, &map).passes(&map);
    assert_eq!(passes, [pass(0, 0.0, 4.0, 0.0), pass(1, 0.0, 2.0, 2.0)]);
}
