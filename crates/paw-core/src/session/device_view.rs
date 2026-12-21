//! A device and its parameters as `paw.api.device_get` gives them: typed
//! views over the model and the running instance, with their JSON Schema.

use std::collections::BTreeMap;

use paw_engine::device::LoadCause;
use paw_engine::{DeviceInfo, HiddenParams, ParamInfo, ParamKind, Ports};
use serde::Serialize;
use serde_json::{Map, Value};

use crate::model::Id;

/// A parameter of a device, as `param_info` lists it.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "ParamInfo")]
pub(crate) struct ParamView<'a> {
    /// The key that scripts and lanes name it by.
    key: &'a str,
    /// The device's own id for it, or its key.
    id: &'a str,
    name: &'a str,
    group: &'a str,
    min: f32,
    max: f32,
    default: f32,
    unit: &'a str,
    /// The names of its steps, for a parameter of named steps.
    choices: &'a [String],
    kind: ParamKind,
    /// The number of its steps; 0 for a continuous one.
    steps: u32,
    automatable: bool,
    read_only: bool,
    per_note: bool,
    // The fields below are only in a device's `param_info` and in
    // `device_param`: a kind of device (`device_types`) has none of them.
    /// Its place in the device's list, from 1.
    #[serde(skip_serializing_if = "Option::is_none")]
    index: Option<usize>,
    /// A lane of the part moves it.
    #[serde(skip_serializing_if = "Option::is_none")]
    automated: Option<bool>,
    /// Its value now (`device_param`).
    #[serde(skip_serializing_if = "Option::is_none")]
    value: Option<f64>,
    /// Its value now as the device writes it (`device_param`).
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

impl<'a> ParamView<'a> {
    /// The description of `p`, with no place, lane or value.
    pub(super) fn of(p: &'a ParamInfo) -> Self {
        ParamView {
            key: &p.key,
            id: p.stable_id(),
            name: &p.name,
            group: &p.group,
            min: p.min,
            max: p.max,
            default: p.default,
            unit: &p.unit,
            choices: &p.choices,
            kind: p.kind(),
            steps: p.steps,
            automatable: p.automatable,
            read_only: p.read_only,
            per_note: p.per_note,
            index: None,
            automated: None,
            value: None,
            text: None,
        }
    }

    /// The description, with its place in the device's list (from 0) and
    /// whether a lane moves it.
    pub(super) fn at(p: &'a ParamInfo, index: usize, automated: bool) -> Self {
        ParamView { index: Some(index + 1), automated: Some(automated), ..Self::of(p) }
    }

    /// The description, with its value now and that value as text.
    pub(super) fn with_value(self, value: f64, text: String) -> Self {
        ParamView { value: Some(value), text: Some(text), ..self }
    }
}

paw_model::view! {
    /// A device on a part.
    #[schemars(rename = "Device")]
    pub(crate) struct DeviceView<'a> {
        /// Who made it and which it is, as its format names it; nil for a
        /// device of paw.
        pub(super) plugin: Option<DevicePlugin<'a>>,
        pub(super) id: Id,
        pub(super) kind: &'a str,
        pub(super) name: &'a str,
        pub(super) offline: bool,
        pub(super) format: &'a str,
        pub(super) part: Id,
        /// Its place in the chain of its part, from 1.
        pub(super) index: usize,
        pub(super) bypass: bool,
        /// The value now of each parameter, by key.
        pub(super) params: BTreeMap<&'a str, f64>,
        /// The parameters that the project sets, over what the plugin's state
        /// says.
        pub(super) overrides: &'a BTreeMap<String, f64>,
        pub(super) param_info: Vec<ParamView<'a>>,
        /// The parameters of the running plugin that `param_info` does not
        /// give, by the reason; nil when it gives all of them.
        pub(super) hidden_params: Option<HiddenParamsView<'a>>,
        #[schemars(extend("x-teal" = "Meta"))]
        pub(super) meta: &'a Map<String, Value>,
        /// Whether its own window shows; nil for a device with no window.
        pub(super) editor: Option<EditorState>,
        /// The kind is not installed on this machine.
        pub(super) missing: bool,
        /// Why the device stopped working after it ran: a plugin that
        /// crashed or hung.
        pub(super) stopped: Option<String>,
        /// Why its load failed, in words, when `status` is `failed`; why it
        /// is not there, when `status` is `missing` and a plugin file of
        /// its name is installed and refuses to load.
        pub(super) why: Option<&'a str>,
        /// Why its load failed, as a kind with its fields; nil unless
        /// `status` is `failed`.
        pub(super) cause: Option<&'a LoadCause>,
        pub(super) status: DeviceStatus,
        /// The part it listens to.
        pub(super) sidechain: Option<Id>,
        pub(super) sidechain_pre: bool,
        /// The node of the chain of its part that it listens to: a tap. A tap
        /// comes before a side-chain from a part.
        pub(super) tap: Option<TapView>,
        /// The part that each further output pair plays into, by the pair's
        /// number as text.
        pub(super) outputs: PairOutputs<'a>,
        pub(super) ports: DevicePorts,
    }
}

impl<'a> DeviceView<'a> {
    /// The value now of the parameter `key`.
    pub(crate) fn param(&self, key: &str) -> Option<f64> {
        self.params.get(key).copied()
    }

    /// The description of the parameter `key`, as `param_info` lists it.
    pub(super) fn into_param(self, key: &str) -> Option<ParamView<'a>> {
        self.param_info.into_iter().find(|p| p.key == key)
    }
}

/// The parameters of a plugin that paw does not show.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "HiddenParams")]
pub(crate) struct HiddenParamsView<'a> {
    /// Parameters that only stand for a MIDI controller on a channel. A
    /// MIDI controller from a clip or a lane moves them.
    midi_controllers: u32,
    /// The names of the parameters that the plugin marks hidden or read
    /// only.
    flagged: &'a [String],
}

impl<'a> From<&'a HiddenParams> for HiddenParamsView<'a> {
    fn from(hidden: &'a HiddenParams) -> Self {
        HiddenParamsView { midi_controllers: hidden.midi_controllers, flagged: &hidden.flagged }
    }
}

/// A parameter's value now, as `paw.api.device_param` reads it.
pub(crate) struct ParamNow {
    pub(super) key: String,
    pub(crate) value: f64,
    pub(super) text: String,
}

/// Where a device takes its key from inside the chain of its part.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct TapView {
    /// The node whose output it hears; nil for the input of the chain.
    pub(super) from: Option<Id>,
}

/// Who made a plugin and which it is.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct DevicePlugin<'a> {
    format: &'a str,
    id: &'a str,
    name: &'a str,
    vendor: &'a str,
    version: &'a str,
}

impl<'a> DevicePlugin<'a> {
    /// The plugin of `info`; none for a device of paw (no id).
    pub(super) fn of(info: &'a DeviceInfo) -> Option<Self> {
        (!info.id.is_empty()).then(|| DevicePlugin {
            format: info.format.as_str(),
            id: &info.id,
            name: &info.name,
            vendor: &info.vendor,
            version: &info.version,
        })
    }
}

/// What a running device takes and gives besides its main pair.
#[derive(Serialize, schemars::JsonSchema)]
pub(crate) struct DevicePorts {
    /// It listens to a side-chain.
    sidechain: bool,
    /// The names of its output pairs, the main one first.
    outputs: Vec<String>,
}

impl From<Ports> for DevicePorts {
    fn from(ports: Ports) -> Self {
        DevicePorts { sidechain: ports.sidechain, outputs: ports.outputs }
    }
}

/// Whether a device's own window shows.
#[derive(Clone, Copy, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum EditorState {
    Open,
    Closed,
}

/// Whether a device runs, and why not.
#[derive(Clone, Copy, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum DeviceStatus {
    Running,
    /// Being made apart (session/loading.rs).
    Loading,
    /// Its load failed: `why` and `cause` say why.
    Failed,
    Stopped,
    /// Set so: not made at all.
    Offline,
    /// Not installed.
    Missing,
}

/// The output pairs of a device by number, written with the numbers as
/// text: a Lua table keyed by numbers from 2 up reads as a list with holes.
pub(crate) struct PairOutputs<'a>(pub(super) &'a BTreeMap<u32, Id>);

impl Serialize for PairOutputs<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_map(self.0.iter().map(|(pair, to)| (pair.to_string(), to)))
    }
}

impl schemars::JsonSchema for PairOutputs<'_> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "PairOutputs".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        BTreeMap::<String, Id>::json_schema(generator)
    }
}
