//! The values of the model as values of the chain language, and back, by
//! the parameter of the schema that names them. A device keeps a number
//! in the unit of its parameter, the step of a choice, and 0 or 1 for a
//! switch. A split, a branch and a modulator keep JSON values.

use anyhow::{Result, bail};
use chain_syntax::{Dimension, Number, Param, ParamValue, Unit, Value};
use serde_json::Value as Json;

/// A number of a device as the text writes it.
pub(super) fn of_number(param: Option<&Param>, model: f64) -> Value {
    match param.map(|param| &param.value) {
        Some(ParamValue::Number { unit: Some(unit), .. }) => Value::Number(Number::with(unit.to_base(model), unit.dimension())),
        Some(ParamValue::Switch { .. }) => switch(model >= 0.5),
        Some(ParamValue::Choice { choices, .. }) => {
            choices.iter().zip(0_u32..).find(|(_, at)| (f64::from(*at) - model).abs() < 0.5).map_or_else(
                || Value::Number(Number::plain(model)),
                |(choice, _)| Value::Text(choice.clone()),
            )
        }
        _ => Value::Number(Number::plain(model)),
    }
}

/// A value of the text as the number that a device keeps.
pub(super) fn to_number(param: Option<&Param>, key: &str, value: &Value) -> Result<f64> {
    match (param.map(|param| &param.value), value) {
        (Some(ParamValue::Number { unit: Some(unit), .. }), Value::Number(number)) if number.dimension.is_some() => {
            Ok(unit.from_base(number.value))
        }
        (_, Value::Number(number)) => Ok(number.value),
        (Some(ParamValue::Switch { .. }), Value::Text(_)) => Ok(if is_on(value) { 1.0 } else { 0.0 }),
        (Some(ParamValue::Choice { choices, .. }), Value::Text(word)) => match choices.iter().position(|choice| choice == word) {
            Some(step) => Ok(f64::from(u32::try_from(step)?)),
            None => bail!("`{key}` has no choice `{word}`"),
        },
        _ => bail!("`{key}` of a device takes a number, a switch or a choice"),
    }
}

/// `on` or `off`.
pub(super) fn switch(on: bool) -> Value {
    Value::Text(if on { "on" } else { "off" }.into())
}

/// True for the word `on` of a switch.
pub(super) fn is_on(value: &Value) -> bool {
    matches!(value, Value::Text(word) if word == "on")
}

/// The kind word of a modulator line that is a macro of its split.
pub(super) const MACRO: &str = "macro";

/// True for a modulator line that is a macro, not a modulator.
pub(super) fn is_macro(modulator: &chain_syntax::Modulator) -> bool {
    modulator.kind == MACRO
}

/// A JSON value of a split or a modulator as the text writes it. None for
/// a value that the text cannot write.
pub(super) fn of_json(param: Option<&Param>, json: &Json) -> Option<Value> {
    Some(match json {
        Json::Number(number) => of_number(param, number.as_f64()?),
        Json::Bool(on) => switch(*on),
        Json::String(text) if matches!(param.map(|param| &param.value), Some(ParamValue::Note { .. })) => Value::Note(text.parse().ok()?),
        Json::String(text) => Value::Text(text.clone()),
        Json::Array(items) => {
            let unit = match param.map(|param| &param.value) {
                Some(ParamValue::List { unit, .. }) => *unit,
                _ => None,
            };
            let number = |item: &Json| {
                let value = item.as_f64()?;
                Some(Value::Number(match unit {
                    Some(unit) => Number::with(unit.to_base(value), unit.dimension()),
                    None => Number::plain(value),
                }))
            };
            Value::List(items.iter().map(number).collect::<Option<_>>()?)
        }
        Json::Null | Json::Object(_) => return None,
    })
}

/// A value of the text as the JSON value that a split or a modulator keeps.
pub(super) fn to_json(param: Option<&Param>, key: &str, value: &Value) -> Result<Json> {
    Ok(match (param.map(|param| &param.value), value) {
        (Some(ParamValue::Switch { .. }), Value::Text(_)) => Json::Bool(is_on(value)),
        (Some(ParamValue::List { unit, .. }), Value::List(items)) => {
            let numbers = items
                .iter()
                .map(|item| match (item, unit) {
                    (Value::Number(number), Some(unit)) if number.dimension.is_some() => Ok(Json::from(unit.from_base(number.value))),
                    (Value::Number(number), _) => Ok(Json::from(number.value)),
                    _ => bail!("`{key}` takes numbers"),
                })
                .collect::<Result<Vec<_>>>()?;
            Json::Array(numbers)
        }
        (Some(ParamValue::List { .. }), Value::Number(_)) => to_json(param, key, &Value::List(vec![value.clone()]))?,
        (_, Value::Number(_)) => Json::from(to_number(param, key, value)?),
        (_, Value::Note(note)) => Json::String(note.to_string()),
        (_, Value::Text(text)) => Json::String(text.clone()),
        (_, Value::Reference(_) | Value::List(_)) => bail!("`{key}` cannot take `{}`", chain_syntax::value_text(value)),
    })
}

/// The unit of a numeric parameter and the width of its range in that
/// unit: what a depth in that unit is a share of. None when the
/// parameter has no unit or no range.
fn depth_span(param: Option<&Param>) -> Option<(Unit, f64)> {
    match param.map(|param| &param.value) {
        Some(ParamValue::Number { unit: Some(unit), min: Some(min), max: Some(max), .. }) if max > min => Some((*unit, max - min)),
        _ => None,
    }
}

/// The depth of a link, a share of the range of its parameter, as the
/// text writes it: in the unit of the parameter, or in % when the
/// parameter has no unit or no range.
pub(super) fn of_depth(param: Option<&Param>, depth: f64) -> Value {
    match depth_span(param) {
        Some((unit, span)) => {
            let moved = (depth * span * 1e6).round() / 1e6;
            Value::Number(Number::with(unit.to_base(moved), unit.dimension()))
        }
        None => Value::Number(Number::with(depth * 100.0, Dimension::Percent)),
    }
}

/// The depth of a link in the text as a share of the range of its
/// parameter. A bare number is the share itself, `%` is a percent of the
/// range, and a unit must be the unit of the parameter.
pub(super) fn to_depth(param: Option<&Param>, key: &str, value: &Value) -> Result<f64> {
    let Value::Number(number) = value else {
        bail!("the depth of a link is a number, such as `+20%`");
    };
    match number.dimension {
        None => Ok(number.value),
        Some(Dimension::Percent) => Ok(number.value / 100.0),
        Some(dimension) => match depth_span(param) {
            Some((unit, span)) if unit.dimension() == dimension => Ok(unit.from_base(number.value) / span),
            Some((unit, _)) => bail!("a depth on `{key}` is a number in {} or in %, not `{}`", unit.as_str(), chain_syntax::value_text(value)),
            None => bail!("`{key}` has no range, so a depth on it is a bare number or in %, not `{}`", chain_syntax::value_text(value)),
        },
    }
}
