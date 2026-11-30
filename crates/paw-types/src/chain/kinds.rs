//! The kinds of split: the table of the built-in kinds, the kinds that
//! extensions add, and their registry.
//!
//! A split names its kind (`"band"`) and keeps the values of its kind in
//! `Split::values` (the crossovers of a band split). Each built-in kind is
//! one row of the table ([`BuiltinSplit`]): its branches, the fields that
//! the schema of the chain language gives it, the values of a new split,
//! the check of its values, and what the engine plays for it. The model,
//! the schema (`chain_schema.rs` of paw-core) and the engine compiler
//! (`paw_engine::plan`) read the row, so a new kind is one row, and one
//! branch of the engine compiler when it needs a new [`Sound`].
//!
//! The registry is a [`Kinds`] of the split family: the built-in kinds are
//! entries of owner `paw.chain`, and an extension adds a kind with the
//! number of branches it takes. The core checks the values of a built-in
//! kind; an extension's values are its own.
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::ops::RangeInclusive;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use super::{ChainError, MAX_BRANCHES, Split, SplitLink};
use crate::kinds::{KindId, Kinds, ModulatorFamily, Owner, SplitFamily};

/// The name of a kind of split.
pub type SplitKind = KindId<SplitFamily>;

/// The name of a kind of modulator.
pub type ModulatorKind = KindId<ModulatorFamily>;

/// The kinds of modulator that the engine runs. Another kind (of an
/// extension) is kept as it was read, and moves nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuiltinModulator {
    /// A wave: `rate` (Hz) or `sync` (a note value, as `1/4`), `shape`
    /// (sine, triangle, square, saw) and `phase` (%).
    Lfo,
    /// The level of the input of its split: `attack` and `release` (ms).
    Follower,
    /// A value of the notes and controllers that come into the chain:
    /// `source` (velocity, key, cc, pressure, bend) and `cc` (0 to 127).
    Midi,
    /// A new random value at `rate` (Hz), held, and glided by `smooth` (0 to 1).
    Random,
}

impl BuiltinModulator {
    pub const ALL: [BuiltinModulator; 4] = [Self::Lfo, Self::Follower, Self::Midi, Self::Random];

    pub fn word(self) -> &'static str {
        match self {
            Self::Lfo => "lfo",
            Self::Follower => "follower",
            Self::Midi => "midi",
            Self::Random => "random",
        }
    }

    /// The built-in kind that `kind` names, if it names one.
    pub fn of(kind: &ModulatorKind) -> Option<Self> {
        Self::ALL.into_iter().find(|b| b.word() == kind.as_str())
    }

    pub fn kind(self) -> ModulatorKind {
        self.word().parse().expect("a built-in kind of modulator has a valid name")
    }
}

/// The registry of the kinds of split. Not part of the project.
pub type SplitKinds = Kinds<SplitFamily, SplitImpl>;

/// The owner of the built-in kinds.
pub const PAW: Owner = Owner::Paw("paw.chain");

/// What paw keeps for a kind of split.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitImpl {
    /// A kind of the core, which paw checks and plays: its row.
    Builtin(&'static BuiltinSplit),
    /// A kind that an extension defined: the branches it takes.
    Declared(KindSpec),
}

/// What the engine plays for a split: how its input goes into its
/// branches. Each one is one branch of the engine compiler.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// A copy of the input into each branch, summed.
    Layer,
    /// One band of frequencies into each branch, at the crossovers of the
    /// value `xover`, or at [`default_crossovers`] when they do not fit.
    Band,
    /// Mid into the first branch, side into the second.
    MidSide,
    /// Left into the first branch, right into the second.
    LeftRight,
    /// A copy of the input into each branch, with the notes of its key zone.
    Keys,
    /// A copy of the input into each branch, with the notes of its velocity
    /// zone.
    Velocities,
    /// Only the branch of the value `index` (from 0) plays; the first when
    /// the index is past the last.
    Select,
}

/// Why the engine plays only the first branch of a split, in series.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unplayed {
    /// The kind is defined, but the engine has no sound for it yet.
    NotYet,
    /// No loaded extension defines the kind.
    Absent,
}

/// The fields of the chain language that a kind adds to the fields that
/// each split and each branch has (a mix, a gain, a pan).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fields {
    /// None.
    Plain,
    /// None, and the gains of the branches add up.
    Sum,
    /// The crossovers `xover`.
    Crossovers,
    /// The zone of each branch.
    Zones,
    /// The `index`, `fade` and `mode` of a selector.
    Select,
}

/// A built-in kind of split: one row of the table of kinds.
#[derive(Debug)]
pub struct BuiltinSplit {
    /// The kind's name in a file and in `paw.chain`.
    pub word: &'static str,
    /// The kind's name in the chain language.
    pub text: &'static str,
    /// The kind's name in the schema of the chain language.
    pub title: &'static str,
    pub spec: KindSpec,
    /// What the engine plays; `None` while it plays the first branch.
    pub sound: Option<Sound>,
    pub fields: Fields,
    /// The values of a new split of the kind with this many branches.
    pub first_values: fn(usize) -> Map<String, Value>,
    /// Check the values of a split of the kind with this many branches.
    pub check: fn(&Map<String, Value>, usize) -> Result<(), ChainError>,
}

/// Two rows are one kind when they have one name.
impl PartialEq for BuiltinSplit {
    fn eq(&self, other: &Self) -> bool {
        self.word == other.word
    }
}

impl Eq for BuiltinSplit {}

/// The modes of a `select` split.
const SELECT_MODES: [&str; 4] = ["manual", "round-robin", "keyswitch", "cc"];

impl BuiltinSplit {
    /// One branch in series: a rack, and the root of each chain.
    pub const CHAIN: &'static Self = &Self {
        word: "chain",
        text: "rack",
        title: "Rack",
        spec: KindSpec { min: 1, max: 1, first: 1 },
        sound: Some(Sound::Layer),
        fields: Fields::Plain,
        first_values: no_values,
        check: no_check,
    };
    /// A copy of the input into each branch, summed.
    pub const LAYER: &'static Self = &Self {
        word: "layer",
        text: "layer",
        title: "Layer",
        spec: KindSpec { min: 1, max: MAX_BRANCHES, first: 2 },
        sound: Some(Sound::Layer),
        fields: Fields::Sum,
        first_values: no_values,
        check: no_check,
    };
    /// Frequency bands, one for each branch. Values: `xover`, the
    /// crossovers in Hz, low to high, one fewer than the branches.
    pub const BAND: &'static Self = &Self {
        word: "band",
        text: "band",
        title: "Band split",
        spec: KindSpec { min: 2, max: 6, first: 3 },
        sound: Some(Sound::Band),
        fields: Fields::Crossovers,
        first_values: band_values,
        check: check_band,
    };
    /// Mid (branch 1) and side (branch 2).
    pub const MS: &'static Self = &Self {
        word: "ms",
        text: "ms",
        title: "Mid and side",
        spec: KindSpec { min: 2, max: 2, first: 2 },
        sound: Some(Sound::MidSide),
        fields: Fields::Plain,
        first_values: no_values,
        check: no_check,
    };
    /// Left (branch 1) and right (branch 2).
    pub const LR: &'static Self = &Self {
        word: "lr",
        text: "lr",
        title: "Left and right",
        spec: KindSpec { min: 2, max: 2, first: 2 },
        sound: Some(Sound::LeftRight),
        fields: Fields::Plain,
        first_values: no_values,
        check: no_check,
    };
    /// The notes go to the branches whose key zone holds them.
    pub const KEY: &'static Self = &Self {
        word: "key",
        text: "key",
        title: "Key split",
        spec: KindSpec { min: 1, max: MAX_BRANCHES, first: 2 },
        sound: Some(Sound::Keys),
        fields: Fields::Zones,
        first_values: no_values,
        check: no_check,
    };
    /// The notes go to the branches whose velocity zone holds them.
    pub const VEL: &'static Self = &Self {
        word: "vel",
        text: "vel",
        title: "Velocity split",
        spec: KindSpec { min: 1, max: MAX_BRANCHES, first: 2 },
        sound: Some(Sound::Velocities),
        fields: Fields::Zones,
        first_values: no_values,
        check: no_check,
    };
    /// One branch hears the input at a time. Values: `index` (from 0),
    /// `fade` (ms), `mode` (manual, round-robin, keyswitch, cc).
    pub const SELECT: &'static Self = &Self {
        word: "select",
        text: "select",
        title: "Selector",
        spec: KindSpec { min: 1, max: MAX_BRANCHES, first: 2 },
        sound: Some(Sound::Select),
        fields: Fields::Select,
        first_values: select_values,
        check: check_select,
    };
    /// The output pairs of the device before the split, one for each branch.
    pub const OUTS: &'static Self = &Self {
        word: "outs",
        text: "outs",
        title: "Outputs of the device before",
        spec: KindSpec { min: 1, max: MAX_BRANCHES, first: 2 },
        sound: None,
        fields: Fields::Plain,
        first_values: no_values,
        check: no_check,
    };

    /// The table: each built-in kind, in the order that the schema and the
    /// help list them.
    pub const ALL: [&'static Self; 9] =
        [Self::CHAIN, Self::LAYER, Self::BAND, Self::MS, Self::LR, Self::KEY, Self::VEL, Self::SELECT, Self::OUTS];

    pub fn word(&self) -> &'static str {
        self.word
    }

    /// The kind's name.
    pub fn kind(&self) -> SplitKind {
        self.word.parse().expect("a built-in kind is a kind name")
    }

    pub fn spec(&self) -> KindSpec {
        self.spec
    }

    /// The word of the language for `kind`: the `text` of its row in the
    /// table, or the kind's own name when no row has it.
    pub fn text_of(kind: &SplitKind) -> &str {
        Self::ALL.into_iter().find(|row| row.word == kind.as_str()).map_or(kind.as_str(), |row| row.text)
    }

    /// The `word` of the row of the table whose `text` is `text`.
    pub fn word_of_text(text: &str) -> Option<&'static str> {
        Self::ALL.into_iter().find(|row| row.text == text).map(|row| row.word)
    }
}

fn no_values(_: usize) -> Map<String, Value> {
    Map::new()
}

fn band_values(branches: usize) -> Map<String, Value> {
    Map::from_iter([("xover".to_owned(), json!(default_crossovers(branches)))])
}

fn select_values(_: usize) -> Map<String, Value> {
    Map::from_iter([("index".to_owned(), json!(0))])
}

fn no_check(_: &Map<String, Value>, _: usize) -> Result<(), ChainError> {
    Ok(())
}

fn check_band(values: &Map<String, Value>, count: usize) -> Result<(), ChainError> {
    let xover: Vec<f64> = value(values, "xover", "a list of frequencies")?.unwrap_or_default();
    check_crossovers(&xover, count)
}

fn check_select(values: &Map<String, Value>, count: usize) -> Result<(), ChainError> {
    let index: usize = value(values, "index", "a branch from 0")?.unwrap_or(0);
    if index >= count {
        return Err(ChainError::SelectIndex { index, count });
    }
    let fade: f64 = value(values, "fade", "a time in ms")?.unwrap_or(0.0);
    super::in_range("the fade", fade, 0.0..=10_000.0)?;
    let mode: String = value(values, "mode", "a mode")?.unwrap_or_else(|| "manual".into());
    if !SELECT_MODES.contains(&mode.as_str()) {
        return Err(ChainError::Value { key: "mode", want: "manual, round-robin, keyswitch or cc" });
    }
    Ok(())
}

/// The value `key` of a split, read as `T`; `None` when it has none.
fn value<T: serde::de::DeserializeOwned>(
    values: &Map<String, Value>,
    key: &'static str,
    want: &'static str,
) -> Result<Option<T>, ChainError> {
    values.get(key).map(|v| serde_json::from_value(v.clone()).map_err(|_| ChainError::Value { key, want })).transpose()
}

fn check_crossovers(xover: &[f64], bands: usize) -> Result<(), ChainError> {
    if xover.len() + 1 != bands {
        return Err(ChainError::CrossoverCount { bands, count: xover.len() });
    }
    if let Some(bad) = xover.iter().find(|f| !f.is_finite() || **f <= 0.0) {
        return Err(ChainError::CrossoverValue(*bad));
    }
    match xover.windows(2).find(|pair| pair[1] <= pair[0]) {
        Some(pair) => Err(ChainError::CrossoverOrder { before: pair[0], next: pair[1] }),
        None => Ok(()),
    }
}

/// Crossovers that spread `bands` bands over the range of music.
pub fn default_crossovers(bands: usize) -> Vec<f64> {
    match bands {
        0 | 1 => Vec::new(),
        2 => vec![1000.0],
        3 => vec![120.0, 2000.0],
        4 => vec![120.0, 800.0, 4000.0],
        5 => vec![100.0, 400.0, 1600.0, 6000.0],
        n => {
            // Even steps on a log scale from 80 Hz to 10 kHz.
            let steps = (n - 2) as f64;
            (0..n - 1).map(|i| (80.0 * 125.0f64.powf(i as f64 / steps)).round()).collect()
        }
    }
}

/// What a kind of split takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct KindSpec {
    /// The fewest and the most branches.
    pub min: usize,
    pub max: usize,
    /// How many branches a new split of the kind gets.
    pub first: usize,
}

impl KindSpec {
    pub fn branches(&self) -> RangeInclusive<usize> {
        self.min..=self.max
    }
}

impl SplitImpl {
    pub fn spec(self) -> KindSpec {
        match self {
            Self::Builtin(builtin) => builtin.spec,
            Self::Declared(spec) => spec,
        }
    }
}

/// The defined kind that `word` names, as a user typed it.
fn known(kinds: &SplitKinds, word: &str) -> Result<(SplitKind, SplitImpl), ChainError> {
    let unknown = || ChainError::UnknownKind(word.to_owned());
    let kind: SplitKind = word.parse().map_err(|_| unknown())?;
    let found = *kinds.get(&kind).ok_or_else(unknown)?;
    Ok((kind, found))
}

impl Kinds<SplitFamily, SplitImpl> {
    /// The registry with the built-in kinds, of owner `paw.chain`.
    pub fn builtin() -> Self {
        let mut kinds = Self::default();
        for builtin in BuiltinSplit::ALL {
            kinds.put(builtin.kind(), SplitImpl::Builtin(builtin), PAW);
        }
        kinds
    }

    /// Add a kind of `owner` (an extension's). A built-in kind cannot
    /// change.
    pub fn define(&mut self, kind: SplitKind, spec: KindSpec, owner: Owner) -> Result<(), ChainError> {
        if self.owner(&kind) == Some(&PAW) {
            return Err(ChainError::BuiltinKind(kind.to_string()));
        }
        if spec.min == 0 || spec.min > spec.max || spec.max > MAX_BRANCHES || !spec.branches().contains(&spec.first) {
            return Err(ChainError::KindBranches(kind.to_string()));
        }
        self.put(kind, SplitImpl::Declared(spec), owner);
        Ok(())
    }

    /// The kind `word` names, and the values of a new split of it with
    /// `branches` branches.
    pub fn new_split_kind(&self, word: &str, branches: usize) -> Result<(SplitKind, Map<String, Value>), ChainError> {
        let (kind, found) = known(self, word)?;
        let values = match found {
            SplitImpl::Builtin(builtin) => (builtin.first_values)(branches),
            SplitImpl::Declared(_) => Map::new(),
        };
        Ok((kind, values))
    }

    /// How many branches a new split of `word` gets.
    pub fn first_branches(&self, word: &str) -> Result<usize, ChainError> {
        known(self, word).map(|(_, found)| found.spec().first)
    }

    /// Check one split against its kind: the number of branches, and the
    /// values of a built-in kind. A kind that no one has defined passes.
    pub fn check<L: SplitLink>(&self, split: &Split<L>) -> Result<(), ChainError> {
        let Some(found) = self.get(&split.kind) else { return Ok(()) };
        let spec = found.spec();
        let count = split.branches.len();
        if !spec.branches().contains(&count) {
            return Err(ChainError::Branches { kind: split.kind.clone(), range: spec.branches(), count });
        }
        match found {
            SplitImpl::Builtin(builtin) => (builtin.check)(&split.values, count),
            SplitImpl::Declared(_) => Ok(()),
        }
    }

    /// The word of the language for `kind`: the `text` of its row when
    /// the kind is a built-in one, else its own name.
    pub fn text_of<'a>(&self, kind: &'a SplitKind) -> &'a str {
        match self.get(kind) {
            Some(SplitImpl::Builtin(row)) => row.text,
            _ => kind.as_str(),
        }
    }

    /// The `word` of the built-in kind whose `text` is `text`.
    pub fn word_of_text(&self, text: &str) -> Option<&'static str> {
        self.iter().find_map(|(_, found)| match found {
            SplitImpl::Builtin(row) if row.text == text => Some(row.word),
            _ => None,
        })
    }

    /// What the engine plays for a split of `kind`, or why it plays only
    /// the first branch.
    pub fn sound(&self, kind: &SplitKind) -> Result<Sound, Unplayed> {
        match self.get(kind) {
            Some(SplitImpl::Builtin(builtin)) => builtin.sound.ok_or(Unplayed::NotYet),
            Some(SplitImpl::Declared(_)) => Err(Unplayed::NotYet),
            None => Err(Unplayed::Absent),
        }
    }

    /// Each kind with its entry: the rows of the table first, in their
    /// order, then the other kinds in the order of their names.
    pub fn in_order(&self) -> Vec<(SplitKind, SplitImpl)> {
        let table = BuiltinSplit::ALL.into_iter().map(|b| (b.kind(), SplitImpl::Builtin(b)));
        let mut out: Vec<(SplitKind, SplitImpl)> = table.filter(|(kind, found)| self.get(kind) == Some(found)).collect();
        let rest: Vec<(SplitKind, SplitImpl)> =
            self.iter().filter(|(kind, found)| !out.contains(&((*kind).clone(), **found))).map(|(k, f)| (k.clone(), *f)).collect();
        out.extend(rest);
        out
    }

    /// Every kind's name: the built-in kinds first, in their order.
    pub fn words(&self) -> Vec<String> {
        self.in_order().into_iter().map(|(kind, _)| kind.to_string()).collect()
    }
}
