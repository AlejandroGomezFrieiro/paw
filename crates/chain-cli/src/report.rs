//! The diagnostics of a file as `chain` prints them: one line each, as a
//! compiler prints them, or one JSON object with the same fields as
//! `paw chain` gives.

use std::path::Path;

use chain_syntax::Diagnostic;
use serde::Serialize;
use serde_json::json;

/// The line and the column (from 1, in characters) of the byte `at` of `text`.
fn position(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    (line, column)
}

#[derive(Serialize)]
struct Edit {
    line: usize,
    column: usize,
    end_line: usize,
    end_column: usize,
    start: usize,
    end: usize,
    text: String,
}

#[derive(Serialize)]
struct Fix {
    title: String,
    edits: Vec<Edit>,
}

#[derive(Serialize)]
struct Shown {
    line: u32,
    column: u32,
    end_line: usize,
    end_column: usize,
    code: &'static str,
    severity: &'static str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    fix: Option<Fix>,
}

/// The diagnostics of one file.
pub(crate) struct Report<'a> {
    file: String,
    text: &'a str,
    found: &'a [Diagnostic],
}

impl<'a> Report<'a> {
    pub(crate) fn new(file: &Path, text: &'a str, found: &'a [Diagnostic]) -> Self {
        Self { file: file.display().to_string(), text, found }
    }

    fn shown(&self, d: &Diagnostic) -> Shown {
        let (end_line, end_column) = position(self.text, d.span.end);
        Shown {
            line: d.span.line,
            column: d.span.column,
            end_line,
            end_column,
            code: d.code.as_str(),
            severity: d.severity().as_str(),
            message: d.message.clone(),
            fix: d.fix.as_ref().map(|fix| Fix {
                title: fix.title.clone(),
                edits: fix
                    .edits
                    .iter()
                    .map(|edit| {
                        let (line, column) = position(self.text, edit.start);
                        let (end_line, end_column) = position(self.text, edit.end);
                        Edit { line, column, end_line, end_column, start: edit.start, end: edit.end, text: edit.text.clone() }
                    })
                    .collect(),
            }),
        }
    }

    /// The text to print, and exit code 1 when a diagnostic `fails`.
    pub(crate) fn print(&self, json: bool, fails: impl Fn(&Diagnostic) -> bool) -> (String, u8) {
        let code = u8::from(self.found.iter().any(fails));
        if json {
            let diagnostics: Vec<Shown> = self.found.iter().map(|d| self.shown(d)).collect();
            return (format!("{}\n", json!({ "file": self.file, "diagnostics": diagnostics })), code);
        }
        let mut out = String::new();
        for d in self.found {
            let shown = self.shown(d);
            out.push_str(&format!("{}:{}:{}: {} {}: {}\n", self.file, shown.line, shown.column, shown.severity, shown.code, shown.message));
        }
        (out, code)
    }
}

/// What `fmt` prints for a file with no error.
pub(crate) fn formatted(file: &Path, text: &str, formatted: &str, check: bool, json: bool) -> (String, u8) {
    let same = formatted == text;
    let code = u8::from(check && !same);
    if json {
        let mut out = json!({ "file": file.display().to_string(), "formatted": same, "diagnostics": [] });
        if !check {
            out["text"] = json!(formatted);
        }
        return (format!("{out}\n"), code);
    }
    match (check, same) {
        (true, true) => (String::new(), 0),
        (true, false) => (format!("{}: not formatted\n", file.display()), 1),
        (false, _) => (formatted.to_owned(), 0),
    }
}
