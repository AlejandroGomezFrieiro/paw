//! The notes of a stack as columns of numbers: what an extension kind and
//! `paw.notes` get from the kernel and give back, in place of a table for
//! each note (a table for each note costs most of a key over thousands of
//! notes).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Builtin, BuiltinKind, Lines, Midi, ModError};
use crate::model::{Note, Velocity};

/// The notes as one array for each value, all of one length. Each note
/// that comes back names the note that it comes from, so it keeps the
/// other fields of that note (its id, `meta`, lyric and attribute).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "ModifierColumns")]
pub struct Columns {
    pub start: Vec<f64>,
    pub length: Vec<f64>,
    pub pitch: Vec<f64>,
    pub velocity: Vec<f64>,
    /// For each note, the place (from 1) of the note that it comes from.
    /// Left out, each note comes from the note at its own place.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub from: Vec<f64>,
}

impl Columns {
    /// The columns of `notes`, in their order.
    pub fn of<'a>(notes: impl Iterator<Item = &'a Note>) -> Self {
        let mut out = Self::default();
        for n in notes {
            out.start.push(n.start);
            out.length.push(n.length);
            out.pitch.push(f64::from(n.pitch));
            out.velocity.push(f64::from(n.velocity.0));
        }
        out
    }

    /// How many notes the columns hold.
    pub fn len(&self) -> usize {
        self.start.len()
    }

    pub fn is_empty(&self) -> bool {
        self.start.is_empty()
    }

    /// The notes of these columns over `input`, the notes that they were
    /// made from: each a copy of the note it comes from with its four
    /// values. The error says what is wrong, for the message of a kind.
    pub fn notes(&self, input: &[Note]) -> Result<Vec<Note>, String> {
        let n = self.len();
        if self.length.len() != n || self.pitch.len() != n || self.velocity.len() != n {
            return Err(format!(
                "its columns have {n} starts, {} lengths, {} pitches and {} velocities",
                self.length.len(),
                self.pitch.len(),
                self.velocity.len()
            ));
        }
        if !self.from.is_empty() && self.from.len() != n {
            return Err(format!("its columns have {n} notes and {} places in `from`", self.from.len()));
        }
        (0..n)
            .map(|i| {
                let place = self.from.get(i).copied().unwrap_or_else(|| place_of(i));
                let source = whole(place)
                    .and_then(|p| usize::try_from(p).ok())
                    .and_then(|p| p.checked_sub(1))
                    .and_then(|p| input.get(p))
                    .ok_or_else(|| format!("note {} comes from note {place}, which the input does not have", i + 1))?;
                let pitch = whole(self.pitch[i])
                    .and_then(|p| u8::try_from(p).ok())
                    .filter(|p| *p <= 127)
                    .ok_or_else(|| format!("note {} has the pitch {}, not 0 to 127", i + 1, self.pitch[i]))?;
                let (start, length) = (self.start[i], self.length[i]);
                if !(start.is_finite() && length.is_finite() && length > 0.0) {
                    return Err(format!("note {} starts at {start} and is {length} long", i + 1));
                }
                let velocity = whole(self.velocity[i].round())
                    .map(|v| Velocity(v.clamp(1, 127) as u8))
                    .ok_or_else(|| format!("note {} has the velocity {}", i + 1, self.velocity[i]))?;
                Ok(Note { start, length, pitch, velocity, ..source.clone() })
            })
            .collect()
    }
}

/// `n` as a whole number, when it is one.
fn whole(n: f64) -> Option<i64> {
    (n.is_finite() && n.fract() == 0.0).then_some(n as i64)
}

/// The place (from 1) of the note at the index `i`.
fn place_of(i: usize) -> f64 {
    f64::from(u32::try_from(i + 1).unwrap_or(u32::MAX))
}

/// Run the built-in kind `which` with `params` over the notes of
/// `columns`, for all of them: what `paw.notes` calls, so that a key, an
/// operator and a stack share one rule. The notes that come back name
/// their notes in `from`.
pub fn run(which: BuiltinKind, params: &Value, columns: &Columns) -> Result<Columns, ModError> {
    let builtin = Builtin::read(which, params)?;
    let bad = |reason: String| ModError::Params { kind: which.word().to_owned(), reason };
    let blank: Vec<Note> = (0..columns.len())
        .map(|i| Note {
            start: 0.0,
            length: 1.0,
            pitch: 0,
            velocity: Velocity(1),
            meta: serde_json::Map::new(),
            lyric: None,
            id: (i + 1) as u64,
            attr: None,
        })
        .collect();
    let notes = columns.notes(&blank).map_err(bad)?;
    let result = builtin.apply(&Midi { notes: notes.into(), controls: Vec::new().into() }, None);
    let mut out = Columns::of(result.notes.iter());
    out.from = result.notes.iter().map(|n| f64::from(u32::try_from(n.id).unwrap_or(u32::MAX))).collect();
    Ok(out)
}

/// The starts and lengths of notes for `paw.notes.quantize`, with the
/// offset of each note on the grid (the start of its clip) when the notes
/// are of more than one clip.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
#[schemars(rename = "PlacedColumns")]
pub struct Placed {
    pub start: Vec<f64>,
    pub length: Vec<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub offset: Vec<f64>,
}

/// The options of `paw.notes.quantize`: the values of the `quantize` kind,
/// the offset of each note on the grid, the length of the clip that the
/// notes stay inside, and the lines of the song's grid.
#[derive(Clone, Debug, Default, Deserialize)]
pub struct QuantizeOptions {
    #[serde(flatten)]
    pub params: serde_json::Map<String, Value>,
    #[serde(default)]
    pub offset: f64,
    #[serde(default)]
    pub within: Option<f64>,
    /// The lines of the song's grid in beats, in order. When given, they
    /// are the grid, and `grid` and `swing` are not used.
    #[serde(default)]
    pub lines: Vec<f64>,
}

/// The notes of `placed` quantized by `options`, by the rule of the
/// `quantize` kind.
pub fn quantize(placed: &Placed, options: QuantizeOptions) -> Result<Placed, ModError> {
    let bad = |reason: String| ModError::Params { kind: "quantize".to_owned(), reason };
    let QuantizeOptions { params, offset, within, lines } = options;
    let Builtin::Quantize(rule) = Builtin::read(BuiltinKind::Quantize, &Value::Object(params))? else {
        unreachable!("the quantize kind reads as quantize")
    };
    let n = placed.start.len();
    if placed.length.len() != n || !(placed.offset.is_empty() || placed.offset.len() == n) {
        return Err(bad(format!(
            "its columns have {n} starts, {} lengths and {} offsets",
            placed.length.len(),
            placed.offset.len()
        )));
    }
    if !lines.iter().all(|l| l.is_finite()) || !lines.is_sorted() {
        return Err(bad("its lines are not numbers in order".to_owned()));
    }
    let grid = if lines.is_empty() { rule.steps() } else { Lines::Given(&lines) };
    let mut out = Placed::default();
    for (i, (start, length)) in placed.start.iter().zip(&placed.length).enumerate() {
        let offset = placed.offset.get(i).copied().unwrap_or(offset);
        let (start, length) = rule.place(grid, *start, *length, offset, within);
        out.start.push(start);
        out.length.push(length);
    }
    Ok(out)
}
