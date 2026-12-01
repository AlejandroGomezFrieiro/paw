//! Rendering the project to a file.
//!
//! A render takes a snapshot of the project and builds a private engine from
//! it on the main thread (plugins included), then hands that engine to a
//! thread of its own, which plays it as fast as it can and encodes what comes
//! out. The session goes on meanwhile: edits made during a render change the
//! project, not the render. The file is written under a temporary name in the
//! same directory and renamed when it is complete, so that a cancelled or
//! failed render leaves nothing under the name asked for.
//!
//! Normalizing (to a peak level or a loudness) needs the whole song before
//! the first sample can be written: the engine's output goes to a raw
//! temporary file first, is measured, and is then encoded from there with
//! the gain applied, which gives the same samples as playing the song twice.

#![expect(clippy::match_same_arms, reason = "debt: pay down")]
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
#![expect(clippy::float_cmp, reason = "debt: pay down")]

use crate::events::{KernelEvent as E, RenderEnd, RenderProgress};
use std::fs::File;
use std::io::{BufReader, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use crate::clock::{Agenda, ScheduleTime};
use crate::doorbell::Woken;

use anyhow::{Context, Result, anyhow, bail};
use paw_engine::backend;
use paw_engine::{Engine, Msg, wav};
use paw_measure::Analyzer;
use serde::Deserialize;
use serde_json::{Value, json};

use super::encode::{self, Lossy, Quality};
use super::files_watch::{OwnFile, OwnWrites};
use super::tags::{self, Cover, Tags};
use super::statelanes::{self, Settle, Settling, Stop};
use super::{Dither, RenderOpts, Session, block_json, check_sample_rate, play_silence};
use super::freezing::Target;
use crate::bake::scheduler::{Made, Task};
use crate::freeze::Fader;
use crate::model::{Id, Project};
use crate::sync::{LiveDevices, Mapper, Mirror, SyncTarget};

/// Seconds a render goes on after its end at most: ten minutes is more
/// than any reverb or delay rings for.
const MAX_TAIL: f64 = 600.0;

/// An engine built for a render, with what the render needs from the sync.
struct BuiltEngine {
    engine: Engine,
    handle: paw_engine::EngineHandle,
    live: LiveDevices,
    latency: usize,
    mapper_states: std::collections::HashMap<Id, Vec<bool>>,
    mapper_devices: std::collections::HashMap<Id, paw_engine::DeviceSlot>,
    /// The modifiers that the render plays unchanged, as messages.
    unchanged: Vec<String>,
}

/// The point in the signal where a render listens (`tap=`). Each point
/// holds all the points before it:
///
/// ```text
/// clips -> devices -> [pre] -> fader, pan, mute -> [post] -> groups, returns -> [groups] -> master -> [master]
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Tap {
    /// The parts' clips and devices, and the parts that feed them.
    Pre,
    /// `Pre`, and the parts' faders, pans and mutes.
    Post,
    /// The parts as when they are soloed: through their groups, with the
    /// returns that their sends reach. The stems at this point add up to
    /// the mix before the master.
    Groups,
    /// `Groups`, and the master's devices, fader and pan. The stems at this
    /// point add up to the mix.
    Master,
}

impl Tap {
    fn name(self) -> &'static str {
        match self {
            Tap::Pre => "pre",
            Tap::Post => "post",
            Tap::Groups => "groups",
            Tap::Master => "master",
        }
    }
}

/// The channels of a rendered file (`channels=`). paw is stereo inside, so
/// each choice starts from the two sides that the render hears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Channels {
    /// Two channels, as you hear it.
    #[default]
    Stereo,
    /// One channel: (left + right) / 2, a sum at -6 dB. A sound that is the
    /// same on both sides keeps its level.
    Mono,
    /// One channel when the two sides are equal to the bit over the whole
    /// file, else two. It looks at the sound, not at the clips.
    Auto,
}

impl Channels {
    /// The most channels that the file can have.
    fn most(self) -> u16 {
        match self {
            Channels::Mono => 1,
            Channels::Stereo | Channels::Auto => 2,
        }
    }
}

impl RenderOpts {
    /// Where the render listens: `tap`, else `groups` for the older word
    /// `master = false`.
    fn listen_at(&self) -> Result<Tap> {
        match (self.tap, self.master) {
            (Some(Tap::Master), false) => {
                bail!("tap=master and master=false disagree: give tap= alone")
            }
            (Some(tap), _) => Ok(tap),
            (None, true) => Ok(Tap::Master),
            (None, false) => Ok(Tap::Groups),
        }
    }
}

/// Turn a copy of the project into what a render hears: a frozen part
/// alone, a frozen block alone, or the parts of `opts.parts` (all of them
/// when it is empty) at the point of the signal that `opts.tap` names.
pub(super) fn select_render_parts(project: &mut Project, opts: &RenderOpts) -> Result<()> {
    let alone = [opts.freeze.is_some(), opts.block.is_some(), !opts.parts.is_empty()];
    if alone.iter().filter(|a| **a).count() > 1 {
        bail!("a render is of a frozen part, of a frozen block or of a list of parts: one of them");
    }
    // A freeze plays in place of the part or the block, so its file
    // holds no master.
    if opts.freeze.is_some() || opts.block.is_some() {
        if opts.tap.is_some() {
            bail!("a freeze renders before the fader: it takes no tap=");
        }
        if let Some(id) = opts.freeze {
            crate::freeze::alone(project, id)?;
        }
        if let Some(clip) = opts.block {
            crate::freeze::block_alone(project, clip, &opts.through)?;
        }
        bypass_master(project);
        return Ok(());
    }
    let tap = opts.listen_at()?;
    let parts = project.sounding_parts(&opts.parts);
    if parts.is_empty() && !opts.parts.is_empty() {
        bail!("the folders to render hold no parts");
    }
    match tap {
        Tap::Pre | Tap::Post if parts.is_empty() => {
            bail!("tap={} is a point on a part: name the parts with parts=", tap.name())
        }
        Tap::Pre => crate::freeze::parts_alone(project, &parts, Fader::Out)?,
        Tap::Post => crate::freeze::parts_alone(project, &parts, Fader::In)?,
        Tap::Groups | Tap::Master if parts.is_empty() => {}
        // As when they are soloed.
        Tap::Groups | Tap::Master => {
            if let Some(id) = parts.iter().find(|id| project.part(**id).is_none()) {
                bail!("no part {id} to render");
            }
            for part in project.parts.iter_mut() {
                let wanted = parts.contains(&part.id());
                if part.solo() != wanted {
                    Arc::make_mut(part).set_solo(wanted);
                }
            }
        }
    }
    if tap != Tap::Master {
        bypass_master(project);
    }
    Ok(())
}

/// The checks of the levels and of the folder of a render.
fn check_render_target(opts: &RenderOpts, path: &Path) -> Result<()> {
    if let Some(level) = opts.normalize
        && (!level.is_finite() || level > 0.0)
    {
        bail!("normalize to a level in dB at or below 0, such as -1");
    }
    if let Some(level) = opts.loudness
        && (!level.is_finite() || !(-70.0..=0.0).contains(&level))
    {
        bail!("loudness is a level in LUFS between -70 and 0, such as -14");
    }
    if let Some(gain) = opts.gain {
        if !gain.is_finite() {
            bail!("gain is a number of dB, such as -3.5");
        }
        if opts.normalize.is_some() || opts.loudness.is_some() {
            bail!("gain is a fixed level: it does not go with normalize or loudness");
        }
    }
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty())
        && !dir.is_dir()
    {
        bail!(
            "cannot render {}: there is no directory {}",
            path.display(),
            dir.display()
        );
    }
    Ok(())
}

/// A kind of file a render can write.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Wav,
    Flac,
    /// The lossy formats are made by ffmpeg from a WAV: see [`encode`].
    Mp3,
    Vorbis,
    Opus,
}

impl Format {
    /// Every format that can be written, with its extensions.
    pub(crate) const ALL: &'static [(Format, &'static str, &'static [&'static str])] = &[
        (Format::Wav, "WAV", &["wav", "wave"]),
        (Format::Flac, "FLAC", &["flac"]),
        (Format::Mp3, "MP3", &["mp3"]),
        (Format::Vorbis, "Ogg Vorbis", &["ogg", "oga"]),
        (Format::Opus, "Opus", &["opus"]),
    ];

    pub(crate) fn name(self) -> &'static str {
        Self::ALL.iter().find(|f| f.0 == self).map_or("?", |f| f.1)
    }

    /// The sample sizes the format holds.
    fn bits(self) -> &'static [u16] {
        match self {
            Format::Wav => &[16, 24, 32],
            Format::Flac => &[16, 24],
            _ => &[],
        }
    }

    /// The lossy format this is, when it is one.
    fn lossy(self) -> Option<Lossy> {
        match self {
            Format::Mp3 => Some(Lossy::Mp3),
            Format::Vorbis => Some(Lossy::Vorbis),
            Format::Opus => Some(Lossy::Opus),
            _ => None,
        }
    }
}

/// Formats people ask for that cannot be written, and why.
const UNWRITABLE: &[(&str, &str)] = &[
    ("m4a", "AAC"),
    ("aac", "AAC"),
    ("aif", "AIFF"),
    ("aiff", "AIFF"),
    ("wma", "WMA"),
];

/// "WAV (.wav) or FLAC (.flac)": what can be written with nothing else
/// installed, for messages.
pub(crate) fn writable() -> String {
    let names: Vec<String> = Format::ALL
        .iter()
        .filter(|(format, ..)| format.lossy().is_none())
        .map(|(_, name, ext)| format!("{name} (.{})", ext[0]))
        .collect();
    match names.split_last() {
        Some((last, [])) => last.clone(),
        Some((last, rest)) => format!("{} or {last}", rest.join(", ")),
        None => String::new(),
    }
}

/// The format a file name asks for, or why it cannot be written. The lossy
/// formats need ffmpeg: `ffmpeg` is where it is, when not on the PATH.
pub(crate) fn format_of(path: &Path, ffmpeg: Option<&str>) -> Result<Format> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    let Some(ext) = ext else {
        bail!(
            "{} has no extension to say what to write: render to {}",
            path.display(),
            writable()
        );
    };
    if let Some((format, ..)) = Format::ALL
        .iter()
        .find(|(_, _, exts)| exts.contains(&ext.as_str()))
    {
        if let Some(why) = format.lossy().and_then(|l| encode::unavailable(l, ffmpeg)) {
            bail!(
                "cannot render {}: {} {why}; render to {}, which need nothing",
                path.display(),
                format.name(),
                writable()
            );
        }
        return Ok(*format);
    }
    match UNWRITABLE.iter().find(|(e, _)| *e == ext) {
        Some((_, name)) => bail!(
            "cannot render {}: {name} needs an encoder this program does not have; render to {}",
            path.display(),
            writable()
        ),
        None => bail!(
            "cannot render {}: .{ext} is not a format this program writes; render to {}",
            path.display(),
            writable()
        ),
    }
}

/// The formats, for `paw.api.render_formats()`: `{ { name, extensions, bits,
/// lossy, available, why } }`; `why` says what a format that is not
/// available needs.
pub(crate) fn formats_json(ffmpeg: Option<&str>) -> Value {
    Value::Array(
        Format::ALL
            .iter()
            .map(|(format, name, exts)| {
                let why = format.lossy().and_then(|l| encode::unavailable(l, ffmpeg));
                json!({ "name": name, "extensions": exts, "bits": format.bits(),
                    "lossy": format.lossy().is_some(), "available": why.is_none(), "why": why })
            })
            .collect(),
    )
}

/// Where a render is up to, shared with its thread.
#[derive(Default)]
struct Progress {
    /// Fraction done, as the bits of an `f64`.
    fraction: AtomicU64,
    cancel: AtomicBool,
    /// The file is being encoded by ffmpeg: `fraction` is now the encode's.
    encoding: AtomicBool,
}

impl Progress {
    fn set(&self, fraction: f64) {
        self.fraction.store(fraction.to_bits(), Ordering::Relaxed);
    }

    fn get(&self) -> f64 {
        f64::from_bits(self.fraction.load(Ordering::Relaxed))
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    fn stage(&self) -> &'static str {
        if self.encoding.load(Ordering::Relaxed) {
            "encoding"
        } else {
            "rendering"
        }
    }
}

/// A render that is running.
pub(crate) struct Job {
    /// The file that the render writes: paw's own while the render runs.
    file: OwnFile,
    started: Instant,
    progress: Arc<Progress>,
    thread: Option<JoinHandle<Result<Value>>>,
    /// The render's thread did its work: joining it waits no more than
    /// for the thread to end.
    ended: Arc<AtomicBool>,
    /// The main-thread side of the render's devices: kept here until its
    /// engine, on the render's thread, is gone.
    live: Option<LiveDevices>,
    /// The fraction last reported in a `render.progress` event, and when.
    reported: (f64, ScheduleTime),
    /// Where the render stops for a state lane's state that the main
    /// thread gives (see `statelanes.rs`): the render's thread asks by the
    /// stop's number, and is answered once the plugin is ready.
    stops: Vec<Stop>,
    asks: std::sync::mpsc::Receiver<Ask>,
    answers: std::sync::mpsc::Sender<()>,
    /// The modifiers that the render plays unchanged, as messages: they go
    /// with what it left out.
    unchanged: Vec<String>,
    /// The stop being given, while the plugin gets ready; or the start,
    /// while all the plugins get ready (no device).
    settling: Option<(Option<Id>, Settle)>,
    settle: Duration,
    /// Who asked for the render when the user did not: the session takes
    /// its end, and no `render.*` event tells of it.
    owner: Option<Owner>,
}

/// Who takes the end of a render that the user did not ask for.
enum Owner {
    /// The bake of a freeze: it hears the progress and the end, and its
    /// cancel stops the render.
    Bake(Task, Target),
    /// A glue, by the number of its job (`clip_jobs.rs`).
    ClipJob(u64),
}

/// What a render's thread asks of the main thread, and waits for the
/// answer of.
#[derive(Clone, Copy, Debug)]
enum Ask {
    /// The plugins are to be ready before the first frame.
    Start,
    /// The state of the stop of this number is to be given, and its plugin
    /// ready.
    Stop(usize),
}

/// Says that a render's thread did its work, however it ends: the flag
/// first, then the bell.
struct Ended {
    ended: Arc<AtomicBool>,
    bell: paw_engine::Bell,
}

impl Drop for Ended {
    fn drop(&mut self) {
        self.ended.store(true, std::sync::atomic::Ordering::Release);
        self.bell.ring();
    }
}

/// What a render's thread needs besides its engine.
struct Plan {
    format: Format,
    path: PathBuf,
    /// The claims of the files that the render writes.
    own: OwnWrites,
    sample_rate: u32,
    bits: u16,
    channels: Channels,
    frames: usize,
    /// Frames the engine's output is late by, played and thrown away.
    latency: usize,
    dither: bool,
    /// Bring the loudest sample to this level in dB.
    peak: Option<f64>,
    /// Bring the integrated loudness to this level in LUFS.
    loudness: Option<f64>,
    /// A fixed gain for each sample, as a factor: 1 when none is given.
    /// [`check_render_target`] refuses it with `peak` or `loudness`.
    gain: f32,
    progress: Arc<Progress>,
    /// Tells the main loop that the render asks for a stop's state, or
    /// that it ended.
    bell: paw_engine::Bell,
    /// For a lossy format: how ffmpeg is to make the file from the WAV
    /// that is rendered first.
    encode: Option<Encode>,
    /// What the file is tagged with: in a WAV or FLAC as it is written, in
    /// the lossy formats by ffmpeg.
    tags: Tags,
    cover: Option<Cover>,
    /// The engine's frames (from the start, before the latency is played
    /// away) where the render stops for the main thread to give a state;
    /// the main thread is asked by a stop's number, and answers when the
    /// plugin is ready.
    stops: Vec<u64>,
    /// The thread drops it as it ends: the main thread then sees the
    /// channel closed.
    ask: std::sync::mpsc::Sender<Ask>,
    answered: std::sync::mpsc::Receiver<()>,
    /// The beat the render starts at.
    start: f64,
    /// Whether a device of the render has a controller: a plugin that can
    /// prepare in the background. The render then plays silent blocks and
    /// asks the main thread for its plugins to be ready before it starts.
    plugins: bool,
    /// The engine's slot of each device of the render.
    devices: Vec<(Id, paw_engine::DeviceSlot)>,
}

struct Encode {
    format: Lossy,
    program: String,
    quality: Quality,
    bitrate: Option<u32>,
}

/// The temporary name a file is written under until it is complete.
fn partial(path: &Path, what: &str) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    path.with_file_name(format!(".{name}.{what}"))
}

impl Session {
    /// Render the project to a file and wait for it. Returns what
    /// [`render_start`](Self::render_start) does when it is done.
    pub(crate) fn render(&mut self, path: &Path, opts: &RenderOpts) -> Result<Value> {
        self.render_start(path, opts)?;
        self.render_wait()
    }

    /// Wait for the running render to end, and give what it gives.
    pub(super) fn render_wait(&mut self) -> Result<Value> {
        let mut job = self.render_job.take().context("the render did not start")?;
        // The render's thread may ask for its plugins to be ready, or stop
        // on a state lane's point, and wait for the main thread, which is
        // here. The thread closes the channel as it ends.
        loop {
            let ask = match &job.settling {
                Some(_) => job.asks.recv_timeout(crate::session::upkeep::FRAME),
                None => job.asks.recv().map_err(|_| std::sync::mpsc::RecvTimeoutError::Disconnected),
            };
            let late = match ask {
                Ok(ask) => serve_ask(&mut job, ask),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => look_at_settling(&mut job),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            };
            self.warn_late(&late);
        }
        let result = job
            .thread
            .take()
            .expect("a render's thread is joined once")
            .join()
            .unwrap_or_else(|_| Err(anyhow!("the render stopped unexpectedly")));
        let mut left_out = std::mem::take(&mut job.unchanged);
        left_out.extend(self.render_left_out(job.live.take()));
        result.map(|info| with_left_out(info, left_out))
    }

    /// Plugins of a render that stopped answering and were left out of the
    /// rest of it (see the sandbox), as messages; the render's devices are
    /// let go of here, once its engine is gone.
    fn render_left_out(&mut self, live: Option<LiveDevices>) -> Vec<String> {
        let mut out = Vec::new();
        for (id, mut device) in live.into_iter().flatten() {
            if let Some(why) = device.controller.as_mut().and_then(|c| c.health()) {
                let name = self
                    .doc.project
                    .device(id)
                    .map_or("a device", |d| d.kind.as_str());
                out.push(format!(
                    "{name} stopped during the render ({why}); the rest was rendered without it"
                ));
            }
        }
        out
    }

    /// Start rendering the project to a file, on a thread of its own, from a
    /// snapshot of the project as it is now. [`render_poll`](Self::render_poll)
    /// reports progress and the end as events.
    pub(crate) fn render_start(&mut self, path: &Path, opts: &RenderOpts) -> Result<()> {
        format_of(path, opts.ffmpeg.as_deref())?;
        // Every plugin is needed: wait for those still being made, and
        // refuse, naming it, one that did not load.
        self.await_loads(Duration::from_secs(60))?;
        self.capture_states();
        let project = self.doc.project.clone();
        // The file's tags are the project's, over which the render's own
        // go. A lossy file's title is the project's name unless one is
        // given; a WAV or FLAC is only tagged with what was asked for, so
        // that a plain render stays a plain file.
        let mut opts = opts.clone();
        opts.tags = Tags::of_project(&project)?.over(&opts.tags);
        let lossy = format_of(path, opts.ffmpeg.as_deref())?.lossy().is_some();
        if lossy && opts.tags.title.is_empty() {
            opts.tags.title.clone_from(&project.name);
        }
        self.render_snapshot(project, path, &opts)
    }

    /// Start rendering `project`, which need not be the session's: a glue
    /// renders a few clips of it. It waits first for the decodes of long
    /// files at the render's rate, then for the versions of stretched
    /// clips, which are made from the decoded files. A clip whose length
    /// was told before its decode ended renders with the length that the
    /// decode found; the session's own clip is corrected at the end of the
    /// turn ([`correct_lengths`](Self::correct_lengths)), and the render
    /// makes no undo step.
    pub(super) fn render_snapshot(
        &mut self,
        mut project: Project,
        path: &Path,
        opts: &RenderOpts,
    ) -> Result<()> {
        let (format, quality, bits) = self.check_render_opts(path, opts)?;
        select_render_parts(&mut project, opts)?;
        let (sample_rate, _) = self.render_extent(&project, opts, format, bits)?;
        self.await_decodes(&project, sample_rate, Duration::from_secs(120))?;
        for (id, length) in super::stretching::length_fixes(&project, &self.sounds.audio.corrections) {
            if let Some(clip) = project.clip_mut(id) {
                clip.length = length;
            }
        }
        let project = &project;
        let (sample_rate, frames) = self.render_extent(project, opts, format, bits)?;
        self.await_stretches(project, sample_rate, Duration::from_secs(120))?;
        check_render_target(opts, path)?;

        let cover = opts
            .tags
            .load_cover(self.opened.path.as_deref().and_then(Path::parent))?;

        let mut built = self.build_render_engine(project, sample_rate, opts)?;
        let stops = self.start_render_engine(&mut built, project, opts, sample_rate);
        let mut devices: Vec<(Id, paw_engine::DeviceSlot)> = built.mapper_devices.iter().map(|(id, slot)| (*id, *slot)).collect();
        devices.sort_unstable_by_key(|(id, _)| *id);
        let BuiltEngine { engine, handle, live, latency, unchanged, .. } = built;
        let plugins = live.values().any(|d| d.controller.is_some());
        // A plugin that loads in the background (a model) is given time
        // to be ready before the first frame.
        let settle = Duration::from_secs_f64(opts.settle.clamp(0.0, 600.0));
        // The handle stays with the engine: dropping it would leave the
        // engine's side of the channel without its other end.
        let progress = Arc::new(Progress::default());
        let (ask, asks) = std::sync::mpsc::channel();
        let (answers, answered) = std::sync::mpsc::channel();
        let plan = Plan {
            own: self.files_watch.own.clone(),
            stops: stops.iter().map(|s| s.frame).collect(),
            ask,
            answered,
            start: opts.start,
            plugins,
            format,
            path: path.to_path_buf(),
            sample_rate,
            bits,
            channels: opts.channels,
            frames,
            latency,
            dither: opts.dither && format.lossy().is_none(),
            peak: opts.normalize,
            loudness: opts.loudness,
            gain: opts.gain.map_or(1.0, paw_engine::db_to_gain),
            progress: progress.clone(),
            bell: self.clock.bell.bell(Woken::RENDER),
            encode: format.lossy().map(|lossy| Encode {
                format: lossy,
                program: encode::program(opts.ffmpeg.as_deref()).to_owned(),
                quality,
                bitrate: opts.bitrate,
            }),
            tags: opts.tags.clone(),
            cover,
            devices,
        };
        let ended = Arc::new(AtomicBool::new(false));
        let end = Ended { ended: ended.clone(), bell: plan.bell.clone() };
        let thread = std::thread::Builder::new()
            .name("render".into())
            .spawn(move || {
                let _end = end;
                let (mut engine, mut handle) = (engine, handle);
                start_playing(&mut engine, &mut handle, &plan)?;
                run(engine, plan)
            })
            .context("starting the render's thread")?;
        #[expect(clippy::disallowed_methods, reason = "the seconds that a render took are a measure of work")]
        let started = Instant::now();
        let file = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
        let claim = self.files_watch.own.begin(file.clone());
        self.render_takes(&file);
        self.render_job = Some(Job {
            file: claim,
            started,
            progress,
            thread: Some(thread),
            ended,
            live: Some(live),
            reported: (0.0, self.clock.now),
            stops,
            asks,
            answers,
            unchanged,
            settling: None,
            settle,
            owner: None,
        });
        Ok(())
    }

    /// The running render makes the file of a bake into `target`: the bake
    /// ends with it.
    pub(super) fn render_bake(&mut self, task: Task, target: Target) {
        match &mut self.render_job {
            Some(job) => job.owner = Some(Owner::Bake(task, target)),
            None => task.end(Err(anyhow!("the render did not start"))),
        }
    }

    /// The running render makes the file of the glue of clip job `id`:
    /// the job ends with it.
    pub(super) fn render_for_clip_job(&mut self, id: u64) {
        if let Some(job) = &mut self.render_job {
            job.owner = Some(Owner::ClipJob(id));
        }
    }

    /// Stop the render of clip job `id`, if it runs.
    pub(super) fn render_clip_job_cancel(&mut self, id: u64) {
        if let Some(job) = self.render_job.as_ref().filter(|job| matches!(job.owner, Some(Owner::ClipJob(of)) if of == id)) {
            job.progress.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// The format, quality and bit depth of a render, after the checks
    /// that need only its options and whether another render runs.
    fn check_render_opts(&mut self, path: &Path, opts: &RenderOpts) -> Result<(Format, Quality, u16)> {
        let format = format_of(path, opts.ffmpeg.as_deref())?;
        let quality = opts
            .quality
            .as_deref()
            .map_or(Ok(Quality::High), Quality::parse)?;
        if opts.bitrate.is_some_and(|k| !(8..=512).contains(&k)) {
            bail!("bitrate is in kbit/s, from 8 to 512");
        }
        // What is rendered: a lossy format is encoded from 32-bit float.
        let bits = if format.lossy().is_some() { 32 } else { opts.bits };
        // One that has finished but not been reported yet is reported now.
        self.render_poll();
        if let Some(job) = &self.render_job {
            bail!(
                "{} is being rendered: wait for it or cancel it first",
                job.file.path().display()
            );
        }
        if format.lossy().is_none() && !format.bits().contains(&opts.bits) {
            let bits: Vec<String> = format.bits().iter().map(u16::to_string).collect();
            bail!(
                "cannot render {} at {} bits: use {}",
                format.name(),
                opts.bits,
                bits.join(", ")
            );
        }
        Ok((format, quality, bits))
    }

    /// The sample rate and the number of frames of a render, after the
    /// checks of its range and of the size of the file.
    fn render_extent(
        &self,
        project: &Project,
        opts: &RenderOpts,
        format: Format,
        bits: u16,
    ) -> Result<(u32, usize)> {
        let sample_rate = opts.sample_rate.unwrap_or(self.engine.stream.info.sample_rate);
        check_sample_rate(sample_rate)?;
        let end = opts.end.unwrap_or_else(|| project.end());
        if !opts.start.is_finite() || !end.is_finite() || !opts.tail.is_finite() {
            bail!("a render needs a finite start, end and tail");
        }
        if opts.tail > MAX_TAIL {
            bail!("a render's tail is at most {MAX_TAIL} seconds, not {}", opts.tail);
        }
        if end <= opts.start {
            bail!(
                "nothing to render between beat {} and beat {end}",
                opts.start
            );
        }
        let seconds = project.tempo_map().seconds_between(opts.start, end) + opts.tail.max(0.0);
        let frames = (seconds * sample_rate as f64).ceil();
        // A WAV file holds at most 4 GiB of samples.
        let bytes = frames * f64::from(opts.channels.most()) * (bits / 8) as f64;
        if (format == Format::Wav || format.lossy().is_some()) && bytes >= u32::MAX as f64 - 64.0 {
            bail!(
                "{seconds:.0} s at {sample_rate} Hz and {bits} bits is more than a WAV file can hold"
            );
        }
        Ok((sample_rate, frames as usize))
    }

    /// A private engine with its own instances of every device, plugins
    /// included, and the project synced into it.
    fn build_render_engine(
        &mut self,
        project: &Project,
        sample_rate: u32,
        opts: &RenderOpts,
    ) -> Result<BuiltEngine> {
        let (mut engine, mut handle) = Engine::new(f64::from(sample_rate))?;
        engine.set_pool(self.pool(opts.threads));
        engine.set_sleep(opts.sleep.unwrap_or(self.sleep()));
        engine.set_offline(true);
        let mut live = LiveDevices::new();
        let waker = handle.waker();
        // Nothing else is driving this engine, so make room by pumping it.
        let mut send = |msg| {
            let mut msg = msg;
            while let Err(back) = handle.try_send(msg) {
                msg = back;
                engine.pump();
            }
        };
        send(Msg::SetTempo(project.tempo));
        send(Msg::SetTimeSig {
            num: project.sig_num,
            den: project.sig_den,
        });
        let mut mirror = Mirror::rendering(&self.engine.mirror);
        let target = SyncTarget { sample_rate: sample_rate as f32, offline: true, waker, bell: paw_engine::Bell::none() };
        let mut ctx = self.sync_ctx(Some(&mut live), target);
        mirror.bring(project.clone(), &mut ctx, &mut send, &mut Vec::new());
        let mapper = &mirror.map;
        let unchanged = self.unchanged(project, mapper);
        Ok(BuiltEngine {
            unchanged,
            latency: mapper.latency() as usize,
            mapper_states: mapper.state_main().clone(),
            mapper_devices: mapper.device_slots().clone(),
            engine,
            handle,
            live,
        })
    }

    /// Bring the built engine to the first frame: the state lanes' states
    /// in force at the start, the plugins settled, the song at the start
    /// and playing. Returns the stops where the render waits for states.
    fn start_render_engine(
        &mut self,
        built: &mut BuiltEngine,
        project: &Project,
        opts: &RenderOpts,
        sample_rate: u32,
    ) -> Vec<Stop> {
        let BuiltEngine { engine, handle, live, mapper_states, mapper_devices, .. } = built;
        // A state lane's saved states: the one in force at the start is
        // given now, the others where the render stops for them.
        let (first, stops) = {
            let mut mapper = Mapper::new();
            mapper.set_state_main(mapper_states.clone());
            let map = project.tempo_map().clone();
            let t0 = map.seconds(opts.start);
            let sr = sample_rate as f64;
            statelanes::render_stops(project, &mapper, opts.start, |beat| {
                let x = (map.seconds(beat) - t0) * sr;
                if (x - x.round()).abs() < 1e-6 { x.round() as u64 } else { x.ceil() as u64 }
            })
        };
        // Each state lane's state at the start is given now, whole, so
        // that the plugin holds it from the first frame.
        let starting = statelanes::states_at(project, opts.start);
        for (id, state) in &starting {
            let Some(device) = live.get_mut(id) else { continue };
            match statelanes::give_all(device, state) {
                Ok(params) => {
                    if let Some(&slot) = mapper_devices.get(id) {
                        for (param, value) in params {
                            handle.send_while(Msg::SetParam { device: slot, param, value }, engine);
                        }
                    }
                }
                Err(err) => self
                    .doc.warnings
                    .push(format!("state `{}` of a lane: {err:#}", state.name)),
            }
        }
        drop(first);
        stops
    }

    /// Tell of each plugin that still worked when the time to get ready
    /// was over: the render went on with it as it was.
    fn warn_late(&mut self, late: &[Id]) {
        for id in late {
            let kind = self.doc.project.device(*id).map_or("", |d| d.kind.as_str());
            let name = self.device_name(kind);
            self.doc.warnings.push(format!("{name} was still busy when the render went on (see the render's `settle`)"));
        }
    }

    /// Ask the running render to stop. It leaves no file behind. Returns
    /// whether there was one.
    /// Stop the render of a bake, if one runs: a render that the user
    /// asked for goes on.
    pub(super) fn render_bake_cancel(&mut self) {
        if let Some(job) = self.render_job.as_ref().filter(|job| matches!(job.owner, Some(Owner::Bake(..)))) {
            job.progress.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub(crate) fn render_cancel(&mut self) -> bool {
        match &self.render_job {
            Some(job) => {
                job.progress.cancel.store(true, Ordering::Relaxed);
                true
            }
            None => false,
        }
    }

    /// The running render: `{ path, fraction, seconds }`, or null.
    pub(crate) fn render_status(&self) -> Value {
        match &self.render_job {
            Some(job) => json!({
                "path": job.file.path(),
                "fraction": job.progress.get(),
                "seconds": job.started.elapsed().as_secs_f64(),
                "cancelling": job.progress.cancelled(),
                "stage": job.progress.stage(),
            }),
            None => Value::Null,
        }
    }

    /// Whether a render is running.
    pub(crate) fn rendering(&self) -> bool {
        self.render_job.is_some()
    }

    /// Report how the running render is getting on: `render.progress` now
    /// and then, and `render.done`, `render.failed` or `render.cancelled`
    /// when it ends. Called from [`idle`](Self::idle).
    /// Gives true when the render's thread asked for a stop's state or
    /// ended: the news that it rings for.
    pub(crate) fn render_poll(&mut self) -> bool {
        let Some(job) = &mut self.render_job else {
            return false;
        };
        let (asked, late) = serve_stops(job);
        self.warn_late(&late);
        let Some(job) = &mut self.render_job else {
            return asked;
        };
        let finished = job.thread.is_none() || job.ended.load(std::sync::atomic::Ordering::Acquire);
        if let Some(Owner::Bake(task, _)) = &job.owner {
            task.progress(job.progress.get());
            if task.cancelled() {
                job.progress.cancel.store(true, Ordering::Relaxed);
            }
        }
        if !finished && job.owner.is_some() {
            return asked;
        }
        if !finished {
            let fraction = job.progress.get();
            // At most ten times a second of schedule time.
            if fraction != job.reported.0 && self.clock.now - job.reported.1 >= PROGRESS {
                job.reported = (fraction, self.clock.now);
                let progress = RenderProgress { path: job.file.path().to_path_buf(), fraction,
                    stage: job.progress.stage().to_string(), seconds: job.started.elapsed().as_secs_f64() };
                self.doc.emit(E::RenderProgress(progress));
            }
            return asked;
        }
        let mut job = self.render_job.take().expect("checked above");
        let result = match job.thread.take() {
            Some(thread) => thread
                .join()
                .unwrap_or_else(|_| Err(anyhow!("the render stopped unexpectedly"))),
            None => Err(anyhow!("the render stopped unexpectedly")),
        };
        let mut left_out = std::mem::take(&mut job.unchanged);
        left_out.extend(self.render_left_out(job.live.take()));
        match job.owner.take() {
            Some(Owner::Bake(task, target)) => {
                self.doc.warnings.extend(left_out);
                let made = result.and_then(|_| match target {
                    Target::Entry(writer) => Ok(Made::Entry(writer.commit()?)),
                    Target::File(path) => Ok(Made::File(path)),
                });
                task.end(made);
                return true;
            }
            Some(Owner::ClipJob(id)) => {
                self.doc.warnings.extend(left_out);
                let result = if job.progress.cancelled() { Err(anyhow!("cancelled")) } else { result.map(drop) };
                self.clip_job_rendered(id, result);
                return true;
            }
            None => {}
        }
        let event = match result {
            Ok(info) => E::RenderDone(with_left_out(info, left_out)),
            Err(_) if job.progress.cancelled() => {
                E::RenderCancelled(RenderEnd { path: job.file.path().to_path_buf(), error: None })
            }
            Err(err) => E::RenderFailed(RenderEnd { path: job.file.path().to_path_buf(), error: Some(format!("{err:#}")) }),
        };
        self.doc.emit(event);
        true
    }

    /// What the running render has left for the loop: its thread in
    /// flight, its next report of progress, and a tick while a plugin gets
    /// ready for a stop's state.
    pub(crate) fn render_agenda(&self) -> Agenda {
        let Some(job) = &self.render_job else {
            return Agenda::default();
        };
        Agenda {
            in_flight: 1,
            next_due: Some(job.reported.1 + PROGRESS),
            tick: job.settling.is_some().then_some(crate::session::upkeep::FRAME),
            ..Agenda::default()
        }
    }
}

/// The time between two reports of a render's progress.
const PROGRESS: Duration = Duration::from_millis(100);

/// Take what the render's thread asked, and answer it once the plugins
/// are ready. Never waits. Gives whether the thread asked, and the
/// plugins that were late.
fn serve_stops(job: &mut Job) -> (bool, Vec<Id>) {
    if job.settling.is_none()
        && let Ok(ask) = job.asks.try_recv()
    {
        return (true, serve_ask(job, ask));
    }
    (false, look_at_settling(job))
}

/// Begin what the render's thread asks: give a stop's state, and wait for
/// the plugins to be ready. Gives the plugins that were late.
fn serve_ask(job: &mut Job, ask: Ask) -> Vec<Id> {
    let Some(live) = job.live.as_mut() else {
        let _ = job.answers.send(());
        return Vec::new();
    };
    match ask {
        Ask::Start => job.settling = Some((None, Settle::new(job.settle))),
        Ask::Stop(at) => match job.stops.get(at).filter(|stop| live.contains_key(&stop.device)) {
            Some(stop) => {
                if let Some(device) = live.get_mut(&stop.device) {
                    // A state that cannot be given is left out; the render goes on.
                    let _ = statelanes::give(device, &stop.state);
                }
                job.settling = Some((Some(stop.device), Settle::new(job.settle)));
            }
            None => {
                let _ = job.answers.send(());
            }
        },
    }
    look_at_settling(job)
}

/// Look once at the plugins that the render waits for, and answer its
/// thread when they are ready or late. Gives the plugins that were late.
fn look_at_settling(job: &mut Job) -> Vec<Id> {
    let (Some(live), Some((device, settle))) = (job.live.as_mut(), job.settling.as_mut()) else {
        return Vec::new();
    };
    let late = match settle.look(live, device.as_ref().map(std::slice::from_ref)) {
        Settling::Working => return Vec::new(),
        Settling::Ready => Vec::new(),
        Settling::Late(late) => late,
    };
    job.settling = None;
    let _ = job.answers.send(());
    late
}

/// A render's answer with what it had to leave out, if anything.
fn with_left_out(mut info: Value, left_out: Vec<String>) -> Value {
    if !left_out.is_empty()
        && let Value::Object(map) = &mut info
    {
        map.insert("left_out".into(), json!(left_out));
    }
    info
}

/// Take the master part's own processing out: its devices, fader, pan and
/// automation, so that what reaches it is what is written.
fn bypass_master(project: &mut Project) {
    let master = Arc::make_mut(&mut project.master);
    master.retain_devices(|_| false);
    master.clear_curve_lanes();
    master.set_volume(0.0);
    master.set_pan(0.0);
    master.set_mute(false);
}

/// Bring the engine of a render to its first frame, on the render's
/// thread. Plugins first play silent blocks, to begin what they prepare in
/// the background, and the main thread is asked to wait until they are
/// ready. A plugin that has loaded a model can then fade over to it as it
/// plays (TONE3000 takes about a third of a second): half a second of
/// silence, with the song stopped, lets it finish before the first frame,
/// so that each render starts the same.
fn start_playing(engine: &mut Engine, handle: &mut paw_engine::EngineHandle, plan: &Plan) -> Result<()> {
    if plan.plugins {
        play_silence(engine, super::SETTLE_BLOCKS);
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
fn run(engine: Engine, plan: Plan) -> Result<Value> {
    let part = plan.own.begin(partial(&plan.path, "part"));
    let raw = plan.own.begin(partial(&plan.path, "raw"));
    let result = match &plan.encode {
        None => write(engine, &plan, &part, &raw).and_then(|info| {
            if plan.format == Format::Wav {
                tags::write_wav(&part, &plan.tags).context("tagging the file")?;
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
                plan.progress.encoding.store(true, Ordering::Relaxed);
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

/// Ask the main thread to give the state of stop `at`, and wait until the
/// plugin is ready.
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
        if plan.tags.has_text() {
            block(4, &tags::vorbis_comments(&plan.tags))?;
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::doorbell::Waiter;
    use crate::session::fake_plugin::{Setup, setup};

    /// Start a render of one beat of the fake plugin's project, and turn
    /// until the render's thread asks for its plugins to be ready.
    fn render_until_it_asks(s: &mut Setup, waiter: &Waiter, settle: f64) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let opts = RenderOpts { end: Some(1.0), tail: 0.0, settle, ..Default::default() };
        s.session.render_start(&dir.path().join("mix.wav"), &opts).unwrap();
        while !s.session.render_poll() {
            waiter.wait(None).unwrap();
            waiter.doorbell().take();
        }
        dir
    }

    #[test]
    fn a_render_starts_only_when_no_thread_of_a_plugin_works() {
        let mut s = setup();
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone());
        s.values.busy.store(true, Ordering::Relaxed);
        let dir = render_until_it_asks(&mut s, &waiter, 600.0);
        assert!(!s.session.render_poll(), "a thread of the plugin works: the render waits");
        assert!(s.session.rendering());
        assert_eq!(s.session.render_agenda().tick, Some(crate::session::upkeep::FRAME), "it looks again on the frame tick");

        s.values.busy.store(false, Ordering::Relaxed);
        s.session.render_wait().unwrap();
        assert!(dir.path().join("mix.wav").exists());
        assert!(s.session.doc.warnings.is_empty(), "{:?}", s.session.doc.warnings);
    }

    #[test]
    fn a_plugin_that_still_works_after_the_settle_time_is_named_and_the_render_goes_on() {
        let mut s = setup();
        let waiter = Waiter::new().unwrap();
        s.session.set_doorbell(waiter.doorbell().clone());
        s.values.busy.store(true, Ordering::Relaxed);
        let dir = render_until_it_asks(&mut s, &waiter, 0.0);
        s.session.render_wait().unwrap();
        assert!(dir.path().join("mix.wav").exists());
        assert_eq!(s.session.doc.warnings, ["Late was still busy when the render went on (see the render's `settle`)"]);
    }

    #[test]
    fn a_render_thread_that_ends_sets_its_flag_and_then_rings() {
        let waiter = crate::doorbell::Waiter::new().unwrap();
        let ended = Arc::new(AtomicBool::new(false));
        let end = Ended { ended: ended.clone(), bell: waiter.doorbell().bell(Woken::RENDER) };
        std::thread::spawn(move || drop(end)).join().unwrap();
        waiter.wait(None).unwrap();
        assert_eq!(waiter.doorbell().take(), Woken::RENDER);
        assert!(ended.load(std::sync::atomic::Ordering::Acquire));
    }

    #[test]
    fn a_format_that_cannot_be_written_is_refused_by_name() {
        assert_eq!(format_of(Path::new("mix.WAV"), None).unwrap(), Format::Wav);
        assert_eq!(format_of(Path::new("mix.flac"), None).unwrap(), Format::Flac);
        let err = format_of(Path::new("mix.m4a"), None).unwrap_err().to_string();
        assert!(err.contains("AAC") && err.contains(".wav"), "{err}");
        let err = format_of(Path::new("mix.mp3"), Some("/no/such/ffmpeg")).unwrap_err().to_string();
        assert!(err.contains("MP3") && err.contains("ffmpeg") && err.contains(".wav"), "{err}");
        let err = format_of(Path::new("mix.xyz"), None).unwrap_err().to_string();
        assert!(err.contains(".xyz") && err.contains("WAV"), "{err}");
        let err = format_of(Path::new("mix"), None).unwrap_err().to_string();
        assert!(err.contains("no extension"), "{err}");
    }
}
