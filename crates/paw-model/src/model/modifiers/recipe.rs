//! A stack as a text of the chain language: the recipe that `:clip.recipe`
//! edits. Each entry is one node line of version 1, top to bottom, with
//! its kind and its values as fields: `quantize strength=60% grid=1/16`.
//! The word `off` before the kind is an entry that is off, and the field
//! `scope=8,12` is the beats of the clip that the entry changes.
//!
//! The values read with the units of the language. A time in beats takes
//! a note value (`1/16` is a quarter of a beat), a number from 0 to 1
//! takes a percent (`60%` is 0.6), and a switch takes `on` or `off`. The
//! print writes each value in that form, so a print reads back as the
//! same stack. A kind that no extension defines keeps its values as the
//! text gives them.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::sync::Arc;

use chain_syntax::{Content, Dimension, Feel, Node, Note, Number, ParamValue, Severity, Unit, Value};
use serde_json::{Map, Value as Json};

use super::fields::{Field, Take};
use super::{ModImpl, ModKind, ModKinds, Modifier, Scope, Stack, check};
use crate::model::kinds::Version;

/// The word before the kind of an entry that is off.
const OFF: &str = "off";
/// The field of the beats that an entry changes.
const SCOPE: &str = "scope";
/// The divisions of a whole note that the print tries, for a time in beats.
const DIVISIONS: [u32; 8] = [1, 2, 4, 8, 16, 32, 64, 128];

/// A line of a recipe that does not read, with why.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "RecipeError")]
pub struct LineError {
    /// The line, from 1.
    pub line: u32,
    pub message: String,
}

/// A recipe as read: its entries, or each line that does not read.
#[derive(Clone, Debug, PartialEq, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "RecipeRead")]
pub struct Recipe {
    /// The entries, top to bottom; nil when a line does not read.
    pub entries: Option<Stack>,
    /// Each line that does not read, in the order of the text.
    pub errors: Vec<LineError>,
}

impl Recipe {
    /// The result of [`read`] as one value.
    #[must_use]
    pub fn of(read: Result<Stack, Vec<LineError>>) -> Self {
        match read {
            Ok(stack) => Self { entries: Some(stack), errors: Vec::new() },
            Err(errors) => Self { entries: None, errors },
        }
    }
}

/// What a value of a kind takes, for the print and the read.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Want {
    /// A time in beats: a note value or a number.
    Beats,
    /// A number in percent, written with `%`.
    Percent,
    /// A part from 0 to 1, written as a percent.
    Fraction,
    /// A number in a unit of the language, such as `ms`.
    Unit(Unit),
    Number,
    Switch,
    Word,
}

impl Want {
    #[expect(clippy::float_cmp, reason = "a maximum of exactly one makes a fraction")]
    fn of_field(field: &Field) -> Self {
        match field.take {
            Take::Number { beats: true, .. } => Self::Beats,
            Take::Number { unit: Some(Unit::Percent), .. } => Self::Percent,
            Take::Number { unit: Some(unit), .. } => Self::Unit(unit),
            Take::Number { whole: false, min, max, .. } if min >= 0.0 && max == 1.0 => Self::Fraction,
            Take::Number { .. } => Self::Number,
            Take::Switch { .. } => Self::Switch,
            Take::Choice { .. } => Self::Word,
        }
    }

    fn of_param(param: &ParamValue) -> Self {
        match param {
            ParamValue::Number { unit: Some(Unit::Percent), .. } => Self::Percent,
            ParamValue::Number { unit: Some(unit), .. } => Self::Unit(*unit),
            ParamValue::Number { .. } | ParamValue::List { .. } => Self::Number,
            ParamValue::Switch { .. } => Self::Switch,
            ParamValue::Note { .. } => Self::Beats,
            _ => Self::Word,
        }
    }
}

/// The values of the kind `kind`, by name, in the order of the kind: of a
/// built-in kind, of an extension kind with a schema, or none.
fn wants(kinds: &ModKinds, kind: &ModKind) -> Vec<(String, Want)> {
    match kinds.get(kind) {
        Some(ModImpl::Builtin(which)) => which.fields().iter().map(|f| (f.name.to_owned(), Want::of_field(f))).collect(),
        Some(ModImpl::Extern(spec)) => {
            let schema: BTreeMap<String, ParamValue> =
                spec.schema.clone().and_then(|s| serde_json::from_value(s).ok()).unwrap_or_default();
            schema.iter().map(|(name, param)| (name.clone(), Want::of_param(param))).collect()
        }
        None => Vec::new(),
    }
}

/// The time `beats` as a note value, when one of [`DIVISIONS`] gives it.
fn note_of(beats: f64) -> Option<Note> {
    if beats <= 0.0 {
        return None;
    }
    [(Feel::Straight, 1.0), (Feel::Dotted, 1.5), (Feel::Triplet, 2.0 / 3.0)].into_iter().find_map(|(feel, scale)| {
        DIVISIONS.iter().find_map(|&division| {
            let count = beats / scale * f64::from(division) / 4.0;
            let whole = count.round();
            ((count - whole).abs() < 1e-9 && whole >= 1.0 && whole <= f64::from(u32::MAX))
                .then_some(Note { count: whole as u32, division, feel })
        })
    })
}

/// The time of `note` in beats.
fn beats_of(note: Note) -> f64 {
    let straight = 4.0 * f64::from(note.count) / f64::from(note.division);
    match note.feel {
        Feel::Straight => straight,
        Feel::Dotted => straight * 1.5,
        Feel::Triplet => straight * 2.0 / 3.0,
    }
}

/// A JSON value as the text writes it, for `want`.
fn text_of(value: &Json, want: Want) -> Value {
    match (value, want) {
        (Json::Number(n), Want::Beats) => {
            let n = n.as_f64().unwrap_or_default();
            note_of(n).map_or(Value::Number(Number::plain(n)), Value::Note)
        }
        (Json::Number(n), Want::Percent) => Value::Number(Number::with(n.as_f64().unwrap_or_default(), Dimension::Percent)),
        (Json::Number(n), Want::Fraction) => {
            Value::Number(Number::with(scaled(n.as_f64().unwrap_or_default(), 2), Dimension::Percent))
        }
        (Json::Number(n), Want::Unit(unit)) => {
            Value::Number(Number { value: unit.to_base(n.as_f64().unwrap_or_default()), dimension: Some(unit.dimension()) })
        }
        (Json::Number(n), _) => Value::Number(Number::plain(n.as_f64().unwrap_or_default())),
        (Json::Bool(on), _) => Value::Text(if *on { "on" } else { "off" }.to_owned()),
        (Json::String(word), _) => Value::Text(word.clone()),
        (Json::Array(items), _) => Value::List(items.iter().map(|item| text_of(item, want)).collect()),
        (other, _) => Value::Text(other.to_string()),
    }
}

/// `value` times ten to the power `exponent`, exact to its decimal digits,
/// so that 0.6 is 60 and not 59.99.
fn scaled(value: f64, exponent: i32) -> f64 {
    format!("{value}e{exponent}").parse().unwrap_or(value)
}

/// The value of a text as the JSON of a kind's values, for `want`.
fn json_of(value: &Value, want: Want) -> Result<Json, String> {
    let number = |n: f64| {
        if n.fract() == 0.0 && n.abs() < 1e15 {
            return Ok(Json::from(n as i64));
        }
        serde_json::Number::from_f64(n).map(Json::Number).ok_or_else(|| format!("{n} is not a number"))
    };
    match (value, want) {
        (Value::Note(note), Want::Beats | Want::Number) => number(beats_of(*note)),
        (Value::Note(note), _) => Err(format!("{note} is a note value, and this value is not a time in beats")),
        (Value::Number(Number { value, dimension: Some(Dimension::Percent) }), Want::Percent)
        | (Value::Number(Number { value, dimension: None }), _) => number(*value),
        (Value::Number(Number { value, dimension: Some(Dimension::Percent) }), Want::Fraction | Want::Number) => {
            number(scaled(*value, -2))
        }
        (Value::Number(Number { value, dimension: Some(dimension) }), Want::Unit(unit)) if unit.dimension() == *dimension => {
            number(unit.from_base(*value))
        }
        (Value::Number(Number { dimension: Some(_), .. }), _) => {
            Err(format!("{} has a unit that this value does not take", chain_syntax::value_text(value)))
        }
        (Value::Text(word), Want::Switch) => match word.as_str() {
            "on" | "true" => Ok(Json::Bool(true)),
            "off" | "false" => Ok(Json::Bool(false)),
            _ => Err(format!("`{word}` is not on or off")),
        },
        (Value::Text(word), Want::Beats | Want::Percent | Want::Fraction | Want::Unit(_)) => {
            Err(format!("`{word}` is not a number"))
        }
        (Value::Text(word), _) => Ok(Json::String(word.clone())),
        (Value::List(items), _) => items.iter().map(|item| json_of(item, want)).collect::<Result<Vec<_>, _>>().map(Json::Array),
        (Value::Reference(_), _) => Err("a recipe takes no `@` reference".to_owned()),
    }
}

/// The want of the value `name` of an entry: of its kind, else read from
/// what the text or the JSON gives.
fn want_of(wants: &[(String, Want)], name: &str) -> Want {
    wants.iter().find(|(n, _)| n == name).map_or(Want::Number, |(_, want)| *want)
}

/// The line of `entry` in a recipe.
fn line_of(entry: &Modifier, kinds: &ModKinds) -> String {
    let wants = wants(kinds, &entry.kind);
    let mut line = String::new();
    if entry.off {
        line.push_str(OFF);
        line.push(' ');
    }
    line.push_str(entry.kind.as_str());
    let params: Vec<(&String, &Json)> = match &*entry.params {
        Json::Object(map) => {
            let mut given: Vec<_> = map.iter().collect();
            let place = |name: &str| wants.iter().position(|(n, _)| n == name).unwrap_or(usize::MAX);
            given.sort_by_key(|(name, _)| place(name));
            given
        }
        _ => Vec::new(),
    };
    for (name, value) in params {
        let text = chain_syntax::value_text(&text_of(value, want_of(&wants, name)));
        let _ = write!(line, " {}={text}", key_text(name));
    }
    if let Some(Scope { from, to }) = entry.scope {
        let scope = Value::List(vec![Value::Number(Number::plain(from)), Value::Number(Number::plain(to))]);
        let _ = write!(line, " {SCOPE}={}", chain_syntax::value_text(&scope));
    }
    line
}

/// A key as the language writes it: a word, or in quotes.
fn key_text(key: &str) -> String {
    let word = chain_syntax::value_text(&Value::Text(key.to_owned()));
    if word.starts_with('"') { word } else { key.to_owned() }
}

/// The recipe of `stack`: one line for each entry, top to bottom, each
/// with a newline.
#[must_use]
pub fn print(stack: &Stack, kinds: &ModKinds) -> String {
    stack.0.iter().map(|entry| line_of(entry, kinds) + "\n").collect()
}

/// The entry of one node line of a recipe, whose line is `line`. `off` is
/// the line's `off` before the kind.
fn entry_of(node: &Node, off: bool, kinds: &ModKinds) -> Result<Modifier, String> {
    if node.id.is_some() || node.name.is_some() || node.link.is_some() || node.keeps.is_some() {
        return Err("an entry is its kind and its values, as `quantize grid=1/16`".to_owned());
    }
    if !node.body.is_empty() {
        return Err("an entry is one line: the lines under it are not part of a recipe".to_owned());
    }
    let kind: ModKind = node.kind.parse().map_err(|_| format!("`{}` is not the name of a kind", node.kind))?;
    let wants = wants(kinds, &kind);
    let (mut params, mut scope) = (Map::new(), None);
    for field in &node.fields {
        if field.key == SCOPE {
            scope = Some(scope_of(&field.value)?);
            continue;
        }
        let value = json_of(&field.value, want_of(&wants, &field.key)).map_err(|why| format!("{}: {why}", field.key))?;
        if params.insert(field.key.clone(), value).is_some() {
            return Err(format!("{} is given twice", field.key));
        }
    }
    let params = if params.is_empty() { Json::Null } else { Json::Object(params) };
    let entry = Modifier { kind, off, params: Arc::new(params), scope, version: Version::ONE };
    let checked = check(kinds, Stack(vec![entry])).map_err(|error| error.to_string())?;
    Ok(checked.0.into_iter().next().expect("check keeps each entry"))
}

/// `scope=8,12`: the beats from 8 up to 12.
fn scope_of(value: &Value) -> Result<Scope, String> {
    let beats = |value: &Value| match value {
        Value::Number(Number { value, dimension: None }) => Some(*value),
        Value::Note(note) => Some(beats_of(*note)),
        _ => None,
    };
    match value {
        Value::List(ends) => match ends.as_slice() {
            [from, to] => match (beats(from), beats(to)) {
                (Some(from), Some(to)) => Ok(Scope { from, to }),
                _ => Err("scope takes two beats of the clip, as `scope=8,12`".to_owned()),
            },
            _ => Err("scope takes two beats of the clip, as `scope=8,12`".to_owned()),
        },
        _ => Err("scope takes two beats of the clip, as `scope=8,12`".to_owned()),
    }
}

/// Where the word `off` starts in `line`, when the line starts with it
/// and a kind comes after it.
fn off_word(line: &str) -> Option<usize> {
    let start = line.len() - line.trim_start().len();
    let rest = line[start..].strip_prefix(OFF)?;
    rest.starts_with([' ', '\t']).then_some(start)
}

/// Read a recipe: the stack that its lines give, top to bottom, each entry
/// checked against `kinds`. Blank lines and `--` comments are left out.
///
/// # Errors
///
/// Each line that does not read, with why: a parse error of the language,
/// a field that the kind does not take, a value out of its range.
pub fn read(text: &str, kinds: &ModKinds) -> Result<Stack, Vec<LineError>> {
    let mut off_lines = Vec::new();
    let mut body = String::from("chain 1\n");
    for (index, line) in text.lines().enumerate() {
        match off_word(line) {
            Some(at) => {
                off_lines.push(index as u32 + 1);
                body.push_str(&line[..at]);
                body.push_str(line[at + OFF.len()..].trim_start());
            }
            None => body.push_str(line),
        }
        body.push('\n');
    }
    let parsed = chain_syntax::parse(&body);
    let mut errors: Vec<LineError> = parsed
        .diagnostics
        .iter()
        .filter(|d| d.severity() == Severity::Error)
        .map(|d| LineError { line: d.span.line.saturating_sub(1).max(1), message: d.message.clone() })
        .collect();
    let document = parsed.document;
    if document.root.mods.is_some() || document.checks.is_some() {
        errors.push(LineError { line: 1, message: "a recipe holds entries only, not `mods` or `checks`".to_owned() });
    }
    let nodes = match &document.root.content {
        Content::Nodes(nodes) => nodes.as_slice(),
        Content::Branches(_) => &[],
    };
    let mut stack = Vec::with_capacity(nodes.len());
    for node in nodes {
        let line = node.trivia.span.line.saturating_sub(1);
        match entry_of(node, off_lines.contains(&line), kinds) {
            Ok(entry) => stack.push(entry),
            Err(message) => errors.push(LineError { line, message }),
        }
    }
    if errors.is_empty() {
        Ok(Stack(stack))
    } else {
        errors.sort_by_key(|e| e.line);
        errors.dedup();
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::super::builtin_kinds;
    use super::*;

    fn stack(entries: Json) -> Stack {
        serde_json::from_value(entries).unwrap()
    }

    #[test]
    fn a_stack_prints_with_units_and_notes_and_reads_back_the_same() {
        let kinds = builtin_kinds();
        let entries = stack(json!([
            { "kind": "transpose", "params": { "semitones": 3 } },
            { "kind": "quantize", "params": { "grid": 0.25, "strength": 0.6, "lengths": true } },
            { "kind": "humanize", "off": true, "params": { "seed": 7, "time": 0.02 }, "scope": { "from": 8.0, "to": 12.0 } },
            { "kind": "velocity", "params": { "scale": 120 } },
            { "kind": "arp.up", "params": { "rate": "fast", "count": 2 } },
        ]));
        let text = print(&entries, &kinds);
        assert_eq!(
            text,
            "transpose semitones=3\n\
             quantize strength=60% grid=1/16 lengths=on\n\
             off humanize time=0.02 seed=7 scope=8,12\n\
             velocity scale=120%\n\
             arp.up count=2 rate=fast\n"
        );
        assert_eq!(read(&text, &kinds), Ok(entries));
    }

    #[test]
    fn a_recipe_reads_note_values_comments_and_blank_lines() {
        let kinds = builtin_kinds();
        let read = read("-- the groove\n\narpeggiate step=1/8t together=1/64 gate=50%\n", &kinds).unwrap();
        let params = &*read.0[0].params;
        assert_eq!(params["step"], json!(1.0 / 3.0));
        assert_eq!(params["together"], json!(0.0625));
        assert_eq!(params["gate"], json!(0.5));
    }

    #[test]
    fn a_triplet_value_prints_as_a_triplet_and_reads_back() {
        let kinds = builtin_kinds();
        let stack = read("quantize grid=1/8t\n", &kinds).unwrap();
        assert_eq!(print(&stack, &kinds), "quantize grid=1/8t\n");
    }

    #[test]
    fn each_line_that_does_not_read_gives_its_line_and_why() {
        let kinds = builtin_kinds();
        let errors = read("transpose semitones=3\nquantize grid=fast\ntranspose semitones=300\nvelocity add=1 add=2\n", &kinds).unwrap_err();
        let lines: Vec<(u32, &str)> = errors.iter().map(|e| (e.line, e.message.as_str())).collect();
        assert_eq!(
            lines,
            [
                (2, "grid: `fast` is not a number"),
                (3, "transpose: semitones is a whole number from -127 to 127, not 300"),
                (4, "add is given twice"),
            ]
        );
        let parse = read("quantize grid=\n", &kinds).unwrap_err();
        assert_eq!(parse[0].line, 1, "{parse:?}");
    }

    #[test]
    fn an_empty_recipe_is_an_empty_stack() {
        assert_eq!(read("", &builtin_kinds()), Ok(Stack::default()));
        assert_eq!(read("-- nothing\n", &builtin_kinds()), Ok(Stack::default()));
    }
}
