//! The tools of the chain language: read the chain of a part as text,
//! check a text, and apply it as one undo step. The text is the one that
//! `paw chain print` gives, with a `rev` that keeps an agent from writing
//! over a newer chain.

use std::fmt::Write as _;

use serde_json::json;

use super::{Args, Effect, Outcome, Run, Tool, ToolError, Tools};
use crate::answer::{Answer, ChainApplyAnswer, ChainCheck, ChainText, Diagnostic};
use crate::music::Meter;
use crate::schema::*;

const TEXT: &str = "A text of the chain language, version 1: `chain 1` on the first line, then one device or split on each line with its `#id`, as chain_read gives it. A line with no `#id` is a new device; a device of the part that the text leaves out is removed.";

pub(super) fn tools() -> Vec<Tool> {
    vec![
        Tool {
            name: "chain_read",
            title: "Read the chain of a part as text",
            description: "The devices of a part as a text of the chain language: each device, split, branch, macro and modulator on its own line with its `#id` and the values that are not at their defaults, and a `rev` in the header. Edit the text, check it with chain_check, and give it to chain_apply. Reads only.".into(),
            schema: obj(json!({"part": part_ref("The part")}), &["part"]),
            effect: Effect::Reads,
            run: Run::Call(Tools::chain_read),
        },
        Tool {
            name: "chain_check",
            title: "Check a chain text",
            description: "The diagnostics of a text of the chain language against paw's devices: errors (a line that does not parse, an unknown kind or parameter, a value out of range), then warnings and hints of the lints, each with its line, column, code and, when it has one, a fix as edits of the text. chain_apply refuses a text with an error. Reads only.".into(),
            schema: obj(json!({"text": {"type": "string", "description": TEXT}}), &["text"]),
            effect: Effect::Reads,
            run: Run::Call(Tools::chain_check),
        },
        Tool {
            name: "chain_apply",
            title: "Apply a chain text to a part",
            description: format!(
                "Make the devices of a part what a text of the chain language says, and say each change (`changed #5 ratio 4 to 6`, `added compressor #24`). A text with an error changes nothing. A text whose `rev` is not the chain now (it changed after chain_read) changes nothing unless `force`. `dry_run` says what would change. {UNDO}"
            ),
            schema: obj(
                json!({
                    "part": part_ref("The part"),
                    "text": {"type": "string", "description": TEXT},
                    "dry_run": {"type": "boolean", "description": "Say what would change, and change nothing"},
                    "force": {"type": "boolean", "description": "Apply even when the chain changed after the text was read"}
                }),
                &["part", "text"],
            ),
            effect: Effect::Destroys,
            run: Run::Write { prepare: None, show: show_chain_apply },
        },
    ]
}

/// One diagnostic as a line: `3:12 error E203: ...`, and its fix.
fn diagnostic(out: &mut String, d: &Diagnostic) {
    let _ = write!(out, "{}:{} {} {}: {}", d.line, d.column, d.severity, d.code, d.message);
    if let Some(fix) = &d.fix {
        let _ = write!(out, " (fix: {})", fix.title);
    }
    out.push('\n');
}

fn show_chain_apply(r: &Answer, _meter: &Meter) -> Result<String, ToolError> {
    let chain = r.read::<ChainApplyAnswer>()?.chain;
    let mut out = String::new();
    for d in chain.diagnostics.iter() {
        diagnostic(&mut out, d);
    }
    let _ = writeln!(out, "{}", chain.message);
    let _ = write!(out, "rev {}", chain.rev);
    Ok(out)
}

impl Tools {
    fn chain_read(&mut self, a: &Args) -> Outcome {
        let r = self.lua("chain_read", json!({ "part": a["part"] }))?;
        let text = r.read::<ChainText>()?.text;
        Self::reply(text, &r, &Meter::default())
    }

    fn chain_check(&mut self, a: &Args) -> Outcome {
        let r = self.lua("chain_check", json!({ "text": a["text"] }))?;
        let mut out = String::new();
        for d in r.read::<ChainCheck>()?.diagnostics.iter() {
            diagnostic(&mut out, d);
        }
        if out.is_empty() {
            out.push_str("No diagnostics: the text is correct.");
        }
        Self::reply(out, &r, &Meter::default())
    }
}
