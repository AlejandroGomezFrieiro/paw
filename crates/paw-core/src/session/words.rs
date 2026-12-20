//! The words of the messages of the edits of the arrange view and the
//! piano roll: an amount with its unit (`paw.util.amount`), what a delete
//! or a yank took, and what a paste of pieces or of notes did. The kernel
//! and Lua both say them from here.

use serde_json::Value;

use super::PieceMoved;

/// A message of an edit, and whether it is a warning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Notice {
    pub text: String,
    pub warn: bool,
}

impl Notice {
    pub(crate) fn info(text: String) -> Self {
        Self { text, warn: false }
    }

    pub(crate) fn warn(text: impl Into<String>) -> Self {
        Self { text: text.into(), warn: true }
    }
}

/// `n` with the word for its unit, as `%g` writes the number: "4 beats",
/// "1 beat", "0.5 beats" (`paw.util.amount`).
pub(crate) fn amount(n: f64, word: &str) -> String {
    let plural = if (n - 1.0).abs() < f64::EPSILON { "" } else { "s" };
    format!("{} {word}{plural}", short_number(n))
}

/// `n` as C's `%g` writes it: six digits that count, no zeros at the end,
/// and the form with an exponent below 1e-4 and from 1e6.
fn short_number(n: f64) -> String {
    general_number(n, 6)
}

/// `n` as C's `%.<digits>g` writes it: `digits` digits that count (one at
/// least), no zeros at the end, and the form with an exponent below 1e-4
/// and from `10^digits`.
pub(crate) fn general_number(n: f64, digits: usize) -> String {
    if !n.is_finite() {
        return if n.is_nan() { "nan".into() } else if n > 0.0 { "inf".into() } else { "-inf".into() };
    }
    if n == 0.0 {
        return if n.is_sign_negative() { "-0".into() } else { "0".into() };
    }
    let digits = digits.max(1);
    let scientific = format!("{n:.*e}", digits - 1);
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let most = i32::try_from(digits).unwrap_or(i32::MAX);
    if (-4..most).contains(&exponent) {
        let decimals = usize::try_from(most - 1 - exponent).unwrap_or(0);
        return without_zeros(&format!("{n:.decimals$}")).to_owned();
    }
    let sign = if exponent < 0 { '-' } else { '+' };
    format!("{}e{sign}{:02}", without_zeros(mantissa), exponent.unsigned_abs())
}

/// `text` with no zeros at the end of its decimals, and no point after a
/// whole number.
fn without_zeros(text: &str) -> &str {
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { text }
}

/// The parts named `names`, as a message names them: "part Bass", "3 parts".
pub(crate) fn parts_words(names: &[&str]) -> String {
    match names {
        [one] => format!("part {one}"),
        many => format!("{} parts", many.len()),
    }
}

/// A count of notes: "1 note", "3 notes".
pub(crate) fn notes_words(count: usize) -> String {
    if count == 1 { "1 note".to_owned() } else { format!("{count} notes") }
}

/// What a paste of `count` notes says: "pasted 1 note".
pub(crate) fn notes_pasted(count: usize) -> Notice {
    Notice::info(format!("pasted {}", notes_words(count)))
}

/// What a paste of notes says of a register of the kind `kind`.
pub(crate) fn not_notes(kind: &str) -> Notice {
    Notice::warn(format!("that register holds {kind}, not notes"))
}

/// What a paste of an empty register says.
pub(crate) const NOTHING_TO_PASTE: &str = "nothing to paste yet";

/// What a delete or a yank that took the register value `value` says,
/// with its verb: "deleted 4 beats", "yanked part Bass", "yanked 3 notes".
/// None for a value of another kind: a selection of pieces names its
/// members in Lua.
pub(crate) fn taken(verb: &str, value: &Value) -> Option<String> {
    match value.get("kind").and_then(Value::as_str)? {
        "range" => Some(format!("{verb} {}", amount(value.get("length").and_then(Value::as_f64).unwrap_or(0.0), "beat"))),
        "parts" => {
            let parts = value.get("parts").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
            let names: Vec<&str> = parts.iter().map(|part| part.get("name").and_then(Value::as_str).unwrap_or_default()).collect();
            Some(format!("{verb} {}", parts_words(&names)))
        }
        "notes" => Some(format!("{verb} {}", notes_words(value.get("notes").and_then(Value::as_array).map_or(0, Vec::len)))),
        _ => None,
    }
}

/// What a paste of `total` pieces over `span` beats says: a warning when
/// only `landed` of them fit.
pub(crate) fn say_pieces(landed: usize, total: usize, span: f64) -> Notice {
    let words = |n: usize| if n == 1 { "1 piece".to_owned() } else { format!("{n} pieces") };
    let over = format!(" over {}", amount(span, "beat"));
    if landed < total {
        return Notice::warn(format!("pasted {landed} of {}{over}: the others do not fit", words(total)));
    }
    Notice::info(format!("pasted {}{over}", words(total)))
}

/// Words joined as a list: "a", "a and b", "a, b and c".
fn list_words(words: &[String]) -> String {
    match words {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What a piece of a rearrange put at its new place, as a message says
/// it: "14 clips on 9 parts, 2 marks and 1 region, with 78 bpm, 6/8 and
/// A minor". The held values are the ones that differ from the values at
/// its new place. "nothing" for a piece that holds nothing.
pub(crate) fn carried_words(moved: &PieceMoved) -> String {
    let count = |n: usize, word: &str| amount(f64::from(u32::try_from(n).unwrap_or(u32::MAX)), word);
    let c = &moved.carried;
    let mut things = Vec::new();
    if moved.clips > 0 {
        things.push(format!("{} on {}", count(moved.clips, "clip"), count(moved.parts, "part")));
    }
    for (n, word) in [(c.marks, "mark"), (c.regions, "region")] {
        if n > 0 {
            things.push(count(n, word));
        }
    }
    let things = if things.is_empty() { "nothing".to_owned() } else { list_words(&things) };
    let tempo = c.tempo.map(|bpm| format!("{} bpm", general_number(bpm, 6)));
    let meter = c.meter.map(|(num, den)| format!("{num}/{den}"));
    let held: Vec<String> = [tempo, meter, c.key.clone()].into_iter().flatten().collect();
    if held.is_empty() { things } else { format!("{things}, with {}", list_words(&held)) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_amount_is_written_as_percent_g_writes_it() {
        for (n, want) in [
            (4.0, "4 beats"),
            (1.0, "1 beat"),
            (0.5, "0.5 beats"),
            (1.0 / 3.0, "0.333333 beats"),
            (128.25, "128.25 beats"),
            (0.0, "0 beats"),
            (-2.0, "-2 beats"),
            (999_999.5, "1e+06 beats"),
            (1_234_567.0, "1.23457e+06 beats"),
            (0.000_012_5, "1.25e-05 beats"),
            (0.0001, "0.0001 beats"),
        ] {
            assert_eq!(amount(n, "beat"), want, "{n} beats");
        }
    }

    #[test]
    fn the_words_of_a_piece_name_what_it_carried_and_the_held_values_that_it_brings() {
        use crate::model::rearrange::Carried;
        let piece = |clips, parts, marks, regions, held: Option<(f64, (u32, u32), &str)>| PieceMoved {
            clips,
            parts,
            carried: Carried { marks, regions, tempo: held.map(|h| h.0), meter: held.map(|h| h.1), key: held.map(|h| h.2.to_owned()) },
        };
        let rows = [
            (piece(14, 9, 2, 1, Some((78.0, (6, 8), "A minor"))), "14 clips on 9 parts, 2 marks and 1 region, with 78 bpm, 6/8 and A minor"),
            (piece(1, 1, 0, 0, None), "1 clip on 1 part"),
            (piece(0, 0, 1, 0, None), "1 mark"),
            (piece(0, 0, 0, 0, None), "nothing"),
            (PieceMoved { carried: Carried { tempo: Some(92.5), ..Carried::default() }, ..PieceMoved::default() }, "nothing, with 92.5 bpm"),
        ];
        for (moved, want) in rows {
            assert_eq!(carried_words(&moved), want);
        }
    }

    #[test]
    fn a_number_is_written_as_percent_dot_g_writes_it() {
        let rows: [(f64, usize, &str); 21] = [
            (1.5, 3, "1.5"),
            (2.0, 3, "2"),
            (1.234_5, 3, "1.23"),
            (9.996, 3, "10"),
            (100.4, 3, "100"),
            (1234.0, 3, "1.23e+03"),
            (-0.75, 3, "-0.75"),
            (0.000_01, 3, "1e-05"),
            (999.5, 3, "1e+03"),
            (99.95, 3, "100"),
            (0.0001, 3, "0.0001"),
            (0.000_12, 3, "0.00012"),
            (0.000_12, 1, "0.0001"),
            (12.5, 1, "1e+01"),
            (12.5, 0, "1e+01"),
            (1.25, 0, "1"),
            (0.0, 3, "0"),
            (-0.0, 3, "-0"),
            (f64::NAN, 3, "nan"),
            (f64::INFINITY, 3, "inf"),
            (f64::NEG_INFINITY, 3, "-inf"),
        ];
        for (n, digits, want) in rows {
            assert_eq!(general_number(n, digits), want, "{n} with {digits} digits");
        }
    }
}
