//! The values of a built-in kind of modifier: one table of fields for
//! each kind, which reads the `params` of an entry and gives the schema
//! of the kind to `paw.kinds` and the tools.
//!
//! A table is the one place that names each value, its range and its
//! default: the read, the check and the schema use it, so they cannot
//! disagree.

use chain_syntax::{ParamValue, Unit};
use serde_json::{Map, Value};

use super::ModError;

/// What a field takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Take {
    /// A number from `min` to `max`, a whole number when `whole`. A number
    /// of `beats` is a time in beats, which a text can give as a note value
    /// (`1/16` is a quarter of a beat).
    Number { min: f64, max: f64, default: f64, whole: bool, unit: Option<Unit>, beats: bool },
    /// One of the words.
    Choice { words: &'static [&'static str], default: &'static str },
    /// `true` or `false`.
    Switch { default: bool },
}

/// One value of a kind: its name and what it takes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Field {
    pub name: &'static str,
    pub take: Take,
}

impl Field {
    pub const fn number(name: &'static str, min: f64, max: f64, default: f64) -> Self {
        Self { name, take: Take::Number { min, max, default, whole: false, unit: None, beats: false } }
    }

    /// A time in beats.
    pub const fn beats(name: &'static str, min: f64, max: f64, default: f64) -> Self {
        Self { name, take: Take::Number { min, max, default, whole: false, unit: None, beats: true } }
    }

    pub const fn whole(name: &'static str, min: f64, max: f64, default: f64) -> Self {
        Self { name, take: Take::Number { min, max, default, whole: true, unit: None, beats: false } }
    }

    pub const fn percent(name: &'static str, min: f64, max: f64, default: f64) -> Self {
        Self { name, take: Take::Number { min, max, default, whole: false, unit: Some(Unit::Percent), beats: false } }
    }

    pub const fn choice(name: &'static str, words: &'static [&'static str], default: &'static str) -> Self {
        Self { name, take: Take::Choice { words, default } }
    }

    pub const fn switch(name: &'static str, default: bool) -> Self {
        Self { name, take: Take::Switch { default } }
    }

    /// The field as a parameter of a schema (`ParamSchema`).
    pub fn schema(&self) -> ParamValue {
        match self.take {
            Take::Number { min, max, default, whole, unit, .. } => {
                ParamValue::Number { unit, min: Some(min), max: Some(max), default: Some(default), integer: whole }
            }
            Take::Choice { words, default } => ParamValue::Choice {
                choices: words.iter().map(|w| (*w).to_owned()).collect(),
                default: Some(default.to_owned()),
            },
            Take::Switch { default } => ParamValue::Switch { default: Some(default) },
        }
    }

    /// The value as the file writes it, when `given` fits: a whole number
    /// with no fraction. Lua gives each number as a float.
    fn read(&self, given: &Value) -> Option<Value> {
        match self.take {
            Take::Number { min, max, whole, .. } => {
                let n = given.as_f64().filter(|n| (min..=max).contains(n))?;
                if !whole {
                    return Some(given.clone());
                }
                (n.fract() == 0.0).then(|| Value::from(n as i64))
            }
            Take::Choice { words, .. } => given.as_str().filter(|w| words.contains(w)).map(|_| given.clone()),
            Take::Switch { .. } => given.as_bool().map(Value::Bool),
        }
    }

    /// What the field takes, for a message.
    fn wants(&self) -> String {
        match self.take {
            Take::Number { min, max, whole: true, .. } => format!("a whole number from {min} to {max}"),
            Take::Number { min, max, .. } => format!("a number from {min} to {max}"),
            Take::Choice { words, .. } => format!("one of {}", words.join(", ")),
            Take::Switch { .. } => "true or false".to_owned(),
        }
    }
}

/// The values of one entry, read against its table: each field given,
/// as the file writes it. A field not given has its default.
#[derive(Debug)]
pub(super) struct Values {
    fields: &'static [Field],
    given: Map<String, Value>,
}

impl Values {
    /// Read `params` of the kind `kind` against `fields`. An unknown name,
    /// or a value that its field does not take, is an error that names it.
    pub(super) fn read(kind: &str, fields: &'static [Field], params: &Value) -> Result<Self, ModError> {
        let bad = |reason: String| ModError::Params { kind: kind.to_owned(), reason };
        let given = match params {
            Value::Null => return Ok(Self { fields, given: Map::new() }),
            Value::Object(given) => given,
            other => return Err(bad(format!("its values are a table, not {other}"))),
        };
        let mut read = Map::new();
        for (name, value) in given {
            let Some(field) = fields.iter().find(|f| f.name == name) else {
                let names: Vec<String> = fields.iter().map(|f| format!("`{}`", f.name)).collect();
                return Err(bad(format!("it has no value `{name}`: say {}", names.join(", "))));
            };
            let value = field.read(value).ok_or_else(|| bad(format!("{name} is {}, not {value}", field.wants())))?;
            read.insert(name.clone(), value);
        }
        Ok(Self { fields, given: read })
    }

    /// How the field `name` takes a value, when the kind's table has it.
    fn take(&self, name: &str) -> Option<Take> {
        self.fields.iter().find(|f| f.name == name).map(|f| f.take)
    }

    /// The number `name`, or its default.
    pub(super) fn number(&self, name: &str) -> f64 {
        match (self.given.get(name).and_then(Value::as_f64), self.take(name)) {
            (Some(n), _) => n,
            (None, Some(Take::Number { default, .. })) => default,
            (None, _) => 0.0,
        }
    }

    /// The whole number `name`, or its default.
    pub(super) fn whole(&self, name: &str) -> i64 {
        self.number(name) as i64
    }

    /// The word `name`, or its default.
    pub(super) fn word(&self, name: &str) -> &str {
        match (self.given.get(name).and_then(Value::as_str), self.take(name)) {
            (Some(word), _) => word,
            (None, Some(Take::Choice { default, .. })) => default,
            (None, _) => "",
        }
    }

    /// The switch `name`, or its default.
    pub(super) fn switch(&self, name: &str) -> bool {
        match (self.given.get(name).and_then(Value::as_bool), self.take(name)) {
            (Some(on), _) => on,
            (None, Some(Take::Switch { default })) => default,
            (None, _) => false,
        }
    }

    /// The values as the file writes them: the fields given, whole numbers
    /// with no fraction.
    pub(super) fn params(self) -> Value {
        Value::Object(self.given)
    }
}
