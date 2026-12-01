//! paw's schema for the chain language (`paw chain schema`): the kinds of
//! stream that `paw.kinds` defined, the roles of a node of the part's graph, each kind of device
//! that the registry has (built-in, CLAP, VST3, LV2 and Lua), the kinds of
//! split of the registry (`paw_types::chain::kinds`), and the kinds of
//! modulator, as the generic crate `chain-syntax` reads them.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
#![expect(clippy::float_cmp, reason = "debt: pay down")]

use chain_syntax::{Count, Kind, Param, ParamValue, Port, Schema, SplitKind, Stream, Trait, Unit};
use paw_engine::{Category, DeviceFormat, DeviceInfo, ParamInfo};

use crate::model::chain::{BuiltinSplit, Fields, KindSpec, SplitImpl, SplitKinds};

mod params;

use params::params_of;

/// The kinds that a host can lack, by their prefix: a plugin that is not
/// installed on this machine, or a Lua device of an extension that is not
/// loaded. The check gives a warning for one, not an error.
const OPEN_PREFIXES: [&str; 4] = ["clap:", "vst3:", "lv2:", "lua:"];

/// The schema of the kinds of device that `session` has now, as JSON: what
/// `paw chain schema` prints and `paw.api.chain_schema` gives.
pub(crate) fn json(session: &crate::session::Session) -> String {
    of(session).to_json()
}

/// The schema of the kinds of device that `session` has now.
pub(crate) fn of(session: &crate::session::Session) -> Schema {
    let devices = session.host.registry.iter().map(|factory| (factory.info(), factory.ports().outputs.len()));
    let mut schema = schema(devices, session.doc.split_kinds(), session.doc.kinds.streams());
    schema.producers = session.doc.kinds.schema_producers();
    schema
}

/// The schema of the kinds of device in `devices`, with the kinds of
/// stream `streams`, paw's roles of a node, the kinds of split of `kinds`,
/// and paw's kinds of modulator.
pub(crate) fn schema<'a>(
    devices: impl IntoIterator<Item = (&'a DeviceInfo, usize)>,
    kinds: &SplitKinds,
    streams: impl IntoIterator<Item = &'a Stream>,
) -> Schema {
    let mut schema = Schema::new("paw");
    schema.streams = streams.into_iter().cloned().collect();
    schema.default_ports = vec![port("in", "audio", false), port("out", "audio", true), state_port()];
    schema.nodes = nodes();
    schema.io = io();
    schema.devices = devices.into_iter().map(|(info, pairs)| device(info, pairs)).collect();
    schema.splits = splits(kinds);
    schema.modulators = modulators();
    schema.open_prefixes = OPEN_PREFIXES.map(String::from).to_vec();
    schema
}

/// `schema` with the fields of a device that the text of a part graph
/// gives besides its parameters: `bypass`, `offline`, `key` (the part that
/// it listens to), `key_pre` (ADR 0089), and `out2` and up for the part
/// that each further output pair plays into.
pub(crate) fn with_device_fields(mut schema: Schema) -> Schema {
    let switch = |key: &str, name: &str| Param {
        key: key.into(),
        name: name.into(),
        label: String::new(),
        description: String::new(),
        value: ParamValue::Switch { default: Some(false) },
    };
    let key = Param {
        key: "key".into(),
        name: "Side-chain".into(),
        label: String::new(),
        description: String::new(),
        value: ParamValue::Source { stream: Some("audio".into()), main: false },
    };
    let fields = [switch("bypass", "Bypass"), switch("offline", "Offline"), key.clone(), switch("key_pre", "Side-chain before the fader")];
    for kind in schema.devices.iter_mut().filter(|kind| !kind.open_params) {
        let pairs: Vec<Param> = kind
            .ports
            .iter()
            .flatten()
            .filter(|port| port.out && !port.main)
            .map(|port| Param { key: port.port.clone(), name: format!("Output pair {}", &port.port[3..]), ..key.clone() })
            .collect();
        for field in fields.iter().chain(&pairs) {
            if !kind.params.iter().any(|param| param.key == field.key) {
                kind.params.push(field.clone());
            }
        }
    }
    schema
}

/// `pairs` is the number of output pairs of the device, the main one
/// included: each further pair is a port `out2`, `out3`, and so on.
fn device(info: &DeviceInfo, pairs: usize) -> Kind {
    Kind {
        kind: info.kind.clone(),
        name: info.name.clone(),
        // A value that the device only shows is not a field of the text.
        params: info.params.iter().filter(|param| !param.read_only).map(param).collect(),
        // A plugin with no parameters in its description has them only
        // for each instance (`DeviceInfo::params`).
        open_params: info.params.is_empty() && info.format != DeviceFormat::Builtin,
        // An instrument plays the notes that come in; an effect has the
        // default ports, audio in and out. Each takes a state lane.
        ports: device_ports(info, pairs),
        traits: traits(&info.features),
        ..Kind::default()
    }
}

/// The ports of a device that has more than the default ones: the notes of
/// an instrument, and each further output pair.
fn device_ports(info: &DeviceInfo, pairs: usize) -> Option<Vec<Port>> {
    let instrument = info.category == Category::Instrument;
    if !instrument && pairs < 2 {
        return None;
    }
    let mut ports = if instrument {
        vec![port("notes", "midi", false), port("out", "audio", true), state_port()]
    } else {
        vec![port("in", "audio", false), port("out", "audio", true), state_port()]
    };
    ports.extend((2..=pairs).map(|pair| Port { main: false, ..port(&format!("out{pair}"), "audio", true) }));
    Some(ports)
}

/// The traits of the lints for the features of a device: CLAP's words, and
/// `lookahead` of paw's own effects.
fn traits(features: &[String]) -> Vec<Trait> {
    let mut traits: Vec<Trait> = features
        .iter()
        .filter_map(|feature| match feature.as_str() {
            "gate" | "expander" => Some(Trait::Gate),
            "distortion" => Some(Trait::Distortion),
            "limiter" => Some(Trait::Limiter),
            "lookahead" => Some(Trait::Lookahead),
            _ => None,
        })
        .collect();
    traits.dedup();
    traits
}

/// The input of a device that a state lane feeds: the wire of the lane
/// ends at `#<device>.state`.
fn state_port() -> Port {
    Port { main: false, ..port("state", "state", false) }
}

/// A main port of `stream`: an output when `out`.
fn port(name: &str, stream: &str, out: bool) -> Port {
    Port { port: name.into(), stream: stream.into(), props: Default::default(), main: true, out }
}

/// The roles of a node line, with the parameters and ports of each. A
/// strip takes notes for the instrument among its inserts, and audio. A
/// strip, a bus and the master give their sound after the fader at `out`,
/// and before it at `pre`, and a strip its MIDI at `midi`.
fn nodes() -> Vec<Kind> {
    let fader = params_of::<params::Fader>;
    let role = |kind: &str, params: Vec<Param>, ports: Option<Vec<Port>>| Kind { kind: kind.into(), params, ports, ..Kind::default() };
    let pre = || Port { main: false, ..port("pre", "audio", true) };
    let strip_ports = vec![
        port("in", "audio", false),
        port("notes", "midi", false),
        port("out", "audio", true),
        pre(),
        Port { main: false, ..port("midi", "midi", true) },
    ];
    let bus_ports = vec![port("in", "audio", false), port("out", "audio", true), pre()];
    vec![
        role("strip", fader(), Some(strip_ports)),
        role("bus", fader(), Some(bus_ports.clone())),
        role("master", fader(), Some(bus_ports)),
        role("send", params_of::<params::SendParams>(), None),
        role("vca", params_of::<params::Vca>(), Some(vec![port("out", "curve", true)])),
    ]
}

/// The kinds of input and output of a node line: a MIDI output port.
fn io() -> Vec<Kind> {
    let mut midi_out = port("notes", "midi", false);
    midi_out.main = true;
    vec![Kind {
        kind: "midi-out".into(),
        name: "MIDI output".into(),
        params: params_of::<params::MidiOut>(),
        ports: Some(vec![midi_out]),
        ..Kind::default()
    }]
}

fn param(info: &ParamInfo) -> Param {
    let (min, max, default) = (exact(info.min), exact(info.max), exact(info.default));
    let unit = unit(&info.unit);
    let value = if info.boolean {
        ParamValue::Switch { default: Some(default > min) }
    } else if !info.choices.is_empty() {
        // The default is the number of its step from `min`.
        let step = (default - min).round().max(0.0) as usize;
        ParamValue::Choice { choices: info.choices.clone(), default: info.choices.get(step).cloned() }
    } else {
        let whole = info.steps > 0 && f64::from(info.steps) == max - min;
        ParamValue::Number { unit, min: Some(min), max: Some(max), default: Some(default), integer: whole }
    };
    // A unit of paw that the language has not (`°`, `:1`, `x`) stays as a label.
    let label = if unit.is_none() && !info.boolean && info.choices.is_empty() { info.unit.clone() } else { String::new() };
    Param { key: info.key.clone(), name: info.name.clone(), label, description: String::new(), value }
}

/// The unit of the language for a unit as paw's devices write it.
fn unit(text: &str) -> Option<Unit> {
    match text.trim() {
        "st" | "semitones" => Some(Unit::Semitone),
        other => Unit::from_suffix(other),
    }
}

/// An `f32` of a device as the `f64` of its shortest decimal: 0.1 stays
/// 0.1, not 0.100000001490116.
fn exact(value: f32) -> f64 {
    format!("{value}").parse().unwrap_or(f64::from(value))
}

/// The kinds of split of `kinds`: the built-in kinds in their order, then
/// the other kinds. Each split has a dry and wet `mix` and an output
/// `gain`, and each branch a gain, a pan, a mute and a solo. A built-in
/// kind has the name, the title and the fields of its row: the text names
/// the kind `chain` (one branch in series) `rack`, as the header of a
/// document is `chain`.
fn splits(kinds: &SplitKinds) -> Vec<SplitKind> {
    kinds
        .in_order()
        .into_iter()
        .map(|(kind, found)| match found {
            SplitImpl::Builtin(row) => builtin_split(row),
            SplitImpl::Declared(spec) => split(kind.as_str(), "", spec),
        })
        .collect()
}

/// A split kind of the language with the parameters that each split has.
fn split(kind: &str, name: &str, spec: KindSpec) -> SplitKind {
    SplitKind {
        kind: kind.into(),
        name: name.into(),
        branches: Count { min: spec.min, max: spec.max },
        params: params_of::<params::Split>(),
        branch_params: params_of::<params::Branch>(),
        sum: None,
    }
}

/// A built-in kind of split, with the fields of its row.
fn builtin_split(row: &BuiltinSplit) -> SplitKind {
    let spec = row.spec;
    let mut kind = split(row.text, row.title, spec);
    match row.fields {
        Fields::Plain => {}
        Fields::Sum => kind.sum = Some("gain".into()),
        Fields::Crossovers => kind.params.push(Param {
            key: "xover".into(),
            name: "Crossovers".into(),
            label: String::new(),
            description: String::new(),
            value: ParamValue::List {
                unit: Some(Unit::Hertz),
                min: Some(20.0),
                max: Some(20000.0),
                count: Some(Count { min: spec.min - 1, max: spec.max - 1 }),
                ascending: true,
            },
        }),
        Fields::Zones => kind.branch_params.extend(params_of::<params::Zone>()),
        Fields::Select => kind.params.extend(params_of::<params::Select>()),
    }
    kind
}

/// The kinds of modulator of a chain.
fn modulators() -> Vec<Kind> {
    vec![
        Kind { kind: "macro".into(), name: "Macro".into(), params: params_of::<params::Macro>(), ..Kind::default() },
        Kind { kind: "lfo".into(), name: "LFO".into(), params: params_of::<params::Lfo>(), ..Kind::default() },
        Kind { kind: "follower".into(), name: "Follower".into(), params: params_of::<params::Follower>(), ..Kind::default() },
        Kind { kind: "midi".into(), name: "MIDI".into(), params: params_of::<params::Midi>(), ..Kind::default() },
        Kind { kind: "random".into(), name: "Random".into(), params: params_of::<params::Random>(), ..Kind::default() },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use chain_syntax::TimeBase;


    /// The kinds of stream that the runtime defines when paw starts
    /// (`runtime/lua/paw/kinds/streams.tl`).
    fn streams() -> Vec<Stream> {
        let stream = |stream: &str, name: &str, time: TimeBase, control: bool| Stream {
            stream: stream.into(),
            name: name.into(),
            time: Some(time),
            records: true,
            control,
            props: Vec::new(),
        };
        vec![
            stream("audio", "Audio", TimeBase::Samples, false),
            stream("midi", "MIDI", TimeBase::Beats, false),
            stream("curve", "Curve", TimeBase::Beats, true),
        ]
    }

    fn kind_of<'a>(schema: &'a Schema, kind: &str) -> &'a Kind {
        schema.device(kind).unwrap_or_else(|| panic!("the schema has `{kind}`"))
    }

    #[test]
    fn the_schema_has_each_built_in_device_and_a_part_of_them_checks() {
        let registry = paw_engine::Registry::with_builtins();
        let schema = schema(registry.iter().map(|factory| (factory.info(), factory.ports().outputs.len())), &SplitKinds::builtin(), &streams());
        assert_eq!(schema.devices.len(), registry.iter().count(), "one kind for each device");
        // The JSON that `paw chain schema` writes loads again as the same schema.
        let loaded = Schema::from_json(&schema.to_json()).expect("paw's schema loads");
        assert_eq!(loaded, schema);
        // An effect before the instrument passes the notes on to it.
        let text = "chain 2\nstrip #1 gain=-3dB\n  compressor #2\n  synth #3\n  layer #4\n    | Dry\n    | Wet gain=-6dB\n      clap:org.example.missing #5\nbus #6\nsend #7 level=-12dB\nvca #8\n#1 -> #6\n#1 -> #7\n#7 -> #6\n#8 -> #6.gain\n";
        let errors: Vec<String> = chain_syntax::check_text(text, &schema, None)
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.is_error())
            .map(ToString::to_string)
            .collect();
        assert_eq!(errors, Vec::<String>::new(), "paw's kinds check");
    }

    #[test]
    fn a_device_with_several_output_pairs_has_a_port_for_each_further_pair() {
        let registry = paw_engine::Registry::with_builtins();
        let schema = schema(registry.iter().map(|factory| (factory.info(), factory.ports().outputs.len())), &SplitKinds::builtin(), &streams());
        let ports = |kind: &str| -> Vec<String> {
            kind_of(&schema, kind).ports.iter().flatten().map(|port| format!("{}{}", port.port, if port.main { "" } else { "*" })).collect()
        };
        assert_eq!(ports("drums"), ["notes", "out", "state*", "out2*", "out3*", "out4*", "out5*", "out6*", "out7*"], "the kit has its six further pairs");
        assert_eq!(ports("compressor"), Vec::<String>::new(), "a device with one pair has the default ports");
    }

    #[test]
    fn a_plugin_parameter_takes_the_type_and_the_unit_of_its_description() {
        let params = vec![
            ParamInfo { boolean: true, ..ParamInfo::new("Bypass").range(0.0, 1.0).default_value(1.0) },
            ParamInfo::choice("Mode", &["clean", "tube"], 1),
            ParamInfo::new("Drive").range(-12.0, 12.0).default_value(0.1).unit("dB"),
            ParamInfo { steps: 4, ..ParamInfo::new("Voices").range(1.0, 5.0).default_value(2.0) },
            ParamInfo::new("Angle").range(0.0, 360.0).default_value(90.0).unit("°"),
            ParamInfo { read_only: true, ..ParamInfo::new("Meter").range(0.0, 1.0).default_value(0.0) },
        ];
        let info = DeviceInfo { kind: "clap:org.example.amp".into(), format: DeviceFormat::Clap, params, ..DeviceInfo::default() };
        let schema = schema([(&info, 1)], &SplitKinds::builtin(), &[]);
        let amp = kind_of(&schema, "clap:org.example.amp");
        let values: Vec<(&str, &str, &ParamValue)> =
            amp.params.iter().map(|param| (param.key.as_str(), param.label.as_str(), &param.value)).collect();
        assert_eq!(
            values,
            [
                ("Bypass", "", &ParamValue::Switch { default: Some(true) }),
                ("Mode", "", &ParamValue::Choice { choices: vec!["clean".into(), "tube".into()], default: Some("tube".into()) }),
                (
                    "Drive",
                    "",
                    &ParamValue::Number { unit: Some(Unit::Decibel), min: Some(-12.0), max: Some(12.0), default: Some(0.1), integer: false }
                ),
                ("Voices", "", &ParamValue::Number { unit: None, min: Some(1.0), max: Some(5.0), default: Some(2.0), integer: true }),
                ("Angle", "°", &ParamValue::Number { unit: None, min: Some(0.0), max: Some(360.0), default: Some(90.0), integer: false }),
            ],
            "the parameters of the plugin; the meter that it only shows is not one"
        );
        assert!(!amp.open_params);
        let unknown = DeviceInfo { kind: "vst3:Amp".into(), format: DeviceFormat::Vst3, ..DeviceInfo::default() };
        assert!(device(&unknown, 1).open_params, "a plugin with no parameters known has them for each instance");
    }

    #[test]
    fn the_kinds_of_split_are_those_of_the_registry() {
        use crate::model::kinds::Owner;
        let mut kinds = SplitKinds::builtin();
        let spec = KindSpec { min: 2, max: 3, first: 2 };
        kinds.define("drums.transient".parse().unwrap(), spec, Owner::Extension("drums".into())).unwrap();
        let schema = schema([], &kinds, &[]);
        let counts: Vec<(&str, usize, usize)> =
            schema.splits.iter().map(|s| (s.kind.as_str(), s.branches.min, s.branches.max)).collect();
        assert_eq!(
            counts,
            [
                ("rack", 1, 1),
                ("layer", 1, 16),
                ("band", 2, 6),
                ("ms", 2, 2),
                ("lr", 2, 2),
                ("key", 1, 16),
                ("vel", 1, 16),
                ("select", 1, 16),
                ("drums.transient", 2, 3),
            ],
            "the built-in kinds with the branches the model takes, then the extension's"
        );
    }
}
