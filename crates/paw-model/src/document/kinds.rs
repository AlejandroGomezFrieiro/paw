//! The kinds that `paw.kinds.define` puts, as the kernel reads them.
//!
//! Lua keeps the registries (`runtime/lua/paw/kinds.tl`): each family is
//! a `paw.registry`, with the owner of each entry and the entries that an
//! entry on top shadows. Each change of the entry on top of a kind comes
//! here through `paw.api.kinds_put`, so this mirror holds only the entry
//! on top. The kernel reads what it saves or checks: the properties of a
//! stream kind, the stream that a clip kind gives, the version and the file
//! ending of a template kind, and the schema of the data of a kind, which
//! `paw.api.kinds_list` gives to tools such as `paw-mcp`.

use std::collections::BTreeMap;

use anyhow::{Context, Result, bail};
use chain_syntax::{Param, ParamValue, Stream, TimeBase};
use paw_types::stream::{Converter, LIVE_CONVERTERS, Prop, Props, StreamType, live_converter};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::written::WrittenFields;
use crate::model::graph::ClipStreams;
use crate::model::kinds::{
    ClipFamily, Family, KindId, Kinds, MetaFamily, Owner, PartFamily, ProducerFamily, StreamFamily, TemplateFamily, Version,
};
use crate::model::meta_times::{KeyTimes, MetaTimes};
use crate::model::modifiers::{BuiltinKind, ExternKind, ModImpl, ModKind, ModKinds, ModRegistry, builtin_kinds};

/// The schema of the data of a kind: the words of each field, as the
/// parameters of a Lua device have them (`ParamSchema`).
pub(crate) type DataSchema = BTreeMap<String, ParamValue>;

/// A stream kind that the core defines when paw starts: what the lanes of a
/// project carry. `paw.kinds` defines each, with the properties of its
/// stream.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct CoreStream {
    pub name: &'static str,
    /// The name to show, for people.
    pub title: &'static str,
    pub time: TimeBase,
    /// A lane of this stream can record from an input.
    pub records: bool,
    /// The stream can feed a parameter of a node.
    pub control: bool,
}

/// The stream kinds of the core, in the order that `paw.kinds` defines them.
pub const CORE_STREAMS: [CoreStream; 4] = [
    CoreStream { name: "midi", title: "MIDI", time: TimeBase::Beats, records: true, control: false },
    CoreStream { name: "audio", title: "Audio", time: TimeBase::Samples, records: false, control: false },
    CoreStream { name: "curve", title: "Curve", time: TimeBase::Beats, records: true, control: true },
    CoreStream { name: "state", title: "State", time: TimeBase::Beats, records: true, control: true },
];

/// A clip kind that the core defines: the kernel keeps the content of its
/// clips. The kernel has these kinds before Lua starts.
#[derive(Debug, Serialize, schemars::JsonSchema)]
pub struct CoreClip {
    pub name: &'static str,
    /// The name to show, for people.
    pub title: &'static str,
    /// The stream that its clips give to their lane.
    pub gives: &'static str,
}

/// The clip kinds of the core.
pub const CORE_CLIPS: [CoreClip; 4] = [
    CoreClip { name: "midi", title: "MIDI clip", gives: "midi" },
    CoreClip { name: "audio", title: "Audio clip", gives: "audio" },
    CoreClip { name: "nest", title: "Subproject clip", gives: "audio" },
    CoreClip { name: "curve", title: "Curve clip", gives: "curve" },
];

/// A stream kind as `paw.kinds.define("stream", name, spec)` gives it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StreamGiven {
    #[serde(default)]
    title: String,
    #[serde(default)]
    time: Option<TimeBase>,
    #[serde(default)]
    records: bool,
    #[serde(default)]
    control: bool,
    #[serde(default)]
    props: DataSchema,
    /// The fields of the data of the kind, as every family may give them.
    #[serde(default)]
    schema: Option<DataSchema>,
}

/// A stream kind as the kernel keeps it: the stream of the chain schema,
/// and the schema of its data.
pub(crate) struct StreamSpec {
    stream: Stream,
    schema: Option<DataSchema>,
}

impl StreamGiven {
    /// The stream kind `name` as the kernel keeps it.
    fn into_spec(mut self, name: &str) -> StreamSpec {
        let schema = self.schema.take();
        StreamSpec { stream: self.into_stream(name), schema }
    }

    /// The stream of the chain schema that the kind `name` is.
    fn into_stream(self, name: &str) -> Stream {
        let props = self
            .props
            .into_iter()
            .map(|(key, value)| Param { key, name: String::new(), label: String::new(), description: String::new(), value })
            .collect();
        Stream { stream: name.to_owned(), name: self.title, time: self.time, records: self.records, control: self.control, props }
    }
}

/// A clip kind as the kernel keeps it: the stream that its clips give to
/// their lane, and the schema of its data.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClipSpec {
    pub gives: KindId<StreamFamily>,
    #[serde(default)]
    title: String,
    #[serde(default)]
    schema: Option<DataSchema>,
}

/// A part kind or a declared key of `meta`, as the kernel keeps it: its
/// title, the version of its data (of a `meta` key), and the schema of its
/// data.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DataSpec {
    #[serde(default)]
    title: String,
    #[serde(default)]
    version: Version,
    #[serde(default)]
    schema: Option<DataSchema>,
    /// Where its data on a note holds the written time of the note.
    #[serde(default)]
    written: Option<WrittenFields>,
    /// Where the data of a `meta` key holds times.
    #[serde(default)]
    times: Option<KeyTimes>,
}

/// A template kind as the kernel keeps it: its title, the version of the
/// data that its files hold, and the ending of its files (`json`, `chain`).
/// The kernel never reads the files: the kind reads its own form.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TemplateMeta {
    #[serde(default)]
    title: String,
    #[serde(default)]
    version: Version,
    ending: String,
}

/// When a producer runs: in the engine (`live`), on the kernel thread in
/// the work steps of a turn (`kernel`), or as a bake job (`bake`).
#[derive(Clone, Copy, Debug, Deserialize, Serialize, schemars::JsonSchema)]
#[schemars(rename = "ProducerTier")]
#[serde(rename_all = "lowercase")]
pub(crate) enum Tier {
    Live,
    Kernel,
    Bake,
}

/// A producer kind as the kernel keeps it: its title, its tier, the
/// version of what it makes and its ports. The kernel reads whether a kind
/// is defined, for the freshness of a derived take, lists its tier, and
/// gives its ports to the chain schema; Lua keeps the functions.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProducerSpec {
    #[serde(default)]
    title: String,
    tier: Tier,
    #[serde(default)]
    version: Version,
    #[serde(default)]
    ports: Vec<ProducerPort>,
    /// A producer with one input and one output that turns one type of a
    /// stream into another: paw may put it on a wire whose ends differ.
    #[serde(default)]
    converts: bool,
}

/// A port of a producer kind, as `paw.producers.define` gives it: its
/// name, the base kind of its stream and the properties that it needs (an
/// input) or gives (an output).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ProducerPort {
    port: String,
    #[serde(rename = "type")]
    stream: String,
    #[serde(default)]
    props: Props,
    #[serde(default)]
    out: bool,
}

impl ProducerPort {
    /// The properties as the chain schema writes them.
    fn schema_props(&self) -> chain_syntax::Props {
        self.props.iter().map(|(key, value)| (key.to_owned(), prop_value(value))).collect()
    }
}

/// A property as the chain schema writes it.
fn prop_value(value: &Prop) -> chain_syntax::PropValue {
    match value {
        Prop::Flag(on) => chain_syntax::PropValue::Switch(*on),
        Prop::Count(n) => chain_syntax::PropValue::Number(f64::from(*n)),
        Prop::Ratio(n, d) => chain_syntax::PropValue::Number(f64::from(*n) / f64::from(*d)),
        Prop::Word(word) => chain_syntax::PropValue::Text(word.clone()),
    }
}

/// The producer kind of the built-in live converter `converter`, as the
/// chain schema lists it.
fn converter_kind(converter: &Converter) -> chain_syntax::Kind {
    let port = |name: &str, out: bool| chain_syntax::Port {
        port: name.to_owned(),
        stream: converter.base.to_owned(),
        props: converter.port_type(out).props.iter().map(|(key, value)| (key.to_owned(), prop_value(value))).collect(),
        main: true,
        out,
    };
    chain_syntax::Kind {
        kind: converter.kind.to_owned(),
        name: converter.title.to_owned(),
        ports: Some(vec![port("in", false), port("out", true)]),
        converts: true,
        ..chain_syntax::Kind::default()
    }
}

impl ProducerSpec {
    /// The kind of the chain schema that the producer `name` is. The first
    /// input and the first output of each stream are main ports. A spec
    /// with no ports reads notes and makes notes.
    fn schema_kind(&self, name: &str) -> chain_syntax::Kind {
        let mut ports: Vec<chain_syntax::Port> = Vec::new();
        let given = if self.ports.is_empty() {
            vec![
                ProducerPort { port: "in".into(), stream: "midi".into(), props: Props::default(), out: false },
                ProducerPort { port: "out".into(), stream: "midi".into(), props: Props::default(), out: true },
            ]
        } else {
            self.ports.clone()
        };
        for port in given {
            let main = !ports.iter().any(|p| p.out == port.out && p.stream == port.stream);
            let props = port.schema_props();
            ports.push(chain_syntax::Port { port: port.port, stream: port.stream, props, main, out: port.out });
        }
        let tier = match self.tier {
            Tier::Live => chain_syntax::Tier::Live,
            Tier::Kernel => chain_syntax::Tier::Kernel,
            Tier::Bake => chain_syntax::Tier::Bake,
        };
        chain_syntax::Kind {
            kind: name.to_owned(),
            name: self.title.clone(),
            open_params: true,
            ports: Some(ports),
            tier,
            converts: self.converts,
            ..chain_syntax::Kind::default()
        }
    }

    /// A converter has one input and one output of one stream, and is of
    /// tier bake: only the built-in converters run live, as only they
    /// allocate nothing on the audio thread.
    fn check_converter(&self, name: &str) -> Result<()> {
        if !self.converts {
            return Ok(());
        }
        let (inputs, outputs): (Vec<&ProducerPort>, Vec<&ProducerPort>) = self.ports.iter().partition(|port| !port.out);
        let [input] = inputs.as_slice() else { bail!("the converter `{name}` has one input, not {}", inputs.len()) };
        let [output] = outputs.as_slice() else { bail!("the converter `{name}` has one output, not {}", outputs.len()) };
        if input.stream != output.stream {
            bail!("the converter `{name}` turns one type of a stream into another, not {} into {}", input.stream, output.stream);
        }
        if !matches!(self.tier, Tier::Bake) {
            bail!("the converter `{name}` is of tier bake: only the built-in converters mono and stereo run live");
        }
        Ok(())
    }

    /// The stream of the main output of the producer: what the lane of its
    /// store wire holds.
    pub(crate) fn output_stream(&self) -> &str {
        self.ports.iter().find(|p| p.out).map_or("midi", |p| p.stream.as_str())
    }
}

/// The families that the kernel mirrors, by the name that Lua gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FamilyName {
    Stream,
    Clip,
    Part,
    Meta,
    Modifier,
    Producer,
    Template,
}

impl FamilyName {
    const ALL: [Self; 7] =
        [Self::Stream, Self::Clip, Self::Part, Self::Meta, Self::Modifier, Self::Producer, Self::Template];

    fn parse(word: &str) -> Result<Self> {
        Ok(match word {
            "stream" => Self::Stream,
            "clip" => Self::Clip,
            "part" => Self::Part,
            "meta" => Self::Meta,
            "modifier" => Self::Modifier,
            "producer" => Self::Producer,
            "template" => Self::Template,
            other => bail!(
                "`{other}` is no family of kinds that the kernel keeps: stream, clip, part, meta, modifier, producer or template"
            ),
        })
    }

    /// The name of the core's feature that puts the built-in kinds of
    /// the family.
    fn core(self) -> &'static str {
        match self {
            Self::Stream => "paw.streams",
            Self::Clip => "paw.clips",
            Self::Part => "paw.parts",
            Self::Meta => "paw.meta",
            Self::Modifier => "paw.modifiers",
            Self::Producer => "paw.producers",
            Self::Template => "paw.templates",
        }
    }

    /// The owner that Lua names: the core's feature, an extension, or the
    /// user (no name).
    fn owner(self, name: Option<String>) -> Owner {
        match name {
            None => Owner::User,
            Some(name) if name == self.core() => Owner::Paw(self.core()),
            Some(name) => Owner::Extension(name.into()),
        }
    }
}

/// One kind as `paw.api.kinds_list` gives it.
#[derive(Serialize, schemars::JsonSchema)]
#[schemars(rename = "KindInfo")]
pub struct KindInfo {
    /// The family: `stream`, `clip`, `part`, `meta`, `modifier`,
    /// `producer` or `template`.
    family: &'static str,
    name: String,
    /// The extension that defined the kind, or `paw.<feature>` for the core.
    owner: String,
    title: String,
    /// The stream that the clips of a clip kind give to their lane.
    #[serde(skip_serializing_if = "Option::is_none")]
    gives: Option<String>,
    /// The version of the data of a `meta` key, of a modifier kind or of a
    /// template kind, or of what a producer makes.
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<u32>,
    /// The words of each field of the data of the kind (of a stream kind:
    /// of each property). Nil when the kind gave none.
    #[schemars(with = "Option<BTreeMap<String, chain_syntax::ParamSchema>>")]
    schema: Option<Value>,
    /// A tool may write the data of the kind: the kind gave a schema.
    writable: bool,
    /// The value of a modifier kind that `+ -` change.
    #[serde(skip_serializing_if = "Option::is_none")]
    main: Option<String>,
    /// The names of the values of a built-in modifier kind, in its order:
    /// the main value first, then the second value that `] [` change.
    #[serde(skip_serializing_if = "Option::is_none")]
    fields: Option<Vec<String>>,
    /// The ending of the files of a template kind: `json`, `chain`.
    #[serde(skip_serializing_if = "Option::is_none")]
    ending: Option<String>,
    /// When the producers of a producer kind run.
    #[serde(skip_serializing_if = "Option::is_none")]
    tier: Option<Tier>,
}

/// The kinds of each family that the kernel mirrors, each with its entry
/// on top and the owner of that entry.
pub struct KindBook {
    streams: Kinds<StreamFamily, StreamSpec>,
    clips: Kinds<ClipFamily, ClipSpec>,
    parts: Kinds<PartFamily, DataSpec>,
    metas: Kinds<MetaFamily, DataSpec>,
    /// The times that each `meta` key declared, none for a key that is
    /// defined with none. They stay when the key goes, so that an edit moves
    /// them after its extension is unloaded.
    pub(super) meta_times: MetaTimes,
    templates: Kinds<TemplateFamily, TemplateMeta>,
    producers: Kinds<ProducerFamily, ProducerSpec>,
    /// The kinds of modifier: the built-in kinds of the core, which Lua
    /// does not put, and the kinds of extensions on top of them.
    pub modifiers: ModKinds,
}

impl Default for KindBook {
    /// The kinds of the core: its streams, its clip kinds and its kinds
    /// of modifier.
    fn default() -> Self {
        Self {
            streams: core_streams(),
            clips: core_clips(),
            parts: Kinds::default(),
            metas: Kinds::default(),
            meta_times: MetaTimes::default(),
            templates: Kinds::default(),
            producers: Kinds::default(),
            modifiers: builtin_kinds(),
        }
    }
}

fn core_streams() -> Kinds<StreamFamily, StreamSpec> {
    let mut kinds = Kinds::default();
    for core in &CORE_STREAMS {
        let stream = Stream {
            stream: core.name.to_owned(),
            name: core.title.to_owned(),
            time: Some(core.time),
            records: core.records,
            control: core.control,
            props: Vec::new(),
        };
        let kind = core.name.parse().expect("a core stream has a valid name");
        kinds.put(kind, StreamSpec { stream, schema: None }, Owner::Paw(FamilyName::Stream.core()));
    }
    kinds
}

fn core_clips() -> Kinds<ClipFamily, ClipSpec> {
    let mut kinds = Kinds::default();
    for core in &CORE_CLIPS {
        let gives = core.gives.parse().expect("a core clip kind gives a valid stream");
        let spec = ClipSpec { gives, title: core.title.to_owned(), schema: None };
        kinds.put(core.name.parse().expect("a core clip kind has a valid name"), spec, Owner::Paw(FamilyName::Clip.core()));
    }
    kinds
}

/// The schema of the values of the built-in kind `which`.
fn builtin_schema(which: BuiltinKind) -> Option<Value> {
    schema_json(which.fields().iter().map(|field| (field.name, field.schema())).collect::<Vec<_>>().iter().map(|(k, v)| (*k, v)))
}

/// Put `entry` at `name` in `kinds`, in place of every entry there, or
/// clear the kind when `entry` is `None`.
fn mirror<F: Family, S>(kinds: &mut Kinds<F, S>, name: &str, entry: Option<(S, Owner)>) -> Result<()> {
    let kind: KindId<F> = name.parse()?;
    while kinds.remove(&kind).is_some() {}
    if let Some((spec, owner)) = entry {
        kinds.put(kind, spec, owner);
    }
    Ok(())
}

/// Read the spec of a kind as Lua gave it.
fn read<T: serde::de::DeserializeOwned>(family: FamilyName, name: &str, spec: Value) -> Result<T> {
    serde_json::from_value(spec).with_context(|| format!("the {family:?} kind `{name}`").to_lowercase())
}

/// One kind of `kinds` as `kinds_list` gives it, with its title, schema
/// and extra fields from `entry`.
fn info_of<F: Family, S>(
    kinds: &Kinds<F, S>,
    entry: impl Fn(&S) -> (String, Option<Value>, Option<String>, Option<u32>),
) -> Vec<KindInfo> {
    kinds.iter().map(|(kind, spec)| {
        let (title, schema, gives, version) = entry(spec);
        KindInfo {
            family: F::NAME,
            name: kind.to_string(),
            owner: kinds.owner(kind).map(ToString::to_string).unwrap_or_default(),
            title,
            gives,
            version,
            writable: schema.is_some(),
            schema,
            main: None,
            fields: None,
            ending: None,
            tier: None,
        }
    })
    .collect()
}

/// The schema of `props` as JSON, or `None` when it has no field.
fn schema_json<'a>(props: impl IntoIterator<Item = (&'a str, &'a ParamValue)>) -> Option<Value> {
    let map: serde_json::Map<String, Value> =
        props.into_iter().filter_map(|(key, value)| serde_json::to_value(value).ok().map(|v| (key.to_owned(), v))).collect();
    (!map.is_empty()).then_some(Value::Object(map))
}

impl KindBook {
    /// The kind `name` of `family` is now `spec` (a table as Lua gave it)
    /// of `owner` (an extension, `paw.<family>s` for a built-in kind, or
    /// `None` for the user), or no kind when `spec` is `None`.
    pub fn put(&mut self, family: &str, name: &str, spec: Option<Value>, owner: Option<String>) -> Result<()> {
        let family = FamilyName::parse(family)?;
        let owner = family.owner(owner);
        match family {
            FamilyName::Stream => {
                let given = spec.map(|spec| read::<StreamGiven>(family, name, spec)).transpose()?;
                mirror(&mut self.streams, name, given.map(|given| (given.into_spec(name), owner)))
            }
            FamilyName::Clip => {
                let given = spec.map(|spec| read::<ClipSpec>(family, name, spec)).transpose()?;
                if let Some(spec) = &given
                    && self.streams.get(&spec.gives).is_none()
                {
                    bail!("the clip kind `{name}` gives `{}`, which is no stream kind", spec.gives);
                }
                mirror(&mut self.clips, name, given.map(|spec| (spec, owner)))
            }
            FamilyName::Part => {
                let given = spec.map(|spec| read::<DataSpec>(family, name, spec)).transpose()?;
                mirror(&mut self.parts, name, given.map(|spec| (spec, owner)))
            }
            FamilyName::Meta => {
                let given = spec.map(|spec| read::<DataSpec>(family, name, spec)).transpose()?;
                let times = given.as_ref().map(|spec| spec.times.clone().unwrap_or_default());
                if let Some(times) = &times {
                    times.check().with_context(|| format!("the meta key `{name}`"))?;
                }
                mirror(&mut self.metas, name, given.map(|spec| (spec, owner)))?;
                if let Some(times) = times {
                    self.meta_times.put(name, times);
                }
                Ok(())
            }
            FamilyName::Producer => {
                if live_converter(name).is_some() {
                    bail!("`{name}` is a built-in converter: it is not defined again");
                }
                let given = spec.map(|spec| read::<ProducerSpec>(family, name, spec)).transpose()?;
                if let Some(spec) = &given {
                    spec.check_converter(name)?;
                }
                mirror(&mut self.producers, name, given.map(|spec| (spec, owner)))
            }
            FamilyName::Template => {
                let given = spec.map(|spec| read::<TemplateMeta>(family, name, spec)).transpose()?;
                mirror(&mut self.templates, name, given.map(|spec| (spec, owner)))
            }
            FamilyName::Modifier => {
                let kind: ModKind = name.parse()?;
                if self.modifiers.owner(&kind) == Some(&Owner::Paw(family.core())) {
                    bail!("`{name}` is a built-in kind of modifier: it is not defined again");
                }
                while self.modifiers.remove(&kind).is_some() {}
                if let Some(spec) = spec {
                    let spec = read::<ExternKind>(family, name, spec)?;
                    self.modifiers.define(kind, spec, owner)?;
                }
                Ok(())
            }
        }
    }

    /// The keys of `note.meta` that hold the written time of a note, each with
    /// the names of its fields.
    pub(super) fn written_keys(&self) -> impl Iterator<Item = (&str, &WrittenFields)> {
        self.metas.iter().filter_map(|(key, spec)| Some((key.as_str(), spec.written.as_ref()?)))
    }

    /// The clip kind `kind`, when a clip of it is made with data: an
    /// extension defined it. A built-in kind (`paw.clips`) has its own
    /// content and is not made so.
    pub(crate) fn data_clip(&self, kind: &KindId<ClipFamily>) -> Result<&ClipSpec> {
        let spec = self.clips.get(kind).with_context(|| {
            format!("no clip kind `{kind}` is defined: an extension defines it with paw.kinds.define(\"clip\", ...)")
        })?;
        if matches!(self.clips.owner(kind), Some(Owner::Paw(_))) {
            bail!("`{kind}` is a built-in kind of clip, and a clip of it holds no data of an extension");
        }
        Ok(spec)
    }

    /// The kinds of `family` (of every family when `None`), each with its
    /// owner and the schema of its data.
    pub fn list(&self, family: Option<&str>) -> Result<Vec<KindInfo>> {
        let wanted = family.map(FamilyName::parse).transpose()?;
        let mut out = Vec::new();
        for family in FamilyName::ALL.into_iter().filter(|f| wanted.is_none_or(|w| w == *f)) {
            match family {
                FamilyName::Stream => out.extend(info_of(&self.streams, |spec| {
                    let props = || schema_json(spec.stream.props.iter().map(|p| (p.key.as_str(), &p.value)));
                    (spec.stream.name.clone(), data_schema(spec.schema.as_ref()).or_else(props), None, None)
                })),
                FamilyName::Clip => out.extend(info_of(&self.clips, |spec| {
                    (spec.title.clone(), data_schema(spec.schema.as_ref()), Some(spec.gives.to_string()), None)
                })),
                FamilyName::Part => out.extend(info_of(&self.parts, |spec| {
                    (spec.title.clone(), data_schema(spec.schema.as_ref()), None, None)
                })),
                FamilyName::Meta => out.extend(info_of(&self.metas, |spec| {
                    (spec.title.clone(), data_schema(spec.schema.as_ref()), None, Some(spec.version.get()))
                })),
                FamilyName::Producer => {
                    let infos = info_of(&self.producers, |spec| (spec.title.clone(), None, None, Some(spec.version.get())));
                    out.extend(
                        infos
                            .into_iter()
                            .zip(self.producers.iter())
                            .map(|(info, (_, spec))| KindInfo { tier: Some(spec.tier), ..info }),
                    );
                }
                FamilyName::Template => {
                    let infos = info_of(&self.templates, |spec| (spec.title.clone(), None, None, Some(spec.version.get())));
                    out.extend(infos.into_iter().zip(self.templates.iter()).map(|(info, (_, spec))| KindInfo {
                        ending: Some(spec.ending.clone()),
                        ..info
                    }));
                }
                FamilyName::Modifier => {
                    let infos = info_of(&self.modifiers, |kind| match kind {
                        ModImpl::Builtin(which) => (which.title().to_owned(), builtin_schema(*which), None, Some(1)),
                        ModImpl::Extern(spec) => (spec.title.clone(), spec.schema.clone(), None, Some(spec.version.get())),
                    });
                    out.extend(infos.into_iter().zip(self.modifiers.iter()).map(|(info, (_, kind))| KindInfo {
                        main: match kind {
                            ModImpl::Builtin(which) => Some(which.main().to_owned()),
                            ModImpl::Extern(spec) => spec.main.clone(),
                        },
                        fields: match kind {
                            ModImpl::Builtin(which) => Some(which.fields().iter().map(|f| f.name.to_owned()).collect()),
                            ModImpl::Extern(_) => None,
                        },
                        ..info
                    }));
                }
            }
        }
        Ok(out)
    }

    /// The stream that the clips of the clip kind `kind` give to their
    /// lane, if a kind of that name is defined.
    pub fn gives(&self, kind: &KindId<ClipFamily>) -> Option<&str> {
        self.clips.get(kind).map(|spec| spec.gives.as_str())
    }

    /// Whether a producer of the kind `kind` is defined.
    pub(crate) fn has_producer(&self, kind: &KindId<ProducerFamily>) -> bool {
        self.producers.get(kind).is_some()
    }

    /// The producer kind `kind`, if one is defined.
    pub(crate) fn producer(&self, kind: &KindId<ProducerFamily>) -> Option<&ProducerSpec> {
        self.producers.get(kind)
    }

    /// The producer kinds, as the chain schema lists them: the built-in
    /// live converters first.
    pub fn schema_producers(&self) -> Vec<chain_syntax::Kind> {
        let converters = LIVE_CONVERTERS.iter().map(converter_kind);
        converters.chain(self.producers.iter().map(|(name, spec)| spec.schema_kind(name.as_str()))).collect()
    }

    /// The stream that the clips of each defined clip kind give.
    pub(crate) fn clip_streams(&self) -> ClipStreams {
        ClipStreams::new(self.clips.iter().map(|(kind, spec)| (kind.to_string(), spec.gives.to_string())))
    }

    /// The stream kinds, as the chain schema lists them.
    pub fn streams(&self) -> impl Iterator<Item = &Stream> {
        self.streams.iter().map(|(_, spec)| &spec.stream)
    }

    /// Check a stream type against its base kind: the kind is defined, and
    /// it takes each property with its value.
    pub fn check_stream(&self, ty: &StreamType) -> Result<()> {
        let base = &ty.base;
        let stream = &self
            .streams
            .get(base)
            .with_context(|| format!("no stream kind `{base}`: an extension defines one with paw.kinds.define(\"stream\", ...)"))?
            .stream;
        for (name, value) in ty.props.iter() {
            let Some(param) = stream.props.iter().find(|p| p.key == name) else {
                let known: Vec<&str> = stream.props.iter().map(|p| p.key.as_str()).collect();
                bail!("the stream kind `{base}` has no property `{name}` (it has: {})", words(&known));
            };
            if !fits(&param.value, value) {
                bail!("the property `{name}` of `{base}` does not take {value}");
            }
        }
        Ok(())
    }
}

/// The schema of the data of a kind as JSON, or `None` when it has none.
fn data_schema(schema: Option<&DataSchema>) -> Option<Value> {
    schema.and_then(|schema| schema_json(schema.iter().map(|(key, value)| (key.as_str(), value))))
}

/// `a, b` for a message, or "none".
fn words(list: &[&str]) -> String {
    if list.is_empty() { "none".to_owned() } else { list.join(", ") }
}

/// True when `value` is in the range of `min` and `max`.
fn within(value: f64, min: Option<f64>, max: Option<f64>) -> bool {
    min.is_none_or(|m| value >= m) && max.is_none_or(|m| value <= m)
}

/// True when the words of a property take `value`: a flag for a switch, a
/// whole number in the range of a number (a ratio too, when the number
/// may have a fraction), and a word for a choice or a text.
fn fits(want: &ParamValue, value: &Prop) -> bool {
    match (want, value) {
        (ParamValue::Number { min, max, .. }, Prop::Count(n)) => within(f64::from(*n), *min, *max),
        (ParamValue::Number { min, max, integer: false, .. }, Prop::Ratio(n, d)) => {
            *d != 0 && within(f64::from(*n) / f64::from(*d), *min, *max)
        }
        (ParamValue::Choice { choices, .. }, Prop::Word(word)) => choices.contains(word),
        _ => matches!((want, value), (ParamValue::Switch { .. }, Prop::Flag(_)) | (ParamValue::Text { .. }, Prop::Word(_))),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn book_with_video() -> KindBook {
        let mut book = KindBook::default();
        let spec = json!({ "title": "Video", "time": "seconds",
            "props": { "rate": { "type": "number", "minimum": 1.0 }, "alpha": { "type": "boolean" } },
            "schema": { "frames": { "type": "integer" } } });
        book.put("stream", "video", Some(spec), Some("film".into())).expect("a stream kind");
        book
    }

    #[test]
    fn a_stream_kind_checks_the_properties_of_a_type() {
        let book = book_with_video();
        let ty = |text: &str| serde_json::from_str::<StreamType>(text).unwrap();
        assert!(book.check_stream(&ty(r#"{"base":"video","props":{"rate":[30000,1001],"alpha":true}}"#)).is_ok());
        let wrong = |text: &str| book.check_stream(&ty(text)).unwrap_err().to_string();
        assert_eq!(wrong(r#"{"base":"video","props":{"fps":24}}"#), "the stream kind `video` has no property `fps` (it has: alpha, rate)");
        assert_eq!(wrong(r#"{"base":"video","props":{"alpha":"yes"}}"#), "the property `alpha` of `video` does not take yes");
        assert_eq!(wrong(r#"{"base":"video","props":{"rate":0}}"#), "the property `rate` of `video` does not take 0");
        assert!(wrong(r#"{"base":"text"}"#).starts_with("no stream kind `text`"));
    }

    #[test]
    fn a_kind_lists_with_its_owner_and_schema_and_goes_when_cleared() {
        let mut book = book_with_video();
        let listed = serde_json::to_value(book.list(Some("stream")).unwrap()).unwrap();
        let video = listed.as_array().unwrap().iter().find(|k| k["name"] == "video").expect("the video kind");
        assert_eq!(video["owner"], "film");
        assert_eq!(video["writable"], true);
        assert_eq!(video["schema"], json!({ "frames": { "type": "integer" } }), "the schema of its data");
        book.put("stream", "video", None, None).unwrap();
        let left = serde_json::to_value(book.list(None).unwrap()).unwrap();
        let mut owners: Vec<&str> = left.as_array().unwrap().iter().map(|k| k["owner"].as_str().unwrap()).collect();
        owners.dedup();
        assert_eq!(owners, ["paw.streams", "paw.clips", "paw.modifiers"], "only the kinds of the core, which Lua does not put");
        assert!(book.put("lane", "x", None, None).is_err(), "an unknown family");
    }

    #[test]
    fn the_times_of_a_meta_key_are_those_of_its_last_definition() {
        let mut book = KindBook::default();
        let times = json!({ "marks": { "at": "at" } });
        book.put("meta", "score", Some(json!({ "title": "Score", "times": times })), None).unwrap();
        let saved = book.meta_times.clone();
        let known = |book: &KindBook| {
            let mut all = saved.clone();
            all.learn(&book.meta_times);
            all.get("score").is_some()
        };
        book.put("meta", "score", None, None).unwrap();
        assert!(known(&book), "its extension is unloaded");
        book.put("meta", "score", Some(json!({ "title": "Score" })), None).unwrap();
        assert!(!known(&book), "a version that keeps no times");
    }

    #[test]
    fn a_template_kind_lists_with_its_version_and_the_ending_of_its_files() {
        let mut book = KindBook::default();
        book.put("template", "drums.kit", Some(json!({ "title": "Drum kit", "version": 2, "ending": "kit" })), Some("drums".into()))
            .unwrap();
        book.put("template", "part", Some(json!({ "title": "Part", "ending": "json" })), Some("paw.templates".into())).unwrap();
        let listed = serde_json::to_value(book.list(Some("template")).unwrap()).unwrap();
        assert_eq!(listed[0], json!({ "family": "template", "name": "drums.kit", "owner": "drums", "title": "Drum kit",
            "version": 2, "ending": "kit", "schema": null, "writable": false }));
        assert_eq!(listed[1]["owner"], "paw.templates", "a kind of the core");
        let wrong = book.put("template", "x", Some(json!({ "title": "No ending" })), None).unwrap_err();
        assert!(format!("{wrong:#}").contains("missing field `ending`"), "{wrong:#}");
    }

    #[test]
    fn a_clip_kind_gives_a_stream_kind_and_only_an_extensions_kind_takes_data() {
        let mut book = book_with_video();
        book.put("clip", "cues", Some(json!({ "gives": "midi" })), None).unwrap();
        book.put("clip", "film", Some(json!({ "gives": "video", "schema": { "file": { "type": "string" } } })), Some("film".into()))
            .unwrap();
        let wrong = book.put("clip", "lyrics", Some(json!({ "gives": "text" })), Some("lyrics".into())).unwrap_err();
        assert_eq!(wrong.to_string(), "the clip kind `lyrics` gives `text`, which is no stream kind");
        let kind = |name: &str| name.parse::<KindId<ClipFamily>>().unwrap();
        assert_eq!(book.data_clip(&kind("film")).unwrap().gives.as_str(), "video");
        assert_eq!(book.gives(&kind("nest")), Some("audio"), "a subproject clip of the core gives sound");
        assert!(book.data_clip(&kind("midi")).unwrap_err().to_string().starts_with("`midi` is a built-in kind of clip"));
        assert!(book.data_clip(&kind("lyrics")).unwrap_err().to_string().starts_with("no clip kind `lyrics`"));
        assert!(book.data_clip(&kind("cues")).is_ok(), "a kind of the user's config takes data");
        let listed = serde_json::to_value(book.list(Some("clip")).unwrap()).unwrap();
        let owners: Vec<&str> = listed.as_array().unwrap().iter().map(|k| k["owner"].as_str().unwrap()).collect();
        assert_eq!(
            owners,
            ["paw.clips", "the user", "paw.clips", "film", "paw.clips", "paw.clips"],
            "audio, cues, curve, film, midi and nest, by name"
        );
        assert_eq!(listed[3]["gives"], "video");
        assert_eq!(listed[4]["writable"], false, "a kind with no schema is read only for a tool");
    }
}
