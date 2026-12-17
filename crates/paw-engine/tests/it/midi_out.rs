//! MIDI output: what an engine's parts send is stamped with when it is
//! heard, on their port and channel, and a part that stops ends its notes.
//! The ports that get the song's clock get its ticks on the frames of
//! their beats, and Start, Continue, Stop and the song position as the
//! song starts, stops and jumps.
//!
//! No test here opens the ALSA sequencer: it is shared by every process of
//! the machine, and a test that listens there hears the notes of others.
//! The unit tests in `src/midi_out.rs` check where a route's messages go
//! and in which form, with a spy in place of the sequencer, and what paw
//! asks the sequencer for (`queue_time`). The round trip through the
//! sequencer is `tests/midi_out.lua` and `tests/midi2.lua`. How early or
//! late the messages arrive is measured by `benches/midi_lateness.rs`.

use paw_engine::midi::port_key;
use paw_engine::midi_out::{ClockMessage, ClockPorts, Message, MidiOut, MidiOutQueue};
use paw_engine::{
    ClipSet, Engine, EngineHandle, MidiEv, Msg, SchedEntry, Schedule, PartRt, PartSlot,
};
use paw_types::{Attr, Ctl, EventKind, TempoMap, TempoPoint, SigPoint, midi_form::Form};

const RATE: f64 = 48_000.0;

/// What a part sends to end what it plays, on channel 10: its notes, the
/// pedal and the wheel.
const RESET: [EventKind; 3] = [
    EventKind::AllNotesOff,
    EventKind::Control { ctl: Ctl::Cc(64), value: 0.0, ch: 9 },
    EventKind::Control { ctl: Ctl::Bend, value: 0.0, ch: 9 },
];

/// A part that sends to `port` on channel 10 a note held from the first
/// beat and another from the second, at 120 BPM; and what the engine
/// sends out, read where the MIDI output thread reads it.
fn engine_sending_to(port: u32) -> (Engine, EngineHandle, rtrb::Consumer<MidiOut>) {
    let (mut engine, mut handle) = Engine::new(RATE).unwrap();
    let (queue, sent) = MidiOutQueue::unwatched();
    handle.set_midi_output(queue);
    let mut clips = ClipSet::default();
    clips.midi = vec![
        MidiEv { beat: 0.0, kind: EventKind::NoteOn { key: 50, vel: 0.5, ch: 0, attr: Attr::NONE } },
        MidiEv { beat: 1.0, kind: EventKind::NoteOn { key: 52, vel: 0.5, ch: 0, attr: Attr::NONE } },
    ];
    let entries = vec![
        SchedEntry::new(PartSlot(1), PartSlot::MASTER),
        SchedEntry::new(PartSlot::MASTER, PartSlot::NONE),
    ];
    for msg in [
        Msg::InsertPart { slot: PartSlot(1), part: PartRt::new() },
        Msg::SetClips { part: PartSlot(1), clips: Box::new(clips) },
        Msg::SetMidiOutput { part: PartSlot(1), port, channel: 10, form: Form::Auto },
        Msg::SetSchedule(Box::new(Schedule::new(entries, 0))),
        Msg::SetTempo(120.0),
    ] {
        handle.send_while(msg, &mut engine);
    }
    (engine, handle, sent)
}

/// Run `frames` frames in one callback.
fn run(engine: &mut Engine, frames: usize) {
    let (mut left, mut right) = (vec![0.0; frames], vec![0.0; frames]);
    engine.process(&mut left, &mut right);
}

/// Everything the engine has sent since the last read.
fn drain(sent: &mut rtrb::Consumer<MidiOut>) -> Vec<MidiOut> {
    std::iter::from_fn(|| sent.pop().ok()).collect()
}

/// The message of a part in `sent`, if it is one.
fn event_kind(sent: &MidiOut) -> Option<EventKind> {
    match sent.message {
        Message::Event { kind, .. } => Some(kind),
        Message::Clock(_) => None,
    }
}

#[test]
fn an_engine_stamps_what_a_part_plays_and_ends_it_when_stopped() {
    let port = port_key("paw: Synth");
    let (mut engine, mut handle, mut sent) = engine_sending_to(port);

    // One callback a little past the second beat: its stamps all count
    // from the same time, so they are as far apart as the notes.
    handle.send_while(Msg::Play, &mut engine);
    run(&mut engine, 24_480);
    let played = drain(&mut sent);
    handle.send_while(Msg::Stop, &mut engine);
    run(&mut engine, 64);
    let stopped = drain(&mut sent);

    assert!(
        played.iter().chain(&stopped).all(|m| m.port == port
            && matches!(m.message, Message::Event { form: Form::Auto, .. })),
        "all to the part's port, in its form"
    );
    // New clips reset what the part plays first: its first block sends
    // the reset, then both notes on the part's channel.
    let kinds: Vec<EventKind> = played.iter().filter_map(event_kind).collect();
    let mut want = RESET.to_vec();
    want.extend([
        EventKind::NoteOn { key: 50, vel: 0.5, ch: 9, attr: Attr::NONE },
        EventKind::NoteOn { key: 52, vel: 0.5, ch: 9, attr: Attr::NONE },
    ]);
    assert_eq!(kinds, want, "the reset, then both notes on the part's channel");
    // A beat at 120 BPM is 500 ms. A frame turned into nanoseconds is
    // rounded down, so the stamps may be some nanoseconds off, never a
    // frame (20 833 ns at 48 kHz).
    let apart = played[4].at - played[3].at;
    assert!(apart.abs_diff(500_000_000) < 1_000, "a beat apart: {apart} ns");
    // Stopped: the held notes end, and the pedal and the wheel go back.
    let kinds: Vec<EventKind> = stopped.iter().filter_map(event_kind).collect();
    assert_eq!(kinds, RESET, "the notes ended when the part stopped");
}

/// The port that gets the song's clock in these tests.
const GEAR: &str = "Drums: in";

/// An engine on `map` that sends the song's clock to [`GEAR`], and what
/// it sends.
fn engine_with_clock(map: TempoMap) -> (Engine, EngineHandle, rtrb::Consumer<MidiOut>) {
    let (mut engine, mut handle) = Engine::new(RATE).unwrap();
    let (queue, sent) = MidiOutQueue::unwatched();
    handle.set_midi_output(queue);
    let ports = ClockPorts::new(&[port_key(GEAR)]).expect("one port");
    for msg in [Msg::SetTempoMap(Box::new(map)), Msg::SetClockOut(ports)] {
        handle.send_while(msg, &mut engine);
    }
    (engine, handle, sent)
}

/// The clock messages in `sent`, each with its frame from the first
/// message of a callback: the stamps of one callback count from one time.
fn clock_frames(sent: &[MidiOut]) -> Vec<(u64, ClockMessage)> {
    let Some(first) = sent.first() else { return Vec::new() };
    sent.iter()
        .map(|m| {
            assert_eq!(m.port, port_key(GEAR), "only the clock's port gets messages");
            let Message::Clock(clock) = m.message else { panic!("a part's message: {m:?}") };
            // A frame turned into nanoseconds is rounded down: some
            // nanoseconds, far under a frame.
            let frame = ((m.at - first.at) * 48_000 + 500_000_000) / 1_000_000_000;
            (frame, clock)
        })
        .collect()
}

/// 120 BPM, and from beat 1 60 BPM: a tick is 1000 frames, then 2000.
fn slower_from_beat_1() -> TempoMap {
    let t = |beat, bpm| TempoPoint { beat, bpm, ramp: false };
    TempoMap::new(&[t(0.0, 120.0), t(1.0, 60.0)], &[SigPoint { beat: 0.0, num: 4, den: 4 }])
}

#[test]
fn a_tick_is_on_the_frame_of_its_beat_on_the_tempo_map() {
    let from_0_at_120: Vec<u64> = (0..48).map(|k| k * 1000).collect();
    let slower: Vec<u64> = (0..24).map(|k| k * 1000).chain((24..48).map(|k| 24_000 + (k - 24) * 2000)).collect();
    let from_sixteenth_1: Vec<u64> = (0..45).map(|k| 3600 + k * 1000).collect();
    let rows = [
        ("120 BPM from bar 1", TempoMap::constant(120.0, 4, 4), 0.0, 48_000, from_0_at_120),
        ("60 BPM from beat 1", slower_from_beat_1(), 0.0, 72_000, slower),
        ("from beat 0.1, the next sixteenth", TempoMap::constant(120.0, 4, 4), 0.1, 48_000, from_sixteenth_1),
    ];
    for (name, map, from, frames, want) in rows {
        let (mut engine, mut handle, mut sent) = engine_with_clock(map);
        handle.send_while(Msg::Seek(from), &mut engine);
        handle.send_while(Msg::Play, &mut engine);
        run(&mut engine, frames);
        let ticks: Vec<u64> = clock_frames(&drain(&mut sent))
            .into_iter()
            .filter_map(|(frame, clock)| (clock == ClockMessage::Tick).then_some(frame))
            .collect();
        // Off the plain arithmetic of one tempo, a beat goes to seconds
        // and back with a rounding: a tick can be on the frame before.
        assert_eq!(ticks.len(), want.len(), "{name}: {ticks:?}");
        for (got, want) in ticks.iter().zip(&want) {
            assert!(got.abs_diff(*want) <= 1, "{name}: a tick on frame {got}, not {want}: {ticks:?}");
        }
    }
}

/// A name, the steps before a first callback and a second, and what the
/// second sends besides its ticks.
type Row = (&'static str, &'static [Step], &'static [Step], &'static [ClockMessage]);

/// What a test does to the transport before a callback.
#[derive(Clone, Copy)]
enum Step {
    Play,
    Stop,
    Seek(f64),
    Loop(f64, f64),
}

impl Step {
    fn msg(self) -> Msg {
        match self {
            Step::Play => Msg::Play,
            Step::Stop => Msg::Stop,
            Step::Seek(beat) => Msg::Seek(beat),
            Step::Loop(start, end) => Msg::SetLoop { enabled: true, start, end },
        }
    }
}

#[test]
fn the_gear_is_told_where_the_song_starts_stops_and_jumps() {
    use ClockMessage::{Continue, SongPosition, Start, Stop};
    // Each row: the steps of a first beat, those of a second, and what the
    // second beat sends besides its ticks. Bar 5 is beat 16, the
    // sixteenth 64.
    let rows: [Row; 8] = [
        ("play from bar 1", &[], &[Step::Play], &[Start]),
        ("play from bar 5", &[Step::Seek(16.0)], &[Step::Play], &[SongPosition(64), Continue]),
        ("play from between two sixteenths", &[Step::Seek(16.1)], &[Step::Play], &[SongPosition(65), Continue]),
        ("stop", &[Step::Play], &[Step::Stop], &[Stop]),
        ("seek while stopped", &[], &[Step::Seek(8.0)], &[SongPosition(32)]),
        ("seek while playing", &[Step::Play], &[Step::Seek(16.0)], &[Stop, SongPosition(64), Continue]),
        ("the loop wraps", &[Step::Loop(4.0, 8.0), Step::Seek(7.0), Step::Play], &[], &[Stop, SongPosition(16), Continue]),
        ("the loop wraps to bar 1", &[Step::Loop(0.0, 4.0), Step::Seek(3.0), Step::Play], &[], &[Stop, Start]),
    ];
    for (name, first, second, want) in rows {
        let (mut engine, mut handle, mut sent) = engine_with_clock(TempoMap::constant(120.0, 4, 4));
        for steps in [first, second] {
            drain(&mut sent);
            for step in steps {
                handle.send_while(step.msg(), &mut engine);
            }
            run(&mut engine, 24_000);
        }
        let told: Vec<ClockMessage> = clock_frames(&drain(&mut sent))
            .into_iter()
            .map(|(_, clock)| clock)
            .filter(|clock| *clock != ClockMessage::Tick)
            .collect();
        assert_eq!(told, want, "{name}");
    }
}

#[test]
fn a_tick_and_a_note_on_one_beat_leave_together() {
    let port = port_key("paw: Synth");
    let (mut engine, mut handle, mut sent) = engine_sending_to(port);
    let ports = ClockPorts::new(&[port_key(GEAR)]).expect("one port");
    handle.send_while(Msg::SetClockOut(ports), &mut engine);
    handle.send_while(Msg::Play, &mut engine);
    run(&mut engine, 30_000);
    let sent = drain(&mut sent);
    let note = sent
        .iter()
        .find(|m| matches!(m.message, Message::Event { kind: EventKind::NoteOn { key: 52, .. }, .. }))
        .expect("the note on the second beat");
    let tick = sent
        .iter()
        .filter(|m| m.message == Message::Clock(ClockMessage::Tick))
        .nth(24)
        .expect("the tick on the second beat");
    assert_eq!(tick.at, note.at, "the tick of beat 2 leaves with the note of beat 2");
}
