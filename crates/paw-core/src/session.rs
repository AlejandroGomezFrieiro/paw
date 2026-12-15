//! The session: the project, its undo history and the running engine.
//!
//! Every edit changes the project of [`Session::doc`] (a [`Document`]) and
//! marks it dirty. [`Session::flush`] then diffs it against what the engine
//! last saw and sends the difference.

#![expect(clippy::struct_excessive_bools, reason = "debt: pay down")]
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use paw_engine::backend::{self, BackendChoice, BackendOptions, Stream, StreamInfo};
use paw_engine::{Engine, EngineHandle, Msg, ParamInfo, Patience, Pool, Quality, Registry};
use paw_proto::dirs::Dirs;
use paw_types::EventKind;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::history::{self, History};
use crate::model::{
    Clip, ClipContent, Control, DeviceInst, Id, Lane, LaneState, NestPlay, Note, NoteAttr, Project,
    StretchMode, Target, Timebase, Part,
};
use crate::sync::{Follow, LiveDevices, Mirror, ModelEvent, SyncCtx, SyncTarget, World};

mod document;
pub(crate) use document::{HeadFields, LineError, Lined, NodePatch, NodeView, ProjectGraphView, Routing, WireEnd};
#[cfg(test)]
pub(crate) use document::PartChange;
pub(crate) use document::{NestOpts, PartOpts, UndoTreeView};
pub(crate) use document::{CORE_STREAMS, Change, ClipKind, CoreStream, ClipLanePatch, ClipOpts, ClipPatch, CustomSet, DeviceFields, DevicePatch, Document, KindInfo, LanePatch, LaneView, PartListOpts, PartPatch, PartView, ProjectPatch, ProjectView, Settable, controls, notes, search, snap};
use document::{finite, new_history, sorted};
mod editing;
mod device_host;
mod opened;
mod places;
mod sounds;
mod modifier_jobs;
pub(crate) mod played;
mod roll_context;
mod roll_notes;
mod roll_stack;
pub(crate) use roll_stack::{Plays, PlaysAsk, StackLook, bends};
pub(crate) use roll_notes::{Chosen, ChosenNotes, Edited, Held, NoteAt, NoteRegion, NoteShape, NoteSpot, NoteValue, RollClip, RollPasteSpot, VoiceNote, voice};
pub(crate) use roll_context::{ContextAsk, RollContext};
pub(crate) mod harmony;
pub(crate) use played::{Played, Trace};
pub(crate) use modifier_jobs::JobDone;
mod project;
pub(crate) use project::{Generations, ProjectFileView, RecoveryNote, SafetyCopyListing, list_safety_copies, process_started, recovery_note, session_token};
pub(crate) use loading::OpenOpts;
mod parts;
mod device_view;
mod devices;
pub(crate) use device_view::{DeviceView, ParamNow, ParamView};
pub(crate) use devices::{DeviceQuery, DeviceType};
mod clips;
pub(crate) use clips::FoundNotes;
mod rows;
pub(crate) use rows::ArrangeRow;
mod automation;
mod modulation;
mod transport;
pub(crate) use transport::Transport;
mod recording;
pub(crate) use recording::TakeFaults;
mod midi_in;
pub(crate) use midi_in::{FilterRule, MidiPortView, TransportChange, TransportPatch, TransportView};
pub(crate) use audition::PreviewView;
mod engine;
pub(crate) use engine::short_device_name;
mod audition;
mod clipops;
mod snapshot;
pub(crate) use snapshot::Fields;
mod clip_time;
mod take_peaks;
pub(crate) use clip_time::{ClipTime, EPS, Moved};
mod cut;
mod paste;
pub(crate) use paste::{LastPaste, PasteMove, PastePlace, Pasted, clip_shown, clip_under, pieces_span};
mod restore;
mod words;
pub(crate) use words::{Notice, amount, general_number, say_pieces, taken};
pub(crate) use clipops::ClipEdits;
mod clip_jobs;
pub(crate) use clip_jobs::{ClipJobApplied, ClipJobAsked, ClipJobKind};
mod encode;
pub(crate) mod file_marks;
mod file_check;
mod files_watch;
pub(crate) use files_watch::{OwnFile, OwnWrites};
pub mod folder;
pub mod project_files;
mod undo_file;
mod safety_copies;
pub(crate) use safety_copies::BackupQueued;
pub(crate) use undo_file::UndoFileOpen;
mod keep;
pub(crate) mod cues;
mod loading;
pub(crate) mod media;
mod midi_out;
mod promote;
mod readback;
#[cfg(test)]
pub(crate) mod fake_plugin;
mod save;
mod export;
pub(crate) use export::{ExportOpts, Exported};
pub(crate) use save::{SaveOpts, Saved};
pub(crate) use promote::Promoted;
mod schedule;
mod upkeep;
pub(crate) use document::{Detached, Place, Rendered, TakeData, TakesData, WrapOpts};
mod monitor;
mod statelanes;
mod stretching;
pub(crate) use stretching::{BakeRow, Delivery};
pub(crate) mod offline;
pub mod panic;
mod ports;
mod posts;
pub(crate) mod render;
pub(crate) mod tags;
mod undo;
pub(crate) use undo::{AdjustStart, Checkpoint, UndoDiff};
mod watch;
pub(crate) use watch::Lost;
mod write;
mod freezing;
pub(crate) use freezing::{FreezeState, RenderAsk, RenderBaked};

const FILE_VERSION: u32 = 1;
/// More points than any screen has columns.
const MAX_PEAKS: usize = 1 << 16;

#[derive(Serialize, Deserialize)]
struct ProjectFile {
    version: u32,
    project: Project,
    #[serde(default)]
    transport: Transport,
    /// The tabs and windows the project opens with, as the frontends' Lua
    /// keeps them: not part of the song, and not an edit to undo.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    screen: Option<Value>,
}

/// The text of a project file for a project given as data, such as one
/// merged from three in a script. It goes through the model, so that it has
/// the form and the key order `project_save` writes (two writers that agree
/// make small diffs) and cannot be a file that does not load.
pub(crate) fn project_file_text(value: Value) -> Result<String> {
    let mut file: ProjectFile = serde_json::from_value(value).context("not a project file")?;
    if file.version > FILE_VERSION {
        bail!("the file is of a newer version");
    }
    let problems = file.project.take_route_problems();
    if !problems.is_empty() {
        bail!("{}", problems.join("; "));
    }
    file.project.validate()?;
    Ok(serde_json::to_string_pretty(&file)?)
}

#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct PresetLoad {
    /// The preset's name, shown with the device.
    pub name: Option<String>,
    /// The plugin's state, base64 encoded.
    pub state: Option<String>,
    pub params: BTreeMap<String, f64>,
    /// One of the plugin's own presets, by the id its list gives.
    pub factory: Option<String>,
    /// A request to the device that changes its state (see
    /// [`Session::device_call`]), such as an LV2 property set to a new file:
    /// the state the device has then is what is kept.
    pub call: Option<LoadCall>,
}

/// A request to a device that a preset makes: the call of a state lane.
pub(crate) type LoadCall = crate::model::StateCall;

#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "DeviceOptions")]
pub(crate) struct DeviceOpts {
    /// Position in the chain, counting from 1. Appended when absent.
    pub index: Option<usize>,
    pub params: BTreeMap<String, f64>,
    /// A plugin's state as [`Session::device_state`] gave it, to start from.
    pub state: Option<String>,
}

/// What a new lane automates: `volume`, `pan`, `param`, `state`, `macro`
/// or `send` in Lua.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase", try_from = "String")]
pub(crate) enum LaneKind {
    Volume,
    Pan,
    Param,
    State,
    Macro,
    Send,
}

impl std::str::FromStr for LaneKind {
    type Err = anyhow::Error;

    fn from_str(word: &str) -> Result<Self> {
        Ok(match word {
            "volume" => Self::Volume,
            "pan" => Self::Pan,
            "param" => Self::Param,
            "state" => Self::State,
            "macro" => Self::Macro,
            "send" => Self::Send,
            other => bail!("cannot automate `{other}`: use volume, pan, param, state, macro or send"),
        })
    }
}

impl TryFrom<String> for LaneKind {
    type Error = anyhow::Error;

    fn try_from(word: String) -> Result<Self> {
        word.parse()
    }
}

#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "LaneOptions")]
pub(crate) struct LaneOpts {
    /// What the lane moves; required unless `to` is given.
    #[schemars(with = "Option<String>", extend("x-teal" = "LaneTarget"))]
    pub target: Option<LaneKind>,
    /// The end of the wire of the lane, in place of `target`: a parameter
    /// of a node of the part, or the state port of one of its devices.
    pub to: Option<document::WireEnd>,
    /// The name of the lane; else the name of its target.
    pub name: Option<String>,
    /// For `param`: the device, on the same part, and its parameter by key
    /// or name. For `send`: `level` or `mute`.
    pub device: Option<Id>,
    pub param: Option<String>,
    pub enabled: Option<bool>,
    pub points: Vec<(f64, f64)>,
    /// For `state`: the states the lane gives its device.
    pub states: Vec<LaneState>,
    /// For `macro`: the macro of the part's chain, by its id. For `send`:
    /// the send node of the part.
    pub node: Option<Id>,
}

#[derive(Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct RenderOpts {
    pub start: f64,
    /// Beat to stop at. Defaults to the end of the last clip.
    pub end: Option<f64>,
    /// Extra seconds after `end`, for release and delay tails.
    pub tail: f64,
    pub sample_rate: Option<u32>,
    /// 16 or 24 for integer PCM, 32 for float.
    pub bits: u16,
    /// Only these parts, heard at `tap`: a stem. All when empty.
    pub parts: Vec<Id>,
    /// This part and what feeds it, before its fader, and nothing else:
    /// what freezing it plays (see [`crate::freeze::alone`]).
    pub freeze: Option<Id>,
    /// This block of a subproject (a nest clip) as it plays into its row,
    /// and nothing else: what freezing the block plays (see
    /// [`crate::freeze::block_alone`]).
    pub block: Option<Id>,
    /// For a `block` inside a subproject: the blocks that place it in the
    /// song, where it has more than one place (see
    /// [`crate::freeze::block_path`]).
    pub through: Vec<Id>,
    /// Add dither when writing 16 or 24 bits.
    pub dither: bool,
    /// Bring the loudest sample to this level in dB.
    pub normalize: Option<f64>,
    /// Bring the integrated loudness to this level in LUFS. With `normalize`
    /// as well, the peak level is a ceiling the loudness gives way to.
    pub loudness: Option<f64>,
    /// Raise or lower the whole file by this many dB, as measured
    /// elsewhere: one gain for each file of a set of stems, so that the
    /// set still adds up to the mix. It does not go with `normalize` or
    /// `loudness`.
    pub gain: Option<f64>,
    /// How many channels the file has: see [`render::Channels`].
    pub channels: render::Channels,
    /// Where in the signal the render listens: see [`render::Tap`]. `master`
    /// when not given.
    pub tap: Option<render::Tap>,
    /// The older word for `tap`: false is `tap = groups`. `paw.render`
    /// still takes it.
    pub master: bool,
    /// Threads to render on, when not as many as the session uses. The file
    /// is the same whatever the number.
    pub threads: Option<usize>,
    /// Whether devices at rest sleep through silence, when not as the
    /// session has it. The file is the same either way.
    pub sleep: Option<bool>,
    /// For MP3, Ogg Vorbis and Opus: "low", "medium", "high" (the default)
    /// or "best"; or a bitrate in kbit/s instead. They need ffmpeg, which is
    /// `ffmpeg` when it is not on the PATH.
    pub quality: Option<String>,
    pub bitrate: Option<u32>,
    pub ffmpeg: Option<String>,
    /// What the file is tagged with, over the project's own
    /// (`project.meta.tags`): see [`tags::Tags`].
    pub tags: tags::Tags,
    /// Write the marks of the song into the file: in a WAV, a cue point for
    /// each mark and region; in a FLAC, MP3, Ogg or Opus file, a chapter
    /// for each mark of the kind `chapter`. When not given, a WAV has no
    /// cue points and the other formats have their chapters.
    pub marks: Option<bool>,
    /// The most seconds a render waits for plugins to be ready: at its
    /// start, and after a state lane gives one a saved state. It waits
    /// until no thread of a plugin's own works and no plugin says that it
    /// is busy (`paw.busy`).
    pub settle: f64,
}

impl Default for RenderOpts {
    fn default() -> Self {
        Self {
            start: 0.0,
            end: None,
            tail: 1.0,
            sample_rate: None,
            bits: 24,
            parts: Vec::new(),
            freeze: None,
            block: None,
            through: Vec::new(),
            dither: false,
            normalize: None,
            loudness: None,
            gain: None,
            channels: render::Channels::Stereo,
            tap: None,
            master: true,
            threads: None,
            sleep: None,
            quality: None,
            bitrate: None,
            ffmpeg: None,
            tags: tags::Tags::default(),
            marks: None,
            settle: 5.0,
        }
    }
}

/// The session is a composition of groups of state. Each field is one
/// group, a struct in the file of its subsystem, and its type names that
/// module. A new subsystem adds its group, not a field of loose state:
/// `tools/ast-grep/rules/session-field-group.yml` checks it. The methods of
/// a subsystem borrow the fields of their group, so that two groups can be
/// borrowed at once (see `Session::split` in `session/engine.rs`).
///
/// A large subsystem keeps its group in a child module with private fields
/// that does not name `Session` (for example `session/files_watch/watch.rs`).
/// The parent file holds the glue: an `impl Session` block that reads the
/// other groups and calls the interface of the module.
/// `tools/ast-grep/rules/session-module-state.yml` checks the modules.
pub(crate) struct Session {
    /// The project, its edits and its undo tree: see `session/document.rs`.
    pub doc: document::Document,
    /// The undo file of the project, which a thread writes: see
    /// `session/undo_file.rs`. The states of the undo tree of `doc` that
    /// are only in this file are read back from it.
    undo_file: undo_file::UndoFile,
    /// The safety copies that jobs write, and the copies this session
    /// wrote: see `session/safety_copies.rs`.
    safety_copies: safety_copies::SafetyCopies,
    /// The running engine and how it was started: see `session/engine.rs`.
    engine: engine::EngineLink,
    /// The kinds of device and the devices the engine runs: see
    /// `session/device_host.rs`.
    pub(crate) host: device_host::DeviceHost,
    /// The decoded audio and the index of the project's files: see
    /// `session/sounds.rs`.
    pub(crate) sounds: sounds::Sounds,
    /// The time of the turn and the bells of the workers: see
    /// `session/schedule.rs`.
    clock: schedule::Clock,

    /// The transport settings that the project file keeps: see
    /// `session/transport.rs`.
    pub transport: transport::Transport,
    /// Whether the song plays, and the seeks under way: see
    /// `session/transport.rs`.
    play: transport::Playback,
    /// The take being recorded: see `session/recording.rs`.
    rec: recording::Recorder,
    /// MIDI ports, in and out: see `session/midi_in.rs`.
    midi: midi_in::MidiIo,
    /// Automation written by moving controls: see `session/write.rs`.
    writing: write::Writing,

    /// The file of the open project, its screen and the project put
    /// aside: see `session/opened.rs`.
    pub(crate) opened: opened::Opened,
    /// The user's folders and files that are not in the project: see
    /// `session/places.rs`.
    pub(crate) places: places::Places,
    /// Changes made outside paw to the open project's files.
    files_watch: files_watch::FileWatch,
    /// Whether the files that clips read are there, looked at no more than
    /// once a second for each: see `session/file_check.rs`.
    files_there: file_check::FileCheck,
    /// The hashes of the clips of each row that the arrange view drew
    /// last: see `session/rows.rs`.
    row_hashes: rows::RowHashes,

    /// The render running on a thread of its own: session/render.rs.
    render_job: Option<render::Job>,
    /// The measurements of the mix, whose threads ask the turn for their
    /// plugins: session/render/span.rs.
    spans: render::Spans,
    /// The bakes of freezes: session/freezing.rs.
    freezes: freezing::Freezes,
    /// The jobs of normalize and glue: session/clip_jobs.rs.
    clip_jobs: clip_jobs::ClipJobs,
    /// Plugins being made apart from the main loop: see `session/loading.rs`.
    loads: loading::Loads,
    /// The requests to plugins whose new state the session reads back
    /// after the plugins' next blocks: see `session/readback.rs`.
    readbacks: readback::Readbacks,
    /// The audio device and MIDI ports, watched for going and coming back.
    watch: watch::Watch,
    /// Edits that may yet be thrown away, and the sound file heard on its
    /// own: see `session/audition.rs`.
    audition: audition::Audition,
    /// The chord reading of the song: see `session/harmony.rs`.
    harmony: harmony::Harmony,
}

/// The rest of what [`Session::audio_use`] can change: the sound system
/// and the sample rate (0 for the device's own).
#[derive(Default)]
pub(crate) struct AudioChoice {
    pub backend: Option<String>,
    pub rate: Option<u32>,
}

impl Session {
    pub(crate) fn new(opts: &BackendOptions, registry: Registry, threads: Threads) -> Result<Self> {
        let (handle, stream) = start_engine(opts)?;
        let doc = Document::new(history::now());
        let mirror = Mirror::starting_at(doc.project.clone());
        let mut session = Self {
            doc,
            undo_file: Default::default(),
            safety_copies: Default::default(),
            engine: engine::EngineLink {
                handle,
                mirror,
                stream,
                threads: 0,
                machine: threads,
                sleep: true,
                quality: Quality::Full,
                backend: opts.clone(),
                watches: HashMap::new(),
            },
            host: device_host::DeviceHost::new(registry),
            sounds: Default::default(),
            clock: Default::default(),
            transport: Default::default(),
            play: Default::default(),
            rec: Default::default(),
            midi: Default::default(),
            writing: Default::default(),
            opened: Default::default(),
            places: Default::default(),
            files_watch: Default::default(),
            files_there: Default::default(),
            row_hashes: Default::default(),
            render_job: None,
            spans: Default::default(),
            freezes: Default::default(),
            clip_jobs: Default::default(),
            loads: Default::default(),
            readbacks: Default::default(),
            watch: Default::default(),
            audition: Default::default(),
            harmony: Default::default(),
        };
        session.sounds.audio.renders = crate::bake::scheduler::Scheduler::new(threads.bakes, 2);
        session.doc.warnings.extend(session.engine.stream.info.warning.clone());
        session.send_settings();
        session.send_transport();
        session.connect_midi();
        Ok(session)
    }

    /// A session of a test on `backend`, with the fixed threads of the
    /// tests ([`Threads::FIXED`]).
    #[cfg(test)]
    pub(crate) fn for_test(backend: paw_engine::backend::BackendChoice, registry: Registry) -> Self {
        let opts = BackendOptions { backend, ..BackendOptions::default() };
        Self::new(&opts, registry, Threads::FIXED).expect("a session of a test")
    }

    // Rendering to a file: session/render.rs.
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
        // xorshift32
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

impl Drop for Session {
    fn drop(&mut self) {
        // Finish the files of a take still being recorded, and make the
        // clips of those that close.
        self.stop();
        self.finish_takes_now();
    }
}

/// A name made of letters, digits, `-` and `_`, for use in a file name.
fn file_safe(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if safe.is_empty() {
        "part".into()
    } else {
        safe
    }
}

/// More threads than this are not started, whatever is asked for.
const MAX_THREADS: usize = 64;

/// How many threads the session works on. The program counts them on the
/// machine once at its start ([`Threads::of_the_machine`]). A test gives
/// fixed counts, so that what it checks does not change with the machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Threads {
    /// The threads of an engine when no number is asked for
    /// (`paw.opt.threads` is 0). 1 processes on the audio thread alone.
    pub engine: usize,
    /// The bakes of stretched and shifted clips that run on threads at once.
    pub bakes: usize,
}

impl Threads {
    /// One engine thread per core, counting cores and not the hardware
    /// threads on them, and no more than 16. One bake for each four
    /// hardware threads, and from 1 to 4.
    pub fn of_the_machine() -> Self {
        let usable = std::thread::available_parallelism().map_or(1, |n| n.get());
        Self {
            engine: physical_cores().unwrap_or(usable).min(usable).clamp(1, 16),
            bakes: (usable / 4).clamp(1, 4),
        }
    }

    /// The counts of the tests: more than one of each, so that the pool of
    /// the engine and two bakes at once are in what a test runs.
    #[cfg(test)]
    pub(crate) const FIXED: Self = Self { engine: 2, bakes: 2 };
}

/// How many cores the machine has, where the system says.
fn physical_cores() -> Option<usize> {
    let mut cores = std::collections::HashSet::new();
    for entry in std::fs::read_dir("/sys/devices/system/cpu").ok()?.flatten() {
        let topology = entry.path().join("topology");
        let read = |name: &str| std::fs::read_to_string(topology.join(name)).ok();
        if let (Some(package), Some(core)) = (read("physical_package_id"), read("core_id")) {
            cores.insert((package, core));
        }
    }
    (!cores.is_empty()).then_some(cores.len())
}

fn start_engine(opts: &BackendOptions) -> Result<(EngineHandle, Stream)> {
    if let Some(rate) = opts.sample_rate {
        check_sample_rate(rate)?;
    }
    if let Some(size) = opts.buffer_size
        && !(16..=16384).contains(&size)
    {
        bail!("a buffer of {size} frames is not supported: use 16 to 16384");
    }
    let opened = backend::open(opts)?;
    check_sample_rate(opened.sample_rate())?;
    let (engine, mut handle) = Engine::new(f64::from(opened.sample_rate()))?;
    let stream = opened.start(engine)?;
    if stream.is_stepped() {
        handle.set_patience(Patience::NoWait);
    }
    Ok((handle, stream))
}

/// Processing times per engine callback, in milliseconds.
#[derive(Clone, Copy, Debug, Serialize)]
pub(crate) struct BlockTimes {
    pub count: u64,
    pub mean: f64,
    pub max: f64,
    pub p50: f64,
    pub p99: f64,
    pub p999: f64,
    /// The time one callback of the average size may take in real time.
    pub budget: f64,
}

impl BlockTimes {
    pub(crate) fn new(s: &paw_engine::BlockSummary, sample_rate: u32) -> Self {
        let ms = |ns: f64| ns / 1e6;
        let per_call = |n: u64| if s.count > 0 { n as f64 / s.count as f64 } else { 0.0 };
        Self {
            count: s.count,
            mean: ms(per_call(s.total_ns)),
            max: ms(s.max_ns as f64),
            p50: ms(s.quantile_ns(0.5)),
            p99: ms(s.quantile_ns(0.99)),
            p999: ms(s.quantile_ns(0.999)),
            budget: per_call(s.frames) * 1000.0 / sample_rate.max(1) as f64,
        }
    }
}

/// [`BlockTimes`] as JSON.
fn block_json(s: &paw_engine::BlockSummary, sample_rate: u32) -> Value {
    serde_json::to_value(BlockTimes::new(s, sample_rate)).unwrap_or(Value::Null)
}

/// Where a parameter is in a device's list: by key, else by the device's
/// own id for it, else by its shown name (any case).
fn find_param(params: &[ParamInfo], name: &str) -> Option<usize> {
    params
        .iter()
        .position(|p| p.key == name)
        .or_else(|| params.iter().position(|p| !p.id.is_empty() && p.id == name))
        .or_else(|| params.iter().position(|p| p.name.eq_ignore_ascii_case(name)))
}

/// Sample rates an engine or a render can run at.
pub(crate) fn check_sample_rate(rate: u32) -> Result<()> {
    if !(8000..=384_000).contains(&rate) {
        bail!("a sample rate of {rate} Hz is not supported: use 8000 to 384000");
    }
    Ok(())
}

/// The silent blocks that an engine about to render offline plays first,
/// when it has plugins. Many plugins prepare in the background what a
/// change of settings needs (a delay line, an impulse response, samples),
/// and begin it in a block: when playing live it is there a moment later,
/// but an offline render would be over before they began.
pub(crate) const SETTLE_BLOCKS: usize = 5;

/// Play `blocks` blocks of the engine, with the transport as it is, and
/// throw the output away.
pub(crate) fn play_silence(engine: &mut Engine, blocks: usize) {
    let mut scratch = vec![0.0f32; 2 * paw_engine::MAX_BLOCK];
    let (left, right) = scratch.split_at_mut(paw_engine::MAX_BLOCK);
    for _ in 0..blocks {
        engine.process(left, right);
    }
}

/// A warp marker of an audio clip: moments of its file in seconds; in a
/// clip's view, with the `beat` it plays on.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "WarpMarker")]
pub(crate) struct WarpView {
    source: f64,
    target: f64,
    beat: f64,
}

/// Sound that a recording lost, where an audio clip plays it: seconds of
/// its file, and the beats of the song where the clip plays them.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "LostSound")]
pub(crate) struct LostView {
    pub(crate) start: f64,
    #[serde(rename = "end")]
    pub(crate) stop: f64,
    pub(crate) beat: f64,
    pub(crate) beat_end: f64,
}

/// `paw.api.clip_get(id)` and each entry of `clip_list`, without the notes.
/// MIDI clips have `note_count`, `control_count` and the stamps, which
/// change when the notes or controls do; audio clips have `file` and how
/// they play it, and `edits`, the number of edits. What does not apply to
/// its kind is left out.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "Clip")]
pub(crate) struct ClipView<'a> {
    id: Id,
    name: &'a str,
    start: f64,
    length: f64,
    muted: bool,
    #[schemars(extend("x-teal" = "ClipKind"))]
    kind: &'a str,
    part: Id,
    /// The take of the part's lane that the clip is on. A cue keeps the
    /// take of the clip that it was.
    #[serde(skip_serializing_if = "Option::is_none")]
    take: Option<crate::model::TakeId>,
    #[schemars(extend("x-teal" = "Meta"))]
    meta: &'a Map<String, Value>,
    #[serde(rename = "loop")]
    looped: bool,
    loop_start: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    loop_length: Option<f64>,
    /// The comp that a MIDI clip is a piece of.
    #[serde(skip_serializing_if = "Option::is_none")]
    comp: Option<Id>,
    /// The takes of a clip that has more than one: their names and which
    /// plays, without what they hold (`paw.api.clip_take`).
    #[serde(skip_serializing_if = "Option::is_none")]
    takes: Option<crate::model::takes::TakesView<'a>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cue: Option<bool>,
    // A MIDI clip's.
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'a Path>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offline: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    origin: Option<&'a Path>,
    #[serde(skip_serializing_if = "Option::is_none")]
    note_count: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    control_count: Option<usize>,
    /// Changes whenever the notes do (`model::Notes::stamp`).
    #[serde(skip_serializing_if = "Option::is_none")]
    stamp: Option<u64>,
    /// The same for the controller moves.
    #[serde(skip_serializing_if = "Option::is_none")]
    control_stamp: Option<u64>,
    /// A linked clip's link, and how many clips it has (`link_count` only
    /// from `clip_get`).
    #[serde(skip_serializing_if = "Option::is_none")]
    link: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    link_count: Option<usize>,
    /// A MIDI clip's modifiers, top to bottom (`model/modifiers.rs`).
    #[serde(skip_serializing_if = "Option::is_none")]
    modifiers: Option<&'a [crate::model::Modifier]>,
    // An audio clip's.
    #[serde(skip_serializing_if = "Option::is_none")]
    edits: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    file: Option<&'a Path>,
    #[serde(skip_serializing_if = "Option::is_none")]
    offset: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    gain: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fade_in: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    fade_out: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    timebase: Option<Timebase>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stretch: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pitch: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stretch_mode: Option<StretchMode>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_tempo: Option<f64>,
    // How its stretch stands (`Session::note_stretching`).
    #[serde(skip_serializing_if = "Option::is_none")]
    stretching: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    made: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    preview: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stale: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    bent: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    formants: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    warp: Option<Vec<WarpView>>,
    /// The sound that a recording lost, in the part of the file that the
    /// clip plays: silence is there.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) lost: Option<Vec<LostView>>,
    // A nest clip's: the subproject it places and what it plays of it.
    #[serde(skip_serializing_if = "Option::is_none")]
    nest: Option<crate::model::NestId>,
    #[serde(skip_serializing_if = "Option::is_none")]
    play: Option<NestPlay>,
}

/// A hash of a clip's controller moves, as a number Lua holds exactly.
fn control_stamp(controls: &[crate::model::Control]) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hash = std::collections::hash_map::DefaultHasher::new();
    for control in controls {
        control.start.to_bits().hash(&mut hash);
        control.value.to_bits().hash(&mut hash);
        control.key.hash(&mut hash);
        control.what.hash(&mut hash);
    }
    hash.finish() >> 11
}

fn clip_json<'a>(c: &'a Clip, part: Id, files: &file_check::FileCheck) -> ClipView<'a> {
    let mut v = ClipView {
        id: c.id,
        name: &c.name,
        start: c.start,
        length: c.length,
        muted: c.muted,
        kind: c.content.kind(),
        part,
        take: c.take,
        meta: &c.meta,
        looped: c.looped,
        loop_start: c.loop_start,
        loop_length: c.loop_length,
        comp: c.comp,
        takes: c.takes.as_deref().map(crate::model::takes::ClipTakes::view),
        cue: None,
        source: None,
        offline: None,
        origin: None,
        note_count: None,
        control_count: None,
        stamp: None,
        control_stamp: None,
        link: None,
        link_count: None,
        modifiers: None,
        edits: None,
        file: None,
        offset: None,
        gain: None,
        fade_in: None,
        fade_out: None,
        timebase: None,
        stretch: None,
        pitch: None,
        stretch_mode: None,
        source_tempo: None,
        stretching: None,
        made: None,
        preview: None,
        stale: None,
        bent: None,
        formants: None,
        warp: None,
        lost: None,
        nest: None,
        play: None,
    };
    match &c.content {
        ClipContent::Midi { notes, controls } => {
            if let Some(source) = &c.source {
                v.source = Some(source);
                if !files.is_file(source) {
                    v.offline = Some(true);
                }
            }
            v.origin = c.origin.as_deref();
            v.note_count = Some(notes.len());
            v.control_count = Some(controls.len());
            v.stamp = Some(notes.stamp());
            v.control_stamp = Some(control_stamp(controls));
            v.modifiers = Some(&c.stack.0);
        }
        ClipContent::Audio { file, offset, gain, edits } => {
            if !edits.is_empty() {
                v.edits = Some(edits.len());
            }
            // Its file is not there: the clip is silent until it is relinked.
            if !files.is_file(file) {
                v.offline = Some(true);
            }
            v.file = Some(file);
            v.offset = Some(*offset);
            v.gain = Some(*gain);
            v.fade_in = Some(c.fade_in);
            v.fade_out = Some(c.fade_out);
            v.timebase = Some(c.timebase.unwrap_or_default());
            v.stretch = Some(c.stretch.0);
            v.pitch = Some(c.pitch);
            v.stretch_mode = Some(c.stretch_mode);
            v.source_tempo = c.source_tempo;
        }
        ClipContent::Nest { nest, offset, play } => {
            v.nest = Some(*nest);
            v.offset = Some(*offset);
            v.play = Some(*play);
        }
        ClipContent::Custom(_) => {}
    }
    v
}
