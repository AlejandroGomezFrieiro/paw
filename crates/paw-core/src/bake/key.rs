//! What a bake is known by: its job as canonical JSON, hashed.
//!
//! ```text
//! input_key = H( "paw.bake/2\n" ‖ canonical_json(job) )
//! entry     = hex( H( input_key ‖ tool )[0..16] )
//! ```
//!
//! The job names its sources by the hash of their bytes, never by a path,
//! so a moved or copied file finds its entries again. `tool` names who made
//! the entry ("paw.peaks/1"): a new baker is a new entry, never a wrong one.
//!
//! `H` is [`Hasher`], BLAKE3 (`media::hash`), the hash that names sources.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize};

use crate::media::hash;
use crate::model::{AudioEdit, SourceHash, StretchMode as Mode};

/// The format of a key: a change of the canonical form is a new prefix.
const PREFIX: &[u8] = b"paw.bake/2\n";

/// The hash of keys and sources. The one place that names the algorithm.
pub(crate) struct Hasher(hash::Incremental);

impl Hasher {
    pub(crate) fn new() -> Self {
        Self(hash::Incremental::new())
    }

    pub(crate) fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }

    pub(crate) fn finish(self) -> Digest {
        Digest(*self.0.finish().as_bytes())
    }
}

impl Default for Hasher {
    fn default() -> Self {
        Self::new()
    }
}

/// 32 bytes of [`Hasher`]: a job's input key. (A source is named by
/// [`SourceHash`], the same hash of its bytes.)
/// Written as 64 hex digits.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Digest(pub [u8; 32]);

impl fmt::Display for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

impl fmt::Debug for Digest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl Serialize for Digest {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

/// Why a text is not a [`Digest`].
#[derive(Debug, thiserror::Error)]
#[error("{0:?} is not the key of a bake (64 hexadecimal digits)")]
pub(crate) struct BadDigest(String);

impl FromStr for Digest {
    type Err = BadDigest;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        blake3::Hash::from_hex(text).map(|hash| Self(*hash.as_bytes())).map_err(|_| BadDigest(text.to_owned()))
    }
}

impl<'de> Deserialize<'de> for Digest {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?.parse().map_err(serde::de::Error::custom)
    }
}

/// The kind of output of a bake.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Stream {
    Sound,
    Picture,
    Data,
}

/// What a bake makes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Output {
    pub stream: Stream,
    /// Frames a second of sound or picture.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rate: Option<u32>,
    /// The form of a data output ("peaks"), or of a helper's file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

/// One input of a bake.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged, deny_unknown_fields)]
pub(crate) enum Input {
    /// A whole source file, by the hash of its bytes.
    File { source: SourceHash },
    /// A range of frames of one stream of a source.
    Range {
        hash: SourceHash,
        stream: u16,
        from: u64,
        to: u64,
        reverse: bool,
    },
    /// The output of another bake: keys chain.
    Bake { key: Digest },
}

/// What a bake does, with the parameters of that operation: `op` and
/// `params` in the job. The operations are a closed set, so each has its
/// own shape of parameters.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", content = "params", rename_all = "lowercase")]
pub(crate) enum Operation {
    /// Stretch, warp or shift a sound, after its edit list.
    Stretch(StretchParams),
    /// Apply the edit list of a sound, with no stretch.
    Edit(StretchParams),
    /// The waveform overview of a sound.
    Peaks(PeaksParams),
    /// A render of a part or a block of a subproject as a freeze plays it
    /// (`freeze.rs`).
    Render(RenderParams),
}

/// The parameters of a stretch or of an edit list. The floats are kept as
/// their bits: exact, and never NaN in the JSON.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct StretchParams {
    /// The warp, as `Warp::bits` gives it.
    pub warp: Vec<u64>,
    /// The shift in semitones.
    pub pitch: u64,
    pub mode: Mode,
    pub formants: bool,
    pub edits: Vec<AudioEdit>,
}

/// The parameters of a waveform overview.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PeaksParams {
    /// The frames of each point of the overview.
    pub block: u32,
}

/// The parameters of a render of a freeze. The stamps of its key say what
/// it plays (`freeze::key`): its sources are in them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RenderParams {
    /// `part` or `block`.
    pub scope: String,
    pub key: crate::model::freeze::key::Stamps,
    /// The seconds after the end, as their bits.
    pub tail: u64,
    /// The beats from the start to the end, as their bits.
    pub beats: u64,
}

/// Everything a bake needs, and nothing else: the key is the hash of this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct BakeJob {
    #[serde(flatten)]
    pub operation: Operation,
    /// Of the operation's meaning.
    pub version: u32,
    pub inputs: Vec<Input>,
    pub output: Output,
}

/// Teal gives a job as a union of records with `where` (the kind of each
/// job and each input), which a schema does not give: the record is
/// `types.BakeJob` of runtime/lua/paw/types.tl.
impl schemars::JsonSchema for BakeJob {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "BakeJob".into()
    }

    fn json_schema(_: &mut schemars::SchemaGenerator) -> schemars::Schema {
        schemars::json_schema!({ "x-teal": "BakeJob" })
    }
}

impl BakeJob {
    /// The job as one text: compact JSON with every map's keys sorted
    /// (`serde_json` without `preserve_order`, as paw builds it; CK-A6's
    /// form), numbers as `float_roundtrip` writes them. The parameters hold
    /// no NaN or infinity: the floats of a stretch are kept as bits, and a
    /// gain or a pencil value is checked as the edit is made.
    pub(crate) fn canonical(&self) -> Vec<u8> {
        let value = serde_json::to_value(self).expect("a job is plain data");
        serde_json::to_vec(&value).expect("a value is JSON")
    }

    /// What was asked: the hash of the canonical job.
    pub(crate) fn input_key(&self) -> Digest {
        let mut hasher = Hasher::new();
        hasher.update(PREFIX);
        hasher.update(&self.canonical());
        hasher.finish()
    }
}

/// The name of a cache entry: what was asked and who made it. 128 bits,
/// written as 32 hex digits; the entry keeps the whole input key.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct EntryKey {
    pub input: Digest,
    pub tool: String,
}

impl EntryKey {
    pub(crate) fn new(job: &BakeJob, tool: impl Into<String>) -> Self {
        Self {
            input: job.input_key(),
            tool: tool.into(),
        }
    }

    /// The entry's name in the cache.
    pub(crate) fn id(&self) -> String {
        let mut hasher = Hasher::new();
        hasher.update(&self.input.0);
        hasher.update(self.tool.as_bytes());
        let full = hasher.finish().to_string();
        full[..32].to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn job() -> BakeJob {
        BakeJob {
            operation: Operation::Stretch(StretchParams {
                warp: vec![0, 1, 20, 3],
                pitch: 0,
                mode: Mode::Tonal,
                formants: false,
                edits: vec![AudioEdit::Reverse],
            }),
            version: 3,
            inputs: vec![Input::Range {
                hash: SourceHash::from_bytes([7; 32]),
                stream: 0,
                from: 0,
                to: 960_000,
                reverse: true,
            }],
            output: Output {
                stream: Stream::Sound,
                rate: Some(48_000),
                format: None,
            },
        }
    }

    #[test]
    fn a_fixed_job_has_a_fixed_key() {
        let job = job();
        assert_eq!(
            String::from_utf8(job.canonical()).unwrap(),
            r#"{"inputs":[{"from":0,"hash":"b3:0707070707070707070707070707070707070707070707070707070707070707","reverse":true,"stream":0,"to":960000}],"op":"stretch","output":{"rate":48000,"stream":"sound"},"params":{"edits":[{"kind":"reverse"}],"formants":false,"mode":"tonal","pitch":0,"warp":[0,1,20,3]},"version":3}"#
        );
        // Golden: a change here is a change of every key, so of the format
        // (a new PREFIX) or of the hash (a new Hasher). Checked with b3sum.
        let key = EntryKey::new(&job, "paw.stretch/3");
        assert_eq!(key.input.to_string(), GOLDEN_INPUT);
        assert_eq!(key.id(), GOLDEN_ENTRY);
    }

    #[test]
    fn a_job_read_from_its_json_has_the_same_key_and_a_bad_key_is_refused() {
        let text = serde_json::to_string(&job()).expect("a job is plain data");
        let read: BakeJob = serde_json::from_str(&text).expect("the job reads back");
        assert_eq!(read.input_key().to_string(), GOLDEN_INPUT);
        let chained: Input = serde_json::from_value(serde_json::json!({ "key": GOLDEN_INPUT })).expect("a chained input");
        assert_eq!(chained, Input::Bake { key: GOLDEN_INPUT.parse().expect("a key") });
        let bad = serde_json::from_value::<Input>(serde_json::json!({ "key": "5b85" }));
        assert!(bad.is_err(), "a key of 4 digits is no key");
        let source = format!("b3:{}", "07".repeat(32));
        let both = serde_json::from_value::<Input>(serde_json::json!({ "source": source, "hash": source }));
        assert!(both.is_err(), "an input of two kinds is refused");
    }

    const GOLDEN_INPUT: &str = "765f75d4e2cd73eb42a8b17026510ba6913b024dcec1d413eb5ca46ddaf7bc41";
    const GOLDEN_ENTRY: &str = "e2687f40088cdc8e309bbfc9fe4b2911";
}
