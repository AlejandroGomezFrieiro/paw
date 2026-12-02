//! What a render's thread does: play its engine through as fast as it
//! can, measure and encode what comes out, and give the file its name
//! when it is complete.
#![expect(clippy::match_same_arms, reason = "debt: pay down")]
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::float_cmp, reason = "debt: pay down")]

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow, bail};
use paw_engine::{Engine, Msg, backend, wav};
use paw_measure::Analyzer;
use serde_json::{Value, json};

use super::format::Format;
use super::job::Progress;
use super::Channels;
use crate::model::Id;
use crate::session::encode::{self, Lossy, Quality};
use crate::session::files_watch::{OwnFile, OwnWrites};
use crate::session::file_marks::FileMarks;
use crate::session::tags::{self, Cover, Tags};
use crate::session::{Dither, SETTLE_BLOCKS, block_json, play_silence};

/// What a render's thread needs besides its engine.
pub(super) struct Plan {
    pub(super) format: Format,
    pub(super) path: PathBuf,
    /// The claims of the files that the render writes.
    pub(super) own: OwnWrites,
    pub(super) sample_rate: u32,
    pub(super) bits: u16,
    pub(super) channels: Channels,
    pub(super) frames: usize,
    /// Frames the engine's output is late by, played and thrown away.
    pub(super) latency: usize,
    pub(super) dither: bool,
    /// Bring the loudest sample to this level in dB.
    pub(super) peak: Option<f64>,
    /// Bring the integrated loudness to this level in LUFS.
    pub(super) loudness: Option<f64>,
    /// A fixed gain for each sample, as a factor: 1 when none is given.
    /// [`check_render_target`] refuses it with `peak` or `loudness`.
    pub(super) gain: f32,
    pub(super) progress: Arc<Progress>,
    /// Tells the main loop that the render asks for a stop's state, or
    /// that it ended.
    pub(super) bell: paw_engine::Bell,
    /// For a lossy format: how ffmpeg is to make the file from the WAV
    /// that is rendered first.
    pub(super) encode: Option<Encode>,
    /// What the file is tagged with: in a WAV or FLAC as it is written, in
    /// the lossy formats by ffmpeg.
    pub(super) tags: Tags,
    pub(super) cover: Option<Cover>,
    /// The marks of the song in the time of the file.
    pub(super) marks: FileMarks,
    /// The engine's frames (from the start, before the latency is played
    /// away) where the render stops for the main thread to give a state;
    /// the main thread is asked by a stop's number, and answers when the
    /// plugin is ready.
    pub(super) stops: Vec<u64>,
    /// The thread drops it as it ends: the main thread then sees the
    /// channel closed.
    pub(super) ask: std::sync::mpsc::Sender<Ask>,
    pub(super) answered: std::sync::mpsc::Receiver<()>,
    /// The engine's slot of each device of the render.
    pub(super) devices: Vec<(Id, paw_engine::DeviceSlot)>,
    /// The beat the render starts at.
    pub(super) start: f64,
    /// Whether a device of the render has a controller: a plugin that can
    /// prepare in the background. The render then plays silent blocks and
    /// asks the main thread for its plugins to be ready before it starts.
    pub(super) plugins: bool,
}

/// What a render's thread asks of the main thread, and waits for the
/// answer of.
#[derive(Clone, Copy, Debug)]
pub(super) enum Ask {
    /// The plugins are to be ready before the first frame.
    Start,
    /// The state of the stop of this number is to be given, and its plugin
    /// ready.
    Stop(usize),
}

pub(super) struct Encode {
    pub(super) format: Lossy,
    pub(super) program: String,
    pub(super) quality: Quality,
    pub(super) bitrate: Option<u32>,
}

/// The temporary name a file is written under until it is complete.
fn partial(path: &Path, what: &str) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.{what}"))
}


/// Bring the engine of a render to its first frame, on the render's
/// thread. Plugins first play silent blocks, to begin what they prepare in
/// the background, and the main thread is asked to wait until they are
/// ready. A plugin that has loaded a model can then fade over to it as it
/// plays (TONE3000 takes about a third of a second): half a second of
/// silence, with the song stopped, lets it finish before the first frame,
/// so that each render starts the same.
pub(super) fn start_playing(engine: &mut Engine, handle: &mut paw_engine::EngineHandle, plan: &Plan) -> Result<()> {
    if plan.plugins {
        play_silence(engine, SETTLE_BLOCKS);
        wait_for_state(plan, Ask::Start)?;
        play_silence(engine, (plan.sample_rate as usize / 2).div_ceil(paw_engine::MAX_BLOCK));
    }
    handle.send_while(Msg::Seek(plan.start), engine);
    handle.send_while(Msg::StatesHeld, engine);
    handle.send_while(Msg::Play, engine);
    Ok(())
}

/// What the render's thread does: play the engine through, write the file
/// under a temporary name, and give it its name when it is complete.
pub(super) fn run(engine: Engine, plan: Plan) -> Result<Value> {
    let part = plan.own.begin(partial(&plan.path, "part"));
    let raw = plan.own.begin(partial(&plan.path, "raw"));
    let result = match &plan.encode {
        None => write(engine, &plan, &part, &raw).and_then(|info| {
            if plan.format == Format::Wav {
                let mut chunks = tags::wav_info(&plan.tags)?;
                chunks.extend(plan.marks.wav_chunks(plan.sample_rate)?);
                tags::append_wav_chunks(&part, &chunks).context("tagging the file")?;
            }
            Ok(info)
        }),
        Some(encode) => {
            // The mix goes to a WAV beside the file, which ffmpeg then
            // encodes into the part; the WAV goes either way.
            let wav = plan.own.begin(partial(&plan.path, "wav.part"));
            let metadata = plan.own.begin(partial(&plan.path, "meta"));
            let cover_file = plan.own.begin(partial(
                &plan.path,
                &format!("cover.{}", plan.cover.as_ref().map_or("png", Cover::extension)),
            ));
            let result = write(engine, &plan, &wav, &raw).and_then(|info| {
                plan.progress.set_encoding();
                plan.progress.set(0.0);
                let seconds = plan.frames as f64 / plan.sample_rate as f64;
                encode::run(
                    &encode::Job {
                        format: encode.format,
                        program: &encode.program,
                        input: wav.path(),
                        output: part.path(),
                        rate: plan.sample_rate,
                        seconds,
                        tags: &plan.tags,
                        cover: plan.cover.as_ref(),
                        chapters: &plan.marks.chapters(),
                        metadata: &metadata,
                        cover_file: &cover_file,
                        quality: encode.quality,
                        bitrate: encode.bitrate,
                    },
                    &|f| plan.progress.set(f),
                    &|| plan.progress.cancelled(),
                )?;
                plan.progress.set(1.0);
                Ok(info)
            });
            let _ = wav.remove();
            let _ = metadata.remove();
            let _ = cover_file.remove();
            result.map(|mut info| {
                info["bits"] = Value::Null;
                info["quality"] = json!(format!("{:?}", encode.quality).to_lowercase());
                info["bitrate"] = json!(encode.bitrate);
                info
            })
        }
    };
    let _ = raw.remove();
    match result {
        Ok(info) => {
            plan.own
                .rename(part.path(), &plan.path)
                .with_context(|| format!("writing {}", plan.path.display()))?;
            Ok(info)
        }
        Err(err) => {
            let _ = part.remove();
            Err(err)
        }
    }
}

/// What playing the engine through found.
struct Pass {
    peak: f32,
    nonfinite: u64,
    /// Whether each frame had the same left and right sample.
    sides_equal: bool,
    elapsed: f64,
    processing: f64,
    blocks: Value,
    threads: u32,
    /// Blocks of devices run, and slept through.
    device_blocks: (u64, u64),
    /// Integrated loudness of what was played, when it was measured.
    loudness: Option<f64>,
    /// The devices that the engine silenced, each with why: `panicked`
    /// or `not_finite` (it put out NaN or infinity).
    silenced: Vec<(Id, &'static str)>,
}

/// Play the engine through, handing every frame of output (mono or stereo
/// as the plan says) to `sink`. Progress goes from `from` to `to`.
#[expect(clippy::disallowed_methods, reason = "the processor time of a render is a measure of work")]
fn play(
    mut engine: Engine,
    plan: &Plan,
    measure: bool,
    span: (f64, f64),
    sink: &mut dyn FnMut(f32, f32) -> Result<()>,
) -> Result<Pass> {
    let frames = plan.frames;
    let mut left = vec![0.0f32; 512];
    let mut right = vec![0.0f32; 512];
    let mut peak = 0f32;
    let mut nonfinite = 0u64;
    let mut sides_equal = true;
    let mut done = 0;
    let began = Instant::now();
    let mut processing = Duration::ZERO;
    let mut analyzer = measure.then(|| Analyzer::new(plan.sample_rate as f64));
    // As on the audio thread: decaying tails must not slow the render down.
    let denormals = backend::NoDenormals::new();
    let mut skip = plan.latency;
    // Frames the engine has played, and the next stop for a state.
    let mut played = 0u64;
    let mut stop = 0;
    while done < frames {
        if plan.progress.cancelled() {
            bail!("the render was cancelled");
        }
        while plan.stops.get(stop).is_some_and(|&at| at <= played) {
            if plan.stops[stop] == played && played > 0 {
                wait_for_state(plan, Ask::Stop(stop))?;
            }
            stop += 1;
        }
        let mut n = (frames - done + skip).min(left.len());
        if let Some(&at) = plan.stops.get(stop) {
            n = n.min((at - played) as usize);
        }
        played += n as u64;
        let block = Instant::now();
        engine.process(&mut left[..n], &mut right[..n]);
        processing += block.elapsed();
        let skipped = skip.min(n);
        skip -= skipped;
        if plan.channels == Channels::Mono {
            for i in skipped..n {
                let mono = (left[i] + right[i]) * 0.5;
                left[i] = mono;
                right[i] = mono;
            }
        }
        for (l, r) in left[skipped..n].iter().zip(&right[skipped..n]) {
            peak = peak.max(l.abs()).max(r.abs());
            nonfinite += (!l.is_finite()) as u64 + (!r.is_finite()) as u64;
            // `==` takes 0 and -0 as equal, which the file also does.
            sides_equal &= l == r || l.to_bits() == r.to_bits();
            sink(*l, *r)?;
        }
        if let Some(analyzer) = &mut analyzer {
            analyzer.push(&left[skipped..n], &right[skipped..n]);
        }
        done += n - skipped;
        plan.progress
            .set(span.0 + (span.1 - span.0) * done as f64 / frames.max(1) as f64);
    }
    drop(denormals);
    let sample_rate = plan.sample_rate;
    Ok(Pass {
        peak,
        nonfinite,
        sides_equal,
        elapsed: began.elapsed().as_secs_f64() * 1000.0,
        processing: processing.as_secs_f64() * 1000.0,
        blocks: block_json(&engine.shared().blocks.summary(), sample_rate),
        threads: engine.shared().threads(),
        device_blocks: engine.shared().device_blocks(),
        loudness: analyzer.and_then(|a| a.finish().integrated),
        silenced: silenced(&engine, &plan.devices),
    })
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

/// Ask the main thread for `ask`, and wait for its answer: the plugins
/// are ready, or late.
fn wait_for_state(plan: &Plan, ask: Ask) -> Result<()> {
    let asked = plan.ask.send(ask);
    plan.bell.ring();
    if asked.is_err() {
        return Ok(());
    }
    loop {
        match plan.answered.recv_timeout(Duration::from_millis(50)) {
            Ok(()) => return Ok(()),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                if plan.progress.cancelled() {
                    bail!("the render was cancelled");
                }
            }
        }
    }
}

fn write(engine: Engine, plan: &Plan, part: &OwnFile, raw: &OwnFile) -> Result<Value> {
    let normalizing = plan.peak.is_some() || plan.loudness.is_some();
    // `channels=auto` knows the channels of the file only at the end, as
    // normalizing knows its gain only at the end.
    let (pass, gain, channels) = if normalizing || plan.channels == Channels::Auto {
        // Play it all into a raw file, measuring, then encode from there.
        let mut out = BufWriter::new(
            raw.create().with_context(|| format!("creating {}", raw.path().display()))?,
        );
        let pass = play(
            engine,
            plan,
            plan.loudness.is_some(),
            (0.0, 0.8),
            &mut |l, r| {
                out.write_all(&l.to_le_bytes())?;
                out.write_all(&r.to_le_bytes())?;
                Ok(())
            },
        )?;
        out.flush()?;
        drop(out);
        let mut gain = plan.gain;
        if let Some(level) = plan.peak
            && pass.peak > 0.0
            && pass.peak.is_finite()
        {
            gain = paw_engine::db_to_gain(level) / pass.peak;
        }
        if let (Some(target), Some(measured)) = (plan.loudness, pass.loudness) {
            let to_loudness = paw_engine::db_to_gain(target - measured);
            // With a peak level too, the peak is a ceiling the loudness gives way to.
            gain = if plan.peak.is_some() {
                gain.min(to_loudness)
            } else {
                to_loudness
            };
        }
        let channels = match plan.channels {
            Channels::Auto if pass.sides_equal => 1,
            other => other.most(),
        };
        let mut encoder = Encoder::create(plan, channels, part)?;
        let mut input =
            BufReader::new(File::open(raw.path()).with_context(|| format!("reading {}", raw.path().display()))?);
        input.seek(SeekFrom::Start(0))?;
        let mut bytes = [0u8; 8];
        for i in 0..plan.frames {
            if plan.progress.cancelled() {
                bail!("the render was cancelled");
            }
            input.read_exact(&mut bytes)?;
            let l = f32::from_le_bytes(bytes[..4].try_into().expect("4 bytes"));
            let r = f32::from_le_bytes(bytes[4..].try_into().expect("4 bytes"));
            encoder.frame(l * gain, r * gain)?;
            if i % 65536 == 0 {
                plan.progress
                    .set(0.8 + 0.2 * i as f64 / plan.frames.max(1) as f64);
            }
        }
        encoder.finish()?;
        (pass, gain, channels)
    } else {
        let channels = plan.channels.most();
        let mut encoder = Encoder::create(plan, channels, part)?;
        let gain = plan.gain;
        let pass = play(engine, plan, false, (0.0, 1.0), &mut |l, r| {
            encoder.frame(l * gain, r * gain)
        })?;
        encoder.finish()?;
        (pass, gain, channels)
    };
    plan.progress.set(1.0);
    let seconds = plan.frames as f64 / plan.sample_rate as f64;
    Ok(json!({
        "path": plan.path, "frames": plan.frames, "seconds": seconds,
        "sample_rate": plan.sample_rate, "peak": pass.peak * gain,
        "format": plan.format.name(), "bits": plan.bits, "channels": channels,
        // What normalizing raised or lowered the level by, in dB.
        "gain": paw_engine::gain_to_db(gain),
        // Integrated loudness of the file, in LUFS, when it was measured.
        "loudness": pass.loudness.map(|l| l + paw_engine::gain_to_db(gain)),
        // Samples that came out NaN or infinite, which the file holds as 0 or full scale.
        "nonfinite": pass.nonfinite,
        "silenced": pass.silenced.iter().map(|(device, reason)| json!({"device": device, "reason": reason})).collect::<Vec<_>>(),
        // Wall-clock time of the render loop, and of the engine alone
        // (without encoding and writing the file), in milliseconds.
        "elapsed": pass.elapsed, "processing": pass.processing,
        "blocks": pass.blocks, "threads": pass.threads,
        // Blocks of devices run, and blocks that devices at rest slept through.
        "device_runs": pass.device_blocks.0, "device_sleeps": pass.device_blocks.1,
    }))
}

/// Writes frames to a file in the plan's format, with dither for integers.
struct Encoder {
    out: Out,
    dither: Dither,
    channels: u16,
}

enum Out {
    Wav(wav::Writer),
    Flac(Box<Flac>),
}

impl Encoder {
    /// A file of `channels` (1 or 2): a mono file takes the left side of
    /// each frame, which the render made the same as the right.
    fn create(plan: &Plan, channels: u16, file: &OwnFile) -> Result<Self> {
        let path = file.path();
        let out = match plan.format {
            Format::Wav | Format::Mp3 | Format::Vorbis | Format::Opus => Out::Wav(
                wav::WavFormat::from_bits(plan.bits)
                    .ok_or_else(|| anyhow!("cannot write a WAV file at {} bits", plan.bits))
                    .and_then(|format| file.wav(plan.sample_rate, format, channels))
                    .with_context(|| format!("creating {}", path.display()))?,
            ),
            Format::Flac => Out::Flac(Box::new(Flac::create(file, plan, channels)?)),
        };
        Ok(Self {
            out,
            dither: Dither::new(if plan.dither { plan.bits } else { 32 }),
            channels,
        })
    }

    fn sample(&mut self, sample: f32) -> Result<()> {
        let sample = self.dither.apply(sample);
        match &mut self.out {
            Out::Wav(w) => w.write(sample),
            Out::Flac(f) => f.write(sample),
        }
    }

    fn frame(&mut self, l: f32, r: f32) -> Result<()> {
        self.sample(l)?;
        if self.channels == 2 {
            self.sample(r)?;
        }
        Ok(())
    }

    fn finish(self) -> Result<()> {
        match self.out {
            Out::Wav(w) => w.finish(),
            Out::Flac(f) => (*f).finish(),
        }
    }
}

/// A FLAC file written a frame at a time, its header put right at the end.
struct Flac {
    file: BufWriter<File>,
    config: flacenc::error::Verified<flacenc::config::Encoder>,
    stream: flacenc::component::Stream,
    buf: flacenc::source::FrameBuf,
    context: flacenc::source::Context,
    /// Interleaved samples of the frame being filled.
    pending: Vec<i32>,
    channels: usize,
    scale: f32,
    /// Smallest and largest frame written, in bytes.
    sizes: (usize, usize),
    sink: flacenc::bitsink::ByteSink,
}

/// Samples per channel in a FLAC frame.
const FLAC_BLOCK: usize = 4096;

impl Flac {
    fn create(file: &OwnFile, plan: &Plan, channels: u16) -> Result<Self> {
        use flacenc::error::Verify;
        let channels = usize::from(channels);
        let bits = plan.bits as usize;
        let mut config = flacenc::config::Encoder::default();
        // flacenc's fixed predictors can pick a Rice parameter far too small
        // for a block of loud 24-bit sound (the demo song's), which writes
        // one frame of hundreds of megabytes. Its LPC does not, and does the
        // fixed predictors' work as well.
        config.subframe_coding.use_fixed = false;
        let config = config
            .into_verified()
            .map_err(|e| anyhow!("FLAC settings: {e:?}"))?;
        let mut stream = flacenc::component::Stream::new(plan.sample_rate as usize, channels, bits)
            .map_err(|e| anyhow!("FLAC stream: {e:?}"))?;
        stream
            .stream_info_mut()
            .set_block_sizes(FLAC_BLOCK, FLAC_BLOCK)
            .map_err(|e| anyhow!("FLAC stream: {e:?}"))?;
        // Tags go after STREAMINFO, as a Vorbis comment block (type 4) and a
        // picture block (type 6); the header is the same size when it is
        // written again at the end.
        let mut block = |tag, data: &[u8]| {
            let data = flacenc::component::MetadataBlockData::new_unknown(tag, data)
                .map_err(|e| anyhow!("FLAC metadata: {e:?}"))?;
            stream.add_metadata_block(data);
            Ok::<_, anyhow::Error>(())
        };
        let chapters = crate::session::file_marks::chapter_comments(&plan.marks.chapters());
        if plan.tags.has_text() || !chapters.is_empty() {
            block(4, &tags::vorbis_comments(&plan.tags, &chapters))?;
        }
        if let Some(cover) = &plan.cover {
            block(6, &cover.picture_block())?;
        }
        let file = file.create().with_context(|| format!("creating {}", file.path().display()))?;
        let mut flac = Self {
            file: BufWriter::new(file),
            config,
            stream,
            buf: flacenc::source::FrameBuf::with_size(channels, FLAC_BLOCK)
                .map_err(|e| anyhow!("FLAC buffer: {e:?}"))?,
            context: flacenc::source::Context::new(bits, channels),
            pending: Vec::with_capacity(FLAC_BLOCK * channels),
            channels,
            scale: ((1i64 << (bits - 1)) - 1) as f32,
            sizes: (usize::MAX, 0),
            sink: flacenc::bitsink::ByteSink::new(),
        };
        // The header as it will be, to be written again when the totals are known.
        flac.write_header()?;
        Ok(flac)
    }

    fn write_header(&mut self) -> Result<()> {
        use flacenc::component::BitRepr;
        self.sink.clear();
        self.stream
            .write(&mut self.sink)
            .map_err(|e| anyhow!("FLAC header: {e:?}"))?;
        self.file.write_all(self.sink.as_slice())?;
        Ok(())
    }

    fn write(&mut self, sample: f32) -> Result<()> {
        // As the WAV writer rounds: towards zero, after clamping.
        self.pending
            .push((sample.clamp(-1.0, 1.0) * self.scale) as i32);
        if self.pending.len() == FLAC_BLOCK * self.channels {
            self.frame()?;
        }
        Ok(())
    }

    fn frame(&mut self) -> Result<()> {
        use flacenc::component::BitRepr;
        use flacenc::source::Fill;
        if self.pending.is_empty() {
            return Ok(());
        }
        let mut target = (&mut self.buf, &mut self.context);
        target
            .fill_interleaved(&self.pending)
            .map_err(|e| anyhow!("FLAC: {e:?}"))?;
        let number = self.context.current_frame_number().unwrap_or(0);
        let frame = flacenc::encode_fixed_size_frame(
            &self.config,
            &self.buf,
            number,
            self.stream.stream_info(),
        )
        .map_err(|e| anyhow!("FLAC: {e:?}"))?;
        self.sink.clear();
        frame
            .write(&mut self.sink)
            .map_err(|e| anyhow!("FLAC: {e:?}"))?;
        let bytes = self.sink.as_slice();
        self.sizes = (self.sizes.0.min(bytes.len()), self.sizes.1.max(bytes.len()));
        self.file.write_all(bytes)?;
        self.pending.clear();
        Ok(())
    }

    fn finish(mut self) -> Result<()> {
        self.frame()?;
        let total = self.context.total_samples();
        let md5 = self.context.md5_digest();
        let info = self.stream.stream_info_mut();
        info.set_md5_digest(&md5);
        info.set_total_samples(total);
        if self.sizes.1 > 0 {
            let _ = info.set_frame_sizes(self.sizes.0, self.sizes.1);
        }
        self.file.flush()?;
        let mut file = self.file.into_inner().map_err(|e| e.into_error())?;
        file.seek(SeekFrom::Start(0))?;
        let mut header = BufWriter::new(file);
        {
            use flacenc::component::BitRepr;
            self.sink.clear();
            self.stream
                .write(&mut self.sink)
                .map_err(|e| anyhow!("FLAC header: {e:?}"))?;
            header.write_all(self.sink.as_slice())?;
        }
        header.flush()?;
        header
            .into_inner()
            .map_err(|e| e.into_error())?
            .sync_all()?;
        Ok(())
    }
}

