//! A part's attribute map (`part.attr_map`): how the MIDI 2.0 attributes
//! of its notes (articulations, mostly) reach an instrument that does not
//! take them, as the keyswitches, controllers, program changes and channels
//! it does take.
//!
//! The map is plain data, written by whatever knows the instrument (the
//! articulations extension writes it from an articulation file); the core
//! only plays it, so a project plays the same with no extension loaded:
//!
//! ```lua
//! part.attr_map = {
//!   send = "change",                  -- or "every": before every note
//!   chase = { 1, 11 },                -- controllers sent again after a change
//!   default = { out = "ks=C1" },      -- notes with no attribute, or a code: "10.0"
//!   arts = { ["11.0"] = { out = "ks=D1" }, ["11.A"] = { out = "ks=E1 cc1=90" } },
//!   by_type = { [0x13] = { out = "ks=G1" } },   -- a whole classification, or another type
//!   attribute = true,                 -- notes keep their attribute too (false: drop it)
//! }
//! ```
//!
//! `out` is events separated by spaces: `ks=D1` (a keyswitch struck, with
//! `:velocity` from 1 to 127 if wanted), `hold=D1` (held while the
//! articulation lasts), `ccN=V` (0 to 127), `pc=P` or `pc=P/BANK`,
//! `bend=X` (-1 to 1), `ch=N` (the note itself goes out on channel N, 1 to
//! 16, and so do these events), `attr` (the note keeps its attribute even
//! when the map drops the others). An articulation is found by its M2-123
//! code (`"11.A"`, with the variation `"11.A2"`), falling back as the
//! profile says: the subclass without the variation, the classification's
//! entry in `by_type`, subclass 0 of the classification, then `"10.0"`; an
//! attribute of another type by `by_type`, and a note with none, or with
//! nothing found, by `default`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct AttrMap {
    pub send: SendWhen,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub chase: Vec<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<Art>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub arts: BTreeMap<String, Art>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub by_type: BTreeMap<TypeKey, Art>,
    /// Whether the notes keep their attribute as they play, true by
    /// default. A file writes it only when it is not its default: the
    /// skip test is the value itself (`bool::clone`), true for the default.
    #[serde(skip_serializing_if = "bool::clone")]
    pub attribute: bool,
    /// Milliseconds every note plays early (below 0) or late, unless its
    /// articulation says otherwise.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub delay: Option<f64>,
}

/// A map that has no articulations, and that keeps the attribute of each
/// note: what a file reads for each field that it does not have.
impl Default for AttrMap {
    fn default() -> Self {
        AttrMap {
            send: SendWhen::default(),
            chase: Vec::new(),
            default: None,
            arts: BTreeMap::new(),
            by_type: BTreeMap::new(),
            attribute: true,
            delay: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum SendWhen {
    /// Only when a note's articulation is not the one before it.
    #[default]
    Change,
    /// Before every note.
    Every,
}

/// What one articulation sends: `{ out = "ks=D1" }`, or the line alone.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum Art {
    Line(String),
    Table {
        out: String,
        /// Milliseconds the articulation's notes play early (below 0: a
        /// sample that is slow to speak) or late, so that they sound on the
        /// beat.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        delay: Option<f64>,
        /// Anything else an entry carries (a name, a tag) is the writer's,
        /// kept as given.
        #[serde(flatten)]
        rest: serde_json::Map<String, serde_json::Value>,
    },
}

impl Art {
    pub(crate) fn out(&self) -> &str {
        match self {
            Art::Line(out) | Art::Table { out, .. } => out,
        }
    }

    pub(crate) fn delay(&self) -> Option<f64> {
        match self {
            Art::Line(_) => None,
            Art::Table { delay, .. } => *delay,
        }
    }
}

/// An attribute type as a key of `by_type`: a number in Lua, a string in
/// the project file ("17" or "0x11").
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct TypeKey(pub u8);

impl Serialize for TypeKey {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.0.to_string())
    }
}

impl<'de> Deserialize<'de> for TypeKey {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Visit;
        impl serde::de::Visitor<'_> for Visit {
            type Value = TypeKey;
            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("an attribute type from 1 to 255")
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<TypeKey, E> {
                u8::try_from(v)
                    .ok()
                    .filter(|v| *v > 0)
                    .map(TypeKey)
                    .ok_or_else(|| E::custom(format!("{v} is not an attribute type (1 to 255)")))
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<TypeKey, E> {
                self.visit_u64(u64::try_from(v).unwrap_or(u64::MAX))
            }
            fn visit_f64<E: serde::de::Error>(self, v: f64) -> Result<TypeKey, E> {
                if v.fract() == 0.0 && v >= 0.0 {
                    self.visit_u64(v as u64)
                } else {
                    Err(E::custom(format!("{v} is not an attribute type")))
                }
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<TypeKey, E> {
                let n = match v.strip_prefix("0x").or_else(|| v.strip_prefix("0X")) {
                    Some(hex) => u64::from_str_radix(hex, 16),
                    None => v.parse(),
                };
                n.map_err(|_| E::custom(format!("`{v}` is not an attribute type")))
                    .and_then(|n| self.visit_u64(n))
            }
        }
        d.deserialize_any(Visit)
    }
}

impl AttrMap {
    /// Whether any note is moved in time: then where it lands depends on
    /// the tempo map, and the part's events are made again with it.
    pub(crate) fn has_delay(&self) -> bool {
        let moves = |a: &Art| a.delay().is_some_and(|d| d != 0.0);
        self.delay.is_some_and(|d| d != 0.0)
            || self.default.as_ref().is_some_and(moves)
            || self.arts.values().any(moves)
            || self.by_type.values().any(moves)
    }
}
