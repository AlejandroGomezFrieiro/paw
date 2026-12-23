//! Samples in memory: read whole from WAV and AIFF files, or made for
//! SFZ's generators, and kept in their own width (16-bit as 16-bit) to
//! halve what a library takes.
//!
//! A voice reads a sample through `Sample::frame`, so a sample whose tail
//! stays on disk (streaming: the first frames in memory, the rest read
//! ahead by a thread into each voice's ring) can be added behind it
//! without the voice changing.

use crate::error::{DecodeError, SampleError};
use crate::files::{Stamp, on_threads};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

/// Frames of silence kept before and after every sample, so that the
/// interpolator's taps never fall outside it.
pub const PAD: usize = 8;

pub enum Pcm {
    I16(Box<[i16]>),
    F32(Box<[f32]>),
}

/// A sample's value as a float, whatever its width.
pub trait Value: Copy {
    fn f(self) -> f32;
    /// The kept samples of this width.
    fn pcm(data: Box<[Self]>) -> Pcm;
}

impl Value for i16 {
    #[inline(always)]
    fn f(self) -> f32 {
        self as f32 * (1.0 / 32768.0)
    }

    fn pcm(data: Box<[i16]>) -> Pcm {
        Pcm::I16(data)
    }
}

impl Value for f32 {
    #[inline(always)]
    fn f(self) -> f32 {
        self
    }

    fn pcm(data: Box<[f32]>) -> Pcm {
        Pcm::F32(data)
    }
}

pub struct Sample {
    pub rate: f64,
    /// 1 or 2: a file with more keeps its first two.
    pub channels: usize,
    /// Without the padding.
    pub frames: usize,
    /// Interleaved, `PAD` frames of silence at each end.
    pub pcm: Pcm,
    /// From the file (a WAV `smpl` chunk): start and end, inclusive.
    pub loop_points: Option<(u64, u64)>,
    pub keycenter: Option<u8>,
    /// Cents, from the file.
    pub fine_tune: f32,
    /// Frames before the attack: the first frame that reaches a tenth
    /// (-20 dB) of the sample's peak. What `describe` reports as a delay.
    pub onset: u64,
    /// Whether the file ends before the sound that its header tells of.
    pub is_cut: bool,
}

/// The fraction of a sample's peak that counts as its attack.
const ONSET: f32 = 0.1;

/// The first frame of `data` (interleaved, padded) that reaches `ONSET` of
/// its peak, counted from the first frame after the padding.
fn onset<S: Value>(data: &[S]) -> u64 {
    let peak = data.iter().fold(0.0f32, |m, v| m.max(v.f().abs()));
    if peak == 0.0 {
        return 0;
    }
    let first = data.iter().position(|v| v.f().abs() >= peak * ONSET).unwrap_or(0);
    first as u64
}

impl Sample {
    pub fn bytes(&self) -> usize {
        match &self.pcm {
            Pcm::I16(d) => d.len() * 2,
            Pcm::F32(d) => d.len() * 4,
        }
    }

    fn padded<S: Value + Default>(rate: f64, channels: usize, data: Vec<S>) -> Sample {
        let frames = data.len() / channels;
        let mut padded = vec![S::default(); (frames + 2 * PAD) * channels];
        padded[PAD * channels..(PAD + frames) * channels].copy_from_slice(&data[..frames * channels]);
        Sample {
            rate,
            channels,
            frames,
            onset: (onset(&padded) / channels as u64).saturating_sub(PAD as u64),
            pcm: S::pcm(padded.into_boxed_slice()),
            loop_points: None,
            keycenter: None,
            fine_tune: 0.0,
            is_cut: false,
        }
    }

    /// One cycle of a generator at key 60's pitch, looped; noise is a
    /// second of it.
    pub fn wave(wave: crate::model::Wave) -> Sample {
        use crate::model::Wave;
        const N: usize = 2048;
        let freq = 440.0 * 2f64.powf((60.0 - 69.0) / 12.0);
        let mut data = vec![0.0f32; N];
        let mut sample = match wave {
            Wave::Noise => {
                // A fixed seed: the same noise in every render.
                let mut state = 0x9E37_79B9_7F4A_7C15u64;
                let mut noise = vec![0.0f32; 48000];
                for v in noise.iter_mut() {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    *v = ((state >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0;
                }
                let mut s = Sample::padded(48000.0, 1, noise);
                s.loop_points = Some((0, 47999));
                return s;
            }
            _ => {
                for (i, v) in data.iter_mut().enumerate() {
                    let t = i as f64 / N as f64;
                    *v = match wave {
                        Wave::Sine => (t * std::f64::consts::TAU).sin(),
                        Wave::Saw => 2.0 * t - 1.0,
                        Wave::Square => if t < 0.5 { 1.0 } else { -1.0 },
                        _ => 1.0 - 4.0 * (t - 0.5).abs(),
                    } as f32;
                }
                Sample::padded(freq * N as f64, 1, data)
            }
        };
        sample.loop_points = Some((0, N as u64 - 1));
        sample.keycenter = Some(60);
        sample
    }

    pub fn silence() -> Sample {
        let mut s = Sample::padded(48000.0, 1, vec![0.0f32; 64]);
        s.loop_points = Some((0, 63));
        s
    }
}

/// Samples by path, kept while an instrument uses them, so that loading
/// it again (a preset after the project's state) reads nothing twice.
#[derive(Clone, Default)]
pub struct Store {
    files: HashMap<PathBuf, Kept>,
}

/// A sample in memory, and the stamp of its file when it was read last.
#[derive(Clone)]
struct Kept {
    stamp: Stamp,
    sample: Arc<Sample>,
    /// Why the file with this stamp does not play: the sample is the one
    /// from before it changed.
    refused: Option<SampleError>,
}

/// What a store has of a file: its stamp, and the sample or why there is
/// none.
pub struct Read {
    pub stamp: Stamp,
    pub result: Result<Arc<Sample>, SampleError>,
    /// Why the file does not play as it is now, when the sample is the one
    /// from before.
    pub refused: Option<SampleError>,
}

impl Store {
    /// Every one of `paths`, looked at and read on several threads at once:
    /// a library is thousands of files, and the disk and the decoding both
    /// go faster so. A file that changed since the store read it is read
    /// again. When it cannot be decoded or was cut short (another program
    /// writes it now), the sample from before stays. Once `stop` is true,
    /// the files that are left are not read.
    pub fn load_all(&mut self, paths: &[PathBuf], stop: &AtomicBool) -> Vec<Read> {
        let looked = on_threads(paths.len(), stop, |i| {
            let path = &paths[i];
            let stamp = Stamp::of(path);
            let is_new = self.files.get(path).is_none_or(|kept| kept.stamp != stamp);
            (stamp, is_new.then(|| read_file(path)))
        });
        let mut out: Vec<Read> = paths
            .iter()
            .map(|p| Read { stamp: Stamp::default(), result: Err(SampleError::NotRead(p.clone())), refused: None })
            .collect();
        for (i, (stamp, read)) in looked {
            if let Some(read) = read {
                self.take_in(&paths[i], stamp, read, &mut out[i]);
            }
            if let Some(kept) = self.files.get(&paths[i]) {
                out[i].result = Ok(kept.sample.clone());
                out[i].refused = kept.refused.clone();
            }
            out[i].stamp = stamp;
        }
        out
    }

    /// Keeps what was read of a changed file, or why it was not read.
    fn take_in(&mut self, path: &Path, stamp: Stamp, read: Result<Sample, SampleError>, out: &mut Read) {
        let cut = |sample: &Sample| sample.is_cut.then(|| SampleError::Decode { path: path.to_path_buf(), reason: DecodeError::Cut });
        let why = match &read {
            Ok(sample) => cut(sample),
            Err(e) => Some(e.clone()),
        };
        if let Some(why @ SampleError::Decode { .. }) = why
            && let Some(kept) = self.files.get_mut(path)
        {
            kept.stamp = stamp;
            kept.refused = Some(why);
            return;
        }
        self.files.remove(path);
        match read {
            Ok(sample) => {
                self.files.insert(path.to_path_buf(), Kept { stamp, sample: Arc::new(sample), refused: None });
            }
            Err(e) => out.result = Err(e),
        }
    }

    /// Forgets samples nothing else holds.
    pub fn trim(&mut self) {
        self.files.retain(|_, kept| Arc::strong_count(&kept.sample) > 1);
    }
}

pub fn read_file(path: &Path) -> Result<Sample, SampleError> {
    let bytes = std::fs::read(path).map_err(|e| SampleError::io(path, e))?;
    let decode_error = |reason| SampleError::Decode { path: path.to_path_buf(), reason };
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WAVE") {
        read_wav(path, &bytes)
    } else if bytes.starts_with(b"FORM") && matches!(bytes.get(8..12), Some(b"AIFF") | Some(b"AIFC")) {
        read_aiff(&bytes).map(|sample| Sample { is_cut: is_cut(&bytes, b"SSND", u32::from_be_bytes), ..sample })
    } else if bytes.starts_with(b"fLaC") || bytes.starts_with(b"OggS") {
        decode(path, bytes)
    } else {
        Err(DecodeError::UnknownKind)
    }
    .map_err(decode_error)
}

/// FLAC and Ogg Vorbis, through symphonia.
fn decode(path: &Path, bytes: Vec<u8>) -> Result<Sample, DecodeError> {
    use symphonia::core::codecs::audio::AudioDecoderOptions;
    use symphonia::core::formats::probe::Hint;
    use symphonia::core::formats::{FormatOptions, TrackType};
    use symphonia::core::io::MediaSourceStream;
    use symphonia::core::meta::MetadataOptions;
    let codec = |e| DecodeError::Codec(Arc::new(e));
    let stream = MediaSourceStream::new(Box::new(std::io::Cursor::new(bytes)), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let mut format = symphonia::default::get_probe()
        .probe(&hint, stream, FormatOptions::default(), MetadataOptions::default())
        .map_err(codec)?;
    let track = format.default_track(TrackType::Audio).ok_or(DecodeError::NoAudio)?;
    let params = track.codec_params.as_ref().and_then(|p| p.audio()).ok_or(DecodeError::NoAudio)?;
    let track_id = track.id;
    let frames_told = track.num_frames;
    let mut decoder = symphonia::default::get_codecs()
        .make_audio_decoder(params, &AudioDecoderOptions::default())
        .map_err(codec)?;
    let mut rate = params.sample_rate.unwrap_or(0);
    let mut planes: Vec<Vec<f32>> = Vec::new();
    let (mut left, mut right): (Vec<f32>, Vec<f32>) = (Vec::new(), Vec::new());
    let mut stereo = false;
    while let Ok(Some(packet)) = format.next_packet() {
        if packet.track_id != track_id {
            continue;
        }
        let Ok(buffer) = decoder.decode(&packet) else { continue };
        if buffer.frames() == 0 || buffer.num_planes() == 0 {
            continue;
        }
        rate = buffer.spec().rate();
        buffer.copy_to_vecs_planar(&mut planes);
        left.extend_from_slice(&planes[0]);
        if let Some(r) = planes.get(1) {
            stereo = true;
            right.extend_from_slice(r);
        }
    }
    if left.is_empty() || rate == 0 {
        return Err(DecodeError::NothingDecoded);
    }
    let is_cut = frames_told.is_some_and(|told| told > left.len() as u64);
    let data = if stereo {
        left.iter().zip(&right).flat_map(|(l, r)| [*l, *r]).collect()
    } else {
        left
    };
    Ok(Sample { is_cut, ..Sample::padded(rate as f64, if stereo { 2 } else { 1 }, data) })
}

fn u32le(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Whether the chunk `id` of a RIFF or an IFF file is longer than what the
/// file has of it. A program that writes a stream gives a size near the
/// most that there is, which tells nothing.
fn is_cut(bytes: &[u8], id: &[u8; 4], word: fn([u8; 4]) -> u32) -> bool {
    const UNKNOWN: usize = 0x7FFF_0000;
    let mut at = 12;
    while let Some(&[a, b, c, d, s0, s1, s2, s3]) = bytes.get(at..).and_then(|rest| rest.first_chunk::<8>()) {
        let size = word([s0, s1, s2, s3]) as usize;
        if [a, b, c, d] == *id {
            return size < UNKNOWN && at + 8 + size > bytes.len();
        }
        at += 8 + size + (size & 1);
    }
    false
}

/// The body of the first RIFF chunk called `id`. `hound` reads the
/// format and the data of a WAV but not its `smpl` chunk, so the key and
/// the loop of a sample come from here.
fn riff_chunk<'a>(bytes: &'a [u8], id: &[u8; 4]) -> Option<&'a [u8]> {
    let mut at = 12;
    while at + 8 <= bytes.len() {
        let size = u32le(bytes, at + 4) as usize;
        if &bytes[at..at + 4] == id {
            return Some(&bytes[at + 8..(at + 8 + size).min(bytes.len())]);
        }
        at += 8 + size + (size & 1);
    }
    None
}

/// The first `keep` of every `channels` values, whole frames only: a file
/// cut short plays what it holds.
fn wav_values<T: hound::Sample>(reader: &mut hound::WavReader<std::io::Cursor<&[u8]>>, channels: usize, keep: usize) -> Vec<T> {
    let mut out = Vec::new();
    let mut values = reader.samples::<T>().map_while(Result::ok);
    'frames: loop {
        let start = out.len();
        for c in 0..channels {
            match values.next() {
                Some(v) if c < keep => out.push(v),
                Some(_) => {}
                None => {
                    out.truncate(start);
                    break 'frames;
                }
            }
        }
    }
    out
}

/// The key, the fine tune and the loop of the file's `smpl` chunk.
fn apply_smpl(sample: &mut Sample, bytes: &[u8]) {
    if let Some(smpl) = riff_chunk(bytes, b"smpl")
        && smpl.len() >= 36
    {
        let unity = u32le(smpl, 12);
        let fraction = u32le(smpl, 16);
        if unity < 128 {
            sample.keycenter = Some(unity as u8);
        }
        sample.fine_tune = fraction as f32 / 4294967296.0 * 100.0;
        if u32le(smpl, 28) > 0 && smpl.len() >= 36 + 24 {
            let (start, end) = (u32le(smpl, 36 + 8) as u64, u32le(smpl, 36 + 12) as u64);
            if end > start && (end as usize) < sample.frames {
                sample.loop_points = Some((start, end));
            }
        }
    }
}

/// The WAV with its `fmt ` chunk moved before the others, for the files
/// that write `data` first; none when `fmt ` is already first or missing.
fn fmt_first(bytes: &[u8]) -> Option<Vec<u8>> {
    let mut at = 12;
    let (mut fmt, mut rest) = (None, Vec::new());
    while at + 8 <= bytes.len() {
        let size = u32le(bytes, at + 4) as usize;
        let end = (at + 8 + size + (size & 1)).min(bytes.len());
        if &bytes[at..at + 4] == b"fmt " {
            fmt = Some(&bytes[at..end]);
        } else {
            rest.extend_from_slice(&bytes[at..end]);
        }
        at = end;
    }
    let mut out = bytes.get(..12)?.to_vec();
    out.extend_from_slice(fmt?);
    out.extend_from_slice(&rest);
    Some(out)
}

/// A WAV through `hound`; what it refuses goes to symphonia (64-bit
/// float), after `fmt ` is moved before `data` for files that write it last. The key and the loop come from the
/// `smpl` chunk either way.
fn read_wav(path: &Path, bytes: &[u8]) -> Result<Sample, DecodeError> {
    let mut sample = match wav_pcm(bytes) {
        Ok(sample) => sample,
        Err(_) => match fmt_first(bytes).map(|b| wav_pcm(&b)) {
            Some(Ok(sample)) => sample,
            _ => decode(path, bytes.to_vec())?,
        },
    };
    apply_smpl(&mut sample, bytes);
    sample.is_cut = is_cut(bytes, b"data", u32::from_le_bytes);
    Ok(sample)
}

fn wav_pcm(bytes: &[u8]) -> Result<Sample, DecodeError> {
    use hound::SampleFormat::{Float, Int};
    let wav = |e| DecodeError::Wav(Arc::new(e));
    let mut reader = hound::WavReader::new(std::io::Cursor::new(bytes)).map_err(wav)?;
    let spec = reader.spec();
    let (channels, rate) = (spec.channels as usize, spec.sample_rate as f64);
    if channels == 0 {
        return Err(DecodeError::NoChannels);
    }
    let keep = channels.min(2);
    let sample = match (spec.sample_format, spec.bits_per_sample) {
        (Int, 16) => Sample::padded(rate, keep, wav_values::<i16>(&mut reader, channels, keep)),
        (Int, 8) => {
            let data = wav_values::<i8>(&mut reader, channels, keep);
            Sample::padded(rate, keep, data.into_iter().map(|v| (v as i16) << 8).collect())
        }
        (Int, 24) => {
            let data = wav_values::<i32>(&mut reader, channels, keep);
            Sample::padded(rate, keep, data.into_iter().map(|v| v as f32 / 8388608.0).collect())
        }
        (Int, 32) => {
            let data = wav_values::<i32>(&mut reader, channels, keep);
            Sample::padded(rate, keep, data.into_iter().map(|v| v as f32 / 2147483648.0).collect())
        }
        (Float, 32) => Sample::padded(rate, keep, wav_values::<f32>(&mut reader, channels, keep)),
        _ => return Err(wav(hound::Error::Unsupported)),
    };
    Ok(sample)
}

fn be16(bytes: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([bytes[at], bytes[at + 1]])
}

fn be32(bytes: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn read_aiff(bytes: &[u8]) -> Result<Sample, DecodeError> {
    let compressed = bytes.get(8..12) == Some(b"AIFC");
    let mut at = 12;
    let mut common = None;
    let mut data = None;
    while let Some(head) = bytes.get(at..at + 8) {
        let size = be32(head, 4) as usize;
        let body = at + 8;
        let chunk = &bytes[body..body.saturating_add(size).min(bytes.len())];
        match &head[..4] {
            b"COMM" if chunk.len() >= 18 => {
                let channels = be16(chunk, 0) as usize;
                let bits = be16(chunk, 6) as usize;
                // An 80-bit extended float.
                let exp = (be16(chunk, 8) & 0x7FFF) as i32 - 16383 - 63;
                let mantissa = (u64::from(be32(chunk, 10)) << 32) | u64::from(be32(chunk, 14));
                let rate = mantissa as f64 * 2f64.powi(exp);
                let kind = if compressed { chunk.get(18..22).unwrap_or(b"NONE") } else { b"NONE" };
                common = Some((channels, bits, rate, kind.to_vec()));
            }
            b"SSND" if chunk.len() >= 8 => {
                data = Some(chunk.get(8 + be32(chunk, 0) as usize..).unwrap_or_default());
            }
            _ => {}
        }
        at = body.saturating_add(size).saturating_add(size & 1).min(bytes.len());
    }
    let (channels, bits, rate, kind) = common.ok_or(DecodeError::NoComm)?;
    let data = data.ok_or(DecodeError::NoSsnd)?;
    let little = kind == b"sowt";
    if (kind != b"NONE" && !little) || channels == 0 {
        return Err(DecodeError::CompressedAiff);
    }
    if bits == 0 {
        return Err(DecodeError::NoAudio);
    }
    let keep = channels.min(2);
    let width = bits.div_ceil(8);
    let frames = data.len() / (width * channels);
    let mut out = Vec::with_capacity(frames * keep);
    for f in 0..frames {
        for c in 0..keep {
            let p = (f * channels + c) * width;
            let mut s = [0u8; 4];
            for i in 0..width.min(4) {
                s[i] = if little { data[p + width - 1 - i] } else { data[p + i] };
            }
            let v = i32::from_be_bytes(s);
            out.push(v as f32 / 2147483648.0);
        }
    }
    Ok(Sample::padded(rate, keep, out))
}


/// Writes a 16-bit WAV (for the fixtures the tests make, and for `render`),
/// with a `smpl` chunk when a key or a loop is given.
pub fn write_wav(path: &Path, rate: u32, channels: u16, data: &[f32], keycenter: Option<u8>, loop_: Option<(u32, u32)>) -> hound::Result<()> {
    let spec = hound::WavSpec { channels, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut out = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut out, spec)?;
    for v in data {
        writer.write_sample((v.clamp(-1.0, 1.0) * 32767.0).round() as i16)?;
    }
    writer.finalize()?;
    let mut bytes = out.into_inner();
    if keycenter.is_some() || loop_.is_some() {
        let loops = loop_.iter().count() as u32;
        bytes.extend_from_slice(b"smpl");
        bytes.extend_from_slice(&(36 + 24 * loops).to_le_bytes());
        for v in [0, 0, 1_000_000_000 / rate, keycenter.unwrap_or(60) as u32, 0, 0, 0, loops, 0] {
            bytes.extend_from_slice(&v.to_le_bytes());
        }
        if let Some((start, end)) = loop_ {
            for v in [0, 0, start, end, 0, 0] {
                bytes.extend_from_slice(&v.to_le_bytes());
            }
        }
        // The RIFF size counts what follows its own eight bytes.
        let riff = (bytes.len() - 8) as u32;
        bytes[4..8].copy_from_slice(&riff.to_le_bytes());
    }
    std::fs::write(path, bytes)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aiff(bits: u16, offset: u32) -> Vec<u8> {
        let mut chunks = b"AIFFCOMM\0\0\0\x12\0\x01\0\0\0\x04".to_vec();
        chunks.extend_from_slice(&bits.to_be_bytes());
        chunks.extend_from_slice(b"\x40\x0e\xac\x44\0\0\0\0\0\0SSND\0\0\0\x10");
        chunks.extend_from_slice(&offset.to_be_bytes());
        chunks.extend_from_slice(b"\0\0\0\0\x10\0\x20\0\x30\0\x40\0");
        let mut file = b"FORM".to_vec();
        file.extend_from_slice(&(chunks.len() as u32).to_be_bytes());
        file.extend(chunks);
        file
    }

    #[test]
    fn an_aiff_cut_at_any_byte_is_read_short_or_refused_and_never_panics() {
        let whole = aiff(16, 0);
        assert!(read_aiff(&whole).is_ok(), "the whole file reads");
        for end in 12..whole.len() {
            let read = read_aiff(&whole[..end]);
            assert_eq!(read.is_ok(), end >= 62 - 8, "cut at {end}");
        }
    }

    #[test]
    fn an_aiff_with_no_bits_or_with_its_sound_past_the_end_does_not_panic() {
        assert!(matches!(read_aiff(&aiff(0, 0)), Err(DecodeError::NoAudio)));
        assert!(read_aiff(&aiff(16, u32::MAX)).is_ok());
    }

    #[test]
    fn other_wav_widths_and_channels_read() {
        let dir = std::env::temp_dir().join(format!("paw-sampler-wav-width-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("b.wav");
        // 24-bit, three channels: the first two are kept.
        let spec = hound::WavSpec { channels: 3, sample_rate: 22050, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(&path, spec).unwrap();
        for _ in 0..10 {
            for v in [4194304, -4194304, 7] {
                w.write_sample(v).unwrap();
            }
        }
        w.finalize().unwrap();
        let s = read_file(&path).unwrap();
        assert_eq!((s.frames, s.channels, s.rate), (10, 2, 22050.0));
        let Pcm::F32(d) = &s.pcm else { panic!("24-bit reads as float") };
        assert_eq!((d[PAD * 2], d[PAD * 2 + 1]), (0.5, -0.5));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_64_bit_float_wav_reads_through_symphonia() {
        let dir = std::env::temp_dir().join(format!("paw-sampler-wav-f64-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("c.wav");
        let mut b = Vec::new();
        b.extend_from_slice(b"RIFF");
        b.extend_from_slice(&(36 + 32u32).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        for v in [3u16, 1] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&8000u32.to_le_bytes());
        b.extend_from_slice(&(8000u32 * 8).to_le_bytes());
        b.extend_from_slice(&8u16.to_le_bytes());
        b.extend_from_slice(&64u16.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&32u32.to_le_bytes());
        for v in [0.25f64, -0.5, 0.75, 0.0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        std::fs::write(&path, b).unwrap();
        let s = read_file(&path).unwrap();
        assert_eq!((s.frames, s.channels, s.rate), (4, 1, 8000.0));
        let Pcm::F32(d) = &s.pcm else { panic!("float") };
        assert_eq!(d[PAD + 1], -0.5);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_wav_with_data_before_fmt_reads() {
        let dir = std::env::temp_dir().join(format!("paw-sampler-wav-order-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("d.wav");
        let mut b = b"RIFF\x34\0\0\0WAVEdata\x08\0\0\0".to_vec();
        for v in [1000i16, -1000, 2000, 0] {
            b.extend_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(b"fmt \x10\0\0\0\x01\0\x01\0\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0");
        std::fs::write(&path, b).unwrap();
        let s = read_file(&path).unwrap();
        assert_eq!((s.frames, s.channels, s.rate), (4, 1, 8000.0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn wav_round_trip_with_loop_and_key() {
        let dir = std::env::temp_dir().join(format!("paw-sampler-wav-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.wav");
        let data: Vec<f32> = (0..1000).map(|i| (i as f32 / 10.0).sin() * 0.5).collect();
        write_wav(&path, 44100, 1, &data, Some(57), Some((100, 899))).unwrap();
        let s = read_file(&path).unwrap();
        assert_eq!((s.frames, s.channels, s.rate), (1000, 1, 44100.0));
        assert_eq!(s.keycenter, Some(57));
        assert_eq!(s.loop_points, Some((100, 899)));
        let Pcm::I16(d) = &s.pcm else { panic!("16-bit kept as 16-bit") };
        assert!((d[PAD + 5].f() - data[5]).abs() < 1e-4);
        assert_eq!(d[0].f(), 0.0);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
