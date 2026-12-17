//! The chain of an owner as a text of the chain language, and the tools
//! over such texts that `paw chain`, `paw.chain` and `paw-mcp` share: the
//! lint with paw's schema, the print of the chain with its `rev`, and the
//! apply of a text as one undo step.
//!
//! The text of a chain is version 1 of the language, the inserts of the
//! owner's strip. The print writes each device, split, branch, macro and
//! modulator with its id. Keys from a part or from a node, a bypass and the
//! state of a plugin are not in the text: an apply keeps them as they are.
//! The lint also reads a text of version 2, the part graph of a part (see
//! [`graph`]), and a fresh apply takes the inserts of its head.

pub(crate) mod apply;
mod graph;
pub(crate) mod lane_strips;
pub(crate) mod lane_wires;
pub(crate) mod print;
pub(crate) mod producers;
mod racks;
pub(crate) mod values;
pub(crate) mod words;

use anyhow::{Context as _, Result, bail};
use chain_syntax::{Document, Schema, Severity, VERSION_1, Value};
use paw_engine::Registry;
use serde::Serialize;

use crate::model::chain::{Chain, Split};
use crate::model::ids::{DefId, NodeId};
use crate::model::racks::RackDef;
use crate::model::owner::OwnerRef;
use crate::session::Session;
pub(crate) use graph::{GraphApplied, GraphApplyOptions};

/// One diagnostic of a text, as `paw.chain` and the command line give it.
/// Lines and columns count from 1, and a column counts characters.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct ChainDiagnostic {
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub end_column: u32,
    /// `E202`, `L004`, or the code of a lint of an extension.
    pub code: String,
    pub severity: ChainSeverity,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fix: Option<ChainFix>,
}

/// How bad a diagnostic is: an error stops an apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ChainSeverity {
    Error,
    Warning,
    Hint,
}

/// A change of the text that solves a diagnostic.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct ChainFix {
    pub title: String,
    pub edits: Vec<ChainEdit>,
}

/// Puts `text` in place of the text from `line`:`column` to
/// `end_line`:`end_column`, which are also the bytes `start` to `end`
/// (from 0).
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct ChainEdit {
    pub line: u32,
    pub column: u32,
    pub end_line: u32,
    pub end_column: u32,
    pub start: usize,
    pub end: usize,
    pub text: String,
}

/// What `paw.api.chain_apply` did.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct ChainApplied {
    /// True when the chain changed.
    pub applied: bool,
    /// True when paw refused the text: it has an error, the `rev` of an
    /// older chain, or a change that paw cannot make. Nothing changed.
    pub refused: bool,
    /// Each change, in words: `added compressor #24`, `changed #5 ratio 4 to 6`.
    pub changes: Vec<String>,
    /// The diagnostics of the text. An error stops the apply.
    pub diagnostics: Vec<ChainDiagnostic>,
    /// The text names a `rev` that is not the chain now: someone changed
    /// the chain after the text was read.
    pub stale: bool,
    /// The `rev` of the chain after the apply.
    pub rev: String,
    /// What the apply did, or why it changed nothing, in one line.
    pub message: String,
}

/// What `paw.api.chain_lint` gives: the diagnostics of a text, and its
/// nodes for the lints of extensions. The nodes are empty when the text has
/// an error.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct ChainLinted {
    /// The version of the language that the header of the text gives: 1
    /// for the inserts of a strip, 2 for a part graph.
    pub version: u32,
    pub diagnostics: Vec<ChainDiagnostic>,
    pub nodes: Vec<ChainLintNode>,
    /// The lines of the `checks` block, for `paw chain test`. Empty when
    /// the text has an error.
    pub checks: Vec<ChainCheck>,
}

/// One line of the `checks` block: `gain pink -20dB = 0dB +- 1dB`.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct ChainCheck {
    pub line: u32,
    /// The line as the text writes it, without its comment.
    pub text: String,
    /// What is measured: each word and value before the comparison, as
    /// the text writes it (`gain`, `pink`, `-20dB`).
    pub subject: Vec<String>,
    /// `<`, `<=`, `=`, `>=` or `>`.
    pub compare: String,
    pub expected: ChainCheckValue,
    pub tolerance: Option<ChainCheckValue>,
}

/// A number of a check in its base unit (seconds for a time, decibels for
/// a gain), with the dimension of its unit, if it has one.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct ChainCheckValue {
    pub value: f64,
    /// `gain`, `time`, `frequency`, `percent` or `pitch`.
    pub dimension: Option<String>,
}

/// One node line of a text, as a lint of an extension reads it.
#[derive(Clone, Debug, PartialEq, Serialize, schemars::JsonSchema)]
pub(crate) struct ChainLintNode {
    /// The kind of a device or a split, or the role word of a node line of
    /// version 2 (`strip`, `bus`).
    pub kind: String,
    pub id: Option<String>,
    pub name: Option<String>,
    pub line: u32,
    pub column: u32,
    /// How many splits or strips hold the node: 0 at the top.
    pub depth: u32,
    /// The index (from 1) of the node that holds it, if any.
    pub parent: Option<usize>,
    /// Each field of the line, its value as the text writes it.
    pub fields: std::collections::BTreeMap<String, String>,
    /// The codes that `-- allow` turns off on the line of the node.
    pub allow: Vec<String>,
}

/// How `paw.api.chain_lint` lints a text.
#[derive(Clone, Copy, Debug, Default, serde::Deserialize, schemars::JsonSchema)]
pub(crate) struct ChainLintOptions {
    /// The part whose part graph a text of version 2 is: the lint then
    /// checks each lane and each end in another part. With no part, such
    /// an end gets the warning W302.
    #[serde(default)]
    pub part: Option<crate::model::Id>,
}

/// How `paw.api.chain_apply` applies a text.
#[derive(Clone, Copy, Debug, Default, serde::Deserialize, schemars::JsonSchema)]
pub(crate) struct ChainApplyOptions {
    /// Say what would change, and change nothing.
    #[serde(default)]
    pub dry_run: bool,
    /// Apply even when the `rev` of the text is not the chain now.
    #[serde(default)]
    pub force: bool,
    /// Make each node of the text new, in place of the chain now: for a
    /// text of another project, such as a template. Its `#id`s only name
    /// the nodes for its links. A text of version 2 gives the inserts of
    /// its head, with the `bypass` and `offline` of each device.
    #[serde(default)]
    pub fresh: bool,
}

/// The line and the column (from 1, in characters) of the byte `at` of `text`.
pub(crate) fn position(text: &str, at: usize) -> (u32, u32) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    (u32::try_from(line).unwrap_or(u32::MAX), u32::try_from(column).unwrap_or(u32::MAX))
}

/// The diagnostics of the crate in the form of `paw.chain`, for `text`.
pub(crate) fn diagnostics(text: &str, found: &[chain_syntax::Diagnostic]) -> Vec<ChainDiagnostic> {
    found
        .iter()
        .map(|diagnostic| {
            let (end_line, end_column) = position(text, diagnostic.span.end);
            ChainDiagnostic {
                line: diagnostic.span.line,
                column: diagnostic.span.column,
                end_line,
                end_column,
                code: diagnostic.code.as_str().to_owned(),
                severity: match diagnostic.severity() {
                    Severity::Error => ChainSeverity::Error,
                    Severity::Warning => ChainSeverity::Warning,
                    Severity::Hint => ChainSeverity::Hint,
                },
                message: diagnostic.message.clone(),
                fix: diagnostic.fix.as_ref().map(|fix| ChainFix {
                    title: fix.title.clone(),
                    edits: fix
                        .edits
                        .iter()
                        .map(|edit| {
                            let (line, column) = position(text, edit.start);
                            let (end_line, end_column) = position(text, edit.end);
                            ChainEdit { line, column, end_line, end_column, start: edit.start, end: edit.end, text: edit.text.clone() }
                        })
                        .collect(),
                }),
            }
        })
        .collect()
}

/// The name of the plugin of the kind of device `kind`, which a text keeps
/// for when the plugin is not installed. None for a device of paw.
fn plugin_name(registry: &Registry, kind: &str) -> Option<String> {
    registry.get(kind).map(|factory| factory.info()).filter(|info| info.format != paw_engine::DeviceFormat::Builtin).map(|info| info.name.clone())
}

/// The `rev` of a document: the first digits of the hash of its text with
/// no `rev` and no comments.
fn rev(document: &Document) -> String {
    let mut plain = document.clone();
    plain.header.fields.retain(|field| field.key != "rev");
    let hash = blake3::hash(chain_syntax::print(&plain).as_bytes()).to_hex();
    hash[..8].to_owned()
}

/// The `rev` that the header of `document` names.
pub(super) fn rev_of(document: &Document) -> Option<String> {
    document.header.fields.iter().find(|field| field.key == "rev").map(|field| chain_syntax::value_text(&field.value).trim_matches('"').to_owned())
}

impl Session {
    pub(crate) fn chain_schema(&self) -> Schema {
        crate::chain_schema::of(self)
    }

    /// The definition of the linked rack `rack` as a text of version 1:
    /// its devices as the inserts of a part, with the ids of the definition.
    pub(crate) fn rack_text(&self, rack: DefId<RackDef>) -> Result<String> {
        let def = self.doc.project.rack(rack).with_context(|| format!("no rack definition {rack}"))?;
        let document = print::document(&def.name, Some(&def.split), &def.devices, &self.chain_schema(), self.doc.split_kinds());
        Ok(chain_syntax::print(&document))
    }

    /// Make the definition of the linked rack `rack` the text `text` (of
    /// version 1, as a rack template holds it), as one undo step: each
    /// instance follows it and keeps its overrides. A text with an error
    /// changes nothing.
    pub(crate) fn rack_redefine(&mut self, rack: DefId<RackDef>, text: &str) -> Result<()> {
        let schema = self.chain_schema();
        let parsed = chain_syntax::lint_text(text, &schema, None);
        if let Some(error) = parsed.diagnostics.iter().find(|diagnostic| diagnostic.is_error()) {
            bail!("line {}: {}", error.span.line, error.message);
        }
        let kinds = self.doc.split_kinds().clone();
        let registry = &self.host.registry;
        let plugin_name = |kind: &str| plugin_name(registry, kind);
        let plan = |new_id: &mut dyn FnMut() -> NodeId| {
            let (kind, values) = kinds.new_split_kind("chain", 1)?;
            let now = Chain { root: Split::new(kind, values, 1, new_id), taps: Vec::new() };
            let inputs = apply::Inputs { now: &now, devices: &[], schema: &schema, kinds: &kinds, plugin_name: &plugin_name, fresh: true, racks: None };
            apply::plan(&parsed.document, &inputs, new_id)
        };
        self.doc.rack_redefine(rack, &plan)
    }

    /// The chain of `owner` as a document, with the `rev` in its header.
    fn chain_document(&self, owner: OwnerRef, schema: &Schema) -> Result<Document> {
        let part = self.doc.project.owner(owner).with_context(|| format!("no {owner}"))?;
        let mut document = print::document(&part.name, part.chain().map(|chain| &chain.root), part.devices(), schema, self.doc.split_kinds());
        let rev = rev(&document);
        document.header.fields.push(print::field("rev", Value::Text(rev)));
        Ok(document)
    }

    /// The text of the chain of `owner`.
    pub(crate) fn chain_text(&self, owner: OwnerRef) -> Result<String> {
        Ok(chain_syntax::print(&self.chain_document(owner, &self.chain_schema())?))
    }

    /// paw's schema for `text`: a text of version 2 also takes the fields
    /// of a device that are not parameters (`bypass`, `key`).
    fn schema_of_text(&self, text: &str) -> Schema {
        let schema = self.chain_schema();
        if chain_syntax::parse(text).document.header.version == VERSION_1 {
            schema
        } else {
            crate::chain_schema::with_device_fields(schema)
        }
    }

    /// Check and lint `text` with paw's schema, and for a part graph with
    /// the context of `options.part`: see [`ChainLinted`].
    pub(crate) fn chain_lint(&self, text: &str, options: ChainLintOptions) -> Result<ChainLinted> {
        let context = options.part.map(|part| self.part_graph_context(part)).transpose()?;
        let parsed = chain_syntax::lint_text(text, &self.schema_of_text(text), context.as_ref());
        let (nodes, checks) = if parsed.has_errors() {
            (Vec::new(), Vec::new())
        } else {
            (lint_nodes(&parsed.document), checks(&parsed.document))
        };
        Ok(ChainLinted { version: parsed.document.header.version, diagnostics: diagnostics(text, &parsed.diagnostics), nodes, checks })
    }

    /// Apply `text` to the chain of `owner` as one undo step: see
    /// [`ChainApplied`].
    pub(crate) fn chain_apply(&mut self, owner: OwnerRef, text: &str, options: ChainApplyOptions) -> Result<ChainApplied> {
        let schema = self.chain_schema();
        let parsed = chain_syntax::lint_text(text, &self.schema_of_text(text), None);
        let now = self.chain_document(owner, &schema)?;
        let rev_now = rev_of(&now).unwrap_or_default();
        let mut report = ChainApplied {
            applied: false,
            refused: true,
            changes: Vec::new(),
            diagnostics: diagnostics(text, &parsed.diagnostics),
            stale: false,
            rev: rev_now.clone(),
            message: String::new(),
        };
        let errors = parsed.diagnostics.iter().filter(|diagnostic| diagnostic.is_error()).count();
        if errors > 0 {
            report.message = format!("the text has {errors} error{}: nothing changed", if errors == 1 { "" } else { "s" });
            return Ok(report);
        }
        if let Some(rev) = rev_of(&parsed.document)
            && rev != rev_now
            && !options.force
            && !options.fresh
        {
            report.stale = true;
            report.message = format!("the chain changed after rev {rev} was read (it is {rev_now} now): read it again, or apply with force");
            return Ok(report);
        }
        let (document, switches) = match parsed.document.header.version {
            VERSION_1 => (parsed.document, Vec::new()),
            _ if options.fresh => graph::head_inserts(&parsed.document, &schema),
            _ => {
                report.message = "a text of version 2 is the part graph of a part: apply it with paw.api.part_graph_apply; nothing changed".into();
                return Ok(report);
            }
        };
        let part = self.doc.project.owner(owner).with_context(|| format!("no {owner}"))?;
        let devices = part.devices().to_vec();
        let kinds = self.doc.split_kinds().clone();
        let registry = &self.host.registry;
        let plugin_name = |kind: &str| plugin_name(registry, kind);
        let make = |now: &Chain, new_id: &mut dyn FnMut() -> NodeId| {
            let inputs = apply::Inputs { now, devices: &devices, schema: &schema, kinds: &kinds, plugin_name: &plugin_name, fresh: options.fresh, racks: None };
            let mut plan = apply::plan(&document, &inputs, new_id)?;
            graph::switch_added(&mut plan.added, &switches);
            Ok(plan)
        };
        let plan = match self.doc.chain_plan(owner, &make) {
            Ok(plan) => plan,
            Err(error) => {
                report.message = format!("{error:#}: nothing changed");
                return Ok(report);
            }
        };
        report.refused = false;
        report.changes.clone_from(&plan.changes);
        if plan.changes.is_empty() {
            report.message = "the text is the chain: nothing changed".into();
            return Ok(report);
        }
        if options.dry_run {
            report.message = format!("would apply: {}", plan.changes.join(", "));
            return Ok(report);
        }
        self.doc.chain_apply_plan(owner, &make)?;
        report.applied = true;
        report.rev = rev_of(&self.chain_document(owner, &schema)?).unwrap_or_default();
        report.message = format!("applied: {}", report.changes.join(", "));
        Ok(report)
    }
}

/// The node lines of `document`, each after the node that holds it.
fn lint_nodes(document: &Document) -> Vec<ChainLintNode> {
    let mut list = NodeList { allows: chain_syntax::Allows::of(document), out: Vec::new() };
    list.body(&document.root, 0, None);
    for node in document.graph_nodes() {
        let kind = node.kind.as_deref().unwrap_or(node.role.as_str());
        let line = Line { kind, id: node.id.as_ref(), name: node.name.as_ref(), fields: &node.fields, span: node.trivia.span };
        let at = list.push(&line, 0, None);
        list.body(&node.inserts, 1, Some(at));
    }
    list.out
}

/// The parts of one node line of either version.
struct Line<'a> {
    kind: &'a str,
    id: Option<&'a String>,
    name: Option<&'a String>,
    fields: &'a [chain_syntax::Field],
    span: chain_syntax::Span,
}

struct NodeList {
    allows: chain_syntax::Allows,
    out: Vec<ChainLintNode>,
}

impl NodeList {
    fn body(&mut self, body: &chain_syntax::Body, depth: u32, parent: Option<usize>) {
        let nodes: Vec<&chain_syntax::Node> = match &body.content {
            chain_syntax::Content::Nodes(nodes) => nodes.iter().collect(),
            chain_syntax::Content::Branches(branches) => branches.iter().flat_map(|branch| &branch.nodes).collect(),
        };
        for node in nodes {
            let line = Line { kind: &node.kind, id: node.id.as_ref(), name: node.name.as_ref(), fields: &node.fields, span: node.trivia.span };
            let at = self.push(&line, depth, parent);
            self.body(&node.body, depth + 1, Some(at));
        }
    }

    /// Adds a node, and gives its index from 1.
    fn push(&mut self, line: &Line, depth: u32, parent: Option<usize>) -> usize {
        self.out.push(ChainLintNode {
            kind: line.kind.to_owned(),
            id: line.id.cloned(),
            name: line.name.cloned(),
            line: line.span.line,
            column: line.span.column,
            depth,
            parent,
            fields: line.fields.iter().map(|field| (field.key.clone(), chain_syntax::value_text(&field.value))).collect(),
            allow: self.allows.on_line(line.span.line).into_iter().map(str::to_owned).collect(),
        });
        self.out.len()
    }
}

/// The lines of the `checks` block of `document`.
fn checks(document: &Document) -> Vec<ChainCheck> {
    let value = |value: &Value| match value {
        Value::Number(number) => Some(ChainCheckValue {
            value: number.value,
            dimension: number.dimension.map(|dimension| format!("{dimension:?}").to_lowercase()),
        }),
        _ => None,
    };
    let Some(block) = &document.checks else { return Vec::new() };
    block
        .lines
        .iter()
        .filter_map(|check| {
            let subject: Vec<String> = check.subject.iter().map(chain_syntax::value_text).collect();
            let expected = value(&check.expected)?;
            let mut text = format!("{} {} {}", subject.join(" "), check.compare.as_str(), chain_syntax::value_text(&check.expected));
            if let Some(tolerance) = &check.tolerance {
                text = format!("{text} +- {}", chain_syntax::value_text(tolerance));
            }
            Some(ChainCheck {
                line: check.trivia.span.line,
                text,
                subject,
                compare: check.compare.as_str().to_owned(),
                expected,
                tolerance: check.tolerance.as_ref().and_then(value),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests;
