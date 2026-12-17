//! The answers of the kernel side (`tools/mcp.lua`) and of the kernel calls
//! that the server makes, as types. Each tool reads its answer into its type
//! before it writes the text, so an answer that lost a field is an error
//! that names the field, not a 0 or an empty name in the text.
//!
//! A field that the kernel side can leave out is an `Option`, and its doc
//! comment tells what the absence means. Every other field is required.

use std::fmt;
use std::marker::PhantomData;
use std::ops::Deref;

use serde::de::{self, DeserializeOwned, Deserializer, MapAccess, SeqAccess, Visitor};
use serde::Deserialize;
use serde_json::Value;

use crate::tools::ToolError;

/// The answer of one tool of the kernel side, as it came.
#[derive(Debug, Clone)]
pub(crate) struct Answer {
    /// The tool of the kernel side that gave it.
    pub tool: &'static str,
    pub value: Value,
}

impl Answer {
    /// The answer as `T`, or an error that names the tool and the field.
    pub(crate) fn read<T: DeserializeOwned>(&self) -> Result<T, ToolError> {
        T::deserialize(&self.value).map_err(|err| {
            ToolError(format!(
                "the kernel's answer to `{}` is not what paw-mcp reads ({err}); paw and paw-mcp may be of different versions",
                self.tool
            ))
        })
    }
}

/// A list of the kernel side. Lua sends an empty table as `{}`, so an empty
/// object is an empty list too.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct List<T>(Vec<T>);

impl<T> Default for List<T> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<T> Deref for List<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        &self.0
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for List<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ListVisitor<T>(PhantomData<T>);

        impl<'de, T: Deserialize<'de>> Visitor<'de> for ListVisitor<T> {
            type Value = List<T>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a list")
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<List<T>, A::Error> {
                let mut items = Vec::with_capacity(seq.size_hint().unwrap_or(0));
                while let Some(item) = seq.next_element()? {
                    items.push(item);
                }
                Ok(List(items))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<List<T>, A::Error> {
                match map.next_key::<de::IgnoredAny>()? {
                    None => Ok(List::default()),
                    Some(_) => Err(de::Error::invalid_type(de::Unexpected::Map, &self)),
                }
            }
        }

        deserializer.deserialize_any(ListVisitor(PhantomData))
    }
}

/// How important a message of paw is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Level {
    Debug,
    Info,
    Warn,
    Error,
}

impl Level {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Info => "info",
            Self::Warn => "warn",
            Self::Error => "error",
        }
    }
}

/// A message that paw said while a tool ran.
#[derive(Debug, Deserialize)]
pub(crate) struct Message {
    pub level: Level,
    pub text: String,
}

/// What each answer carries besides its own fields.
#[derive(Debug, Deserialize)]
pub(crate) struct Said {
    pub messages: List<Message>,
}

/// `paw.api.transport_get`, the part of it that the text shows.
#[derive(Debug, Deserialize)]
#[expect(clippy::struct_excessive_bools, reason = "the fields are the transport as the kernel gives it")]
pub(crate) struct Transport {
    pub playing: bool,
    pub position: f64,
    pub loop_enabled: bool,
    pub loop_start: f64,
    pub loop_end: f64,
    pub metronome: bool,
    pub recording: bool,
}

/// A change of the time signature, from `beat` on.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct SigChange {
    pub beat: f64,
    pub num: u32,
    pub den: u32,
}

/// The time signatures of a project: what `bar.beat` positions depend on.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Signatures {
    pub sig_num: u32,
    pub sig_den: u32,
    pub sig_changes: List<SigChange>,
}

/// A change of the tempo, from `beat` on.
#[derive(Debug, Deserialize)]
pub(crate) struct TempoChange {
    pub beat: f64,
    pub bpm: f64,
    pub ramp: bool,
}

/// The settings of a project, as the first line of its text gives them.
#[derive(Debug, Deserialize)]
pub(crate) struct ProjectHeader {
    pub name: String,
    /// The project folder; `None` before the first save.
    pub path: Option<String>,
    pub modified: bool,
    pub tempo: f64,
    /// The key of the song; `None` when none is set.
    pub key: Option<String>,
    pub length: f64,
    pub tempo_ramp: bool,
    pub tempo_changes: List<TempoChange>,
    #[serde(flatten)]
    pub signatures: Signatures,
}

/// A key change of the song.
#[derive(Debug, Deserialize)]
pub(crate) struct KeyChange {
    pub beat: f64,
    pub key: String,
}

/// The whole project: `project_view` of the kernel side.
#[derive(Debug, Deserialize)]
pub(crate) struct Project {
    #[serde(flatten)]
    pub header: ProjectHeader,
    pub transport: Transport,
    pub parts: List<Part>,
    pub master: Part,
    pub marks: List<Mark>,
    pub regions: List<Region>,
    pub key_changes: List<KeyChange>,
}

/// A mark of the song.
#[derive(Debug, Deserialize)]
pub(crate) struct Mark {
    pub id: u64,
    /// `None` for a mark with no name.
    pub name: Option<String>,
    pub beat: f64,
    /// The letter that `'` jumps to; `None` for a mark with no letter.
    pub letter: Option<String>,
    /// `None` for a plain mark.
    pub kind: Option<String>,
    /// The time in seconds that a held mark keeps; `None` when it is not held.
    pub seconds: Option<f64>,
    /// `None` for a mark with no note.
    pub note: Option<String>,
}

/// A region of the song.
#[derive(Debug, Deserialize)]
pub(crate) struct Region {
    pub id: u64,
    /// `None` for a region with no name.
    pub name: Option<String>,
    pub beat: f64,
    pub length: f64,
}

/// A send of a part.
#[derive(Debug, Deserialize)]
pub(crate) struct Send {
    pub target: u64,
    pub level: f64,
    pub name: String,
}

/// The live peak of a part, in dB.
#[derive(Debug, Deserialize)]
pub(crate) struct PartMeter {
    pub left: f64,
    pub right: f64,
}

/// A part: `part_view` of the kernel side.
#[derive(Debug, Deserialize)]
#[expect(clippy::struct_excessive_bools, reason = "the fields are the switches of a part as the kernel gives them")]
pub(crate) struct Part {
    pub id: u64,
    /// Its place among the parts, from 1; `None` for the master.
    pub index: Option<u64>,
    pub name: String,
    pub volume: f64,
    pub pan: f64,
    pub mute: bool,
    pub solo: bool,
    pub armed: bool,
    pub master: bool,
    /// Its audio input; `None` when it records nothing.
    pub input: Option<String>,
    /// The part that it plays into; `None` for the master, or the master.
    pub output: Option<u64>,
    /// The name of `output`, when there is one.
    pub output_name: Option<String>,
    pub sends: List<Send>,
    pub devices: List<Device>,
    pub clips: List<Clip>,
    pub lanes: List<Lane>,
    /// Only in the detail of `get_part`.
    pub meter: Option<PartMeter>,
}

/// A parameter of a device, with its value now.
#[derive(Debug, Deserialize)]
pub(crate) struct Param {
    pub key: String,
    pub name: String,
    pub value: f64,
    pub min: f64,
    pub max: f64,
    pub default: f64,
    pub unit: String,
    pub choices: List<String>,
}

/// A device on a part: `device_view` of the kernel side.
#[derive(Debug, Deserialize)]
#[expect(clippy::struct_excessive_bools, reason = "the fields are the state of a device as the kernel gives it")]
pub(crate) struct Device {
    pub id: u64,
    pub kind: String,
    pub name: String,
    pub format: String,
    pub bypass: bool,
    pub missing: bool,
    pub index: u64,
    pub part: u64,
    pub param_count: usize,
    /// `None` where the answer lists the devices without their parameters.
    pub params: Option<List<Param>>,
    /// The parameters are the ones that a filter kept.
    pub filtered: bool,
    /// The parameters are the ones that the call changed.
    pub only_changed: bool,
    /// Only in the answer of `get_device`.
    pub part_name: Option<String>,
}

/// A note of a clip; `start` is in beats from the start of the clip.
#[derive(Debug, Deserialize)]
pub(crate) struct Note {
    pub id: u64,
    pub pitch: u8,
    pub start: f64,
    pub length: f64,
    pub velocity: f64,
    /// `None` for a note with no lyric.
    pub lyric: Option<String>,
}

/// What a clip holds, by its kind.
#[derive(Debug)]
pub(crate) enum ClipContent {
    Midi {
        note_count: usize,
        /// The lowest and the highest pitch; `None` for a clip with no notes.
        range: Option<(u8, u8)>,
        /// `None` where the answer gives the clip without its notes.
        notes: Option<List<Note>>,
        /// The notes are the ones that a filter kept.
        filtered: bool,
    },
    Audio {
        file: String,
        offset: f64,
        gain: f64,
    },
    /// A kind with nothing more to show, such as a nested project.
    Other(String),
}

/// A clip: `clip_view` of the kernel side.
#[derive(Debug, Deserialize)]
#[serde(try_from = "ClipFields")]
pub(crate) struct Clip {
    pub id: u64,
    pub name: String,
    pub part: u64,
    pub start: f64,
    pub length: f64,
    pub muted: bool,
    pub content: ClipContent,
    /// Only in the answer of `get_clip`.
    pub part_name: Option<String>,
}

impl Clip {
    pub(crate) fn kind(&self) -> &str {
        match &self.content {
            ClipContent::Midi { .. } => "midi",
            ClipContent::Audio { .. } => "audio",
            ClipContent::Other(kind) => kind,
        }
    }
}

/// The fields of a clip as they come, before its kind says which apply.
#[derive(Deserialize)]
struct ClipFields {
    id: u64,
    name: String,
    part: u64,
    start: f64,
    length: f64,
    muted: bool,
    kind: String,
    note_count: Option<usize>,
    low: Option<u8>,
    high: Option<u8>,
    notes: Option<List<Note>>,
    filtered: Option<bool>,
    file: Option<String>,
    offset: Option<f64>,
    gain: Option<f64>,
    part_name: Option<String>,
}

impl TryFrom<ClipFields> for Clip {
    type Error = String;

    fn try_from(c: ClipFields) -> Result<Self, String> {
        let missing = |field: &str| format!("a {} clip without `{field}`", c.kind);
        let content = match c.kind.as_str() {
            "midi" => ClipContent::Midi {
                note_count: c.note_count.ok_or_else(|| missing("note_count"))?,
                range: c.low.zip(c.high),
                notes: c.notes,
                filtered: c.filtered.ok_or_else(|| missing("filtered"))?,
            },
            "audio" => ClipContent::Audio {
                file: c.file.ok_or_else(|| missing("file"))?,
                offset: c.offset.ok_or_else(|| missing("offset"))?,
                gain: c.gain.ok_or_else(|| missing("gain"))?,
            },
            _ => ClipContent::Other(c.kind),
        };
        Ok(Self {
            id: c.id,
            name: c.name,
            part: c.part,
            start: c.start,
            length: c.length,
            muted: c.muted,
            content,
            part_name: c.part_name,
        })
    }
}

/// An automation lane: `lane_view` of the kernel side.
#[derive(Debug, Deserialize)]
pub(crate) struct Lane {
    pub id: u64,
    /// `volume`, `pan`, `param` and others; `None` for a lane whose wire
    /// names nothing.
    pub target: Option<String>,
    /// The device of a parameter lane.
    pub device: Option<u64>,
    /// The key of the parameter of a parameter lane.
    pub param: Option<String>,
    pub enabled: bool,
    pub min: f64,
    pub max: f64,
    pub point_count: usize,
    /// Each point as a beat and a value; `None` where the answer gives the
    /// lane without its points.
    pub points: Option<List<(f64, f64)>>,
}

/// The answer of `get_project` and of `project_file` when it opens.
#[derive(Debug, Deserialize)]
pub(crate) struct ProjectAnswer {
    pub project: Project,
}

/// The answer of `get_part`, `add_part` and `set_part`.
#[derive(Debug, Deserialize)]
pub(crate) struct PartAnswer {
    pub part: Part,
}

/// The answer of `get_clip` and `add_clip`.
#[derive(Debug, Deserialize)]
pub(crate) struct ClipAnswer {
    pub clip: Clip,
}

/// The clip that `edit_clip` changed, and what changed in its notes.
#[derive(Debug, Deserialize)]
pub(crate) struct EditedClip {
    #[serde(flatten)]
    pub clip: Clip,
    pub removed_notes: u64,
    pub changed_notes: u64,
    /// The keys that the scale degrees of a transposition were counted in.
    pub keys_used: List<String>,
}

/// The answer of `edit_clip`.
#[derive(Debug, Deserialize)]
pub(crate) struct EditClipAnswer {
    pub clip: EditedClip,
}

/// The answer of `duplicate_clip` and `repeat_bars`.
#[derive(Debug, Deserialize)]
pub(crate) struct CopiesAnswer {
    pub clips: List<Clip>,
    /// The ids of the clips that cross an edge of the stretch.
    pub skipped: List<u64>,
}

/// The answer of `get_device`, `add_device` and `set_device`.
#[derive(Debug, Deserialize)]
pub(crate) struct DeviceAnswer {
    pub device: Device,
}

/// The lane that `automate` made or changed.
#[derive(Debug, Deserialize)]
pub(crate) struct AutomatedLane {
    #[serde(flatten)]
    pub lane: Lane,
    pub created: bool,
    pub part: u64,
    pub part_name: String,
    /// The device of a parameter lane.
    pub device_name: Option<String>,
}

/// The answer of `automate`: the lane, or what it removed.
#[derive(Debug, Deserialize)]
pub(crate) struct AutomateAnswer {
    pub lane: Option<AutomatedLane>,
    pub removed: Option<List<String>>,
}

/// The answer of `set_project`.
#[derive(Debug, Deserialize)]
pub(crate) struct HeaderAnswer {
    pub project: ProjectHeader,
}

/// The answer of `mark`: the marks and regions after it, and the one that
/// it made, changed or removed.
#[derive(Debug, Deserialize)]
pub(crate) struct MarkAnswer {
    pub marks: List<Mark>,
    pub regions: List<Region>,
    pub mark: Option<Mark>,
    pub region: Option<Region>,
    pub removed: Option<List<String>>,
}

/// The answer of `remove`.
#[derive(Debug, Deserialize)]
pub(crate) struct RemoveAnswer {
    pub removed: List<String>,
}

/// The answer of `batch`: the answer of each step, which its tool reads.
#[derive(Debug, Deserialize)]
pub(crate) struct BatchAnswer {
    pub results: List<Value>,
}

/// The parameter of a kind of device, as `find_devices` lists it.
#[derive(Debug, Deserialize)]
pub(crate) struct ParamInfo {
    pub key: String,
    pub name: String,
    pub min: f64,
    pub max: f64,
    pub default: f64,
}

/// A kind of device that a part can take.
#[derive(Debug, Deserialize)]
pub(crate) struct DeviceKind {
    pub kind: String,
    pub name: String,
    pub format: String,
    pub vendor: String,
    pub category: String,
    pub params: u64,
    /// Only when the call asks for the parameters.
    pub param_info: Option<List<ParamInfo>>,
}

/// The answer of `find_devices`.
#[derive(Debug, Deserialize)]
pub(crate) struct FindDevicesAnswer {
    pub total: u64,
    pub all: u64,
    pub devices: List<DeviceKind>,
}

/// The audio engine now.
#[derive(Debug, Deserialize)]
pub(crate) struct Engine {
    pub backend: String,
    pub sample_rate: u64,
    pub buffer_size: u64,
    pub cpu: f64,
    pub xruns: u64,
}

/// The answer of `get_status`.
#[derive(Debug, Deserialize)]
pub(crate) struct StatusAnswer {
    pub transport: Transport,
    pub engine: Engine,
    pub project: ProjectHeader,
    pub messages: List<Message>,
}

/// A match of a query.
#[derive(Debug, Deserialize)]
pub(crate) struct Found {
    pub kind: String,
    /// `None` for a match that has no id, such as a controller move.
    pub id: Option<u64>,
    pub text: String,
}

/// The answer of `find`.
#[derive(Debug, Deserialize)]
pub(crate) struct FindAnswer {
    pub total: u64,
    pub found: List<Found>,
}

/// How bad a finding of `diagnose` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Severity {
    Error,
    Warning,
    Info,
}

impl Severity {
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warning => "warning",
            Self::Info => "info",
        }
    }
}

/// A problem that `diagnose` found.
#[derive(Debug, Deserialize)]
pub(crate) struct Finding {
    pub severity: Severity,
    pub rule: String,
    pub message: String,
}

/// The count of findings of each severity.
#[derive(Debug, Deserialize)]
pub(crate) struct Counts {
    pub error: u64,
    pub warning: u64,
    pub info: u64,
}

/// What `diagnose` measured of the whole song. A level is `None` when the
/// song is silent or too short to measure it.
#[derive(Debug, Deserialize)]
pub(crate) struct Measured {
    pub integrated: Option<f64>,
    pub true_peak: Option<f64>,
    pub sample_peak: Option<f64>,
}

/// What another tool in paw reported about the project.
#[derive(Debug, Deserialize)]
pub(crate) struct Published {
    pub severity: Severity,
    /// The tool that reported it, where it says.
    pub source: Option<String>,
    pub message: String,
}

/// The answer of `diagnose`.
#[derive(Debug, Deserialize)]
pub(crate) struct DiagnoseAnswer {
    pub findings: List<Finding>,
    pub counts: Counts,
    /// Only when the call asks to measure.
    pub measure: Option<Measured>,
    pub published: List<Published>,
}

/// The loudness of a rendered or a given file. A level is `None` when the
/// file is silent or too short to measure it.
#[derive(Debug, Deserialize)]
pub(crate) struct Loudness {
    pub integrated: Option<f64>,
    pub short_term_max: Option<f64>,
    pub lra: Option<f64>,
    pub true_peak: Option<f64>,
}

/// What a render of the mix made.
#[derive(Debug, Deserialize)]
pub(crate) struct MixRender {
    pub start: f64,
    pub end: f64,
    pub tempo: f64,
    pub project_length: f64,
}

/// The answer of `render` for one file.
#[derive(Debug, Deserialize)]
pub(crate) struct MixAnswer {
    pub render: MixRender,
    /// `None` when the file cannot be measured.
    pub loudness: Option<Loudness>,
}

/// What a render of stems made.
#[derive(Debug, Deserialize)]
pub(crate) struct StemsRender {
    pub start: f64,
    pub end: f64,
    pub stems: List<String>,
}

/// The answer of `render` with `stems`.
#[derive(Debug, Deserialize)]
pub(crate) struct StemsAnswer {
    pub render: StemsRender,
}

/// The answer of `analyze_audio`.
#[derive(Debug, Deserialize)]
pub(crate) struct AnalyzeAnswer {
    /// `None` when the file cannot be measured.
    pub loudness: Option<Loudness>,
}

/// A change of the text that solves a diagnostic.
#[derive(Debug, Deserialize)]
pub(crate) struct Fix {
    pub title: String,
}

/// A diagnostic of a text of the chain language.
#[derive(Debug, Deserialize)]
pub(crate) struct Diagnostic {
    pub line: u64,
    pub column: u64,
    pub severity: String,
    pub code: String,
    pub message: String,
    /// `None` for a diagnostic with no fix.
    pub fix: Option<Fix>,
}

/// The answer of `chain_read`.
#[derive(Debug, Deserialize)]
pub(crate) struct ChainText {
    pub text: String,
}

/// The answer of `chain_check`.
#[derive(Debug, Deserialize)]
pub(crate) struct ChainCheck {
    pub diagnostics: List<Diagnostic>,
}

/// What `chain_apply` did.
#[derive(Debug, Deserialize)]
pub(crate) struct ChainApplied {
    pub diagnostics: List<Diagnostic>,
    pub message: String,
    pub rev: String,
}

/// The answer of `chain_apply`.
#[derive(Debug, Deserialize)]
pub(crate) struct ChainApplyAnswer {
    pub chain: ChainApplied,
}

/// A step of the undo history.
#[derive(Debug, Deserialize)]
pub(crate) struct Step {
    pub label: String,
}

/// The answer of `undo` with `list`.
#[derive(Debug, Deserialize)]
pub(crate) struct HistoryAnswer {
    pub history: List<Step>,
    pub redoable: List<Step>,
}

/// The answer of `undo` that undoes or redoes.
#[derive(Debug, Deserialize)]
pub(crate) struct UndoAnswer {
    pub done: u64,
    pub steps: List<String>,
}

/// The answer of `transport`.
#[derive(Debug, Deserialize)]
pub(crate) struct TransportAnswer {
    pub transport: Transport,
}

/// The answer of `project_file` when it saves.
#[derive(Debug, Deserialize)]
pub(crate) struct SavedAnswer {
    pub saved: String,
}

/// The answer of `send_keys`.
#[derive(Debug, Deserialize)]
pub(crate) struct KeysAnswer {
    pub mode: String,
    /// The keys that wait for more; empty when none wait.
    pub pending: String,
    /// The view that has the focus.
    pub focused: String,
    pub edited: bool,
}

/// The answer of `lua` and `run_command`.
#[derive(Debug, Deserialize)]
pub(crate) struct EvalAnswer {
    /// `None` when the code or the command gave no value.
    pub result: Option<String>,
    pub edited: bool,
}

/// A page of the manual.
#[derive(Debug, Deserialize)]
pub(crate) struct HelpPage {
    pub name: String,
    pub group: String,
}

/// The answer of `help_pages`.
#[derive(Debug, Deserialize)]
pub(crate) struct HelpPages {
    pub pages: List<HelpPage>,
}

/// The answer of `help_page`.
#[derive(Debug, Deserialize)]
pub(crate) struct HelpText {
    pub text: String,
}

/// The `skills` folder of an extension.
#[derive(Debug, Deserialize)]
pub(crate) struct SkillFolder {
    pub owner: String,
    pub dir: String,
}

/// The answer of `skill_folders`.
#[derive(Debug, Deserialize)]
pub(crate) struct SkillFolders {
    pub folders: List<SkillFolder>,
}

/// The file of the project, from `paw.api.project_get`.
#[derive(Debug, Deserialize)]
pub(crate) struct ProjectFile {
    /// `None` before the first save.
    pub path: Option<String>,
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The fields of a part that an answer may leave out: each is an
    /// `Option` above.
    const PART_MAY_LEAVE_OUT: [&str; 11] = [
        "index", "input", "output", "output_name", "devices/params", "clips/notes", "clips/low", "clips/high",
        "clips/notes/lyric", "lanes/target", "lanes/points",
    ];

    /// Whether the field at `path` (a JSON pointer without the indexes of
    /// lists) may be left out.
    fn may_be_left_out(path: &str) -> bool {
        let Some(rest) = path.strip_prefix("/project/") else { return false };
        if matches!(rest, "path" | "key") {
            return true;
        }
        ["parts/", "master/"]
            .iter()
            .filter_map(|part| rest.strip_prefix(part))
            .any(|field| PART_MAY_LEAVE_OUT.contains(&field))
    }

    /// The answer of `get_project` with each field that the text reads.
    fn project() -> Value {
        let part = |id: u64, master: bool| {
            json!({
                "id": id, "index": id, "name": "Bass", "volume": -3.0, "pan": 0.0, "mute": false, "solo": false,
                "armed": false, "master": master, "input": "1", "output": 9, "output_name": "Bus",
                "sends": [{"target": 9, "level": -6.0, "name": "Bus"}],
                "devices": [{
                    "id": 4, "kind": "synth", "name": "Synth", "format": "builtin", "bypass": false, "missing": false,
                    "index": 1, "part": id, "param_count": 1, "filtered": false, "only_changed": false,
                    "params": [{"key": "cutoff", "name": "Cutoff", "value": 0.5, "min": 0.0, "max": 1.0,
                                "default": 0.5, "unit": "", "choices": {}}],
                }],
                "clips": [
                    {"id": 5, "name": "riff", "part": id, "start": 0.0, "length": 4.0, "muted": false, "kind": "midi",
                     "note_count": 1, "low": 60, "high": 60, "filtered": false,
                     "notes": [{"id": 1, "pitch": 60, "start": 0.0, "length": 1.0, "velocity": 100, "lyric": "la"}]},
                    {"id": 6, "name": "take", "part": id, "start": 4.0, "length": 4.0, "muted": false, "kind": "audio",
                     "file": "take.wav", "offset": 0.0, "gain": 0.0},
                ],
                "lanes": [{"id": 7, "target": "volume", "enabled": true, "min": -60.0, "max": 6.0, "point_count": 1,
                           "points": [[0.0, -6.0]]}],
            })
        };
        json!({"project": {
            "name": "Song", "path": "/songs/song", "modified": false, "tempo": 120.0, "key": "D minor",
            "length": 8.0, "tempo_ramp": false, "tempo_changes": [{"beat": 4.0, "bpm": 90.0, "ramp": false}],
            "sig_num": 4, "sig_den": 4, "sig_changes": [{"beat": 4.0, "num": 3, "den": 4}],
            "transport": {"playing": false, "position": 0.0, "loop_enabled": false, "loop_start": 0.0,
                          "loop_end": 4.0, "metronome": false, "recording": false},
            "parts": [part(1, false)],
            "master": part(0, true),
            "marks": [{"id": 2, "beat": 0.0}],
            "regions": [{"id": 3, "beat": 0.0, "length": 4.0}],
            "key_changes": [{"beat": 4.0, "key": "F major"}],
        }})
    }

    /// The path of each field of `value`, as JSON pointers.
    fn fields(value: &Value, at: &str, out: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                for (key, inner) in map {
                    let path = format!("{at}/{key}");
                    out.push(path.clone());
                    fields(inner, &path, out);
                }
            }
            Value::Array(list) => {
                for (i, inner) in list.iter().enumerate() {
                    fields(inner, &format!("{at}/{i}"), out);
                }
            }
            _ => {}
        }
    }

    fn without(value: &Value, path: &str) -> Value {
        let mut value = value.clone();
        let (parent, key) = path.rsplit_once('/').expect("a path has a slash");
        value.pointer_mut(parent).and_then(Value::as_object_mut).expect("an object").remove(key);
        value
    }

    fn answer(value: Value) -> Answer {
        Answer { tool: "project", value }
    }

    #[test]
    fn an_answer_that_drops_a_field_that_the_text_reads_is_an_error() {
        let full = project();
        answer(full.clone()).read::<ProjectAnswer>().expect("the full answer");
        let mut paths = Vec::new();
        fields(&full, "", &mut paths);
        for path in paths {
            let field: Vec<&str> = path.split('/').filter(|step| step.parse::<usize>().is_err()).collect();
            let read = answer(without(&full, &path)).read::<ProjectAnswer>();
            if may_be_left_out(&field.join("/")) {
                assert!(read.is_ok(), "{path} may be left out: {:?}", read.err());
            } else {
                let Err(ToolError(text)) = read else { panic!("{path} was dropped and the answer reads") };
                assert!(text.starts_with("the kernel's answer to `project` is not what paw-mcp reads"), "{text}");
            }
        }
    }

    #[test]
    fn a_dropped_field_is_named_in_the_error() {
        let Err(ToolError(text)) = answer(without(&project(), "/project/tempo")).read::<ProjectAnswer>() else {
            panic!("the answer without a tempo reads");
        };
        assert!(text.contains("missing field `tempo`"), "{text}");
    }

    #[test]
    fn a_list_of_lua_is_a_list_or_an_empty_table() {
        let read = |value: Value| List::<u64>::deserialize(&value).map(|list| list.to_vec());
        assert_eq!(read(json!([1, 2])).ok(), Some(vec![1, 2]));
        assert_eq!(read(json!({})).ok(), Some(vec![]));
        assert!(read(json!({"1": 1})).is_err(), "a table with keys is not a list");
        assert!(read(json!(null)).is_err(), "nothing is not a list");
    }

    #[test]
    fn a_clip_of_another_kind_needs_only_the_fields_of_every_clip() {
        let nest = json!({"id": 1, "name": "verse", "part": 2, "start": 0.0, "length": 8.0, "muted": false, "kind": "nest"});
        let clip = Clip::deserialize(&nest).expect("a nested project");
        assert!(matches!(&clip.content, ClipContent::Other(kind) if kind == "nest"), "{clip:?}");
        let mut midi = nest;
        midi["kind"] = json!("midi");
        let error = Clip::deserialize(&midi).expect_err("a MIDI clip without its notes' count");
        assert_eq!(error.to_string(), "a midi clip without `note_count`");
    }
}
