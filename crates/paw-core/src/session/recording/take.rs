//! The state of takes: the take that records, the takes that close, and
//! what each take collects of the engine's captures. It knows no session:
//! the glue in `session/recording.rs` starts takes and makes their clips.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;

use paw_engine::PartSlot;
use paw_engine::record::{self, MidiCapture, TakeShared};
use paw_types::{EventKind, TempoMap};
use rtrb::Consumer;
use schemars::JsonSchema;
use serde::Serialize;

use crate::model::nest::{Place, Span};
use crate::model::{Control, Id, LaneId, Note, NoteAttr, Velocity};
use crate::session::files_watch::OwnFile;

/// What records takes: the take under way, the takes that close, how many
/// takes were begun, and how much earlier recordings are moved.
#[derive(Default)]
pub(in crate::session) struct Recorder {
    /// The take that records now. A stop moves it to `closing`.
    take: Option<Take>,
    /// Takes that the engine was told to let go of, in the order they
    /// stopped. `Session::poll_takes` removes each one when it is done.
    closing: Vec<Take>,
    /// Takes begun so far: the next take's number is one more.
    takes: u32,
    /// Milliseconds to move recordings earlier by, on top of what the audio
    /// system reports: found by recording the metronome through a loop-back.
    offset: f64,
    /// What a test makes go wrong in the next take.
    faults: Option<TakeFaults>,
    /// The blocks that the window which started the record was entered
    /// through: the takes of a part of a subproject go into these.
    through: Vec<Id>,
    /// What became clips of the take before the last one and of the takes
    /// since, with the place of the part of each clip.
    clips: HashMap<Id, (TakeClip, Place)>,
}

/// What a take was, for one of the clips that it became
/// (`paw.api.take_clip`).
#[derive(Clone, Debug, Serialize, JsonSchema)]
pub(crate) struct TakeClip {
    /// The number of the take.
    take: u32,
    /// The blocks that place the part in the song, from the song inwards:
    /// none for a part of the song.
    path: Vec<Id>,
    /// The beats of the song from which and to which the clip was played,
    /// also where the clip leaves some of it out.
    from: f64,
    to: f64,
    /// The beat of the part that the take put the start of the clip at.
    start: f64,
    /// The take ended before beat 0 of its subproject, and is there whole:
    /// the clip does not sound where it was played.
    moved: bool,
    /// The beats of the part from the start of the clip back to the beat
    /// that played then.
    #[serde(skip)]
    shift: f64,
}

impl TakeClip {
    pub(super) fn new(take: u32, place: &Place, (from, to): (f64, f64), span: Span) -> Self {
        let shift = span.start - span.origin;
        Self { take, path: place.path.clone(), from, to, start: span.start, moved: shift > 0.0, shift }
    }
}

/// What a test makes go wrong in a take, on the lane of one part: frames
/// of the take that count as a full ring (a start and an end), and the
/// faults of its writer.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TakeFaults {
    pub(crate) part: Id,
    pub(crate) forced_full: Option<(u64, u64)>,
    pub(crate) writer: record::WriterFaults,
}

impl Recorder {
    /// The number of the next take: one more than the takes begun so far.
    pub(super) fn next_number(&mut self) -> u32 {
        self.takes += 1;
        self.takes
    }

    /// The blocks that the window which started the record was entered
    /// through.
    pub(in crate::session) fn through(&self) -> &[Id] {
        &self.through
    }

    /// Forget the clips of takes: the project that has them goes away.
    pub(in crate::session) fn forget(&mut self) {
        self.clips.clear();
    }

    /// Keep what the take was for its clip `id`.
    pub(super) fn keep(&mut self, id: Id, clip: TakeClip, place: &Place) {
        self.clips.insert(id, (clip, place.clone()));
    }

    /// Let the clip `piece`, cut from the clip `id`, be a clip of the same
    /// take.
    pub(in crate::session) fn cut(&mut self, id: Id, piece: Id) {
        if let Some(kept) = self.clips.get(&id).cloned() {
            self.clips.insert(piece, kept);
        }
    }

    /// What the take was that became the clip `id`: None for the clip of an
    /// older take.
    pub(in crate::session) fn clip(&self, id: Id) -> Option<&TakeClip> {
        self.clips.get(&id).map(|(clip, _)| clip)
    }

    /// The beat of the song at which the beat `beat` of the part of the
    /// clip `id` was played, for a clip that [`Recorder::clip`] knows.
    pub(in crate::session) fn played_at(&self, id: Id, beat: f64) -> Option<f64> {
        self.clips.get(&id).map(|(clip, place)| place.song_beat(beat - clip.shift))
    }

    /// Take the blocks `through` for the takes from now on.
    pub(in crate::session) fn enter(&mut self, through: Vec<Id>) {
        self.through = through;
    }

    /// Record into `take` from now.
    pub(super) fn start(&mut self, take: Take) {
        self.clips.retain(|_, (clip, _)| clip.take + 1 >= take.number);
        self.take = Some(take);
    }

    /// Whether a take records now.
    pub(in crate::session) fn is_recording(&self) -> bool {
        self.take.is_some()
    }

    /// The number of the take that records now.
    pub(in crate::session) fn take_number(&self) -> Option<u32> {
        self.take.as_ref().map(Take::number)
    }

    /// The frames that the disk lost of the take that records now.
    pub(in crate::session) fn dropped(&self) -> u64 {
        self.take.as_ref().map_or(0, |take| take.shared.dropped())
    }

    /// Make the next take go wrong as `faults` say.
    pub(in crate::session) fn set_faults(&mut self, faults: TakeFaults) {
        self.faults = Some(faults);
    }

    /// What goes wrong in the take that begins now: the faults that a
    /// test set, once.
    pub(super) fn take_faults(&mut self) -> Option<TakeFaults> {
        self.faults.take()
    }

    /// The parts of the take that records now whose input lost frames
    /// since the last call gave them, with the frames each lost so far.
    /// Each part is given once in a take.
    pub(super) fn newly_lost(&mut self) -> Vec<(Id, u64)> {
        let Some(take) = self.take.as_mut() else {
            return Vec::new();
        };
        take.audio
            .iter_mut()
            .filter(|file| !file.told_lost)
            .filter_map(|file| {
                let lost = file.lost.load(Ordering::Relaxed);
                file.told_lost = lost > 0;
                file.told_lost.then_some((file.part, lost))
            })
            .collect()
    }

    /// Whether a file of the take that records now could not be written.
    pub(in crate::session) fn failed(&self) -> bool {
        self.take.as_ref().is_some_and(|take| take.shared.failed())
    }

    /// How many takes close.
    pub(in crate::session) fn closing(&self) -> usize {
        self.closing.len()
    }

    /// Milliseconds to move recordings earlier by.
    pub(in crate::session) fn offset(&self) -> f64 {
        self.offset
    }

    /// Move recordings earlier by `ms` milliseconds, on top of what the
    /// audio system reports.
    pub(in crate::session) fn set_offset(&mut self, ms: f64) {
        self.offset = ms;
    }

    /// Take in what the engine captured for the take that records now.
    pub(super) fn collect(&mut self, part_of: impl Fn(PartSlot) -> Option<Id>) {
        if let Some(take) = self.take.as_mut() {
            take.collect(part_of);
        }
    }

    /// Move the take that records now to the takes that close. Gives false
    /// when no take records.
    pub(super) fn close(&mut self) -> bool {
        let Some(take) = self.take.take() else {
            return false;
        };
        self.closing.push(take);
        true
    }

    /// How many closing takes the engine has let go of, whose writer
    /// threads still write their files.
    pub(super) fn writing(&self) -> usize {
        self.closing.iter().filter(|take| take.shared.closed() && !take.is_done()).count()
    }

    /// Whether the engine still holds a closing take.
    pub(super) fn letting_go(&self) -> bool {
        self.closing.iter().any(|take| !take.shared.closed())
    }

    /// End each closing take at `position`: the engine that held them is gone.
    pub(super) fn let_go(&self, position: f64) {
        for take in &self.closing {
            take.shared.close(position);
        }
    }

    /// Take out the closing takes that are done, in the order they stopped.
    pub(super) fn take_done(&mut self) -> Vec<Take> {
        if !self.closing.iter().any(Take::is_done) {
            return Vec::new();
        }
        let (done, waiting): (Vec<Take>, Vec<Take>) = std::mem::take(&mut self.closing).into_iter().partition(Take::is_done);
        self.closing = waiting;
        done
    }

    /// Take out every closing take.
    pub(super) fn take_closing(&mut self) -> Vec<Take> {
        std::mem::take(&mut self.closing)
    }

    /// The take that records now, or else the first that closes.
    pub(super) fn in_progress(&self) -> Option<&Take> {
        self.take.iter().chain(&self.closing).next()
    }
}

/// A take: the writer threads that fill its files, and the notes played
/// into armed parts so far.
pub(super) struct Take {
    number: u32,
    shared: Arc<TakeShared>,
    audio: Vec<TakeFile>,
    midi: Consumer<MidiCapture>,
    /// The armed MIDI lane of each part that records notes.
    midi_lanes: HashMap<Id, LaneId>,
    /// Notes still held, by part and key.
    held: BTreeMap<(Id, u8), Held>,
    /// Finished notes by part and time round the loop, with `start` in
    /// project beats.
    notes: BTreeMap<(Id, u32), Vec<Note>>,
    /// Controller moves by part and time round, with `start` in project beats.
    controls: BTreeMap<(Id, u32), Vec<Control>>,
    /// The loop the take goes round, if the loop was on when it began.
    looped: Option<(f64, f64)>,
    /// The range it was punched into, in beats of the song, if punching was
    /// on when it began: only what was played there is captured.
    punch: Option<(f64, f64)>,
    /// The frames captured each time the loop jumped back, as the engine
    /// sends them, and as collected so far.
    wraps: Consumer<u64>,
    wrapped: Vec<u64>,
    /// How far behind the song what it records is, read when it began, so
    /// that a device added while it records does not move all of it.
    behind: Behind,
    /// Where each armed part of a subproject is in the song, read when the
    /// take began: an edit of a block, or a window that leaves the
    /// subproject, does not move the take.
    places: HashMap<Id, Place>,
}

/// Seconds by which what is recorded is behind the song it was played to:
/// sound, and notes (which arrive with no delay of the input).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Behind {
    pub(super) audio: f64,
    pub(super) notes: f64,
}

/// A note still held: the beat it began on, its velocity, which time round
/// the loop it began in, and its attribute.
struct Held {
    start: f64,
    velocity: Velocity,
    pass: u32,
    attr: Option<NoteAttr>,
}

/// The file of one armed audio lane with an input, the thread that
/// writes it, and the frames that its input lost.
pub(super) struct TakeFile {
    pub(super) part: Id,
    pub(super) lane: LaneId,
    pub(super) file: OwnFile,
    pub(super) writer: JoinHandle<record::Written>,
    pub(super) lost: Arc<AtomicU64>,
    /// The user was told that the input lost frames.
    pub(super) told_lost: bool,
}

/// One time round the loop of a take, or the whole of a take that never
/// went round: where it lies on the timeline and where its sound begins in
/// the take's files.
#[derive(Debug, PartialEq)]
pub(super) struct Pass {
    /// Its number among the take's passes, from 0.
    pub(super) index: u32,
    pub(super) start: f64,
    pub(super) end: f64,
    /// Seconds into the files, before the latency is taken off.
    pub(super) seconds: f64,
}

/// What a take starts with: its number, what the engine shares with it,
/// the files that its writers fill, the rings that the engine fills, and
/// where it records.
pub(super) struct TakeStart {
    pub(super) number: u32,
    pub(super) shared: Arc<TakeShared>,
    pub(super) audio: Vec<TakeFile>,
    pub(super) midi: Consumer<MidiCapture>,
    pub(super) midi_lanes: HashMap<Id, LaneId>,
    pub(super) looped: Option<(f64, f64)>,
    pub(super) punch: Option<(f64, f64)>,
    pub(super) wraps: Consumer<u64>,
    pub(super) behind: Behind,
    pub(super) places: HashMap<Id, Place>,
}

impl Take {
    pub(super) fn new(start: TakeStart) -> Self {
        let TakeStart { number, shared, audio, midi, midi_lanes, looped, punch, wraps, behind, places } = start;
        Self {
            number,
            shared,
            audio,
            midi,
            midi_lanes,
            held: BTreeMap::new(),
            notes: BTreeMap::new(),
            controls: BTreeMap::new(),
            looped,
            punch,
            wraps,
            wrapped: Vec::new(),
            behind,
            places,
        }
    }

    /// The number of the take among the takes begun, from 1.
    pub(super) fn number(&self) -> u32 {
        self.number
    }

    /// What the engine and the writer threads share with the take.
    pub(super) fn shared(&self) -> &Arc<TakeShared> {
        &self.shared
    }

    /// Whether the take was punched into a range that ends. A take that
    /// only starts at a playhead after a pre-roll has no end to cover.
    pub(super) fn is_punched(&self) -> bool {
        self.punch.is_some_and(|(_, to)| to.is_finite())
    }

    /// How far behind the song what the take records is, read when it began.
    pub(super) fn behind(&self) -> Behind {
        self.behind
    }

    /// Where `part` is in the song, when it is a part of a subproject.
    pub(super) fn place(&self, part: Id) -> Option<&Place> {
        self.places.get(&part)
    }

    /// The files of the take's armed audio lanes.
    pub(super) fn files(&self) -> &[TakeFile] {
        &self.audio
    }

    /// Take the files out of the take, to make clips of them.
    pub(super) fn take_files(&mut self) -> Vec<TakeFile> {
        std::mem::take(&mut self.audio)
    }

    /// The armed MIDI lane of `part` when the take began.
    pub(super) fn midi_lane(&self, part: Id) -> Option<LaneId> {
        self.midi_lanes.get(&part).copied()
    }

    /// The parts that something was played into.
    pub(super) fn played_parts(&self) -> BTreeSet<Id> {
        self.notes.keys().chain(self.controls.keys()).map(|(part, _)| *part).collect()
    }

    /// Take out the notes and controller moves played into `part` in the
    /// time round `pass`.
    pub(super) fn take_played(&mut self, part: Id, pass: u32) -> (Vec<Note>, Vec<Control>) {
        let notes = self.notes.remove(&(part, pass)).unwrap_or_default();
        let controls = self.controls.remove(&(part, pass)).unwrap_or_default();
        (notes, controls)
    }

    /// Whether the take can become clips: the engine has let go of it, and
    /// each writer thread has finished its file.
    pub(super) fn is_done(&self) -> bool {
        self.shared.closed() && self.shared.writing() == 0
    }

    /// Take in what the engine captured since the last call: the times it
    /// went round the loop, and the notes and controller moves. `part_of`
    /// gives the part of an engine slot; a capture of a slot with no part
    /// is left out.
    pub(super) fn collect(&mut self, part_of: impl Fn(PartSlot) -> Option<Id>) {
        while let Ok(frames) = self.wraps.pop() {
            self.wrapped.push(frames);
        }
        while let Ok(capture) = self.midi.pop() {
            let Some(part) = part_of(capture.slot) else {
                continue;
            };
            let (beat, pass) = (capture.beat, capture.pass);
            match capture.kind {
                EventKind::NoteOn { key, vel, attr, .. } => {
                    // A key struck again ends the note it held.
                    self.end_note(part, key, beat, pass);
                    let velocity = Velocity::from_unit(vel);
                    let held = Held { start: beat, velocity, pass, attr: NoteAttr::of(attr) };
                    self.held.insert((part, key), held);
                }
                EventKind::NoteOff { key, .. } => self.end_note(part, key, beat, pass),
                EventKind::Control { .. } | EventKind::NoteControl { .. } | EventKind::Program { .. } => {
                    if let Some(control) = Control::from_event(beat, capture.kind) {
                        self.controls.entry((part, pass)).or_default().push(control);
                    }
                }
                EventKind::AllNotesOff => {
                    let keys: Vec<u8> =
                        self.held.keys().filter(|(t, _)| *t == part).map(|(_, k)| *k).collect();
                    for key in keys {
                        self.end_note(part, key, beat, pass);
                    }
                }
            }
        }
    }

    /// End a held note at `at`, played in pass `pass`. A note still held
    /// when the loop jumps back ends at the loop's end.
    fn end_note(&mut self, part: Id, key: u8, at: f64, pass: u32) {
        if let Some(held) = self.held.remove(&(part, key)) {
            let at = match self.looped {
                Some((_, end)) if pass > held.pass => end,
                _ => at,
            };
            self.notes.entry((part, held.pass)).or_default().push(Note {
                start: held.start,
                length: (at - held.start).max(1.0 / 128.0),
                pitch: key,
                velocity: held.velocity,
                meta: Default::default(),
                lyric: None,
                id: 0,
                attr: held.attr,
            });
        }
    }

    /// End every note still held at `end`, where the engine let go of the
    /// take, in its last time round.
    pub(super) fn end_held(&mut self, end: f64) {
        let rounds = self.wrapped.len() as u32;
        let held: Vec<(Id, u8)> = self.held.keys().copied().collect();
        for (part, key) in held {
            self.end_note(part, key, end, rounds);
        }
    }

    /// The passes of a take that captured from `start` and was let go of at
    /// `end`, and the range of the clip that holds them as takes when there
    /// are several: the loop, or the punch range.
    pub(super) fn passes(&self, start: f64, end: f64, map: &TempoMap, rate: f64) -> (Vec<Pass>, Option<(f64, f64)>) {
        if let Some(punch) = self.punch {
            let passes = self.punched_passes(punch, start, end, map, rate);
            // Several times round the punch range are takes of one clip
            // over it, as several times round the loop are over the loop.
            let over = (passes.len() > 1).then(|| {
                let stop = self.looped.map_or(punch.1, |(_, loop_end)| punch.1.min(loop_end));
                let begin = match self.looped {
                    Some((loop_start, _)) if !self.is_punched() => loop_start,
                    _ => punch.0,
                };
                (begin, stop)
            });
            return (passes, over);
        }
        let Some((loop_start, loop_end)) = self.looped.filter(|_| !self.wrapped.is_empty()) else {
            return (vec![Pass { index: 0, start, end, seconds: 0.0 }], None);
        };
        // The first time round runs from where the take began to the loop's
        // end; each later one from the loop's start, the last to the end.
        let mut passes = vec![Pass { index: 0, start, end: loop_end, seconds: 0.0 }];
        for (i, frames) in self.wrapped.iter().enumerate() {
            let last = i + 1 == self.wrapped.len();
            passes.push(Pass {
                index: i as u32 + 1,
                start: loop_start,
                end: if last { end.min(loop_end) } else { loop_end },
                seconds: *frames as f64 / rate,
            });
        }
        (passes, Some((loop_start, loop_end)))
    }

    /// The times a punched take went through its range (`from` to `to`):
    /// one pass for each time round the loop that captured anything, each
    /// with where its sound begins in the take's files. Capturing began at
    /// `start` and the take was let go of at `end`.
    fn punched_passes(&self, (from, to): (f64, f64), start: f64, end: f64, map: &TempoMap, rate: f64) -> Vec<Pass> {
        // Capturing stops at the loop's end if that comes first, and after
        // a jump back starts again where the loop does if that is later.
        let (stop, again) = match self.looped {
            Some((loop_start, loop_end)) if to.is_finite() => (to.min(loop_end), from.max(loop_start)),
            Some((loop_start, loop_end)) => (loop_end, loop_start),
            None => (to, from),
        };
        // A block cut at the punch in may start a hair after it.
        let first = if map.seconds_between(from, start).abs() * rate < 1.5 { from } else { start.max(from) };
        let mut out = Vec::new();
        let mut before = 0u64;
        for round in 0..=self.wrapped.len() {
            let last = round == self.wrapped.len();
            let seconds = before as f64 / rate;
            let floor = if round == 0 { from } else { again };
            let captured = if last { end > floor + 1e-9 } else { self.wrapped[round] > before };
            if !last {
                before = self.wrapped[round];
            }
            if !captured {
                continue;
            }
            let begin = if out.is_empty() { first } else { again };
            let finish = if last { end.min(stop) } else { stop };
            if finish - begin > 1e-9 {
                out.push(Pass { index: round as u32, start: begin, end: finish, seconds });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use paw_types::Attr;
    use rtrb::RingBuffer;

    use super::*;

    const RATE: f64 = 48000.0;
    const PART: Id = 7;
    const SLOT: PartSlot = PartSlot(3);

    /// A take with no audio, and the producer ends that the engine fills.
    struct Captured {
        take: Take,
        midi: rtrb::Producer<MidiCapture>,
        wraps: rtrb::Producer<u64>,
    }

    fn take(looped: Option<(f64, f64)>, punch: Option<(f64, f64)>) -> Captured {
        let (midi, midi_rx) = RingBuffer::new(64);
        let (wraps, wraps_rx) = RingBuffer::new(16);
        let take = Take {
            number: 1,
            shared: Arc::new(TakeShared::default()),
            audio: Vec::new(),
            midi: midi_rx,
            midi_lanes: HashMap::new(),
            held: BTreeMap::new(),
            notes: BTreeMap::new(),
            controls: BTreeMap::new(),
            looped,
            punch,
            wraps: wraps_rx,
            wrapped: Vec::new(),
            behind: Behind::default(),
            places: HashMap::new(),
        };
        Captured { take, midi, wraps }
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

        /// (pass, start, length) of each note collected, by pass.
        fn notes(&self) -> Vec<(u32, f64, f64)> {
            let mut out = Vec::new();
            for ((_, pass), notes) in &self.take.notes {
                out.extend(notes.iter().map(|n| (*pass, n.start, n.length)));
            }
            out
        }
    }

    fn pass(index: u32, start: f64, end: f64, seconds: f64) -> Pass {
        Pass { index, start, end, seconds }
    }

    #[test]
    fn a_take_is_done_only_when_the_engine_has_let_go_of_it() {
        let captured = take(None, None);
        assert!(!captured.take.is_done(), "a take the engine still holds");
        captured.take.shared.close(4.0);
        assert!(captured.take.is_done(), "a take the engine let go of, with no files");
    }

    #[test]
    fn a_take_that_never_went_round_is_one_pass() {
        let captured = take(Some((0.0, 8.0)), None);
        let (passes, over) = captured.take.passes(1.0, 5.0, &TempoMap::default(), RATE);
        assert_eq!(passes, [pass(0, 1.0, 5.0, 0.0)]);
        assert_eq!(over, None, "a loop it never went round holds no takes");
    }

    #[test]
    fn each_time_round_the_loop_is_a_pass_from_its_start() {
        let mut captured = take(Some((4.0, 8.0)), None);
        // At 120 beats a minute, 4 beats are 2 s: 96000 frames.
        captured.wraps.push(96000 + 48000).unwrap();
        captured.wraps.push(2 * 96000 + 48000).unwrap();
        captured.collect();
        let (passes, over) = captured.take.passes(2.0, 6.0, &TempoMap::default(), RATE);
        assert_eq!(passes, [pass(0, 2.0, 8.0, 0.0), pass(1, 4.0, 8.0, 3.0), pass(2, 4.0, 6.0, 5.0)]);
        assert_eq!(over, Some((4.0, 8.0)));
    }

    #[test]
    fn a_punched_take_keeps_only_the_rounds_that_captured() {
        let mut captured = take(Some((0.0, 8.0)), Some((2.0, 4.0)));
        // Round 0 captured 48000 frames, round 1 nothing, round 2 is the last.
        captured.wraps.push(48000).unwrap();
        captured.wraps.push(48000).unwrap();
        captured.collect();
        let (passes, over) = captured.take.passes(2.0, 3.0, &TempoMap::default(), RATE);
        assert_eq!(passes, [pass(0, 2.0, 4.0, 0.0), pass(2, 2.0, 3.0, 1.0)]);
        assert_eq!(over, Some((2.0, 4.0)), "two rounds are takes of one clip over the range");
    }

    #[test]
    fn notes_held_at_the_end_are_ended_in_the_order_of_their_keys() {
        let mut captured = take(None, None);
        for key in (60..72).rev() {
            captured.press(key, 1.0, 0);
        }
        captured.collect();
        captured.take.end_held(2.0);
        let pitches: Vec<u8> = captured.take.notes[&(PART, 0)].iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, (60..72).collect::<Vec<u8>>());
    }

    #[test]
    fn all_notes_off_ends_the_held_notes_in_the_order_of_their_keys() {
        let mut captured = take(None, None);
        for key in (60..72).rev() {
            captured.press(key, 1.0, 0);
        }
        captured.play(2.0, 0, EventKind::AllNotesOff);
        captured.collect();
        let pitches: Vec<u8> = captured.take.notes[&(PART, 0)].iter().map(|n| n.pitch).collect();
        assert_eq!(pitches, (60..72).collect::<Vec<u8>>());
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
        captured.collect();
        captured.take.end_held(1.5);
        assert_eq!(captured.notes(), [(0, 1.0, 1.0), (0, 3.0, 1.0), (1, 0.25, 1.0), (1, 1.0, 0.5)]);
    }
}
