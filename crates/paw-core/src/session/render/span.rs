//! An offline span of the project: a private engine that plays from a
//! start to an end on a thread of its own, as fast as it can. A render
//! writes the span to a file, and a measurement measures it. Both play it
//! here, so that both hear the same sound.
//!
//! The span has two sides. The thread side ([`Span`]) brings the engine to
//! its first frame and plays it through. It waits first until the main
//! thread met the needs of the span ([`super::needs`], ADR 0228): its
//! devices made apart, its sounds decoded and stretched. When the span has
//! plugins, it then asks the main thread ([`Ask`]) to wait until the
//! threads of the plugins are ready, at the start and at each stop for a
//! state lane's state. When the span played, it asks what the instruments
//! know of the notes that it judges (ADR 0273). The main side ([`Waits`]) holds the devices and the
//! preparation of the span and answers each ask (ADR 0111).

use std::cell::RefCell;
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use paw_engine::device::AskedNote;
use paw_engine::{AudioData, ClipSet, Engine, EngineHandle, Msg, PartSlot, backend};
use paw_measure::{Analyzer, FLOOR_DB};
use paw_types::TempoMap;
use serde::Serialize;
use serde_json::Value;

use super::Channels;
use super::needs::{Failed, Preparation, Refusal};
use super::levels::Levels;
use super::score::{Score, Timing};
use super::unheard::{Cause, SILENT_DB, Told, Verdict};
use crate::clock::Agenda;
use crate::model::Id;
use crate::session::statelanes::{self, Settle, Settling, Stop};
use crate::session::engine::block_json;
use crate::sync::LiveDevices;

/// The silent blocks that an engine about to render offline plays first,
/// when it has plugins. Many plugins prepare in the background what a
/// change of settings needs (a delay line, an impulse response, samples),
/// and begin it in a block: when playing live it is there a moment later,
/// but an offline render would be over before they began.
const SETTLE_BLOCKS: usize = 5;

/// Play `blocks` blocks of the engine, with the transport as it is, and
/// throw the output away.
fn play_silence(engine: &mut Engine, blocks: usize) {
    let mut scratch = vec![0.0f32; 2 * paw_engine::MAX_BLOCK];
    let (left, right) = scratch.split_at_mut(paw_engine::MAX_BLOCK);
    for _ in 0..blocks {
        engine.process(left, right);
    }
}

/// Where a span is up to, shared with its thread.
#[derive(Default)]
pub(crate) struct Progress {
    /// Fraction done, as the bits of an `f64`.
    fraction: AtomicU64,
    cancel: AtomicBool,
    /// The file is being encoded by ffmpeg: `fraction` is now the encode's.
    encoding: AtomicBool,
}

impl Progress {
    pub(crate) fn set(&self, fraction: f64) {
        self.fraction.store(fraction.to_bits(), Ordering::Relaxed);
    }

    pub(crate) fn get(&self) -> f64 {
        f64::from_bits(self.fraction.load(Ordering::Relaxed))
    }

    pub(crate) fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub(crate) fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// From now, `fraction` is the encode's.
    pub(super) fn set_encoding(&self) {
        self.encoding.store(true, Ordering::Relaxed);
    }

    pub(super) fn stage(&self) -> &'static str {
        if self.encoding.load(Ordering::Relaxed) {
            "encoding"
        } else {
            "rendering"
        }
    }
}

/// What an instrument is asked about its part.
#[derive(Clone, Debug)]
pub(super) struct Asked {
    device: Id,
    notes: Vec<AskedNote>,
    /// Which controllers turn it up and down.
    controllers: bool,
}

/// What the thread of a span asks of the main thread, and waits for the
/// answer of.
#[derive(Clone, Debug)]
pub(super) enum Ask {
    /// The plugins are to be ready before the first frame.
    Start,
    /// The state of the stop of this number is to be given, and its plugin
    /// ready.
    Stop(usize),
    /// The instruments are to tell which notes they do not sound.
    Instruments(Vec<Asked>),
}

/// What the main thread answers to the thread of a span.
pub(super) enum Answer {
    /// The plugins are ready, or late: the span goes on.
    Go,
    /// Each need of the span is met: the span takes what its preparation
    /// made, and plays.
    Ready(Box<Ready>),
    /// A need of the span failed: the span does not play, for this reason.
    Refuse(String),
    /// What each instrument told, in the order of the ask.
    Told(Vec<Told>),
}

/// What the preparation of a span gives its thread when each need is met.
pub(crate) struct Ready {
    /// The messages that put the devices made apart in place of their
    /// stand-ins, and that play the sounds that came in.
    pub(crate) msgs: Vec<Msg>,
    pub(crate) frames: usize,
    pub(crate) latency: usize,
    pub(crate) plugins: bool,
    pub(crate) sounds: Vec<Arc<AudioData>>,
}

/// The thread side of a span: what plays its engine through.
pub(crate) struct Span {
    pub(crate) sample_rate: u32,
    pub(crate) frames: usize,
    /// Frames the engine's output is late by, played and thrown away.
    pub(super) latency: usize,
    pub(super) channels: Channels,
    /// The beats the span starts and ends at, without its tail.
    pub(super) beats: (f64, f64),
    tempo: Arc<TempoMap>,
    /// Whether a device of the span has a controller: a plugin that can
    /// prepare in the background. The span then plays silent blocks and
    /// asks the main thread for its plugins to be ready before it starts.
    pub(super) plugins: bool,
    /// The engine's frames (from the start, before the latency is played
    /// away) where the span stops for the main thread to give a state;
    /// the main thread is asked by a stop's number, and answers when the
    /// plugin is ready.
    pub(super) stops: Vec<u64>,
    /// The thread drops it as it ends: the main thread then sees the
    /// channel closed.
    ask: Sender<Ask>,
    answered: Receiver<Answer>,
    /// Tells the main loop that the span asks for its plugins, or that it
    /// ended.
    bell: paw_engine::Bell,
    pub(crate) progress: Arc<Progress>,
    /// The engine's slot of each device of the span.
    pub(super) devices: Vec<(Id, paw_engine::DeviceSlot)>,
    /// Each part of the span that has a slot, the master included: the
    /// span reads the meter of each one as it plays.
    pub(crate) parts: Vec<SpanPart>,
    /// The parts that are soloed in what the span plays: the solo of the
    /// user in a mix, the parts of a stem.
    pub(crate) soloed: Vec<Id>,
    /// The sounds on the disk that the span can play. The span gives back
    /// their pages each [`paw_engine::RELEASE_FRAMES`] and at its end, so
    /// that a long clip is never resident whole.
    sounds: Vec<Arc<AudioData>>,
}

/// What a span is made of, besides the channels between its two sides.
pub(super) struct SpanParts {
    pub(super) sample_rate: u32,
    pub(super) frames: usize,
    pub(super) channels: Channels,
    pub(super) beats: (f64, f64),
    pub(super) tempo: Arc<TempoMap>,
    pub(super) stops: Vec<Stop>,
    pub(super) devices: Vec<(Id, paw_engine::DeviceSlot)>,
    pub(super) parts: Vec<SpanPart>,
    pub(super) soloed: Vec<Id>,
    pub(super) live: LiveDevices,
    pub(super) settle: Duration,
    pub(super) bell: paw_engine::Bell,
    pub(super) preparation: Preparation,
}

/// The two sides of a new span: the thread side, and the main side with
/// the devices and the preparation of the span.
pub(super) fn sides(parts: SpanParts) -> (Span, Waits) {
    let SpanParts { sample_rate, frames, channels, beats, tempo, stops, devices, parts, soloed, live, settle, bell, preparation } = parts;
    let (ask, asks) = std::sync::mpsc::channel();
    let (answers, answered) = std::sync::mpsc::channel();
    let span = Span {
        sample_rate,
        frames,
        latency: 0,
        channels,
        beats,
        tempo,
        plugins: false,
        stops: stops.iter().map(|stop| stop.frame).collect(),
        ask,
        answered,
        bell,
        progress: Arc::new(Progress::default()),
        devices,
        parts,
        soloed,
        sounds: Vec::new(),
    };
    let waits = Waits {
        live: Some(live),
        preparation: Some(Box::new(preparation)),
        skipped: Vec::new(),
        refusal: None,
        stops,
        asks,
        answers,
        settling: None,
        settle,
        ran_out: false,
        end: None,
    };
    (span, waits)
}

/// What playing a span through found.
pub(crate) struct Pass {
    pub(super) peak: f32,
    pub(super) nonfinite: u64,
    /// Whether each frame had the same left and right sample.
    pub(super) sides_equal: bool,
    pub(super) elapsed: f64,
    pub(super) processing: f64,
    pub(super) blocks: Value,
    pub(super) threads: u32,
    /// Blocks of devices run, and slept through.
    pub(super) device_blocks: (u64, u64),
    /// Integrated loudness of what was played, when it was measured.
    pub(super) loudness: Option<f64>,
    /// The devices that the engine silenced, each with why: `panicked`
    /// or `not_finite` (it put out NaN or infinity).
    pub(super) silenced: Vec<(Id, &'static str)>,
    /// The peak of each part of the span.
    pub(crate) parts: Vec<PartPeak>,
}

/// A part of a span, as the span knows it before it plays.
#[derive(Clone)]
pub(crate) struct SpanPart {
    pub(crate) id: Id,
    pub(crate) slot: PartSlot,
    /// Whether the mix hears the part: a mute does not silence it, and a
    /// solo of other parts does not leave it quiet (see
    /// [`crate::sync::Mapper::silent`]).
    pub(crate) heard: bool,
    /// Whether the fader of the part is muted: a side-chain from after
    /// its fader then hears nothing of it.
    pub(crate) muted: bool,
    /// The notes of a frozen part, of which the engine plays only the file.
    pub(crate) frozen: Option<Arc<ClipSet>>,
    /// The instrument whose word on the notes of the part is the truth for
    /// its sound: the first device that plays, when no other device of the
    /// part makes sound of notes.
    pub(crate) instrument: Option<Id>,
}

/// The peak of one part's output after its fader, from the engine's
/// meters, and what the span knew of the part. The results of a render
/// and of a measurement give one for each part.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct PartPeak {
    pub(crate) id: Id,
    /// dBFS, and where, in seconds from the start of the span: the end of
    /// the block of the span (about 11 ms at 48 kHz) it happened in.
    pub(crate) peak: f64,
    pub(crate) peak_at: f64,
    /// Where the part first went over full scale, if it did.
    pub(crate) over_at: Option<f64>,
    /// The clips of the part that play a note or a recording in the span.
    pub(crate) clips: usize,
    pub(crate) heard: bool,
    /// The part gave no sound at all, and its clips play notes or a
    /// recording that should.
    pub(crate) silent: bool,
    /// Each stretch of the song, in beats, whose notes of the part gave no
    /// sound ([`Score::judge`]).
    pub(crate) unheard: Vec<[f64; 2]>,
    /// The reasons that the instrument gives for the notes with no sound,
    /// each once and in the order of the song.
    pub(crate) causes: Vec<Cause>,
    /// A hash of the levels of the part in each block, in hexadecimal:
    /// two spans with the same sound of the part have the same hash.
    pub(crate) sound: String,
}

/// What the meter of one part read: its peak and where, where it first
/// went over full scale, in frames of the span. The levels read the meter
/// before the fader: whether the part makes sound, however loud the mix
/// has it.
#[derive(Clone, Default)]
struct Reading {
    peak: f32,
    peak_at: usize,
    over: Option<usize>,
    levels: Levels,
    sound: u64,
}

/// The readings of the meters of the parts of a span as it plays. Each
/// reading is the peak of the last block or the falling hold of an earlier,
/// higher one: the largest reading is the part's peak, in its own block.
struct Meters {
    readings: Vec<Reading>,
    /// The frame of the span where the last block that was read ended.
    last: usize,
    rate: f64,
}

impl Meters {
    fn new(parts: &[SpanPart], rate: u32) -> Self {
        Self { readings: vec![Reading::default(); parts.len()], last: 0, rate: f64::from(rate) }
    }

    /// Read each meter after the block that ends at frame `at` of the span.
    /// A block is placed by its end, so that an over just after a bar line
    /// is not put in the bar before.
    #[expect(clippy::cast_precision_loss, reason = "a frame of a span")]
    fn read(&mut self, engine: &Engine, parts: &[SpanPart], at: usize) {
        let (from, to) = (self.last as f64 / self.rate, at as f64 / self.rate);
        for (part, reading) in parts.iter().zip(self.readings.iter_mut()) {
            let (left, right) = engine.shared().peak(part.slot);
            reading.sound = (reading.sound.rotate_left(7) ^ (u64::from(left.to_bits()) << 32 | u64::from(right.to_bits())))
                .wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let level = left.max(right);
            if level > reading.peak {
                reading.peak = level;
                reading.peak_at = at;
            }
            if level > 1.0 && reading.over.is_none() {
                reading.over = Some(at);
            }
            reading.levels.hear(from, to, level_db(engine.shared().take_pre_fader_peak(part.slot)));
        }
        self.last = at;
    }

    /// What the clips that `engine` played ask of each part in the time of
    /// `timing`.
    fn scores(&self, engine: &mut Engine, parts: &[SpanPart], timing: &Timing<'_>) -> Vec<Score> {
        let none = ClipSet::default();
        let score = |(part, reading): (&SpanPart, &Reading)| {
            let clips = part.frozen.as_deref().or_else(|| engine.clips(part.slot)).unwrap_or(&none);
            Score::of(clips, timing, part.heard && level_db(reading.peak) <= SILENT_DB)
        };
        parts.iter().zip(&self.readings).map(score).collect()
    }

    /// What the meters read, with the judgement of the `scores` of the
    /// parts, about which their instruments told `told`.
    #[expect(clippy::cast_precision_loss, reason = "a frame of a span")]
    fn finish(self, parts: &[SpanPart], scores: &[Score], told: &[Told], timing: &Timing<'_>) -> Vec<PartPeak> {
        let rate = self.rate;
        let of_part = |(((part, reading), score), told): (((&SpanPart, Reading), &Score), &Told)| {
            let peak = level_db(reading.peak);
            let verdict = if part.heard { score.judge(peak, &reading.levels, told, timing) } else { Verdict::default() };
            PartPeak {
                id: part.id,
                peak,
                peak_at: reading.peak_at as f64 / rate,
                over_at: reading.over.map(|frame| frame as f64 / rate),
                clips: score.clips,
                heard: part.heard,
                silent: verdict.silent,
                unheard: verdict.unheard,
                causes: verdict.causes,
                sound: format!("{:016x}", reading.sound),
            }
        };
        parts.iter().zip(self.readings).zip(scores).zip(told).map(of_part).collect()
    }
}

/// A level as dBFS, no lower than the floor of the measurements.
fn level_db(level: f32) -> f64 {
    if level > 0.0 { (20.0 * f64::from(level).log10()).max(FLOOR_DB) } else { FLOOR_DB }
}

/// What the sink of a span takes: the frames of one block of the engine,
/// after the latency, on the left and the right.
pub(crate) type Sink<'a> = dyn FnMut(&[f32], &[f32]) -> Result<()> + 'a;

impl Span {
    /// Bring the engine to its first frame, on the span's thread. Plugins
    /// first play silent blocks, to begin what they prepare in the
    /// background, and the main thread is asked to wait until they are
    /// ready. A plugin that has loaded a model can then fade over to it as
    /// it plays (TONE3000 takes about a third of a second): half a second
    /// of silence, with the song stopped, lets it finish before the first
    /// frame, so that each span starts the same.
    pub(crate) fn start_playing(&mut self, engine: &mut Engine, handle: &mut EngineHandle) -> Result<()> {
        self.take_ready(engine, handle)?;
        if self.plugins {
            play_silence(engine, SETTLE_BLOCKS);
            self.wait_for(Ask::Start)?;
            play_silence(engine, (self.sample_rate as usize / 2).div_ceil(paw_engine::MAX_BLOCK));
        }
        handle.send_while(Msg::Seek(self.beats.0), engine);
        handle.send_while(Msg::StatesHeld, engine);
        handle.send_while(Msg::Play, engine);
        Ok(())
    }

    /// Wait until the main thread met the needs of the span, and take
    /// what its preparation made: the devices made apart and the sounds.
    /// A need that failed stops the span with its reason.
    fn take_ready(&mut self, engine: &mut Engine, handle: &mut EngineHandle) -> Result<()> {
        match self.answer()? {
            Some(Answer::Ready(ready)) => {
                let Ready { msgs, frames, latency, plugins, sounds } = *ready;
                for msg in msgs {
                    handle.send_while(msg, engine);
                }
                engine.pump();
                (self.frames, self.latency, self.plugins, self.sounds) = (frames, latency, plugins, sounds);
                Ok(())
            }
            Some(Answer::Refuse(why)) => bail!(why),
            Some(Answer::Go | Answer::Told(_)) | None => Ok(()),
        }
    }

    /// What the instruments of the parts know of the notes of `scores`, for
    /// each part of the span. A part that the mix does not hear is not
    /// asked.
    fn told(&self, scores: &[Score]) -> Result<Vec<Told>> {
        let mut told: Vec<Told> = self.parts.iter().map(|_| Told::default()).collect();
        let mut places = Vec::new();
        let mut asks = Vec::new();
        for (place, (part, score)) in self.parts.iter().zip(scores).enumerate() {
            if let Some(device) = part.instrument.filter(|_| part.heard && !score.notes.is_empty()) {
                places.push(place);
                asks.push(Asked { device, notes: score.asked(), controllers: score.controllers.are_doubtful() });
            }
        }
        if !asks.is_empty()
            && let Some(Answer::Told(answers)) = self.wait_for(Ask::Instruments(asks))?
        {
            for (place, answer) in places.into_iter().zip(answers) {
                told[place] = answer;
            }
        }
        Ok(told)
    }

    /// Ask the main thread for `ask`, and wait for its answer. Gives none
    /// when the main side is gone.
    fn wait_for(&self, ask: Ask) -> Result<Option<Answer>> {
        let asked = self.ask.send(ask);
        self.bell.ring();
        if asked.is_err() {
            return Ok(None);
        }
        self.answer()
    }

    /// Wait for the next answer of the main thread. Gives none when the
    /// main side is gone.
    fn answer(&self) -> Result<Option<Answer>> {
        loop {
            match self.answered.recv_timeout(Duration::from_millis(50)) {
                Ok(answer) => return Ok(Some(answer)),
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {
                    if self.progress.cancelled() {
                        bail!("the render was cancelled");
                    }
                }
            }
        }
    }

    /// Give back the pages of the span's sounds on the disk that were read.
    fn release_sounds(&self) {
        for sound in &self.sounds {
            sound.release();
        }
    }

    /// Play the engine through from its first frame, and give each block
    /// of its output (mono or stereo as the span says) to `sink`. Progress
    /// goes from `span.0` to `span.1`. With `loudness`, the pass measures
    /// the integrated loudness.
    #[expect(clippy::disallowed_methods, reason = "the processor time of a render is a measure of work")]
    #[expect(clippy::cast_possible_truncation, reason = "a block is at most 512 frames")]
    #[expect(clippy::cast_precision_loss, reason = "a fraction of the frames")]
    #[expect(clippy::float_cmp, reason = "two renders are the same only when each sample matches bit for bit")]
    pub(crate) fn play(&self, engine: &mut Engine, loudness: bool, span: (f64, f64), sink: &mut Sink<'_>) -> Result<Pass> {
        let frames = self.frames;
        let mut left = vec![0.0f32; 512];
        let mut right = vec![0.0f32; 512];
        let mut peak = 0f32;
        let mut nonfinite = 0u64;
        let mut sides_equal = true;
        let mut done = 0;
        let began = Instant::now();
        let mut processing = Duration::ZERO;
        let mut analyzer = loudness.then(|| Analyzer::new(f64::from(self.sample_rate)));
        let denormals = backend::NoDenormals::new();
        let mut skip = self.latency;
        let mut played = 0u64;
        let mut stop = 0;
        let mut meters = Meters::new(&self.parts, self.sample_rate);
        while done < frames {
            if self.progress.cancelled() {
                bail!("the render was cancelled");
            }
            while self.stops.get(stop).is_some_and(|&at| at <= played) {
                if self.stops[stop] == played && played > 0 {
                    self.wait_for(Ask::Stop(stop))?;
                }
                stop += 1;
            }
            let mut n = (frames - done + skip).min(left.len());
            if let Some(&at) = self.stops.get(stop) {
                n = n.min((at - played) as usize);
            }
            played += n as u64;
            let block = Instant::now();
            engine.process(&mut left[..n], &mut right[..n]);
            processing += block.elapsed();
            let skipped = skip.min(n);
            skip -= skipped;
            if self.channels == Channels::Mono {
                for i in skipped..n {
                    let mono = (left[i] + right[i]) * 0.5;
                    left[i] = mono;
                    right[i] = mono;
                }
            }
            let (left, right) = (&left[skipped..n], &right[skipped..n]);
            for (l, r) in left.iter().zip(right) {
                peak = peak.max(l.abs()).max(r.abs());
                nonfinite += u64::from(!l.is_finite()) + u64::from(!r.is_finite());
                sides_equal &= l == r || l.to_bits() == r.to_bits();
            }
            if !left.is_empty() {
                sink(left, right)?;
                meters.read(engine, &self.parts, done + left.len());
            }
            if let Some(analyzer) = &mut analyzer {
                analyzer.push(left, right);
            }
            if paw_engine::passes_release(done, done + n - skipped) {
                self.release_sounds();
            }
            done += n - skipped;
            self.progress.set(span.0 + (span.1 - span.0) * done as f64 / frames.max(1) as f64);
        }
        drop(denormals);
        let rate = f64::from(self.sample_rate);
        let timing = Timing { tempo: &self.tempo, beats: self.beats, seconds: frames as f64 / rate, early: self.latency as f64 / rate };
        let scores = meters.scores(engine, &self.parts, &timing);
        let parts = meters.finish(&self.parts, &scores, &self.told(&scores)?, &timing);
        self.release_sounds();
        Ok(Pass {
            peak,
            nonfinite,
            sides_equal,
            elapsed: began.elapsed().as_secs_f64() * 1000.0,
            processing: processing.as_secs_f64() * 1000.0,
            blocks: block_json(&engine.shared().blocks.summary(), self.sample_rate),
            threads: engine.shared().threads(),
            device_blocks: engine.shared().device_blocks(),
            loudness: analyzer.and_then(|a| a.finish().integrated),
            silenced: silenced(engine, &self.devices),
            parts,
        })
    }
}

/// The devices of `devices` that the engine silenced, each with why.
fn silenced(engine: &Engine, devices: &[(Id, paw_engine::DeviceSlot)]) -> Vec<(Id, &'static str)> {
    use paw_engine::guard::Fault;
    devices
        .iter()
        .filter_map(|(id, slot)| {
            let fault = engine.shared().fault(*slot, Fault::empty());
            if fault.contains(Fault::PANICKED) {
                Some((*id, "panicked"))
            } else if fault.contains(Fault::NOT_FINITE) {
                Some((*id, "not_finite"))
            } else {
                None
            }
        })
        .collect()
}

/// The main side of a span: its devices, and the answers to what its
/// thread asks.
pub(crate) struct Waits {
    /// The main-thread side of the span's devices: kept here until its
    /// engine is gone.
    live: Option<LiveDevices>,
    /// The work that meets the needs of the span, until each need is met
    /// or one failed: the session moves it on (see [`super::needs`]).
    preparation: Option<Box<Preparation>>,
    /// The needs that the span plays without (`missing=skip`).
    skipped: Vec<Failed>,
    /// The needs that failed, when they stopped the span.
    refusal: Option<Refusal>,
    /// Where the span stops for a state lane's state that the main thread
    /// gives (see `statelanes.rs`): the span's thread asks by the stop's
    /// number, and is answered once the plugin is ready.
    stops: Vec<Stop>,
    asks: Receiver<Ask>,
    answers: Sender<Answer>,
    /// The stop being given, while the plugin gets ready; or the start,
    /// while all the plugins get ready (no device).
    settling: Option<(Option<Id>, Settle)>,
    settle: Duration,
    /// [`Self::run_out`] saw the thread close its channel: the span ended,
    /// and the value of its job comes in a moment.
    ran_out: bool,
    /// Waits for the value of the span's job after its thread closed the
    /// channel, for an owner that does not take the value itself.
    end: Option<Box<dyn Fn()>>,
}

impl Waits {
    /// Serve what the thread asks until it ends, and give the plugins that
    /// were late. Blocks on the channel of the thread: the thread closes
    /// it as it ends. While plugins get ready, it looks at them on each
    /// frame tick.
    pub(crate) fn run_out(&mut self) -> Vec<Id> {
        let mut late = Vec::new();
        loop {
            let ask = match &self.settling {
                Some(_) => self.asks.recv_timeout(crate::session::upkeep::FRAME),
                None => self.asks.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match ask {
                Ok(ask) => late.extend(self.serve_ask(ask)),
                Err(RecvTimeoutError::Timeout) => late.extend(self.look_at_settling()),
                Err(RecvTimeoutError::Disconnected) => {
                    self.ran_out = true;
                    return late;
                }
            }
        }
    }

    /// The preparation of the span, while it prepares, and the devices of
    /// the span: the session moves the preparation on.
    pub(crate) fn preparing(&mut self) -> Option<(&mut Preparation, &mut LiveDevices)> {
        Some((self.preparation.as_deref_mut()?, self.live.as_mut()?))
    }

    /// The longest time that the span waits for its plugins to be ready.
    pub(super) fn settle(&self) -> Duration {
        self.settle
    }

    /// The preparation of the span, while it prepares.
    pub(crate) fn preparation(&self) -> Option<&Preparation> {
        self.preparation.as_deref()
    }

    /// End the preparation: give the thread what it made, or stop the span
    /// for the needs that failed.
    pub(crate) fn prepared(&mut self, outcome: std::result::Result<(Ready, Vec<Failed>), Refusal>) {
        self.preparation = None;
        let answer = match outcome {
            Ok((ready, skipped)) => {
                self.skipped = skipped;
                Answer::Ready(Box::new(ready))
            }
            Err(refusal) => {
                let why = refusal.message.clone();
                self.refusal = Some(refusal);
                Answer::Refuse(why)
            }
        };
        let _ = self.answers.send(answer);
    }

    /// End the preparation, if the span prepares: its needs are not waited
    /// for, and the thread stops.
    pub(super) fn stop_preparing(&mut self) {
        if self.preparation.take().is_some() {
            let _ = self.answers.send(Answer::Refuse("the render was cancelled".into()));
        }
    }

    /// The needs that the span played without.
    pub(super) fn take_skipped(&mut self) -> Vec<Failed> {
        std::mem::take(&mut self.skipped)
    }

    /// The needs that failed and stopped the span, if they did.
    pub(super) fn take_refusal(&mut self) -> Option<Refusal> {
        self.refusal.take()
    }

    /// Take what the thread asked, and answer it once the plugins are
    /// ready. Never waits. Gives whether the thread asked, and the plugins
    /// that were late.
    pub(super) fn serve(&mut self) -> (bool, Vec<Id>) {
        if self.settling.is_none()
            && let Ok(ask) = self.asks.try_recv()
        {
            return (true, self.serve_ask(ask));
        }
        (false, self.look_at_settling())
    }

    /// Whether plugins get ready: the loop looks at them on the frame tick.
    pub(super) fn is_settling(&self) -> bool {
        self.settling.is_some()
    }

    /// Whether [`Self::run_out`] saw the end of the thread.
    pub(super) fn ran_out(&self) -> bool {
        self.ran_out
    }

    /// The main-thread side of the span's devices, once its engine is gone.
    pub(crate) fn take_live(&mut self) -> Option<LiveDevices> {
        self.live.take()
    }

    /// Give the wait for the value of the span's job: the turn on the
    /// manual clock waits for it after the thread ends.
    pub(crate) fn set_end(&mut self, end: impl Fn() + 'static) {
        self.end = Some(Box::new(end));
    }

    /// Begin what the thread asks: give a stop's state, and wait for the
    /// plugins to be ready. Gives the plugins that were late.
    fn serve_ask(&mut self, ask: Ask) -> Vec<Id> {
        let Some(live) = self.live.as_mut() else {
            let _ = self.answers.send(Answer::Go);
            return Vec::new();
        };
        match ask {
            Ask::Start => self.settling = Some((None, Settle::new(self.settle))),
            Ask::Stop(at) => match self.stops.get(at).and_then(|stop| Some((stop, live.get_mut(&stop.device)?))) {
                Some((stop, device)) => {
                    let _ = statelanes::give(device, &stop.state);
                    self.settling = Some((Some(stop.device), Settle::new(self.settle)));
                }
                None => {
                    let _ = self.answers.send(Answer::Go);
                }
            },
            Ask::Instruments(asks) => {
                let tell = |asked: Asked| {
                    let controller = live.get_mut(&asked.device).and_then(|device| device.controller.as_mut());
                    controller.map_or_else(Told::default, |controller| Told {
                        silent: controller.silent_notes(&asked.notes).unwrap_or_default(),
                        volumes: if asked.controllers { controller.volume_controllers() } else { Vec::new() },
                    })
                };
                let _ = self.answers.send(Answer::Told(asks.into_iter().map(tell).collect()));
            }
        }
        self.look_at_settling()
    }

    /// Look once at the plugins that the span waits for, and answer its
    /// thread when they are ready or late. Gives the plugins that were late.
    fn look_at_settling(&mut self) -> Vec<Id> {
        let (Some(live), Some((device, settle))) = (self.live.as_mut(), self.settling.as_mut()) else {
            return Vec::new();
        };
        let late = match settle.look(live, device.as_ref().map(std::slice::from_ref)) {
            Settling::Working => return Vec::new(),
            Settling::Ready => Vec::new(),
            Settling::Late(late) => late,
        };
        self.settling = None;
        let _ = self.answers.send(Answer::Go);
        late
    }
}

/// The spans of the session that are not its render (the measurements):
/// the turn serves what their threads ask. Each owner keeps its span's
/// main side, and the session forgets a span once its owner drops it.
#[derive(Default)]
pub(crate) struct Spans(Vec<Weak<RefCell<Waits>>>);

impl Spans {
    pub(crate) fn add(&mut self, waits: &Rc<RefCell<Waits>>) {
        self.0.push(Rc::downgrade(waits));
    }

    /// The spans whose owner keeps them and whose thread did not end.
    pub(super) fn running(&self) -> Vec<Rc<RefCell<Waits>>> {
        self.0.iter().filter_map(Weak::upgrade).filter(|waits| !waits.borrow().ran_out).collect()
    }

    /// Serve the asks of each span. With `stepped` jobs each span runs out
    /// here, and the turn waits for the value of its job. Gives whether a
    /// thread asked or ended, and the plugins that were late.
    pub(super) fn poll(&mut self, stepped: bool) -> (bool, Vec<Id>) {
        self.0.retain(|waits| waits.strong_count() > 0);
        let mut news = false;
        let mut late = Vec::new();
        for waits in self.0.iter().filter_map(Weak::upgrade) {
            let mut waits = waits.borrow_mut();
            if waits.ran_out || waits.preparation.is_some() {
                continue;
            }
            if stepped {
                late.extend(waits.run_out());
                if let Some(end) = &waits.end {
                    end();
                }
                news = true;
            } else {
                let (asked, was_late) = waits.serve();
                news |= asked;
                late.extend(was_late);
            }
        }
        (news, late)
    }

    /// What the spans leave for the loop: a tick while plugins get ready;
    /// with `stepped` jobs, a turn to run out each span.
    pub(super) fn agenda(&self, stepped: bool) -> Agenda {
        let running = || {
            self.0.iter().filter_map(Weak::upgrade).filter(|waits| {
                let waits = waits.borrow();
                !waits.ran_out && !waits.preparation.as_ref().is_some_and(|preparation| preparation.held())
            })
        };
        if stepped {
            return Agenda { ready: running().next().is_some(), ..Agenda::default() };
        }
        let settling = running().any(|waits| waits.borrow().is_settling());
        Agenda { tick: settling.then_some(crate::session::upkeep::FRAME), ..Agenda::default() }
    }
}
