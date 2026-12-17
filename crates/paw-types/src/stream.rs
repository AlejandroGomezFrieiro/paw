//! The type of a stream: a base kind of the stream family (`midi`,
//! `audio`, `curve`, `state`, or a kind of an extension) plus properties,
//! such as the channels of audio or the frame rate of a video.
//!
//! The base kind declares the properties that it takes. The registry of
//! stream kinds checks a type against them; this module only holds the
//! values and their file form:
//!
//! ```json
//! { "base": "audio", "props": { "channels": 2 } }
//! ```

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::kinds::{KindId, StreamFamily};

/// A base kind plus properties. A type with no properties writes no
/// `props`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct StreamType {
    pub base: KindId<StreamFamily>,
    #[serde(default, skip_serializing_if = "Props::is_empty")]
    #[cfg_attr(feature = "schemars", schemars(with = "BTreeMap<String, String>", extend("x-teal" = "StreamProps")))]
    pub props: Props,
}

impl StreamType {
    /// The type of `base` with no properties.
    pub fn of(base: KindId<StreamFamily>) -> Self {
        Self { base, props: Props::default() }
    }

    /// The type of the built-in base kind `base` with the property `key`
    /// at `value`.
    ///
    /// # Panics
    ///
    /// When `base` is not a kind name: the callers give the names of the
    /// built-in kinds.
    #[must_use]
    pub fn with(base: &str, key: &str, value: Prop) -> Self {
        let mut ty = Self::of(base.parse().expect("the name of a built-in stream kind"));
        ty.props.insert(key, value);
        ty
    }

    /// The value of the property `key`: its own, or else the default of
    /// its built-in base kind.
    pub fn prop(&self, key: &str) -> Option<Prop> {
        self.props.get(key).cloned().or_else(|| builtin_default(self.base.as_str(), key))
    }

    /// How a wire from a port of this type joins a port that needs
    /// `wanted`: the types agree, a built-in live converter joins them, or
    /// a property is missing.
    pub fn join(&self, wanted: &StreamType) -> Join {
        if self.base != wanted.base {
            return Join::Gap(Gap::Stream { given: self.base.to_string(), wanted: wanted.base.to_string() });
        }
        let missing: Vec<(&str, &Prop)> =
            wanted.props.iter().filter(|(key, value)| self.prop(key).as_ref() != Some(*value)).collect();
        let Some(&(key, value)) = missing.first() else { return Join::Same };
        let converter = LIVE_CONVERTERS.iter().find(|converter| {
            missing.iter().all(|(key, _)| *key == converter.key) && converter.joins(self, wanted)
        });
        match converter {
            Some(converter) => Join::Convert(converter),
            None => Join::Gap(Gap::Prop {
                base: self.base.to_string(),
                key: key.to_owned(),
                wanted: value.clone(),
                given: self.prop(key),
            }),
        }
    }
}

/// The default of the property `key` of the built-in base kind `base`:
/// two channels of audio, and MIDI with no lyrics. The core defines the
/// same defaults for `paw.kinds` (`runtime/lua/paw/kinds.tl`).
pub fn builtin_default(base: &str, key: &str) -> Option<Prop> {
    match (base, key) {
        ("audio", "channels") => Some(Prop::Count(2)),
        ("midi", "lyrics") => Some(Prop::Flag(false)),
        _ => None,
    }
}

/// A converter that the engine runs on the audio thread: it changes one
/// count property of one base kind and allocates nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Converter {
    /// The name of its producer kind: the word that the graph shows.
    pub kind: &'static str,
    pub title: &'static str,
    pub base: &'static str,
    pub key: &'static str,
    /// The value of `key` that it takes.
    pub from: u32,
    /// The value of `key` that it gives.
    pub to: u32,
}

impl Converter {
    /// Whether it takes `given` and gives `wanted`.
    fn joins(&self, given: &StreamType, wanted: &StreamType) -> bool {
        given.base.as_str() == self.base
            && given.prop(self.key) == Some(Prop::Count(self.from))
            && wanted.prop(self.key) == Some(Prop::Count(self.to))
    }

    /// The type of its input, or of its output when `out`.
    pub fn port_type(&self, out: bool) -> StreamType {
        StreamType::with(self.base, self.key, Prop::Count(if out { self.to } else { self.from }))
    }
}

/// The built-in live converters: two channels to one, and one to two.
pub const LIVE_CONVERTERS: [Converter; 2] = [
    Converter { kind: "mono", title: "To mono", base: "audio", key: "channels", from: 2, to: 1 },
    Converter { kind: "stereo", title: "To stereo", base: "audio", key: "channels", from: 1, to: 2 },
];

/// The built-in live converter `kind`, if there is one.
pub fn live_converter(kind: &str) -> Option<&'static Converter> {
    LIVE_CONVERTERS.iter().find(|converter| converter.kind == kind)
}

/// How a wire joins two types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Join {
    Same,
    /// The types differ, and this converter goes on the wire.
    Convert(&'static Converter),
    Gap(Gap),
}

/// Why no wire joins two types.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Gap {
    /// The base kinds differ.
    Stream { given: String, wanted: String },
    /// The base kinds agree, and the property `key` differs, with no
    /// converter between the two values.
    Prop { base: String, key: String, wanted: Prop, given: Option<Prop> },
}

impl Gap {
    /// The refusal of a wire from the end named `from` to the end named
    /// `to`, in the words of the check of the chain language (E213).
    pub fn message(&self, from: &str, to: &str) -> String {
        match self {
            Self::Stream { given, wanted } => format!("{to} takes {wanted}, and {from} gives {given}"),
            Self::Prop { base, key, wanted, given } => {
                let has = given.as_ref().map_or_else(|| format!("no `{key}`"), |has| format!("{key}={}", has.word()));
                format!("{to} needs {base} with {key}={}, and {from} gives {has}, and paw has no converter", wanted.word())
            }
        }
    }
}

/// The properties of a stream type by name, in the order of their names.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Props(BTreeMap<String, Prop>);

impl Props {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&Prop> {
        self.0.get(name)
    }

    /// Set the property `name`, and give the value that it had.
    pub fn insert(&mut self, name: impl Into<String>, value: Prop) -> Option<Prop> {
        self.0.insert(name.into(), value)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &Prop)> {
        self.0.iter().map(|(name, value)| (name.as_str(), value))
    }
}

/// The value of one property. The file writes a flag as `true`, a count
/// as `2`, a ratio as `[30000, 1001]` and a word as `"stereo"`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Prop {
    Flag(bool),
    Count(u32),
    /// A numerator and a denominator, as a frame rate of 30000/1001.
    Ratio(u32, u32),
    Word(String),
}

impl Prop {
    /// The value as the chain language writes it: a flag as `on` or `off`.
    pub fn word(&self) -> String {
        match self {
            Self::Flag(on) => if *on { "on" } else { "off" }.to_owned(),
            other => other.to_string(),
        }
    }
}

impl fmt::Display for Prop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Flag(on) => on.fmt(f),
            Self::Count(n) => n.fmt(f),
            Self::Ratio(n, d) => write!(f, "{n}/{d}"),
            Self::Word(word) => f.write_str(word),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stream_type_round_trips_with_each_kind_of_property() {
        let text = r#"{"base":"video","props":{"alpha":false,"channels":2,"layout":"stereo","rate":[30000,1001]}}"#;
        let read: StreamType = serde_json::from_str(text).expect("a stream type");
        assert_eq!(read.base.as_str(), "video");
        assert_eq!(read.props.get("rate"), Some(&Prop::Ratio(30000, 1001)));
        assert_eq!(read.props.get("channels"), Some(&Prop::Count(2)));
        assert_eq!(read.props.get("alpha"), Some(&Prop::Flag(false)));
        assert_eq!(read.props.get("layout"), Some(&Prop::Word("stereo".into())));
        assert_eq!(serde_json::to_string(&read).unwrap(), text, "written as it was read");
        let bare = StreamType::of("midi".parse().unwrap());
        assert_eq!(serde_json::to_string(&bare).unwrap(), r#"{"base":"midi"}"#, "no props, no key");
        assert!(serde_json::from_str::<StreamType>(r#"{"base":"Midi"}"#).is_err(), "a base is a kind name");
    }

    fn audio(channels: u32) -> StreamType {
        StreamType::with("audio", "channels", Prop::Count(channels))
    }

    #[test]
    fn a_wire_joins_two_types_the_same_by_a_converter_or_names_the_missing_property() {
        let bare_audio = StreamType::of("audio".parse().unwrap());
        assert_eq!(bare_audio.join(&audio(2)), Join::Same, "audio with no channels has two");
        assert_eq!(audio(2).join(&audio(1)), Join::Convert(live_converter("mono").unwrap()));
        assert_eq!(audio(1).join(&audio(2)), Join::Convert(live_converter("stereo").unwrap()));
        let Join::Gap(wide) = audio(2).join(&audio(6)) else { panic!("no converter from 2 to 6 channels") };
        assert_eq!(wide.message("Lead", "Surround"), "Surround needs audio with channels=6, and Lead gives channels=2, and paw has no converter");
        let sung = StreamType::with("midi", "lyrics", Prop::Flag(true));
        let Join::Gap(lyrics) = StreamType::of("midi".parse().unwrap()).join(&sung) else { panic!("no lyrics") };
        assert_eq!(lyrics.message("\"Chords\"", "Singer"), "Singer needs midi with lyrics=on, and \"Chords\" gives lyrics=off, and paw has no converter");
        let Join::Gap(stream) = audio(2).join(&sung) else { panic!("audio is no MIDI") };
        assert_eq!(stream.message("Bass", "Singer"), "Singer takes midi, and Bass gives audio");
    }
}
