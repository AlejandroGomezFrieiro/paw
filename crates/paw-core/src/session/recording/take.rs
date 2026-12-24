//! The state of takes: the take that records, the takes that close, and
//! what each take collects of the engine's captures. It knows no session:
//! the glue in `session/recording.rs` starts takes and makes their clips.

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::thread::JoinHandle;

use paw_engine::PartSlot;
use paw_engine::record::{self, MidiCapture, TakeShared};
use rtrb::Consumer;
use schemars::JsonSchema;
use serde::Serialize;

use super::log::Log;
use super::record::{Behind, Heard, Punch, RecordedFile, TakeRecord};
use crate::model::nest::{Place, Span};
use crate::model::{Id, LaneId};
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
    /// The notes of a take merge into the clips under them.
    merge: bool,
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
    /// The take joins no clip on the timeline (`paw.api.take_keep_apart`).
    apart: bool,
    /// The notes of the take merge into the clips that they were played
    /// over (`paw.api.record_merge`).
    merge: bool,
    /// The beats of the part from the start of the clip back to the beat
    /// that played then.
    #[serde(skip)]
    shift: f64,
}

impl TakeClip {
    pub(super) fn new(take: &TakeRecord, place: &Place, (from, to): (f64, f64), span: Span) -> Self {
        let shift = span.start - span.origin;
        let path = place.path.clone();
        Self { take: take.number, path, from, to, start: span.start, moved: shift > 0.0, apart: take.apart, merge: take.merge, shift }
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

    /// Count the recovered take `number` as begun: the next take gets a
    /// number that no clip of it has.
    pub(super) fn count(&mut self, number: u32) {
        self.takes = self.takes.max(number);
    }

    /// Keep the clips of the take `number`, which records or closes, apart
    /// from the clips on the timeline. Gives false for another take.
    pub(in crate::session) fn keep_apart(&mut self, number: u32) -> bool {
        let take = self.open_takes_mut().find(|take| take.record.number == number);
        take.map(|take| take.record.apart = true).is_some()
    }

    /// Merge the notes of the open takes and of the takes to come into the
    /// clips under them, or not.
    pub(in crate::session) fn set_merge(&mut self, merge: bool) {
        self.merge = merge;
        for take in self.open_takes_mut().filter(|take| take.record.merge != merge) {
            take.record.merge = merge;
            take.copied = 0;
        }
    }

    /// The takes that close, in the order they stopped, and then the take
    /// that records now.
    fn open_takes(&self) -> impl Iterator<Item = &Take> {
        self.closing.iter().chain(&self.take)
    }

    fn open_takes_mut(&mut self) -> impl Iterator<Item = &mut Take> {
        self.closing.iter_mut().chain(&mut self.take)
    }

    /// Whether a take is open: it records, or closes.
    pub(in crate::session) fn has_open(&self) -> bool {
        self.open_takes().next().is_some()
    }

    /// Whether an open take has something to lose.
    pub(in crate::session) fn holds_work(&self) -> bool {
        self.open_takes().any(|take| take.record.holds_work())
    }

    /// What each open take that has something to lose recorded so far, for
    /// a safety copy: the take that records got to `position`.
    pub(super) fn records(&self, position: f64) -> Vec<TakeRecord> {
        self.open_takes().filter(|take| take.record.holds_work()).map(|take| take.record_at(position)).collect()
    }

    /// Whether the loop jumped back since the takes were collected.
    pub(super) fn went_round(&self) -> bool {
        self.open_takes().any(|take| !take.wraps.is_empty())
    }

    /// The safety copy that is written now has what the open takes recorded.
    pub(in crate::session) fn note_copied(&mut self) {
        self.open_takes_mut().for_each(|take| take.copied = take.record.weight());
    }

    /// No safety copy has what the open takes recorded.
    pub(in crate::session) fn forget_copied(&mut self) {
        self.open_takes_mut().for_each(|take| take.copied = 0);
    }

    /// Whether an open take recorded something that no safety copy has.
    pub(in crate::session) fn has_uncopied(&self) -> bool {
        self.open_takes().any(|take| take.record.weight() > take.copied)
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
    pub(super) fn start(&mut self, mut take: Take) {
        take.record.merge = self.merge;
        self.clips.retain(|_, (clip, _)| clip.take + 1 >= take.record.number);
        self.take = Some(take);
    }

    /// Whether a take records now.
    pub(in crate::session) fn is_recording(&self) -> bool {
        self.take.is_some()
    }

    /// The number of the take that records now.
    pub(in crate::session) fn take_number(&self) -> Option<u32> {
        self.take.as_ref().map(|take| take.record.number)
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
        take.files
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

    /// Take in what the engine captured for the open takes.
    pub(super) fn collect(&mut self, part_of: impl Fn(PartSlot) -> Option<Id>) {
        self.open_takes_mut().for_each(|take| take.collect(&part_of));
    }

    /// Move the take that records now, which got to `position`, to the takes
    /// that close. Gives false when no take records.
    pub(super) fn close(&mut self, position: f64) -> bool {
        let Some(mut take) = self.take.take() else {
            return false;
        };
        take.stopped = Some(position);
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

    /// End each closing take where it stopped, or at `position`: the engine
    /// that held them is gone.
    pub(super) fn let_go(&self, position: f64) {
        for take in &self.closing {
            take.shared.close(take.stopped.unwrap_or(position));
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
}

/// A take that is open: what it recorded so far, the writer threads that
/// fill its files, and the rings that the engine fills.
pub(super) struct Take {
    record: TakeRecord,
    shared: Arc<TakeShared>,
    files: Vec<TakeFile>,
    midi: Consumer<MidiCapture>,
    /// The frames captured each time the loop jumped back, as the engine
    /// sends them.
    wraps: Consumer<u64>,
    /// The beat of the song at which the take was told to close. A seek
    /// moves the song on before the engine lets go of the take.
    stopped: Option<f64>,
    /// The [weight](TakeRecord::weight) of the record in the last safety copy.
    copied: usize,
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

/// What a take starts with: its number, the frames in a second, the beat
/// where its capture is to begin, what the engine shares with it, the files
/// that its writers fill, the rings that the engine fills, and where it
/// records.
pub(super) struct TakeStart {
    pub(super) number: u32,
    pub(super) rate: f64,
    pub(super) begins: f64,
    pub(super) shared: Arc<TakeShared>,
    pub(super) files: Vec<TakeFile>,
    pub(super) midi: Consumer<MidiCapture>,
    pub(super) midi_lanes: BTreeMap<Id, LaneId>,
    pub(super) looped: Option<(f64, f64)>,
    pub(super) punch: Option<(f64, f64)>,
    pub(super) wraps: Consumer<u64>,
    pub(super) behind: Behind,
    pub(super) places: BTreeMap<Id, Place>,
}

impl Take {
    pub(super) fn new(start: TakeStart) -> Self {
        let TakeStart { number, rate, begins, shared, files, midi, midi_lanes, looped, punch, wraps, behind, places } = start;
        let recorded = |file: &TakeFile| RecordedFile { part: file.part, lane: file.lane, file: file.file.path().to_path_buf() };
        let record = TakeRecord {
            number,
            rate,
            start: None,
            begins,
            end: begins,
            looped,
            punch: punch.map(Punch::new),
            wrapped: Vec::new(),
            behind,
            apart: false,
            merge: false,
            files: files.iter().map(recorded).collect(),
            midi_lanes,
            places,
            heard: Log::default(),
        };
        Self { record, shared, files, midi, wraps, stopped: None, copied: 0 }
    }

    /// What the take recorded, when the song is at `position`.
    fn record_at(&self, position: f64) -> TakeRecord {
        let end = if self.shared.closed() { self.shared.end() } else { self.stopped.unwrap_or(position) };
        TakeRecord { end, ..self.record.clone() }
    }

    /// What a take recorded that the engine has let go of, and its files.
    pub(super) fn finish(self) -> (TakeRecord, Vec<TakeFile>) {
        (TakeRecord { end: self.shared.end(), ..self.record }, self.files)
    }

    /// Whether the take can become clips: the engine has let go of it, and
    /// each writer thread has finished its file.
    pub(super) fn is_done(&self) -> bool {
        self.shared.closed() && self.shared.writing() == 0
    }

    /// Take in what the engine captured since the last call: where it
    /// began, the times it went round the loop, and the messages. `part_of`
    /// gives the part of an engine slot; a capture of a slot with no part
    /// is left out.
    pub(super) fn collect(&mut self, part_of: impl Fn(PartSlot) -> Option<Id>) {
        let record = &mut self.record;
        while let Ok(frames) = self.wraps.pop() {
            record.wrapped.push(frames);
        }
        while let Ok(MidiCapture { slot, beat, kind, pass }) = self.midi.pop() {
            if let Some(part) = part_of(slot) {
                record.heard.push(Heard { part, beat, pass, kind });
            }
        }
        record.start = self.shared.start();
    }
}
