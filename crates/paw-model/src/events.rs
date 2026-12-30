//! The events the kernel reports to Lua (`paw.api.events_take`, then
//! `paw.on`): each event's name and the shape of its payload, in one place.
//! tools/apidoc.lua reads this file and writes runtime/lua/paw/events/kernel.tl,
//! the payloads as Teal records and a typed descriptor for each event
//! (`paw.on(kernel.project_saved, function(p: kernel.Saved) ... end)`).
//!
//! For apidoc: a payload is a `pub struct` here, its fields are its
//! record's fields (Rust types: text, numbers, `Option`, `Vec`, pairs, and
//! the structs here), and its `///` comment is the record's. A variant
//! whose payload is a table that another record of runtime/lua/paw/types.tl
//! describes holds a `Value`, and a `/// @type types.Name` line names that
//! record.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::rearrange::Piece;
use crate::model::scope::ScopeKind;
use crate::model::{Id, ScopeLevel};

/// A change event as it waits for Lua: the event, whether it comes from
/// a state that undo or redo put back, or from no edit at all, such as a
/// device that finished its load (`restored` in its payload), and whether
/// the action of an input of the user made it (`user`).
#[derive(Debug, Clone)]
pub struct ModelEvent {
    pub event: KernelEvent,
    pub restored: bool,
    pub user: bool,
}

impl From<KernelEvent> for ModelEvent {
    fn from(event: KernelEvent) -> ModelEvent {
        ModelEvent { event, restored: false, user: false }
    }
}

/// No more than that the event happened.
#[derive(Debug, Clone, Serialize)]
pub struct Nothing {}

/// A part, by its id.
#[derive(Debug, Clone, Serialize)]
pub struct PartId {
    pub id: Id,
}

/// The parts in their new order, by id.
#[derive(Debug, Clone, Serialize)]
pub struct Order {
    pub order: Vec<Id>,
}

/// A clip, a lane or a device, and the part it is on (a device that is
/// gone, and some changes of a device, have no `part`). A MIDI clip also
/// has the `stamp` of its notes, as `clip_get` gives it: a listener can
/// tell that the notes did not change without asking for the clip.
#[derive(Debug, Clone, Serialize)]
pub struct Item {
    pub id: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stamp: Option<u64>,
}

impl Item {
    /// A device or a lane (no stamp) on `part`.
    pub fn on(id: Id, part: Option<Id>) -> Item {
        Item { id, part, stamp: None }
    }
}

/// A part that changed, and the names of its fields that changed, as
/// `part_get` names them (`{ "mute" }`, `{ "clips" }`). The output and the
/// sends of a part change with the graph of the part they go to, and each
/// part changes then.
#[derive(Debug, Clone, Serialize)]
pub struct PartChange {
    pub id: Id,
    /// @type {string}
    pub fields: Vec<&'static str>,
    /// The nodes of its part graph that changed, came or went (`node_get`).
    /// @type {integer}
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<Id>,
}

/// The part whose queue of clips to launch changed.
#[derive(Debug, Clone, Serialize)]
pub struct Cue {
    pub part: Id,
}

/// A device that finished loading, its part and its name.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceReady {
    pub id: Id,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
    pub name: String,
    /// How many devices still wait or load after this one.
    pub left: usize,
}

/// Loads that ended with no answer: their devices went, or the engine
/// started again.
#[derive(Debug, Clone, Serialize)]
pub struct LoadsDropped {
    /// How many devices still wait or load.
    pub left: usize,
}

/// A device that stopped (`reason`; `loading` when it never started) or
/// that gave values it should not (`device.invalid`, no reason).
#[derive(Debug, Clone, Serialize)]
pub struct DeviceTrouble {
    pub device: Id,
    pub part: Id,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "crate::model::serde_util::is_default")]
    pub loading: bool,
    /// Why a load failed, as a kind with its fields; nil for a device that
    /// stopped after it ran.
    /// @type types.LoadCause
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cause: Option<paw_types::load::LoadCause>,
    /// How many devices still wait or load after this one; nil for a
    /// device that stopped after it ran.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub left: Option<usize>,
}

/// A running device that took on a state given to it (a snapshot, a
/// preset, an undo step, a state lane), its part, its name, and the
/// number of that state among those given to it since it was made.
#[derive(Debug, Clone, Serialize)]
pub struct StateApplied {
    pub device: Id,
    pub part: Id,
    pub name: String,
    pub seq: u64,
}

/// A parameter moved by the host (`from = "host"`) or in the plugin's own
/// window (`from = "editor"`, with its `value`): its key, and the
/// device's own id for it.
#[derive(Debug, Clone, Serialize)]
pub struct ParamTouched {
    pub device: Id,
    pub param: String,
    pub id: String,
    pub from: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub value: Option<f64>,
}

/// Where the transport is, in beats.
#[derive(Debug, Clone, Serialize)]
pub struct Position {
    pub position: f64,
}

/// Where play starts, in beats, and the beats counted in before it.
#[derive(Debug, Clone, Serialize)]
pub struct Play {
    pub position: f64,
    pub count_in: f64,
}

/// A take that starts: where, its number, the folder its files go in,
/// how fast they grow and the free space there, in bytes, and the files.
#[derive(Debug, Clone, Serialize)]
pub struct Record {
    pub position: f64,
    pub take: u32,
    pub dir: PathBuf,
    pub bytes_per_second: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub free: Option<u64>,
    pub files: Vec<PathBuf>,
}

/// A take that is done: its clips are in the project.
#[derive(Debug, Clone, Serialize)]
pub struct Recorded {
    pub take: u32,
}

/// The input of a part that a take records began to lose sound, because
/// the disk falls behind: the take, the part, and the seconds lost so far.
#[derive(Debug, Clone, Serialize)]
pub struct Lost {
    pub take: u32,
    pub part: Id,
    pub seconds: f64,
}

/// A pass of automation that ended: the part, the control (`volume`,
/// `pan`, `mute`, or the name of the lane), the mode that wrote it
/// (`touch`, `latch` or `write`), the beats of its first and last point in
/// the time of the part, the count of points that it wrote, and the blocks
/// that place the part in the song (empty for a part of the song).
#[derive(Debug, Clone, Serialize)]
pub struct AutomationPass {
    pub part: Id,
    pub control: String,
    pub mode: String,
    pub from: f64,
    pub to: f64,
    pub points: u32,
    pub path: Vec<Id>,
}

/// The audio device that went away, why, whether a take was being
/// recorded, and whether paw tries to open it again by itself.
#[derive(Debug, Clone, Serialize)]
pub struct AudioLost {
    pub device: String,
    pub reason: String,
    pub recording: bool,
    pub auto: bool,
}

/// The audio device that is back, and the engine that runs on it now.
#[derive(Debug, Clone, Serialize)]
pub struct AudioRestored {
    pub device: String,
    /// @type types.EngineInfo
    pub engine: Value,
}

/// A MIDI port that went away or came back, and the parts (by name) that
/// take their MIDI from it.
#[derive(Debug, Clone, Serialize)]
pub struct MidiPort {
    pub port: String,
    pub parts: Vec<String>,
}

/// A part or a part's chain whose files were copied into the project
/// (`origin`, where they were).
#[derive(Debug, Clone, Serialize)]
pub struct PartCopied {
    pub part: Id,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<PathBuf>,
}

/// A clip whose file was copied into the project (`origin`, where it was).
#[derive(Debug, Clone, Serialize)]
pub struct ClipCopied {
    pub clip: Id,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<PathBuf>,
}

/// A subproject that referred to a project folder and is now the
/// project's own copy (`origin`, the folder).
#[derive(Debug, Clone, Serialize)]
pub struct NestCopied {
    pub nest: u64,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin: Option<PathBuf>,
}

/// How far a render is (`fraction`, 0 to 1), what it does now, and the
/// seconds since it started.
#[derive(Debug, Clone, Serialize)]
pub struct RenderProgress {
    pub path: PathBuf,
    pub fraction: f64,
    pub stage: String,
    pub seconds: f64,
}

/// How far a pack is (`paw.api.project_pack`): what it does now, and
/// the files and bytes copied of all that it copies.
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct PackProgress {
    /// The destination folder.
    pub path: PathBuf,
    /// @type types.PackStage
    pub stage: PackStage,
    pub files: usize,
    pub of_files: usize,
    pub bytes: u64,
    pub of_bytes: u64,
}

/// How far a scan of the plugin files is (`paw.api.plugins_rescan`):
/// the files that it read of the files that it reads.
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct RescanProgress {
    /// The name that the scan matches, or nil for every file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    pub files: usize,
    pub of_files: usize,
}

/// A scan of the plugin files that ended (`paw.api.plugins_rescan`):
/// the plugins are registered again.
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct Rescanned {
    /// The name that the scan matched, or nil for every file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Notes on the files that paw cannot use.
    pub notes: Vec<String>,
}

/// What a pack does now.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PackStage {
    /// It copies the sound files into the staged folder.
    Copying,
    /// It writes the files of the project into the staged folder.
    Writing,
    /// It opens the staged folder again and checks it.
    Checking,
}

/// How a pack ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PackState {
    /// The destination folder holds the checked copy.
    Done,
    /// Nothing is at the destination: `error` says why.
    Failed,
    /// `Esc` or `paw.api.project_pack_cancel` stopped it: nothing is at
    /// the destination.
    Cancelled,
}

/// A pack that ended (`paw.api.project_pack`). The open project, its
/// undo history and its folder are as they were in each case. `missing`
/// holds the files that the copy still names outside its folder, because
/// they are not there: a copy with missing files is not complete.
/// `left_out` names the parts that the copy does not hold, because the
/// project was opened without them.
#[derive(Debug, Clone, Serialize, schemars::JsonSchema)]
pub struct PackEnded {
    /// The destination folder.
    pub path: PathBuf,
    /// @type types.PackState
    pub state: PackState,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The sound files copied, and their bytes.
    pub files: usize,
    pub bytes: u64,
    pub missing: Vec<PathBuf>,
    pub left_out: Vec<String>,
}

/// A safety copy that could not be written: its file, and why. The copies
/// before it are as they were. Sent once, until a copy is written again.
#[derive(Debug, Clone, Serialize)]
pub struct SafetyCopyFailed {
    pub file: PathBuf,
    pub error: String,
}

/// How much paw is baking (stretches, and later other bakes): the bakes
/// being made, waiting and held until the first edit, and how far the
/// running ones are together (`fraction`, 0 to 1). Sent at most 4 times a
/// second, and once when all are done (`running` and `waiting` 0).
#[derive(Debug, Clone, Copy, Serialize)]
pub struct BakeProgress {
    pub running: usize,
    pub waiting: usize,
    pub held: usize,
    pub fraction: f64,
}

/// The bake of a render that ended (a freeze, `paw.api.bake_render`): the
/// input key of its job, and its file in the media folder, or why it
/// failed.
#[derive(Debug, Clone, Serialize)]
pub struct BakeRendered {
    pub key: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// A job on audio clips whose work ended (`paw.api.clip_normalize`,
/// `paw.api.clip_glue`): `paw.api.clip_job_apply` lands its result.
#[derive(Debug, Clone, Serialize)]
pub struct ClipJobEnded {
    pub job: u64,
    /// @type types.ClipJobKind
    pub kind: ClipJobKind,
}

/// What a job does with its clips.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ClipJobKind {
    Normalize,
    Glue,
}

/// A render that stopped: its file, and why when it failed. `needs` names
/// each need that failed when they stopped the render before it played.
#[derive(Debug, Clone, Serialize)]
pub struct RenderEnd {
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<NeedFailed>,
}

/// A need of a render that failed: a device that did not load, or a sound
/// that is not ready. `what` names it in words, and `part`, `device` or
/// `file` is where it is.
#[derive(Debug, Clone, Serialize)]
pub struct NeedFailed {
    pub what: String,
    pub why: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<PathBuf>,
    /// The device plays, without some of its files.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub plays: bool,
}

/// A project that was opened, from `path` (none for a new one).
#[derive(Debug, Clone, Serialize)]
pub struct Loaded {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
}

/// A project that was saved to `path`; saved as a folder, the files
/// written, the files put in `unused/`, the files moved (`{ from, to }`), and
/// the files written over that had changed outside paw.
#[derive(Debug, Clone, Serialize)]
pub struct Saved {
    pub path: PathBuf,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub written: Option<Vec<PathBuf>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unused: Option<Vec<PathBuf>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved: Option<Vec<(PathBuf, PathBuf)>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub over: Option<Vec<PathBuf>>,
}

/// The sound files a project names that are not where it says, and how
/// many were found elsewhere.
#[derive(Debug, Clone, Serialize)]
pub struct MediaMissing {
    pub files: Vec<PathBuf>,
    pub found: usize,
}

/// A program started with `proc_spawn` that has output to read, by its id.
#[derive(Debug, Clone, Serialize)]
pub struct ProcOutput {
    pub id: u64,
}

/// The files of the project that changed outside paw: paths in its
/// folder, or full paths outside it.
#[derive(Debug, Clone, Serialize)]
pub struct FilesChanged {
    pub paths: Vec<PathBuf>,
}

/// An event of the mouse of a seat, as the terminal sent it: what
/// happened (`down`, `up`, `drag`, `move`, `scroll_up` and the other
/// scrolls), the button, the cell and the held modifiers. A listener
/// hears each one, also when the kernel took it.
#[derive(Debug, Clone, Serialize)]
pub struct MouseHeard {
    pub seat: u64,
    pub kind: String,
    pub button: String,
    pub x: u32,
    pub y: u32,
    pub mods: String,
}

impl MouseHeard {
    /// The name of the event.
    pub const NAME: &str = "mouse";
}

/// The cursor of the window `window` of a surface of a seat went to the
/// box `id`: one event for each window in a turn, with where it went last.
#[derive(Debug, Clone, Serialize)]
pub struct SurfaceCursor {
    pub seat: u64,
    pub window: u64,
    pub id: u64,
}

impl SurfaceCursor {
    /// The name of the event.
    pub const NAME: &str = "surface.cursor";
}

/// The lines of a text buffer changed in the kernel, by an edit key, an
/// undo or a redo: the count of changes of the text (`tick`) now.
#[derive(Debug, Clone, Serialize)]
pub struct TextbufChanged {
    pub tick: u64,
}

impl TextbufChanged {
    /// The name of the event.
    pub const NAME: &str = "textbuf.changed";
}

/// The edit cursor of a seat moved: where it is now. A seat other than
/// the one of the turn moved its cursor in a turn of its own.
#[derive(Debug, Clone, Serialize)]
pub struct CursorMoved {
    pub seat: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
    pub beat: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lane: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub take: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<Id>,
}

/// A window of a view of a seat scrolled: `left` along its columns (a
/// beat, or a column of the view) and `top` along its rows. `window` is 0
/// for a view that no window shows.
#[derive(Debug, Clone, Serialize)]
pub struct ViewScrolled {
    pub seat: u64,
    pub window: u64,
    pub view: String,
    pub left: f64,
    pub top: i64,
}

/// An option of Lua that the kernel keeps got a different value from a
/// key that the kernel ran: the same payload as the `option.changed` that
/// Lua sends. The horizontal zoom (`zoom`) is the only such option.
#[derive(Debug, Clone, Serialize)]
pub struct OptionChanged {
    pub name: String,
    pub value: f64,
    pub old: f64,
}

impl OptionChanged {
    /// The name of the option of the horizontal zoom.
    pub const ZOOM: &'static str = "zoom";

    /// The horizontal zoom of a seat went from `old` to `value` columns
    /// of each beat.
    pub fn zoom(value: f64, old: f64) -> Self {
        Self { name: Self::ZOOM.to_owned(), value, old }
    }
}

/// The open set of the selection of a seat changed, or closed: the
/// window or the clip of an editor that holds it, its view, its family
/// (`ranges` or `objects`, none when it closed) and its number of members
/// (0 when it closed). `paw.selection.get()` gives the members.
#[derive(Debug, Clone, Serialize)]
pub struct SelectionChanged {
    pub seat: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clip: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub view: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub family: Option<String>,
    pub count: u32,
}

/// The mode of the keymap of a seat changed: the mode now and the mode
/// before. The kernel gives the changes of the keys of visual mode that it
/// takes in the arrange view, at the end of the turn; Lua sends its own
/// changes at once (`paw.keymap.mode_changed`).
#[derive(Debug, Clone, Serialize)]
pub struct ModeChanged {
    pub seat: u64,
    /// @type types.Mode
    pub mode: Mode,
    /// @type types.Mode
    pub old: Mode,
    /// What the change did to an insert. Only Lua changes an insert, so
    /// the kernel gives none.
    /// @type types.InsertEdge
    #[serde(skip_serializing_if = "Option::is_none")]
    pub insert: Option<InsertEdge>,
}

/// A mode of the keymap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
pub enum Mode {
    /// Normal mode.
    #[serde(rename = "n")]
    Normal,
    /// Visual mode: a selection is open.
    #[serde(rename = "x", alias = "v")]
    Visual,
    /// An operator waits for a motion.
    #[serde(rename = "o")]
    Operator,
    /// Insert mode.
    #[serde(rename = "i")]
    Insert,
    /// A prompt has the keyboard.
    #[serde(rename = "c")]
    Prompt,
}

/// What a change of the mode did to an insert: it began or ended, or a
/// prompt that opened from insert mode held it, or closed and resumed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum InsertEdge {
    Begin,
    End,
    Hold,
    Resume,
}

/// A window of a seat shows another scope (`paw.scope`), or the whole
/// song. `levels` is the scope stack of the window, outermost first, and
/// empty for the song. `group` is the innermost level of kind group, if any.
#[derive(Debug, Clone, Serialize)]
pub struct ScopeChanged {
    pub seat: u64,
    pub window: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<Id>,
    /// @type {types.ScopeLevel}
    pub levels: Vec<ScopeLevel>,
}

impl ScopeChanged {
    /// The scope `levels` of `window` of `seat`, with no group named yet.
    pub fn of(seat: u64, window: u64, levels: Vec<ScopeLevel>) -> Self {
        Self { seat, window, group: None, levels }
    }

    /// Name in `group` the innermost level of kind group whose part
    /// `exists`: a group that is gone is left out, as `paw.scope` does.
    pub fn find_group(&mut self, exists: impl Fn(Id) -> bool) {
        self.group = self
            .levels
            .iter()
            .rev()
            .filter(|level| level.kind == ScopeKind::Group)
            .filter_map(|level| level.id)
            .find(|&id| exists(id));
    }
}

/// A stretch of time went from a timeline or came into it, and what
/// followed moved (`paw.opt.ripple`, `:d!`). Each thing at or after `from`
/// moved by `by` beats; when `by` is below 0, the time from `from + by` to
/// `from` went. With `part`, the clips and lanes of that part moved, in
/// the beats of the part. Without it, the marks, the regions and the tempo
/// changes of the timeline moved: the song's, or with `nest` the
/// subproject's. An extension moves the data that it keeps in time with
/// it. The edit emits the event at once, and the events of the clips
/// that it moved come later, from the sync of the items when the events
/// are taken: a listener of the clips knows of the ripple when it sees
/// them.
#[derive(Debug, Clone, Serialize)]
pub struct Rippled {
    pub from: f64,
    pub by: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nest: Option<u64>,
}

/// A rearrange replaced the time from `from` to `to` of a timeline with
/// the `pieces` of the old time, in a row from `from`
/// (`paw.time.rearrange`). The time after `to` moved by the change of
/// length. Without `nest` the timeline is the song, else the subproject
/// `nest`. The kernel moved the clips and the lanes of each part of the
/// timeline, and with the carry `all` its marks, regions, key changes and
/// tempo map. An extension moves the data that it keeps in time in the
/// same way. As with `edit.ripple`, the events of the clips that moved
/// come later in the delivery.
#[derive(Debug, Clone, Serialize)]
pub struct Rearranged {
    pub from: f64,
    pub to: f64,
    /// @type {types.RearrangePiece}
    pub pieces: Vec<Piece>,
    /// The parts that moved, when it is not each part of the timeline.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parts: Option<Vec<Id>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nest: Option<u64>,
}

/// Each event of the kernel, by its name, with its payload.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "name", content = "payload")]
pub enum KernelEvent {
    /// Anything that a view shows changed: draw again.
    #[serde(rename = "changed")]
    Changed(Nothing),
    #[serde(rename = "project.changed")]
    ProjectChanged(Nothing),
    #[serde(rename = "project.loaded")]
    ProjectLoaded(Loaded),
    #[serde(rename = "project.saved")]
    ProjectSaved(Saved),
    #[serde(rename = "part.added")]
    PartAdded(PartId),
    #[serde(rename = "part.changed")]
    PartChanged(PartChange),
    #[serde(rename = "part.removed")]
    PartRemoved(PartId),
    #[serde(rename = "part.moved")]
    PartMoved(Order),
    #[serde(rename = "part.copied")]
    PartCopied(PartCopied),
    #[serde(rename = "chain.copied")]
    ChainCopied(PartCopied),
    #[serde(rename = "clip.added")]
    ClipAdded(Item),
    #[serde(rename = "clip.changed")]
    ClipChanged(Item),
    #[serde(rename = "clip.removed")]
    ClipRemoved(Item),
    #[serde(rename = "clip.copied")]
    ClipCopied(ClipCopied),
    #[serde(rename = "nest.copied")]
    NestCopied(NestCopied),
    #[serde(rename = "lane.added")]
    LaneAdded(Item),
    #[serde(rename = "lane.changed")]
    LaneChanged(Item),
    #[serde(rename = "lane.removed")]
    LaneRemoved(Item),
    #[serde(rename = "cue.changed")]
    CueChanged(Cue),
    #[serde(rename = "edit.ripple")]
    Rippled(Rippled),
    #[serde(rename = "edit.rearrange")]
    Rearranged(Rearranged),
    #[serde(rename = "device.added")]
    DeviceAdded(Item),
    #[serde(rename = "device.changed")]
    DeviceChanged(Item),
    #[serde(rename = "device.removed")]
    DeviceRemoved(Item),
    #[serde(rename = "device.ready")]
    DeviceReady(DeviceReady),
    #[serde(rename = "device.stopped")]
    DeviceStopped(DeviceTrouble),
    #[serde(rename = "device.loads_dropped")]
    DeviceLoadsDropped(LoadsDropped),
    #[serde(rename = "device.invalid")]
    DeviceInvalid(DeviceTrouble),
    #[serde(rename = "device.state_applied")]
    DeviceStateApplied(StateApplied),
    #[serde(rename = "param.touched")]
    ParamTouched(ParamTouched),
    #[serde(rename = "transport.changed")]
    TransportChanged(Nothing),
    #[serde(rename = "transport.play")]
    TransportPlay(Play),
    #[serde(rename = "transport.stop")]
    TransportStop(Position),
    #[serde(rename = "transport.seek")]
    TransportSeek(Position),
    #[serde(rename = "transport.record")]
    TransportRecord(Record),
    #[serde(rename = "transport.recorded")]
    TransportRecorded(Recorded),
    #[serde(rename = "transport.lost")]
    TransportLost(Lost),
    #[serde(rename = "automation.pass")]
    AutomationPass(AutomationPass),
    /// @type types.MidiEvent
    #[serde(rename = "midi.in")]
    MidiIn(Value),
    #[serde(rename = "midi.lost")]
    MidiLost(MidiPort),
    #[serde(rename = "midi.returned")]
    MidiReturned(MidiPort),
    /// @type types.EngineInfo
    #[serde(rename = "engine.started")]
    EngineStarted(Value),
    #[serde(rename = "audio.lost")]
    AudioLost(AudioLost),
    #[serde(rename = "audio.restored")]
    AudioRestored(AudioRestored),
    #[serde(rename = "render.progress")]
    RenderProgress(RenderProgress),
    /// @type types.RenderResult
    #[serde(rename = "render.done")]
    RenderDone(Value),
    #[serde(rename = "render.failed")]
    RenderFailed(RenderEnd),
    #[serde(rename = "render.cancelled")]
    RenderCancelled(RenderEnd),
    /// The render of the session ended its work, of any kind (a file, a
    /// freeze, a glue of clips, also one that stopped), and takes the next.
    #[serde(rename = "render.free")]
    RenderFree(Nothing),
    #[serde(rename = "project.pack_progress")]
    PackProgress(PackProgress),
    #[serde(rename = "project.packed")]
    PackEnded(PackEnded),
    #[serde(rename = "plugins.rescan_progress")]
    RescanProgress(RescanProgress),
    #[serde(rename = "plugins.rescanned")]
    Rescanned(Rescanned),
    #[serde(rename = "safety_copy.failed")]
    SafetyCopyFailed(SafetyCopyFailed),
    #[serde(rename = "bake.progress")]
    BakeProgress(BakeProgress),
    #[serde(rename = "bake.rendered")]
    BakeRendered(BakeRendered),
    #[serde(rename = "clip.job")]
    ClipJobEnded(ClipJobEnded),
    #[serde(rename = "media.missing")]
    MediaMissing(MediaMissing),
    #[serde(rename = "proc.output")]
    ProcOutput(ProcOutput),
    #[serde(rename = "files.changed")]
    FilesChanged(FilesChanged),
    #[serde(rename = "cursor.moved")]
    CursorMoved(CursorMoved),
    #[serde(rename = "view.scrolled")]
    ViewScrolled(ViewScrolled),
    #[serde(rename = "selection.changed")]
    SelectionChanged(SelectionChanged),
    #[serde(rename = "option.changed")]
    OptionChanged(OptionChanged),
    #[serde(rename = "scope.changed")]
    ScopeChanged(ScopeChanged),
    #[serde(rename = "mode.changed")]
    ModeChanged(ModeChanged),
    #[serde(rename = "mouse")]
    Mouse(MouseHeard),
    #[serde(rename = "surface.cursor")]
    SurfaceCursor(SurfaceCursor),
    #[serde(rename = "textbuf.changed")]
    TextbufChanged(TextbufChanged),
}

/// The value of a column of the change list (`paw.api.events_take`) that
/// has no id, part or stamp. It is not 0, because 0 is the id of the
/// master: a device of the master has part 0.
pub const NO_ITEM: i64 = -1;

impl KernelEvent {
    /// The event that says a view should draw again.
    pub fn changed() -> KernelEvent {
        KernelEvent::Changed(Nothing {})
    }

    /// The name and the item of an event of a clip, a lane or a device.
    /// The change list gives these in its columns, with no payload: an edit
    /// of many clips makes no table for each clip. The names are the serde
    /// names of the variants. The match names each variant, so that a new
    /// variant is a compile error here until it says if it is an item.
    pub fn item(&self) -> Option<(&'static str, &Item)> {
        use KernelEvent as E;
        Some(match self {
            E::ClipAdded(item) => ("clip.added", item),
            E::ClipChanged(item) => ("clip.changed", item),
            E::ClipRemoved(item) => ("clip.removed", item),
            E::LaneAdded(item) => ("lane.added", item),
            E::LaneChanged(item) => ("lane.changed", item),
            E::LaneRemoved(item) => ("lane.removed", item),
            E::DeviceAdded(item) => ("device.added", item),
            E::DeviceChanged(item) => ("device.changed", item),
            E::DeviceRemoved(item) => ("device.removed", item),
            E::Changed(_) | E::ProjectChanged(_) | E::ProjectLoaded(_) | E::ProjectSaved(_) | E::PartAdded(_) |
            E::PartChanged(_) | E::PartRemoved(_) | E::PartMoved(_) | E::PartCopied(_) | E::ChainCopied(_) |
            E::ClipCopied(_) | E::NestCopied(_) | E::CueChanged(_) | E::Rippled(_) | E::Rearranged(_) | E::DeviceReady(_) | E::DeviceStopped(_) | E::DeviceLoadsDropped(_) |
            E::DeviceInvalid(_) | E::DeviceStateApplied(_) | E::ParamTouched(_) | E::TransportChanged(_) |
            E::TransportPlay(_) | E::TransportStop(_) | E::TransportSeek(_) | E::TransportRecord(_) |
            E::TransportRecorded(_) | E::TransportLost(_) | E::AutomationPass(_) | E::MidiIn(_) | E::MidiLost(_) | E::MidiReturned(_) | E::EngineStarted(_) |
            E::AudioLost(_) | E::AudioRestored(_) | E::RenderProgress(_) | E::RenderDone(_) | E::RenderFailed(_) |
            E::RenderCancelled(_) | E::RenderFree(_) | E::PackProgress(_) | E::PackEnded(_) | E::RescanProgress(_) | E::Rescanned(_) | E::SafetyCopyFailed(_) | E::BakeProgress(_) | E::BakeRendered(_) | E::ClipJobEnded(_) | E::MediaMissing(_) |
            E::ProcOutput(_) | E::FilesChanged(_) | E::CursorMoved(_) | E::ViewScrolled(_) | E::ScopeChanged(_) | E::SelectionChanged(_) |
            E::OptionChanged(_) | E::ModeChanged(_) | E::Mouse(_) | E::SurfaceCursor(_) | E::TextbufChanged(_) => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_an_item_event_is_its_serde_name() {
        let item = || Item { id: 7, part: Some(3), stamp: Some(11) };
        let events = [
            KernelEvent::ClipAdded(item()),
            KernelEvent::ClipChanged(item()),
            KernelEvent::ClipRemoved(item()),
            KernelEvent::LaneAdded(item()),
            KernelEvent::LaneChanged(item()),
            KernelEvent::LaneRemoved(item()),
            KernelEvent::DeviceAdded(item()),
            KernelEvent::DeviceChanged(item()),
            KernelEvent::DeviceRemoved(item()),
        ];
        for event in events {
            let serde = serde_json::to_value(&event).expect("an event serializes");
            let (name, _) = event.item().expect("an item event");
            assert_eq!(serde["name"], name);
        }
        assert!(KernelEvent::changed().item().is_none());
    }
}
