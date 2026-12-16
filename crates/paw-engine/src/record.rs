//! Capturing a take while recording.
//!
//! The audio thread copies each recorded part's dry input into a ring, and a
//! writer thread per part empties the ring into a WAV file. Notes that reach
//! armed parts go into another ring for the main thread to collect. Nothing
//! here touches a file on the audio thread.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]

use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use atomic_float::AtomicF64;
use paw_types::EventKind;
use rtrb::{Consumer, Producer};

use crate::bell::Bell;
use crate::slot::PartSlot;

/// What the engine captures while a take is installed and the transport plays.
/// Built on the main thread and sent over with [`Msg::SetTake`](crate::Msg::SetTake).
pub struct Take {
    pub audio: Vec<AudioCapture>,
    pub midi: Producer<MidiCapture>,
    pub shared: Arc<TakeShared>,
    /// With the loop on, a take goes round with it: every time the song
    /// jumps back to the loop's start, the number of frames captured up to
    /// there is pushed here, for the main thread to cut the take into
    /// passes by.
    pub wraps: Producer<u64>,
    /// Punched in and out: only what is played from the first beat up to
    /// the second is captured, though the song plays on either side. The
    /// engine cuts its blocks at both, so that capturing starts and stops
    /// on the frame. The second beat can be infinity: the range has no end,
    /// and after the first jump of the loop it holds back nothing.
    pub punch: Option<(f64, f64)>,
    /// Frames captured so far, and times round the loop: the audio thread's own.
    pub frames: u64,
    pub pass: u32,
}

impl Take {
    pub fn new(
        audio: Vec<AudioCapture>,
        midi: Producer<MidiCapture>,
        shared: Arc<TakeShared>,
        wraps: Producer<u64>,
    ) -> Self {
        Self {
            audio,
            midi,
            shared,
            wraps,
            punch: None,
            frames: 0,
            pass: 0,
        }
    }

    /// Whether what is played at `beat` is captured: always, unless the take
    /// is punched and the beat is outside its range. A range with no end
    /// only holds back the first time round the loop: after the song jumps
    /// back, each pass is captured whole.
    pub fn captures_at(&self, beat: f64) -> bool {
        self.punch.is_none_or(|(from, to)| {
            (to.is_infinite() && self.pass > 0) || (beat >= from - PUNCH_EPS && beat < to - PUNCH_EPS)
        })
    }
}

/// How close to a punch point, in beats, counts as on it: a block cut there
/// may start a rounding error short of it.
pub const PUNCH_EPS: f64 = 1e-9;

/// A run of frames of a take that the engine could not put in a full
/// ring: the frame of the take where the run starts, and its length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Gap {
    pub at: u64,
    pub frames: u64,
}

impl Gap {
    /// The first frame after the run.
    pub fn end(self) -> u64 {
        self.at + self.frames
    }
}

/// Room in the ring of gaps of one input. A gap waits on the audio thread
/// while the ring is full, and grows over the blocks that come in that
/// time, so a full ring loses sound but never moves it.
pub const GAP_SLOTS: usize = 64;

/// One part's input, copied as it arrives. Its rings take the frames in
/// order; a block that does not fit in the ring of samples is a [`Gap`],
/// which goes into the ring of gaps before the first frame after it.
pub struct AudioCapture {
    /// First input channel, counting from 0.
    pub first: usize,
    /// 1 or 2. Samples are interleaved when there are two.
    pub channels: usize,
    ring: Producer<f32>,
    gaps: Producer<Gap>,
    /// The gap that is not in `gaps` yet. While it waits, each frame
    /// that comes is added to it and not to `ring`.
    waiting: Option<Gap>,
    /// Frames of this input lost so far, for the main thread.
    lost: Arc<AtomicU64>,
    /// Frames of the take that count as a full ring, for a test that
    /// makes the disk fall behind on purpose: a start and an end.
    pub forced_full: Option<(u64, u64)>,
}

/// What a writer thread reads of one input: the samples and the gaps
/// between them, in the order that [`AudioCapture`] wrote them.
pub struct WriterInput {
    pub samples: Consumer<f32>,
    pub gaps: Consumer<Gap>,
}

/// The rings of one input of `channels` channels from the input channel
/// `first`, with room for `frames` frames of sound.
pub fn audio_capture(first: usize, channels: usize, frames: usize) -> (AudioCapture, WriterInput) {
    rings(first, channels, frames, GAP_SLOTS)
}

fn rings(first: usize, channels: usize, frames: usize, gap_slots: usize) -> (AudioCapture, WriterInput) {
    let (ring, samples) = rtrb::RingBuffer::new(frames * channels);
    let (gaps_in, gaps) = rtrb::RingBuffer::new(gap_slots);
    let capture = AudioCapture {
        first,
        channels,
        ring,
        gaps: gaps_in,
        waiting: None,
        lost: Arc::default(),
        forced_full: None,
    };
    (capture, WriterInput { samples, gaps })
}

impl AudioCapture {
    /// The count of the frames that this input lost, as the audio thread
    /// adds to it.
    pub fn lost(&self) -> Arc<AtomicU64> {
        self.lost.clone()
    }

    /// Copy the `n` frames of `inputs` that are the frames from `at` of
    /// the take. Gives the frames lost: `n` when the block does not fit.
    pub(crate) fn capture(&mut self, at: u64, n: usize, inputs: &[Vec<f32>]) -> u64 {
        let forced = self.forced_full.is_some_and(|(from, to)| at < to && at + n as u64 > from);
        let samples = n * self.channels;
        // The gap goes into its ring before the first frame after it.
        let room = !forced && self.ring.slots() >= samples && self.send_waiting();
        let Some(mut chunk) = room.then(|| self.ring.write_chunk(samples).ok()).flatten() else {
            self.lose(at, n as u64);
            return n as u64;
        };
        let (a, b) = chunk.as_mut_slices();
        for (i, s) in a.iter_mut().chain(b.iter_mut()).enumerate() {
            let ch = self.first + i % self.channels;
            *s = inputs.get(ch).map_or(0.0, |input| input[i / self.channels]);
        }
        chunk.commit_all();
        0
    }

    /// Put the waiting gap in the ring of gaps. False when the ring is
    /// full and the gap must wait more.
    fn send_waiting(&mut self) -> bool {
        match self.waiting {
            Some(gap) if self.gaps.push(gap).is_err() => false,
            _ => {
                self.waiting = None;
                true
            }
        }
    }

    fn lose(&mut self, at: u64, frames: u64) {
        self.lost.fetch_add(frames, Ordering::Relaxed);
        match &mut self.waiting {
            Some(gap) => gap.frames = at + frames - gap.at,
            None => self.waiting = Some(Gap { at, frames }),
        }
    }
}

/// A note that reached an armed part while recording.
#[derive(Clone, Copy, Debug)]
pub struct MidiCapture {
    pub slot: PartSlot,
    /// Transport position, in beats, of the block the note was played in.
    pub beat: f64,
    pub kind: EventKind,
    /// Which time round the loop it was played in, from 0.
    pub pass: u32,
}

/// What the audio thread reports about a take.
#[derive(Default)]
pub struct TakeShared {
    start: AtomicF64,
    end: AtomicF64,
    started: AtomicBool,
    closed: AtomicBool,
    dropped: AtomicU64,
    /// Frames of the take that the engine captured so far: the length
    /// of each file at the end, with the lost frames as silence.
    captured: AtomicU64,
    /// A writer could not write: the take should stop.
    failed: AtomicBool,
    /// Writer threads that have not finished their files.
    writing: AtomicU32,
    /// Tells the main loop that the engine let go of the take, or that a
    /// writer finished its file.
    bell: Bell,
}

impl TakeShared {
    /// A take whose news goes to the main loop with `bell`.
    pub fn with_bell(bell: Bell) -> Self {
        Self { bell, ..Self::default() }
    }

    /// Writer threads that have not finished their files.
    pub fn writing(&self) -> u32 {
        self.writing.load(Ordering::Acquire)
    }

    /// Where capturing began, once the transport has played with the take installed.
    pub fn start(&self) -> Option<f64> {
        self.started
            .load(Ordering::Acquire)
            .then(|| self.start.load(Ordering::Relaxed))
    }

    pub(crate) fn begin(&self, beat: f64) {
        if !self.started.load(Ordering::Relaxed) {
            self.start.store(beat, Ordering::Relaxed);
            self.started.store(true, Ordering::Release);
        }
    }

    /// The transport position when the take was removed from the engine.
    pub fn end(&self) -> f64 {
        self.end.load(Ordering::Relaxed)
    }

    /// Whether the engine has let go of the take: nothing more will be captured.
    pub fn closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Mark the take finished at `end`. The engine does this when the take is
    /// replaced; the main thread does it if the engine is not running.
    pub fn close(&self, end: f64) {
        if !self.closed.load(Ordering::Relaxed) {
            self.end.store(end, Ordering::Relaxed);
            self.closed.store(true, Ordering::Release);
            // Maybe on the audio thread: a mark, no system call.
            self.bell.mark();
        }
    }

    /// Frames lost because a writer fell behind.
    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    pub(crate) fn add_dropped(&self, frames: u64) {
        self.dropped.fetch_add(frames, Ordering::Relaxed);
    }

    /// Frames of the take that the engine captured so far.
    pub fn captured(&self) -> u64 {
        self.captured.load(Ordering::Acquire)
    }

    pub(crate) fn captured_to(&self, frames: u64) {
        self.captured.store(frames, Ordering::Release);
    }

    /// Whether a writer has stopped on an error (the disk is full, say).
    /// What it wrote before is kept; the take should be stopped.
    pub fn failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }

    fn fail(&self) {
        self.failed.store(true, Ordering::Release);
    }
}

/// How a writer thread ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriterEnd {
    /// It wrote each frame of the take and the final header.
    Finished,
    /// It stopped on a write error (the disk is full, say). The file is a
    /// complete WAV file of the frames before the error.
    Stopped(String),
    /// It could not write the final header, or the thread stopped. The
    /// file may hold more frames than its header names: the length is
    /// not known, and the file must stay as it is.
    Unfinished(String),
}

/// What a writer thread did: the frames in its file, the silence that it
/// wrote for each [`Gap`] (frames of the file, start and end), and how it
/// ended. For [`WriterEnd::Unfinished`], `frames` is what the writer
/// counted, not what the file holds.
#[derive(Debug)]
pub struct Written {
    pub frames: u64,
    pub gaps: Vec<Range<u64>>,
    pub end: WriterEnd,
}

impl Written {
    /// A writer whose thread stopped before it could say what it wrote.
    pub fn lost(reason: impl Into<String>) -> Self {
        Self { frames: 0, gaps: Vec::new(), end: WriterEnd::Unfinished(reason.into()) }
    }
}

/// Faults that a test puts in a writer: it panics once its file has
/// `panic_after` frames, or it does not write the final header.
#[derive(Clone, Copy, Debug, Default)]
pub struct WriterFaults {
    pub panic_after: Option<u64>,
    pub no_final_header: bool,
}

/// How often a writer brings its file's header up to date and flushes it to
/// the disk, so that a crash or a power cut loses no more than this: on the
/// wall clock, or in the sound it wrote, which the stepped backend of the
/// tests records faster than the wall clock.
pub const HEADER_EVERY: Duration = Duration::from_secs(2);

// paw does not use `hound` for takes (decided). For 32-bit float it writes a
// 68-byte WAVE_FORMAT_EXTENSIBLE header, not 44 bytes, so takes would
// change. It counts the bytes given to its writer, not the bytes the disk
// took, which breaks keeping only whole frames on a full disk. It has no
// fsync. Its sizes are u32.
/// A 32-bit float WAV file written as it is recorded. The header always
/// describes whole frames that are on the disk, up to the last update.
pub struct TakeFile {
    file: File,
    channels: u16,
    /// Bytes of sample data in the file.
    data: u64,
    /// `data` when the header was last written.
    in_header: u64,
}

const HEADER_LEN: u64 = 44;

impl TakeFile {
    pub fn create(path: &Path, sample_rate: u32, channels: u16) -> Result<Self> {
        let file = File::create(path).with_context(|| format!("creating {}", path.display()))?;
        let mut take = Self {
            file,
            channels: channels.max(1),
            data: 0,
            in_header: u64::MAX,
        };
        let block = 4 * take.channels as u32;
        let mut header = Vec::with_capacity(HEADER_LEN as usize);
        header.extend_from_slice(b"RIFF");
        header.extend_from_slice(&36u32.to_le_bytes());
        header.extend_from_slice(b"WAVEfmt ");
        header.extend_from_slice(&16u32.to_le_bytes());
        header.extend_from_slice(&3u16.to_le_bytes()); // IEEE float
        header.extend_from_slice(&take.channels.to_le_bytes());
        header.extend_from_slice(&sample_rate.to_le_bytes());
        header.extend_from_slice(&(sample_rate * block).to_le_bytes());
        header.extend_from_slice(&(block as u16).to_le_bytes());
        header.extend_from_slice(&32u16.to_le_bytes());
        header.extend_from_slice(b"data");
        header.extend_from_slice(&0u32.to_le_bytes());
        take.file
            .write_all(&header)
            .with_context(|| format!("writing {}", path.display()))?;
        take.in_header = 0;
        Ok(take)
    }

    fn frame_bytes(&self) -> u64 {
        4 * self.channels as u64
    }

    /// Frames in the file so far.
    pub fn frames(&self) -> u64 {
        self.data / self.frame_bytes()
    }

    /// Append samples (interleaved). On an error, what the disk took is kept
    /// and counted; a frame cut in two is dropped by [`finish`](Self::finish).
    pub fn write(&mut self, samples: &[f32], bytes: &mut Vec<u8>) -> std::io::Result<()> {
        bytes.clear();
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        let mut rest = &bytes[..];
        while !rest.is_empty() {
            match self.file.write(rest) {
                Ok(0) => return Err(std::io::ErrorKind::WriteZero.into()),
                Ok(n) => {
                    self.data += n as u64;
                    rest = &rest[n..];
                }
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => {}
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }

    /// Bring the header up to date with the whole frames written so far and
    /// flush the file to the disk.
    pub fn update(&mut self) -> std::io::Result<()> {
        let data = self.frames() * self.frame_bytes();
        if data != self.in_header {
            let size = data.min(u32::MAX as u64 - 36) as u32;
            self.file.seek(SeekFrom::Start(4))?;
            self.file.write_all(&(size + 36).to_le_bytes())?;
            self.file.seek(SeekFrom::Start(40))?;
            self.file.write_all(&size.to_le_bytes())?;
            self.file.seek(SeekFrom::Start(HEADER_LEN + self.data))?;
            self.in_header = data;
        }
        self.file.sync_data()
    }

    /// Cut off a frame left half written, and write the final header.
    pub fn finish(mut self) -> std::io::Result<u64> {
        let whole = self.frames() * self.frame_bytes();
        if whole != self.data {
            self.file.set_len(HEADER_LEN + whole)?;
            self.data = whole;
        }
        self.update()?;
        Ok(self.frames())
    }
}

/// A take file and when its header was last brought up to date.
struct TakeWriter {
    file: TakeFile,
    bytes: Vec<u8>,
    /// The frames of [`HEADER_EVERY`] at the rate of the take.
    every_frames: u64,
    /// The frames of the file at the last update of the header.
    updated_frames: u64,
    /// The silence written for each gap, in frames of the file.
    gaps: Vec<Range<u64>>,
    faults: WriterFaults,
}

/// Zero samples to write a gap from.
const SILENCE: [f32; 4096] = [0.0; 4096];

impl TakeWriter {
    fn new(file: TakeFile, sample_rate: u32, faults: WriterFaults) -> Self {
        let every_frames = u64::from(sample_rate) * HEADER_EVERY.as_secs();
        Self { file, bytes: Vec::with_capacity(16384 * 4), every_frames, updated_frames: 0, gaps: Vec::new(), faults }
    }

    /// Append `samples`, and bring the header up to date when `waited`
    /// (the time since the last update) or the frames since then reach
    /// [`HEADER_EVERY`]. True when the header was brought up to date.
    fn write(&mut self, samples: &[f32], waited: Duration) -> std::io::Result<bool> {
        self.file.write(samples, &mut self.bytes)?;
        if self.faults.panic_after.is_some_and(|frames| self.file.frames() >= frames) {
            panic!("a test stopped the writer of a take");
        }
        let due = waited >= HEADER_EVERY || self.file.frames() - self.updated_frames >= self.every_frames;
        if due {
            self.updated_frames = self.file.frames();
            self.file.update()?;
        }
        Ok(due)
    }

    /// Write silence up to the frame `end` of the file, and keep where it
    /// is. True when the header was brought up to date.
    fn silence_to(&mut self, end: u64, waited: Duration) -> std::io::Result<bool> {
        let start = self.file.frames();
        if start >= end {
            return Ok(false);
        }
        let channels = u64::from(self.file.channels);
        let mut updated = Ok(false);
        while self.file.frames() < end && updated.is_ok() {
            let frames = (end - self.file.frames()).min(SILENCE.len() as u64 / channels);
            let written = self.write(&SILENCE[..(frames * channels) as usize], waited);
            updated = updated.and_then(|before| written.map(|now| before | now));
        }
        self.gaps.push(start..self.file.frames());
        updated
    }

    /// Write the next of what `input` holds: the silence of a gap that
    /// starts at the end of the file, or else the samples up to the next
    /// gap. Gives the frames taken, and whether the header was brought up
    /// to date.
    fn take_from(&mut self, input: &mut WriterInput, buf: &mut [f32], waited: Duration) -> std::io::Result<(u64, bool)> {
        // The samples first: each gap before them is in its ring by now.
        let ready = input.samples.slots();
        let channels = usize::from(self.file.channels);
        let frames = self.file.frames();
        let next_gap = input.gaps.peek().ok().copied();
        if let Some(gap) = next_gap.filter(|gap| gap.at <= frames) {
            let _ = input.gaps.pop();
            let updated = self.silence_to(gap.end(), waited)?;
            return Ok((gap.frames, updated));
        }
        let before_gap = next_gap.map_or(usize::MAX, |gap| usize::try_from(gap.at - frames).unwrap_or(usize::MAX));
        let count = ready.min(buf.len()).min(before_gap.saturating_mul(channels));
        let got = &mut buf[..count - count % channels];
        if got.is_empty() {
            return Ok((0, false));
        }
        let _ = input.samples.pop_entire_slice(got);
        let updated = self.write(got, waited)?;
        Ok(((got.len() / channels) as u64, updated))
    }

    /// Write what `input` holds until the take is closed and both rings
    /// are empty, then pad the file with silence to the frames that the
    /// engine captured, and finish it. A write error stops it early and
    /// marks the take failed. A panic in the loop does not lose the gaps
    /// that the writer wrote before it: see [`Self::after_panic`].
    fn run(mut self, input: &mut WriterInput, shared: &TakeShared) -> Written {
        let ended = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.pump(input, shared)));
        match ended {
            Ok(None) => self.finish(),
            Ok(Some(reason)) => {
                let mut written = self.finish();
                if written.end == WriterEnd::Finished {
                    written.end = WriterEnd::Stopped(reason);
                }
                written
            }
            Err(_) => self.after_panic(shared),
        }
    }

    /// The loop of [`run`](Self::run). Gives the reason of a write error.
    fn pump(&mut self, input: &mut WriterInput, shared: &TakeShared) -> Option<String> {
        let mut buf = vec![0f32; 16384];
        let mut updated = Instant::now();
        loop {
            // Read the flag first: whatever was captured before it was set
            // is in the rings by now.
            let closed = shared.closed();
            let taken = self.take_from(input, &mut buf, updated.elapsed()).and_then(|(frames, header)| {
                if header {
                    updated = Instant::now();
                }
                if frames == 0 && closed {
                    self.silence_to(shared.captured(), updated.elapsed())?;
                }
                Ok(frames)
            });
            match taken {
                Err(err) => {
                    shared.fail();
                    return Some(err.to_string());
                }
                Ok(0) if closed => return None,
                Ok(0) => std::thread::sleep(Duration::from_millis(5)),
                Ok(_) => {}
            }
        }
    }

    /// What the writer says when its loop panicked: the take is failed,
    /// the file stays as it is, and the gaps that were written before the
    /// panic stay marked, so the recovered clip plays them as lost.
    fn after_panic(self, shared: &TakeShared) -> Written {
        shared.fail();
        Written { frames: self.file.frames(), gaps: self.gaps, end: WriterEnd::Unfinished("its thread stopped".into()) }
    }

    /// Cut off a frame left half written and write the final header.
    fn finish(self) -> Written {
        let Self { file, gaps, faults, .. } = self;
        let frames = file.frames();
        if faults.no_final_header {
            return Written { frames, gaps, end: WriterEnd::Unfinished("a test stopped the final header".into()) };
        }
        match file.finish() {
            Ok(frames) => Written { frames, gaps, end: WriterEnd::Finished },
            Err(err) => Written { frames, gaps, end: WriterEnd::Unfinished(format!("the final header could not be written: {err}")) },
        }
    }
}

/// Create a 32-bit float WAV file and write whatever arrives in `input`
/// into it, with silence for each gap, until the take is closed and both
/// rings are empty. The file then has each frame that the engine
/// captured (silence to the end for a gap there). Every [`HEADER_EVERY`]
/// the header is brought up to date and the file flushed to the disk. On
/// a write error the writer stops, keeps what it wrote, finishes the file
/// and marks the take [`failed`](TakeShared::failed). A writer that panics
/// marks it failed too, and gives back the gaps that it wrote before.
pub fn spawn_writer(
    path: &Path,
    sample_rate: u32,
    channels: u16,
    mut input: WriterInput,
    shared: Arc<TakeShared>,
    faults: WriterFaults,
) -> Result<JoinHandle<Written>> {
    let writer = TakeWriter::new(TakeFile::create(path, sample_rate, channels)?, sample_rate, faults);
    shared.writing.fetch_add(1, Ordering::AcqRel);
    /// Says that the writer finished, at the end of the thread's work
    /// however it ends: a panic marks the take failed, then the count
    /// goes down, then the bell rings.
    struct Finished(Arc<TakeShared>);
    impl Drop for Finished {
        fn drop(&mut self) {
            if std::thread::panicking() {
                self.0.fail();
            }
            self.0.writing.fetch_sub(1, Ordering::AcqRel);
            self.0.bell.ring();
        }
    }
    let finished = Finished(shared.clone());
    let thread = std::thread::Builder::new()
        .name("paw-recorder".into())
        .spawn(move || {
            let _finished = finished;
            writer.run(&mut input, &shared)
        })?;
    Ok(thread)
}

/// Copy the whole frames of the take file `original` to the new file
/// `copy`, with a header that names them all. A writer that did not
/// finish can leave more frames in its file than the header names. The
/// original is only read. Gives the frames of the copy.
pub fn recover(original: &Path, copy: &Path) -> Result<u64> {
    let mut from = File::open(original).with_context(|| format!("opening {}", original.display()))?;
    let mut header = [0u8; HEADER_LEN as usize];
    std::io::Read::read_exact(&mut from, &mut header).with_context(|| format!("reading the header of {}", original.display()))?;
    let field = |at: usize| u16::from_le_bytes([header[at], header[at + 1]]);
    let ours = &header[..4] == b"RIFF" && &header[8..16] == b"WAVEfmt " && field(20) == 3 && &header[36..40] == b"data";
    anyhow::ensure!(ours, "{} is not a take file of paw", original.display());
    let channels = field(22);
    anyhow::ensure!(matches!(channels, 1 | 2), "{} has {channels} channels", original.display());
    let rate = u32::from_le_bytes([header[24], header[25], header[26], header[27]]);
    let data = from.metadata()?.len().saturating_sub(HEADER_LEN);
    let mut to = TakeFile::create(copy, rate, channels)?;
    let whole = data / to.frame_bytes() * to.frame_bytes();
    let copied = std::io::copy(&mut std::io::Read::take(&mut from, whole), &mut to.file)
        .with_context(|| format!("copying {} to {}", original.display(), copy.display()))?;
    to.data = copied;
    Ok(to.finish()?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clip::AudioData;
    use std::path::PathBuf;
    use std::process::Command;

    /// Frames of each block of the scripts.
    const BLOCK: usize = 64;

    /// The input channels of the frames from `at`: frame `f` of the take
    /// is `f + 1` on the left and `-(f + 1)` on the right, so that each
    /// sample names the frame that it belongs on.
    fn ramp(at: u64, n: usize) -> Vec<Vec<f32>> {
        let left: Vec<f32> = (0..n).map(|i| (at + i as u64 + 1) as f32).collect();
        let right = left.iter().map(|s| -s).collect();
        vec![left, right]
    }

    /// The frames of a take file, each as its samples.
    fn frames_of(path: &Path, channels: usize) -> Vec<Vec<f32>> {
        let bytes = std::fs::read(path).unwrap();
        let samples: Vec<f32> = bytes[44..].chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
        samples.chunks_exact(channels).map(<[f32]>::to_vec).collect()
    }

    /// One way that a take goes: the ring of each kind and a script of
    /// steps. `B` captures the next block, and `w` lets the writer take
    /// one step with room for one block: the silence of a gap, or samples
    /// up to the next gap.
    struct Script {
        channels: usize,
        ring_blocks: usize,
        gap_slots: usize,
        forced_full: Option<(u64, u64)>,
        steps: &'static str,
        /// The silence that the file must have, as frames: a start and an end.
        gaps: &'static [(u64, u64)],
    }

    const B: u64 = BLOCK as u64;

    #[test]
    fn a_full_ring_writes_silence_for_exactly_the_lost_frames_and_moves_no_sample() {
        let block = B;
        let rows = [
            ("no frame lost", Script { channels: 1, ring_blocks: 4, gap_slots: GAP_SLOTS, forced_full: None, steps: "BBwwBB", gaps: &[] }),
            ("a block in the middle", Script { channels: 2, ring_blocks: 2, gap_slots: GAP_SLOTS, forced_full: None, steps: "BBBwwB", gaps: &[(2 * B, 3 * B)] }),
            ("blocks in a row", Script { channels: 1, ring_blocks: 2, gap_slots: GAP_SLOTS, forced_full: None, steps: "BBBBBwwB", gaps: &[(2 * B, 5 * B)] }),
            ("the last blocks", Script { channels: 2, ring_blocks: 2, gap_slots: GAP_SLOTS, forced_full: None, steps: "BBBB", gaps: &[(2 * B, 4 * B)] }),
            ("the first block", Script { channels: 1, ring_blocks: 4, gap_slots: GAP_SLOTS, forced_full: Some((0, 1)), steps: "BB", gaps: &[(0, B)] }),
            ("a full ring of gaps", Script { channels: 1, ring_blocks: 3, gap_slots: 1, forced_full: None, steps: "BBBBwBBwBwwwB", gaps: &[(3 * B, 4 * B), (5 * B, 7 * B)] }),
        ];
        for (what, script) in rows {
            let dir = tempfile::tempdir().unwrap();
            let path = dir.path().join("take.wav");
            let shared = TakeShared::default();
            let (mut capture, mut input) = rings(0, script.channels, script.ring_blocks * BLOCK, script.gap_slots);
            capture.forced_full = script.forced_full;
            let mut writer = TakeWriter::new(TakeFile::create(&path, 48000, script.channels as u16).unwrap(), 48000, WriterFaults::default());
            let mut buf = vec![0.0; BLOCK * script.channels];
            let mut at = 0;
            for step in script.steps.chars() {
                if step == 'B' {
                    capture.capture(at, BLOCK, &ramp(at, BLOCK));
                    at += block;
                } else {
                    writer.take_from(&mut input, &mut buf, Duration::ZERO).unwrap();
                }
            }
            shared.captured_to(at);
            shared.close(0.0);
            let written = writer.run(&mut input, &shared);
            assert_eq!(written.end, WriterEnd::Finished, "{what}");
            let gaps: Vec<Range<u64>> = script.gaps.iter().map(|&(start, end)| start..end).collect();
            assert_eq!(written.gaps, gaps, "the silence written: {what}");
            let lost: u64 = gaps.iter().map(|gap| gap.end - gap.start).sum();
            assert_eq!(capture.lost().load(Ordering::Relaxed), lost, "the frames counted lost: {what}");
            let frames = frames_of(&path, script.channels);
            assert_eq!(frames.len() as u64, at, "each frame captured has its place in the file: {what}");
            for (f, samples) in frames.iter().enumerate() {
                let silent = gaps.iter().any(|gap| gap.contains(&(f as u64)));
                let want: Vec<f32> = if silent { vec![0.0; script.channels] } else { ramp(f as u64, 1).iter().take(script.channels).map(|ch| ch[0]).collect() };
                assert_eq!(*samples, want, "frame {f}: {what}");
            }
        }
    }

    /// A writer that a test stops, after the frames of `ramp` up to
    /// `frames` are captured: how it ends, its file, and the take.
    fn stopped_writer(dir: &Path, frames: usize, faults: WriterFaults) -> (std::thread::Result<Written>, PathBuf, Arc<TakeShared>) {
        let path = dir.join("take.wav");
        let shared = Arc::new(TakeShared::default());
        let (mut capture, input) = audio_capture(0, 2, frames);
        for at in (0..frames).step_by(BLOCK) {
            capture.capture(at as u64, BLOCK, &ramp(at as u64, BLOCK));
        }
        shared.captured_to(frames as u64);
        shared.close(0.0);
        let thread = spawn_writer(&path, 48000, 2, input, shared.clone(), faults).unwrap();
        (thread.join(), path, shared)
    }

    #[test]
    fn a_writer_that_stops_leaves_its_file_and_a_copy_recovers_each_whole_frame() {
        let frames = 8 * BLOCK;
        let rows = [
            ("a panic", WriterFaults { panic_after: Some(1), no_final_header: false }),
            ("no final header", WriterFaults { panic_after: None, no_final_header: true }),
        ];
        for (what, faults) in rows {
            let dir = tempfile::tempdir().unwrap();
            let (ended, path, shared) = stopped_writer(dir.path(), frames, faults);
            let written = ended.expect("the writer thread ends with what it wrote");
            assert!(matches!(written.end, WriterEnd::Unfinished(_)), "{what}: {:?}", written.end);
            assert_eq!(shared.failed(), faults.panic_after.is_some(), "only a panic fails the take: {what}");
            assert_eq!(shared.writing(), 0, "the writer is counted out: {what}");
            let before = std::fs::read(&path).expect("the file stays");
            assert_eq!(&before[40..44], &[0; 4], "its header names no frame: {what}");
            let copy = dir.path().join("copy.wav");
            assert_eq!(recover(&path, &copy).unwrap(), frames as u64, "{what}");
            assert_eq!(std::fs::read(&path).unwrap(), before, "the original is only read: {what}");
            let kept = frames_of(&copy, 2);
            assert!(kept.iter().enumerate().all(|(f, s)| *s == [(f + 1) as f32, -((f + 1) as f32)]), "each frame on its place: {what}");
            assert_eq!(AudioData::load(&copy).unwrap().frames(), frames, "the copy reads as a WAV file: {what}");
        }
    }

    #[test]
    fn a_writer_that_panics_after_a_gap_still_gives_the_gap() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("take.wav");
        let shared = TakeShared::default();
        let (mut capture, mut input) = rings(0, 2, 2 * BLOCK, GAP_SLOTS);
        let faults = WriterFaults { panic_after: Some(3 * B + 1), no_final_header: false };
        let mut writer = TakeWriter::new(TakeFile::create(&path, 48000, 2).unwrap(), 48000, faults);
        let mut buf = vec![0.0; 2 * BLOCK];
        for (block, step) in "BBBwwB".chars().enumerate() {
            if step == 'B' {
                capture.capture(block as u64 * B, BLOCK, &ramp(block as u64 * B, BLOCK));
            } else {
                writer.take_from(&mut input, &mut buf, Duration::ZERO).unwrap();
            }
        }
        shared.captured_to(4 * B);
        shared.close(0.0);
        let written = writer.run(&mut input, &shared);
        assert!(matches!(written.end, WriterEnd::Unfinished(_)), "{:?}", written.end);
        assert!(shared.failed(), "a panic fails the take");
        assert_eq!(written.gaps, vec![2 * B..3 * B], "the gap that came before the panic");
    }

    #[test]
    fn a_take_that_captured_nothing_finishes_an_empty_file() {
        let dir = tempfile::tempdir().unwrap();
        let (ended, path, _) = stopped_writer(dir.path(), 0, WriterFaults::default());
        let written = ended.unwrap();
        assert_eq!((written.frames, written.end), (0, WriterEnd::Finished));
        assert_eq!(std::fs::metadata(path).unwrap().len(), 44, "a header and no frame");
    }

    /// Feed one second at a time into a writer until it stops or `seconds` pass.
    fn record(path: &Path, seconds: usize) -> Written {
        let shared = Arc::new(TakeShared::default());
        let (mut capture, input) = audio_capture(0, 1, 48000 * 4);
        let thread = spawn_writer(path, 48000, 1, input, shared.clone(), WriterFaults::default()).unwrap();
        let second: Vec<f32> = (0..48000).map(|i| (i as f32 * 0.05).sin() * 0.5).collect();
        for _ in 0..seconds {
            if shared.failed() {
                break;
            }
            let mut rest = &second[..];
            while !rest.is_empty() && !shared.failed() {
                let n = capture.ring.slots().min(rest.len());
                if let Ok(chunk) = capture.ring.write_chunk_uninit(n) {
                    chunk.fill_from_iter(rest[..n].iter().copied());
                }
                rest = &rest[n..];
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        shared.close(0.0);
        thread.join().unwrap()
    }

    /// Run in a child process whose files may not grow past 300 kB, as on a
    /// full disk: the write fails with EFBIG. The child sets the limit itself.
    #[test]
    fn a_write_error_keeps_what_was_written_as_a_whole_file() {
        let dir = std::env::temp_dir().join(format!("paw-record-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("take.wav");
        let mut child = Command::new(std::env::current_exe().unwrap());
        child
            .args([
                "--exact",
                "record::tests::child_writes_until_the_limit",
                "--nocapture",
            ])
            .env("PAW_TAKE_LIMITED", &path);
        let out = child.output().unwrap();
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert!(
            out.status.success(),
            "{stdout}\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(stdout.contains("1 passed"), "the child ran: {stdout}");
        let data = AudioData::load(&path).expect("the file reads as a WAV file");
        let frames = (300_000 - 44) / 4;
        assert_eq!(
            data.frames(),
            frames,
            "every whole frame that fitted is kept"
        );
        assert!((data.channels[0][1000] - (1000f32 * 0.05).sin() * 0.5).abs() < 1e-6);
    }

    #[test]
    fn child_writes_until_the_limit() {
        let Some(path) = std::env::var_os("PAW_TAKE_LIMITED") else {
            return;
        };
        // rustix cannot set a signal disposition and signal-hook cannot set
        // SIG_IGN, so libc does it here. This is plain test code in the
        // child, not a pre_exec hook. Without it SIGXFSZ kills the process
        // instead of failing the write with EFBIG.
        // SAFETY: signal with SIG_IGN has no handler and no preconditions.
        unsafe {
            libc::signal(libc::SIGXFSZ, libc::SIG_IGN);
        }
        rustix::process::setrlimit(
            rustix::process::Resource::Fsize,
            rustix::process::Rlimit {
                current: Some(300_000),
                maximum: Some(300_000),
            },
        )
        .unwrap();
        let written = record(Path::new(&path), 10);
        let WriterEnd::Stopped(error) = written.end else { panic!("the writer stopped on the error: {:?}", written.end) };
        assert!(error.contains("too large"), "{error}");
        assert_eq!(written.frames, (300_000 - 44) / 4);
    }

    #[test]
    fn a_writer_rings_its_bell_when_it_ends_and_a_close_only_marks_it() {
        use std::sync::atomic::{AtomicU32, AtomicUsize};
        let dir = std::env::temp_dir().join(format!("paw-record-bell-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let bits = Arc::new(AtomicU32::new(0));
        let rings = Arc::new(AtomicUsize::new(0));
        let rung = rings.clone();
        let ringer = Arc::new(move || {
            rung.fetch_add(1, Ordering::AcqRel);
        });
        let shared = Arc::new(TakeShared::with_bell(Bell::new(bits.clone(), 1, ringer)));
        let (_capture, input) = audio_capture(0, 1, 16);
        let thread = spawn_writer(&dir.join("take.wav"), 48000, 1, input, shared.clone(), WriterFaults::default()).unwrap();
        assert_eq!(shared.writing(), 1, "the writer is counted as it starts");
        shared.close(0.0);
        thread.join().unwrap();
        assert_eq!(shared.writing(), 0, "the count is down before the ring");
        assert_eq!(crate::bell::bits_of(bits.load(Ordering::Acquire)), 1, "a mark and a ring of one kind");
        assert_eq!(rings.load(Ordering::Acquire), 1, "the close of the audio thread rings nothing");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_header_is_kept_up_to_date_while_recording() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("take.wav");
        let mut writer = TakeWriter::new(TakeFile::create(&path, 48000, 2).unwrap(), 48000, WriterFaults::default());
        let block = vec![0.25f32; 9600];
        let mut updates = 0;
        for _ in 0..25 {
            updates += usize::from(writer.write(&block, Duration::ZERO).unwrap());
        }
        assert_eq!(updates, 1, "2.5 s of frames bring the header up to date once");
        // As a crash would leave it: read while the take is still open.
        let data = AudioData::load(&path).expect("readable mid-take");
        assert_eq!(data.frames(), 96000, "the 2 s of the update are in the header");
        assert!(writer.write(&block[..2], HEADER_EVERY).unwrap(), "the time since the update also brings it up to date");
        let frames = writer.file.finish().unwrap();
        assert_eq!(AudioData::load(&path).unwrap().frames() as u64, frames);
    }

}
