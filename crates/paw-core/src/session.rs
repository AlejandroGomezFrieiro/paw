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
use paw_engine::{Engine, EngineHandle, Msg, ParamInfo, Patience, Pool, Quality, Registry, StripMeter};
use paw_proto::dirs::Dirs;
use paw_types::EventKind;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::history::History;
use crate::model::{
    Clip, ClipContent, Control, DeviceInst, Id, Lane, LaneState, Note, NoteAttr, Project, Target, Part,
};
use crate::sync::{Follow, LiveDevices, Mirror, ModelEvent, SyncCtx, SyncTarget, World};

use crate::document;
pub(crate) use document::{HeadFields, LineError, Lined, NodePatch, NodeView, ProjectGraphView, Routing, WireEnd};
#[cfg(test)]
pub(crate) use document::PartChange;
pub(crate) use document::{NestOpts, PartOpts, UndoTreeView};
pub(crate) use document::{CORE_CLIPS, CORE_STREAMS, Change, ClipKind, CoreClip, CoreStream, ClipLanePatch, ClipOpts, ClipPatch, CustomSet, DeviceFields, DevicePatch, Document, KindInfo, LanePatch, LaneView, PartListOpts, PartPatch, PartView, ProjectPatch, ProjectView, Settable, controls, notes, search, snap, written};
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
pub(crate) use roll_notes::{Chosen, ChosenNotes, Edited, Held, Lines, NoteAt, NoteRegion, NoteShape, NoteSpot, NoteValue, RollClip, RollPasteSpot, VoiceNote, inside_each, voice};
pub(crate) use roll_context::{ContextAsk, RollContext};
pub(crate) mod harmony;
pub(crate) use played::{Played, Trace};
pub(crate) use modifier_jobs::JobDone;
mod project;
pub(crate) use project::project_file_text;
pub(crate) use project::{ChangedFile, Generations, ProjectFileView, RecoveryNote, SafetyCopyListing, list_safety_copies, process_started, recovery_note, session_token};
pub(crate) use loading::OpenOpts;
mod parts;
mod device_view;
mod devices;
pub(crate) use device_view::{DeviceView, ParamNow, ParamView};
pub(crate) use devices::{DeviceQuery, DeviceType};
mod instruments;
pub(crate) use instruments::SilentNotes;
mod clips;
pub(crate) use clips::FoundNotes;
mod clip_view;
pub(crate) use clip_view::ClipView;
mod rows;
pub(crate) use rows::ArrangeRow;
mod automation;
mod modulation;
mod transport;
pub(crate) use transport::Transport;
mod recording;
pub(crate) use recording::{TakeClip, TakeFaults, TakeOwner, TakesToCopy, take_owners};
use recording::TakeRecord;
mod midi_in;
pub(crate) use midi_in::{FilterRule, MidiPortView, TransportChange, TransportPatch, TransportView};
pub(crate) use audition::PreviewView;
mod engine;
pub use engine::Threads;
pub(crate) use engine::{AudioDevices, ChainMeters, EngineView, short_device_name};
mod audition;
mod clipops;
mod snapshot;
pub(crate) use snapshot::{ClipSnapshot, DeviceSnapshot, PartSnapshot, table};
pub(crate) mod register;
pub(crate) use register::{Pieces, Range, Register, pieces_span};
mod clip_time;
mod take_peaks;
pub(crate) use clip_time::{ClipTime, EPS, Moved};
mod cut;
mod rearrange;
pub(crate) use rearrange::{Carry, PieceMoved};
mod ripple;
pub(crate) use ripple::{RippleMode, Timeline};
mod paste;
pub(crate) use paste::{LastPaste, PasteMove, PastePlace, Pasted, clip_shown, clip_under};
mod restore;
mod words;
pub(crate) use words::{Notice, amount, carried_words, general_number, say_pieces, taken};
pub(crate) use clipops::ClipEdits;
mod clip_jobs;
mod slices;
pub(crate) use slices::ClipSlices;
pub(crate) use clip_jobs::{ClipJobApplied, ClipJobAsked};
mod encode;
pub(crate) mod file_marks;
mod file_check;
mod files_watch;
pub(crate) use files_watch::{OwnFile, OwnWrites};
pub mod folder;
pub mod project_files;
mod undo_file;
mod safety_copies;
mod pack;
mod rescan;
pub(crate) use pack::PackPlan;
pub(crate) use safety_copies::BackupQueued;
pub(crate) use undo_file::UndoFileOpen;
mod keep;
pub(crate) mod cues;
mod loading;
mod preparing;
pub(crate) mod media;
mod midi_out;
mod promote;
mod readback;
mod param_bases;
mod editor_steps;
pub(crate) mod plugin_states;
#[cfg(test)]
pub(crate) mod fake_plugin;
#[cfg(test)]
mod graph_tests;
mod save;
mod export;
pub(crate) use export::{ExportOpts, Exported};
pub(crate) use save::{SaveOpts, Saved};
pub(crate) use promote::Promoted;
mod schedule;
mod upkeep;
mod deadline;
pub(crate) use document::{Detached, Place, Rendered, TakeData, TakesData, WrapOpts};
mod monitor;
mod statelanes;
mod stretching;
mod test_mark;
pub(crate) use test_mark::TestMark;
pub(crate) use stretching::BakeRow;
mod delivery;
pub(crate) mod dry_run;
pub(crate) use delivery::{Delivery, UserInput};
pub(crate) mod offline;
pub mod panic;
mod ports;
mod posts;
pub(crate) mod render;
pub(crate) use render::{Missing, RenderOpts};
pub(crate) mod tags;
mod undo;
mod diff;
mod step_words;
mod checkpoint;
pub(crate) use checkpoint::Checkpoint;
pub(crate) use undo::{AdjustStart, UndoDiff};
mod watch;
pub(crate) use watch::Lost;
mod write;
mod freezing;
pub(crate) use freezing::{FreezeState, RenderAsk, RenderBaked};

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
    Mute,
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
            "mute" => Self::Mute,
            other => bail!("cannot automate `{other}`: use volume, pan, mute, param, state, macro or send"),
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
    /// The project, its edits and its undo tree: see `document.rs`.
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
    /// The sound of the parts of the last render of a file, to name the
    /// parts that do not repeat: session/render/repeat.rs.
    repeats: render::Repeats,
    /// The measurements of the mix, whose threads ask the turn for their
    /// plugins: session/render/span.rs.
    spans: render::Spans,
    /// The bakes of freezes: session/freezing.rs.
    freezes: freezing::Freezes,
    /// The jobs of normalize and glue: session/clip_jobs.rs.
    clip_jobs: clip_jobs::ClipJobs,
    /// The portable copy being written: session/pack.rs.
    packs: pack::Packs,
    rescans: rescan::Rescans,
    /// Plugins being made apart from the main loop: see `session/loading.rs`.
    loads: loading::Loads,
    /// The requests to plugins whose new state the session reads back
    /// after the plugins' next blocks: see `session/readback.rs`.
    readbacks: readback::Readbacks,
    /// The values that the steps of each load of a plugin got before its
    /// first override of a parameter: see `session/param_bases.rs`.
    param_bases: param_bases::ParamBases,
    /// The open undo step of a plugin's window: see
    /// `session/editor_steps.rs`.
    editor: editor_steps::EditorSteps,
    /// The audio device and MIDI ports, watched for going and coming back.
    watch: watch::Watch,
    /// Edits that may yet be thrown away, and the sound file heard on its
    /// own: see `session/audition.rs`.
    audition: audition::Audition,
    /// The chord reading of the song: see `session/harmony.rs`.
    harmony: harmony::Harmony,
    /// Whether the action of an input of the user runs: see
    /// `session/delivery.rs`.
    user_action: delivery::UserAction,
    /// The open dry run, if any: see `session/dry_run.rs`.
    dry_run: dry_run::DryRun,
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
        let (handle, stream) = engine::start_engine(opts)?;
        let doc = Document::new(crate::clock::unix_seconds());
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
                strip_meter: StripMeter::Peak,
                backend: opts.clone(),
                watches: HashMap::new(),
            },
            host: device_host::DeviceHost::new(registry),
            sounds: sounds::Sounds::new(threads.bakes),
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
            repeats: Default::default(),
            spans: Default::default(),
            freezes: Default::default(),
            clip_jobs: Default::default(),
            packs: Default::default(),
            rescans: Default::default(),
            loads: Default::default(),
            readbacks: Default::default(),
            param_bases: Default::default(),
            editor: Default::default(),
            watch: Default::default(),
            audition: Default::default(),
            harmony: Default::default(),
            user_action: Default::default(),
            dry_run: Default::default(),
        };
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

}

impl Drop for Session {
    fn drop(&mut self) {
        // Finish the files of a take still being recorded, and make the
        // clips of those that close.
        self.stop();
        self.finish_takes_now();
    }
}

