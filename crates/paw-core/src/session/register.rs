//! The values of the registers that the kernel reads and writes: parts, a
//! stretch of time, and pieces. A register holds JSON (`keymap/registers.rs`),
//! because Lua and the extensions put values of their own kinds in it. The
//! kernel reads a value through [`Register`] and writes one from it, so
//! that the shape of each kind has one owner.

use anyhow::{Context, Result};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::snapshot::{ClipSnapshot, PartSnapshot, list};

/// A register value of a kind that the kernel knows, by its `kind`.
#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub(crate) enum Register {
    /// Whole parts, from a delete or a yank of parts.
    Parts {
        #[serde(default, deserialize_with = "list")]
        parts: Vec<PartSnapshot>,
    },
    /// A stretch of time of one or more parts.
    Range(Range),
    /// The members of a set of visual mode, each with its place.
    Pieces(Pieces),
    /// A value of another kind: notes of the piano roll, or a kind of an
    /// extension.
    #[serde(other)]
    Other,
}

/// A stretch of time: `length` beats, and for each part from the first, the
/// pieces of its clips, each from the start of the stretch.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Range {
    #[serde(default)]
    pub length: f64,
    #[serde(default, deserialize_with = "rows")]
    pub rows: Vec<Vec<ClipSnapshot>>,
}

/// The rows of a stretch of time: a list of lists, each of which can be an
/// empty table of Lua.
fn rows<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Vec<Vec<ClipSnapshot>>, D::Error> {
    #[derive(Deserialize)]
    struct Row(#[serde(deserialize_with = "list")] Vec<ClipSnapshot>);
    list::<D, Row>(deserializer).map(|rows| rows.into_iter().map(|Row(row)| row).collect())
}

/// The members of a set of visual mode.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RegisterPieces")]
pub(crate) struct Pieces {
    #[serde(default, deserialize_with = "list")]
    pub pieces: Vec<Piece>,
}

/// One member of a register of pieces: its row and its beat from the
/// first member, and what it holds, a register value of its own.
#[derive(Debug, Default, Serialize, Deserialize, JsonSchema)]
#[schemars(rename = "RegisterPiece")]
pub(crate) struct Piece {
    #[serde(default)]
    pub row: i64,
    #[serde(default)]
    pub beat: f64,
    #[serde(default)]
    #[schemars(extend("x-teal" = "Meta"))]
    pub value: Value,
}

/// What each value that can be a piece has: its length in beats.
#[derive(Deserialize)]
struct Span {
    #[serde(default)]
    length: f64,
}

impl Piece {
    /// The beat where the piece ends, from the first member.
    fn end(&self) -> f64 {
        self.beat + Span::deserialize(&self.value).map_or(0.0, |span| span.length)
    }
}

/// The beats from the start of the first piece of a register of pieces to
/// the end of its last piece.
pub(crate) fn pieces_span(pieces: &[Piece]) -> f64 {
    pieces.iter().map(Piece::end).fold(0.0, f64::max)
}

impl Register {
    /// The register value `value`, or an error when a value of a kind
    /// that the kernel knows is not well made.
    pub(crate) fn of(value: &Value) -> Result<Self> {
        if !value.get("kind").is_some_and(Value::is_string) {
            return Ok(Self::Other);
        }
        Self::deserialize(value).with_context(|| format!("a register value of the kind {}", kind_word(value)))
    }

    /// The register value as JSON, as a register holds it.
    pub(crate) fn to_value(&self) -> Result<Value> {
        Ok(serde_json::to_value(self)?)
    }
}

/// The kind of the register value `value` as a word, for a message.
pub(crate) fn kind_word(value: &Value) -> &str {
    value.get("kind").and_then(Value::as_str).unwrap_or("nothing")
}
