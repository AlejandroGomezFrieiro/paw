//! What a render's thread does: play its engine through as fast as it
//! can, measure and encode what comes out, and give the file its name
//! when it is complete.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, anyhow, bail};
use paw_engine::{Engine, wav};
use serde_json::{Value, json};

use super::format::Format;
use super::span::Span;
use super::Channels;
use crate::session::encode::{self, Lossy, Quality};
use crate::session::files_watch::{OwnFile, OwnWrites};
use crate::session::file_marks::FileMarks;
use crate::session::tags::{self, Cover, Tags};

/// What a render's thread needs besides its engine: the span that it
/// plays, and the file that it writes.
pub(super) struct Plan {
    pub(super) span: Span,
    pub(super) format: Format,
    pub(super) path: PathBuf,
    /// The claims of the files that the render writes.
    pub(super) own: OwnWrites,
    pub(super) bits: u16,
    pub(super) dither: bool,
    /// Bring the loudest sample to this level in dB.
    pub(super) peak: Option<f64>,
    /// Bring the integrated loudness to this level in LUFS.
    pub(super) loudness: Option<f64>,
    /// A fixed gain for each sample, as a factor: 1 when none is given.
    /// [`check_render_target`] refuses it with `peak` or `loudness`.
    pub(super) gain: f32,
    /// For a lossy format: how ffmpeg is to make the file from the WAV
    /// that is rendered first.
    pub(super) encode: Option<Encode>,
    /// What the file is tagged with: in a WAV or FLAC as it is written, in
    /// the lossy formats by ffmpeg.
    pub(super) tags: Tags,
    pub(super) cover: Option<Cover>,
    /// The marks of the song in the time of the file.
    pub(super) marks: FileMarks,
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


/// What the render's thread does: play the engine through, write the file
/// under a temporary name, and give it its name when it is complete.
pub(super) fn run(engine: Engine, plan: Plan) -> Result<Value> {
    let part = plan.own.begin(partial(&plan.path, "part"));
    let raw = plan.own.begin(partial(&plan.path, "raw"));
    let result = match &plan.encode {
        None => write(engine, &plan, &part, &raw).and_then(|info| {
            if plan.format == Format::Wav {
                let mut chunks = tags::wav_info(&plan.tags)?;
                chunks.extend(plan.marks.wav_chunks(plan.span.sample_rate)?);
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
                plan.span.progress.set_encoding();
                plan.span.progress.set(0.0);
                let seconds = plan.span.frames as f64 / plan.span.sample_rate as f64;
                encode::run(
                    &encode::Job {
                        format: encode.format,
                        program: &encode.program,
                        input: wav.path(),
                        output: part.path(),
                        rate: plan.span.sample_rate,
                        seconds,
                        tags: &plan.tags,
                        cover: plan.cover.as_ref(),
                        chapters: &plan.marks.chapters(),
                        metadata: &metadata,
                        cover_file: &cover_file,
                        quality: encode.quality,
                        bitrate: encode.bitrate,
                    },
                    &|f| plan.span.progress.set(f),
                    &|| plan.span.progress.cancelled(),
                )?;
                plan.span.progress.set(1.0);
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

fn write(mut engine: Engine, plan: &Plan, part: &OwnFile, raw: &OwnFile) -> Result<Value> {
    let normalizing = plan.peak.is_some() || plan.loudness.is_some();
    // `channels=auto` knows the channels of the file only at the end, as
    // normalizing knows its gain only at the end.
    let (pass, gain, channels) = if normalizing || plan.span.channels == Channels::Auto {
        // Play it all into a raw file, measuring, then encode from there.
        let mut out = BufWriter::new(
            raw.create().with_context(|| format!("creating {}", raw.path().display()))?,
        );
        let pass = plan.span.play(&mut engine, plan.loudness.is_some(), (0.0, 0.8), &mut |left, right| {
            for (l, r) in left.iter().zip(right) {
                out.write_all(&l.to_le_bytes())?;
                out.write_all(&r.to_le_bytes())?;
            }
            Ok(())
        })?;
        drop(engine);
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
        let channels = match plan.span.channels {
            Channels::Auto if pass.sides_equal => 1,
            other => other.most(),
        };
        let mut encoder = Encoder::create(plan, channels, part)?;
        let mut input =
            BufReader::new(File::open(raw.path()).with_context(|| format!("reading {}", raw.path().display()))?);
        input.seek(SeekFrom::Start(0))?;
        let mut bytes = [0u8; 8];
        for i in 0..plan.span.frames {
            if plan.span.progress.cancelled() {
                bail!("the render was cancelled");
            }
            input.read_exact(&mut bytes)?;
            let l = f32::from_le_bytes(bytes[..4].try_into().expect("4 bytes"));
            let r = f32::from_le_bytes(bytes[4..].try_into().expect("4 bytes"));
            encoder.frame(l * gain, r * gain)?;
            if i % 65536 == 0 {
                plan.span.progress
                    .set(0.8 + 0.2 * i as f64 / plan.span.frames.max(1) as f64);
            }
        }
        encoder.finish()?;
        (pass, gain, channels)
    } else {
        let channels = plan.span.channels.most();
        let mut encoder = Encoder::create(plan, channels, part)?;
        let gain = plan.gain;
        let pass = plan.span.play(&mut engine, false, (0.0, 1.0), &mut |left, right| {
            left.iter().zip(right).try_for_each(|(l, r)| encoder.frame(l * gain, r * gain))
        })?;
        drop(engine);
        encoder.finish()?;
        (pass, gain, channels)
    };
    plan.span.progress.set(1.0);
    let seconds = plan.span.frames as f64 / plan.span.sample_rate as f64;
    Ok(json!({
        "path": plan.path, "frames": plan.span.frames, "seconds": seconds, "start": plan.span.beats.0,
        "sample_rate": plan.span.sample_rate, "peak": pass.peak * gain,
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
        "parts": pass.parts, "soloed": plan.span.soloed,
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
                    .and_then(|format| file.wav(plan.span.sample_rate, format, channels))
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
        let mut stream = flacenc::component::Stream::new(plan.span.sample_rate as usize, channels, bits)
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

/// Noise of one step's size, added before a sample is cut down to 16 or 24
/// bits, so that what is cut off becomes a steady hiss far below the music
/// instead of distortion that follows it. The same noise every time, so that
/// a render repeats exactly.
struct Dither {
    step: f32,
    state: u32,
}

impl Dither {
    fn new(bits: u16) -> Self {
        Self {
            step: if bits < 32 {
                1.0 / (1i64 << (bits - 1)) as f32
            } else {
                0.0
            },
            state: 0x9e37_79b9,
        }
    }

    fn uniform(&mut self) -> f32 {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 17;
        self.state ^= self.state << 5;
        self.state as f32 / u32::MAX as f32
    }

    /// Add triangular noise spanning one step each way.
    fn apply(&mut self, sample: f32) -> f32 {
        if self.step == 0.0 {
            return sample;
        }
        sample + (self.uniform() - self.uniform()) * self.step
    }
}
