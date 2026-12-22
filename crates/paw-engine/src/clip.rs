//! What a part plays back: note events and audio regions, laid out in beats.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::fmt::Display;
use std::fs::File;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use anyhow::{Context, Result, bail};
use atomic_float::AtomicF64;
use paw_types::played::{self, Switches};
pub use paw_types::played::{MidiEv, Switch};
use paw_types::{Attr, EventKind};
use symphonia::core::codecs::audio::AudioDecoderOptions;
use symphonia::core::codecs::audio::well_known::{CODEC_ID_MP1, CODEC_ID_MP2, CODEC_ID_MP3};
use symphonia::core::errors::Error;
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;

use crate::samples::{DiskStore, Samples, Sink, store_name};

/// Decoded audio, a run of samples per channel, always stereo: in memory,
/// or read from the disk as it is played (see [`crate::samples`]).
pub struct AudioData {
    pub sample_rate: u32,
    pub channels: [Samples; 2],
}

impl AudioData {
    pub fn frames(&self) -> usize {
        self.channels[0].len()
    }

    pub fn seconds(&self) -> f64 {
        self.frames() as f64 / self.sample_rate as f64
    }

    /// Whether all of the sound is there: false while it is still being
    /// made, when [`frames`](Self::frames) is how much of it is.
    pub fn complete(&self) -> bool {
        self.channels[0].complete()
    }

    /// How long the sound is once it is all there, in seconds.
    pub fn whole_seconds(&self) -> f64 {
        self.channels[0].whole_len() as f64 / self.sample_rate as f64
    }

    /// Decode a whole audio file: WAV, AIFF, FLAC, MP3 or Ogg Vorbis. Mono is
    /// copied to both channels; channels past the second are ignored.
    pub fn load(path: &Path) -> Result<Arc<Self>> {
        Self::load_with(path, None)
    }

    /// As [`load`](Self::load); a file whose decoded sound is larger than
    /// `store`'s limit is kept in the store and read from the disk as it is
    /// played, and one that was kept there before is not decoded again.
    pub fn load_with(path: &Path, store: Option<&DiskStore>) -> Result<Arc<Self>> {
        let kept = store.and_then(|store| Some((store, store_name(path, "src")?)));
        if let Some((store, name)) = &kept
            && let Some(data) = store.open(name)
        {
            return Ok(Arc::new(data));
        }
        let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
        let mut sink = Sink::new(kept);
        let rate = decode(path, file, &mut sink)?;
        sink.finish(rate)
            .with_context(|| format!("keeping the sound of {}", path.display()))
            .map(Arc::new)
    }

    /// Decode the file at `path` as [`load`](Self::load) does, but give
    /// its sound to `each` one decoded block at a time, with the sample
    /// rate, and keep none of it: the memory of a decode is one block for
    /// a file of any length. Mono gives the same block as both channels.
    pub fn decode_blocks(path: &Path, each: impl FnMut(u32, &[f32], &[f32]) -> Result<()>) -> Result<()> {
        let file = File::open(path).with_context(|| format!("opening {}", path.display()))?;
        decode(path, file, &mut Each(each)).map(drop)
    }

    /// Whether the samples are read from the disk as they are played.
    pub fn on_disk(&self) -> bool {
        self.channels[0].on_disk()
    }

    /// Ask for `from..to` seconds to be brought in from the disk now.
    pub fn advise(&self, from: f64, to: f64) {
        let rate = self.sample_rate as f64;
        let (from, to) = ((from.max(0.0) * rate) as usize, (to.max(0.0) * rate) as usize);
        for channel in &self.channels {
            channel.advise(from, to);
        }
    }

    /// Give back the pages of sound on the disk that this process has read
    /// ([`Samples::release`]).
    pub fn release(&self) {
        for channel in &self.channels {
            channel.release();
        }
    }

    /// How many times the pages of the sound were given back.
    pub fn releases(&self) -> u64 {
        self.channels[0].releases()
    }

    /// Give back the read pages when a reader that goes through the sound
    /// moves from frame `from` to frame `to` past a multiple of
    /// [`RELEASE_FRAMES`]: a whole read keeps only that much resident.
    pub fn release_past(&self, from: usize, to: usize) {
        if passes_release(from, to) {
            self.release();
        }
    }
}

/// Frames that a reader of sound on the disk reads between two returns of
/// its pages: about 11 seconds at 48 kHz, 4 MB of stereo.
pub const RELEASE_FRAMES: usize = 1 << 19;

/// Whether a reader that moves from frame `from` to frame `to` passes a
/// multiple of [`RELEASE_FRAMES`].
pub fn passes_release(from: usize, to: usize) -> bool {
    from / RELEASE_FRAMES != to / RELEASE_FRAMES
}

const READABLE: &str = "WAV, AIFF, FLAC, MP3 or Ogg Vorbis";

/// Where a decode puts its sound, block by block.
trait Blocks {
    fn reserve(&mut self, _frames: usize) {}
    fn push(&mut self, rate: u32, left: &[f32], right: Option<&[f32]>) -> Result<()>;
}

impl Blocks for Sink {
    fn reserve(&mut self, frames: usize) {
        Sink::reserve(self, frames);
    }

    fn push(&mut self, _rate: u32, left: &[f32], right: Option<&[f32]>) -> Result<()> {
        Sink::push(self, left, right)
    }
}

struct Each<F>(F);

impl<F: FnMut(u32, &[f32], &[f32]) -> Result<()>> Blocks for Each<F> {
    fn push(&mut self, rate: u32, left: &[f32], right: Option<&[f32]>) -> Result<()> {
        (self.0)(rate, left, right.unwrap_or(left))
    }
}

/// Decode the file into `sink` and give its sample rate.
fn decode(path: &Path, file: File, sink: &mut impl Blocks) -> Result<u32> {
    let name = path.display();
    let stream = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe().probe(
        &hint,
        stream,
        FormatOptions::default(),
        MetadataOptions::default(),
    );
    let mut format = match probed {
        Ok(format) => format,
        Err(Error::IoError(err)) if err.kind() == ErrorKind::UnexpectedEof => {
            bail!("{name} is truncated: it ends before its own headers say it should")
        }
        Err(Error::IoError(err)) => return Err(err).with_context(|| format!("reading {name}")),
        Err(Error::Unsupported(_)) => {
            bail!("{name} is not an audio file in a format that can be read ({READABLE})")
        }
        Err(err) => bail!("{name} cannot be read: {err}"),
    };
    let Some(stream) = format.default_track(TrackType::Audio) else {
        bail!("{name} holds no audio");
    };
    let Some(params) = stream.codec_params.as_ref().and_then(|p| p.audio()) else {
        bail!("{name} holds no audio");
    };
    // An MPEG audio length without a LAME header is guessed from the bitrate,
    // too roughly to show that the file is cut short.
    let mpeg = [CODEC_ID_MP1, CODEC_ID_MP2, CODEC_ID_MP3].contains(&params.codec);
    let expected = stream.num_frames.filter(|_| !mpeg || stream.delay.is_some());
    let stream_id = stream.id;
    let mut decoder = match symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
    {
        Ok(decoder) => decoder,
        Err(Error::Unsupported(_)) => {
            bail!("{name} uses an audio codec that is not supported: convert it to {READABLE}")
        }
        Err(err) => bail!("{name} cannot be decoded: {err}"),
    };
    let mut sample_rate = params.sample_rate.unwrap_or(0);
    if let Some(frames) = expected {
        sink.reserve(frames as usize);
    }
    let mut planes: Vec<Vec<f32>> = Vec::new();
    let mut frames = 0usize;
    let mut damaged = None;
    loop {
        let packet = match format.next_packet() {
            Ok(Some(packet)) => packet,
            Ok(None) => break,
            Err(Error::IoError(err)) if err.kind() == ErrorKind::UnexpectedEof => {
                bail!("{}", truncated(&name, frames, expected, sample_rate))
            }
            Err(Error::ResetRequired) => {
                bail!("{name} changes its audio format partway through, which is not supported")
            }
            Err(err) => bail!("{name} is damaged: {err}"),
        };
        if packet.track_id != stream_id {
            continue;
        }
        let buffer = match decoder.decode(&packet) {
            Ok(buffer) => buffer,
            // One bad packet is a click at worst; keep going and only give up
            // if nothing at all decodes.
            Err(Error::DecodeError(err)) => {
                damaged.get_or_insert(err);
                continue;
            }
            Err(err) => bail!("{name} cannot be decoded: {err}"),
        };
        if buffer.frames() == 0 || buffer.num_planes() == 0 {
            continue;
        }
        sample_rate = buffer.spec().rate();
        buffer.copy_to_vecs_planar(&mut planes);
        let right = planes.get(1).map(Vec::as_slice);
        frames += right.map_or(planes[0].len(), |r| r.len().min(planes[0].len()));
        sink.push(sample_rate, &planes[0], right)
            .with_context(|| format!("keeping the sound of {name}"))?;
    }
    if frames == 0 {
        match damaged {
            Some(err) => bail!("{name} is damaged and none of its audio decodes: {err}"),
            None => bail!("{name} holds no audio"),
        }
    }
    // A little slack for decoders that trim a few frames differently.
    if expected.is_some_and(|n| (frames as f64) < n as f64 * 0.98) {
        bail!("{}", truncated(&name, frames, expected, sample_rate));
    }
    if sample_rate == 0 {
        bail!("{name} does not say what its sample rate is");
    }
    Ok(sample_rate)
}

fn truncated(name: &dyn Display, frames: usize, expected: Option<u64>, rate: u32) -> String {
    let seconds = |n: f64| n / rate.max(1) as f64;
    let got = seconds(frames as f64);
    match expected {
        Some(n) => format!(
            "{name} is truncated: it holds {got:.2} s of audio but says it has {:.2} s",
            seconds(n as f64)
        ),
        None => format!("{name} is truncated: the audio stops after {got:.2} s"),
    }
}

pub struct AudioRegion {
    /// Project position in beats where the region starts and ends.
    pub start: f64,
    pub end: f64,
    pub data: Arc<AudioData>,
    /// Seconds into the source where playback starts.
    pub offset: f64,
    pub gain: f32,
    /// Beats over which the region comes in and goes out.
    pub fade_in: f64,
    pub fade_out: f64,
    /// The shape of each fade, from -1 to 1: a fade `x` of the way from
    /// the edge of the region has the gain `x` to the power `2^curve`.
    pub fade_in_curve: f64,
    pub fade_out_curve: f64,
    /// The region starts, or ends, in the middle of its source, where a
    /// very short fade keeps the cut from clicking.
    pub declick_in: bool,
    pub declick_out: bool,
    /// Where the region stands with sound that is still being made.
    pub hold: Hold,
    /// Which way it reads its source: forward unless made with
    /// [`AudioRegion::reversed`].
    pub direction: Direction,
}

impl AudioRegion {
    /// The region played backwards: the same stretch of its source, from
    /// its end to its start, live, without making a reversed copy. Only for
    /// sound that is all there; a reverse of sound that is still being made
    /// belongs in what makes it.
    pub fn reversed(mut self) -> Result<Self> {
        if !self.data.complete() {
            bail!("only sound that is all there plays backwards: this sound is still being made");
        }
        self.direction = Direction { backward: true };
        Ok(self)
    }
}

/// Which way a region reads its source. Only [`AudioRegion::reversed`]
/// turns it backwards, so that a backward region always reads sound that is
/// all there, from its end, which sound still being made gets last.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Direction {
    backward: bool,
}

impl Direction {
    pub fn is_backward(self) -> bool {
        self.backward
    }
}

/// How a region plays sound that is still being made (a stretch played
/// while it is made): up to where the making has got, fading out just
/// before it, silent past it, and fading in again where it picks up once
/// more is there. Only the audio thread that plays the region touches it.
pub struct Hold(AtomicF64);

/// While the region has run out of sound.
const STARVED: f64 = f64::INFINITY;
/// While it plays as usual.
const PLAYING: f64 = f64::NEG_INFINITY;

impl Default for Hold {
    fn default() -> Self {
        Self(AtomicF64::new(PLAYING))
    }
}

impl Hold {
    fn get(&self) -> f64 {
        self.0.load(Ordering::Relaxed)
    }

    fn set(&self, at: f64) {
        self.0.store(at, Ordering::Relaxed);
    }

    /// Whether playing has to look at the hold: the sound is still being
    /// made, or the region is fading in again after it ran out.
    pub fn watched(&self, complete: bool) -> bool {
        !complete || self.get() != PLAYING
    }

    /// The region ran out of sound.
    pub fn starve(&self) {
        self.set(STARVED);
    }

    /// The gain at source frame `pos`, with `frames` frames there (all of
    /// them when `complete`); the fades are `fade` source frames long and
    /// shaped by `curve`.
    pub fn gain(
        &self,
        pos: f64,
        frames: usize,
        complete: bool,
        fade: f64,
        curve: fn(f64) -> f32,
    ) -> f32 {
        let mut from = self.get();
        if from == STARVED {
            // Picking up again here.
            from = pos;
            self.set(from);
        }
        let mut gain = 1.0;
        if pos >= from {
            if pos - from < fade {
                gain *= curve((pos - from) / fade);
            } else {
                self.set(PLAYING);
            }
        }
        let left = frames as f64 - 1.0 - pos;
        if !complete && left < fade {
            gain *= curve(left / fade);
        }
        gain
    }
}

/// Everything one part plays. Built on the main thread and handed to the
/// engine whole; the audio thread changes it only by the [`PieceEdit`]s it
/// is sent, without allocating.
///
/// What it plays is in one list ([`ClipSet::midi`] and [`ClipSet::audio`]),
/// or in [`Piece`]s, one for each clip, or both: the list plays first on a
/// beat, then the pieces in their order. An edit of one clip then sends and
/// changes only that clip's piece.
#[derive(Default)]
pub struct ClipSet {
    /// Sorted by beat, with note-offs before note-ons on the same beat.
    pub midi: Vec<MidiEv>,
    pub audio: Vec<AudioRegion>,
    /// Where what the part's instrument is told to play changes (the
    /// keyswitches and controllers its notes' attributes are turned into),
    /// by beat: what playing from a place after it sends again first.
    pub switches: Switches,
    /// Sorted by where they start, then by their order: see [`ClipSet::with_pieces`].
    pieces: Vec<Piece>,
    /// The longest stretch a piece has been seen to span, in beats: the
    /// pieces that can sound from a beat start at most this far before it.
    reach: f64,
    /// The pieces that sound in the block being played, with how far into
    /// each the block's events start: as long as `pieces` can grow, so that
    /// it never has to grow on the audio thread.
    sounding: Vec<(u32, u32)>,
}

/// One clip's share of what a part plays.
pub struct Piece {
    /// The clip's id: what an edit names the piece by.
    pub id: u64,
    /// Where its clip is among the part's clips, from 1: on the same beat,
    /// what a piece with a lower order plays comes first.
    pub order: u64,
    /// Sorted as [`ClipSet::midi`] is, counted from
    /// [`offset`](Self::offset): copies of a clip at many places share one
    /// list.
    pub midi: Arc<[MidiEv]>,
    /// The beat its events are counted from: an event plays on its beat
    /// plus this.
    offset: f64,
    /// Sorted by where they start, so that a block finds the few that
    /// sound under it by a search, however many there are (a clip cut into
    /// thousands of slices).
    audio: Vec<AudioRegion>,
    /// The longest of its regions, in beats: the regions that can sound
    /// on a beat start at most this far before it.
    reach: f64,
    /// The first and last beat it has anything on.
    from: f64,
    to: f64,
}

impl Piece {
    /// A piece of `midi` and of `audio` in any order.
    pub fn new(id: u64, order: u64, midi: Arc<[MidiEv]>, mut audio: Vec<AudioRegion>) -> Self {
        let reach = audio.iter().map(|r| r.end - r.start).fold(0.0, f64::max);
        // Stable: regions on the same beat keep their order, and so the
        // order they are added up in.
        audio.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut piece = Self {
            id,
            order,
            midi,
            offset: 0.0,
            audio,
            reach,
            from: f64::INFINITY,
            to: f64::NEG_INFINITY,
        };
        piece.find_bounds();
        piece
    }

    /// The piece with its events counted from `beats`: each plays on its
    /// beat plus `beats`, so that copies of a clip share one list of
    /// events and each plays it from its own start. Its regions stay
    /// where they are.
    #[must_use]
    pub fn with_offset(mut self, beats: f64) -> Self {
        self.offset = beats;
        self.find_bounds();
        self
    }

    /// Set the first and last beat it has anything on.
    fn find_bounds(&mut self) {
        let (mut from, mut to) = (f64::INFINITY, f64::NEG_INFINITY);
        if let (Some(first), Some(last)) = (self.midi.first(), self.midi.last()) {
            from = self.placed(first).beat;
            to = self.placed(last).beat;
        }
        for region in &self.audio {
            from = from.min(region.start);
            to = to.max(region.end);
        }
        (self.from, self.to) = (from, to);
    }

    /// The beat its events are counted from.
    pub fn offset(&self) -> f64 {
        self.offset
    }

    /// Its events, each on the beat it plays on.
    pub fn events(&self) -> impl Iterator<Item = MidiEv> + '_ {
        self.midi.iter().map(|e| self.placed(e))
    }

    /// One of its events on the beat it plays on.
    #[inline]
    fn placed(&self, e: &MidiEv) -> MidiEv {
        MidiEv {
            beat: e.beat + self.offset,
            kind: e.kind,
        }
    }

    /// Its regions, sorted by where they start.
    pub fn audio(&self) -> &[AudioRegion] {
        &self.audio
    }

    /// Its regions, sorted by where they start, for a list of its own.
    pub fn into_audio(self) -> Vec<AudioRegion> {
        self.audio
    }

    /// The regions that may sound from `start` to before `end`.
    fn audio_in(&self, start: f64, end: f64) -> &[AudioRegion] {
        let first = self.audio.partition_point(|r| r.start < start - self.reach);
        let last = first + self.audio[first..].partition_point(|r| r.start < end);
        &self.audio[first..last]
    }

    /// Whether it plays nothing: no piece is kept for it.
    pub fn is_empty(&self) -> bool {
        self.midi.is_empty() && self.audio.is_empty()
    }
}

/// Pieces to take out of a [`ClipSet`] by id and order, and pieces to put
/// in, applied on the audio thread by [`ClipSet::edit`]. The pieces taken
/// out are kept in it, to be freed on another thread.
#[derive(Default)]
pub struct PieceEdit {
    pub remove: Vec<(u64, u64)>,
    pub add: Vec<Piece>,
    pub removed: Vec<Piece>,
}

/// Where an event is in the order a part plays its events in: by beat,
/// rank, the order of its piece (0 for the list) and its place there.
#[derive(Clone, Copy)]
pub(crate) struct Stamp(f64, u8, u64, usize);

impl Stamp {
    pub(crate) const FIRST: Stamp = Stamp(f64::NEG_INFINITY, 0, 0, 0);

    fn of(ev: &MidiEv, order: u64, at: usize) -> Self {
        Stamp(ev.beat, ev.rank(), order, at)
    }

    /// Whether it comes after `other`.
    pub(crate) fn after(&self, other: &Stamp) -> bool {
        self.0
            .total_cmp(&other.0)
            .then(self.1.cmp(&other.1))
            .then(self.2.cmp(&other.2))
            .then(self.3.cmp(&other.3))
            .is_gt()
    }
}

impl ClipSet {
    pub fn push_note(&mut self, start: f64, end: f64, key: u8, vel: f32) {
        self.push_note_attr(start, end, key, vel, Attr::NONE);
    }

    /// A note with a MIDI 2.0 attribute on its start.
    pub fn push_note_attr(&mut self, start: f64, end: f64, key: u8, vel: f32, attr: Attr) {
        self.midi.push(MidiEv {
            beat: start,
            kind: EventKind::NoteOn {
                key,
                vel,
                ch: 0,
                attr,
            },
        });
        self.midi.push(MidiEv {
            beat: end,
            kind: EventKind::NoteOff { key, ch: 0 },
        });
    }

    /// Add a controller move, a program change or any other event.
    pub fn push_event(&mut self, beat: f64, kind: EventKind) {
        self.midi.push(MidiEv { beat, kind });
    }

    /// Sort the events. Call once after the last push. On the same beat a
    /// note ends before a channel's controllers move, they move before a
    /// note starts, and a note's own controllers come after it has started.
    pub fn finish(&mut self) {
        played::sort(&mut self.midi);
    }

    /// The pieces of a part's clips, in any order, with room for `room`
    /// pieces in all before an edit has to send the set whole again.
    pub fn with_pieces(mut self, pieces: Vec<Piece>, room: usize) -> Self {
        let room = room.max(pieces.len());
        self.pieces = Vec::with_capacity(room);
        self.sounding = Vec::with_capacity(room + 1);
        self.reach = 0.0;
        for piece in pieces.into_iter().filter(|p| !p.is_empty()) {
            self.reach = self.reach.max(piece.to - piece.from);
            self.pieces.push(piece);
        }
        self.pieces
            .sort_by(|a, b| a.from.total_cmp(&b.from).then(a.order.cmp(&b.order)));
        self
    }

    /// How many pieces there are, and how many there is room for.
    pub fn pieces(&self) -> (usize, usize) {
        (self.pieces.len(), self.pieces.capacity())
    }

    /// The pieces, sorted by where they start: with [`ClipSet::midi`] and
    /// [`ClipSet::audio`], all that the part plays.
    pub fn all_pieces(&self) -> &[Piece] {
        &self.pieces
    }

    /// Take out and put in the pieces `edit` names. Allocates nothing as long
    /// as there is room for the pieces put in and for those taken out, which
    /// whoever sends the edit sees to: an edit for which there is no room
    /// is not applied, and false returned.
    pub fn edit(&mut self, edit: &mut PieceEdit) -> bool {
        let adding = edit.add.iter().filter(|p| !p.is_empty()).count();
        if edit.removed.capacity() - edit.removed.len() < edit.remove.len()
            || self.pieces.len() + adding > self.pieces.capacity()
        {
            return false;
        }
        for &(id, order) in &edit.remove {
            if let Some(at) = self.pieces.iter().position(|p| p.id == id && p.order == order) {
                edit.removed.push(self.pieces.remove(at));
            }
        }
        for piece in edit.add.drain(..).filter(|p| !p.is_empty()) {
            let at = self.pieces.partition_point(|p| {
                p.from.total_cmp(&piece.from).then(p.order.cmp(&piece.order)).is_lt()
            });
            self.reach = self.reach.max(piece.to - piece.from);
            self.pieces.insert(at, piece);
        }
        true
    }

    /// Find the pieces that may sound from `start` to `end`, in their order,
    /// for [`regions`](Self::regions) and [`events`](Self::events).
    pub fn find_sounding(&mut self, start: f64, end: f64) {
        self.sounding.clear();
        if self.pieces.is_empty() {
            return;
        }
        let first = self.pieces.partition_point(|p| p.from < start - self.reach);
        for (i, piece) in self.pieces.iter().enumerate().skip(first) {
            if piece.from >= end {
                break;
            }
            if piece.to >= start && self.sounding.len() < self.sounding.capacity() {
                let at = piece.midi.partition_point(|e| piece.placed(e).beat < start);
                self.sounding.push((i as u32, at as u32));
            }
        }
        let pieces = &self.pieces;
        self.sounding.sort_unstable_by_key(|&(i, _)| pieces[i as usize].order);
    }

    /// The sound of the list, then of each piece found by
    /// [`find_sounding`](Self::find_sounding) for the same stretch, in
    /// their order: of a piece, only the regions that may sound from `start`
    /// to before `end`.
    pub fn regions(&self, start: f64, end: f64) -> impl Iterator<Item = &AudioRegion> {
        self.audio.iter().chain(
            self.sounding
                .iter()
                .flat_map(move |&(i, _)| self.pieces[i as usize].audio_in(start, end)),
        )
    }

    /// The events from `start` to before `end` of the list and of the pieces
    /// found by [`find_sounding`](Self::find_sounding) for the same stretch,
    /// in the order they play: as if all were in one list sorted by
    /// [`finish`](Self::finish), the list first and each piece after it in
    /// their order.
    pub fn events(&mut self, start: f64, end: f64, mut each: impl FnMut(&MidiEv)) {
        let first = self.midi.partition_point(|e| e.beat < start);
        if self.sounding.is_empty() {
            for ev in self.midi[first..].iter().take_while(|e| e.beat < end) {
                each(ev);
            }
            return;
        }
        let mut list = first;
        loop {
            // The next event of the list and of each piece, the first of them played.
            let mut best: Option<(Stamp, Option<usize>)> = self
                .midi
                .get(list)
                .filter(|e| e.beat < end)
                .map(|e| (Stamp::of(e, 0, list), None));
            for (k, &(i, at)) in self.sounding.iter().enumerate() {
                let piece = &self.pieces[i as usize];
                let next = piece.midi.get(at as usize).map(|e| piece.placed(e));
                if let Some(e) = next.filter(|e| e.beat < end) {
                    let stamp = Stamp::of(&e, piece.order, at as usize);
                    if best.as_ref().is_none_or(|(b, _)| b.after(&stamp)) {
                        best = Some((stamp, Some(k)));
                    }
                }
            }
            match best {
                None => return,
                Some((_, None)) => {
                    each(&self.midi[list]);
                    list += 1;
                }
                Some((_, Some(k))) => {
                    let (i, at) = self.sounding[k];
                    let piece = &self.pieces[i as usize];
                    each(&piece.placed(&piece.midi[at as usize]));
                    self.sounding[k].1 += 1;
                }
            }
        }
    }

    /// Every event before `before`, of the list and of every piece, each
    /// with where it is in the order the part plays them: for what a
    /// chase looks at, which is the last of them for each key and controller.
    pub(crate) fn each_before(&self, before: f64, mut each: impl FnMut(&MidiEv, Stamp)) {
        for (at, ev) in self.midi.iter().enumerate().take_while(|(_, e)| e.beat < before) {
            each(ev, Stamp::of(ev, 0, at));
        }
        for piece in self.pieces.iter().take_while(|p| p.from < before) {
            for (at, ev) in piece.events().enumerate().take_while(|(_, e)| e.beat < before) {
                each(&ev, Stamp::of(&ev, piece.order, at));
            }
        }
    }
}
