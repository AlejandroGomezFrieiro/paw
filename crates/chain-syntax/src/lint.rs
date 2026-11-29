//! The lints: a text that parses and checks with no error, but that is
//! often a mistake. Each lint has a code from `L001`, a warning or a hint,
//! and a fix when one change of the text solves it. A lint reads the
//! traits, the branch levels and the fills of the schema, and the silent
//! ends of the context: it names no kind of a host.
//!
//! `-- allow L004` turns a lint off: on the line of an item, on the comment
//! line just before it, or on the header line for the whole text.

use std::collections::{HashMap, HashSet};

use crate::context::Context;
use crate::diagnostic::{Code, Diagnostic, Edit};
use crate::format::default;
use crate::parse::Parsed;
use crate::print::value_text;
use crate::schema::{Kind, Param, ParamValue, Schema, SplitKind, Trait};
use crate::tree::{Body, Branch, Content, Document, Field, Item, Node, Trivia};
use crate::value::{Reference, Value};

/// Parses `text`, checks it, and lints it when it has no error: the tree,
/// and each diagnostic that no `-- allow` turns off, in the order of the
/// text. A lint does not run on a text with an error, because the tree of
/// such a text can mislead it.
pub fn lint_text(text: &str, schema: &Schema, context: Option<&Context>) -> Parsed {
    let mut parsed = crate::check_text(text, schema, context);
    if !parsed.has_errors() {
        parsed
            .diagnostics
            .extend(lint(&parsed.document, schema, context, text));
    }
    let allows = Allows::of(&parsed.document);
    parsed
        .diagnostics
        .retain(|diagnostic| diagnostic.is_error() || !allows.permits(diagnostic.code.as_str(), diagnostic.span.line));
    parsed
        .diagnostics
        .sort_by_key(|diagnostic| (diagnostic.span.start, diagnostic.span.end));
    parsed
}

/// The lints of `document`, which is the tree of `text`, under `schema`
/// and `context`. The fixes are edits of `text`.
pub fn lint(document: &Document, schema: &Schema, context: Option<&Context>, text: &str) -> Vec<Diagnostic> {
    let mut linter = Linter { schema, context, text, out: Vec::new() };
    linter.body(&document.root, false);
    for item in &document.graph {
        if let Item::Node(node) = item {
            if let Some(kind) = schema.kind_of(node) {
                linter.defaults(&node.fields, &kind.params);
            }
            linter.body(&node.inserts, false);
        }
    }
    linter.out
}

/// The codes that `-- allow` comments turn off: for the whole text, and for
/// each line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Allows {
    text: HashSet<String>,
    lines: HashMap<u32, HashSet<String>>,
}

impl Allows {
    /// The `-- allow` comments of `document`. A comment on the header line,
    /// or before it, counts for the whole text. A comment at the end of the
    /// line of an item, or on a comment line just before it, counts for
    /// that line.
    pub fn of(document: &Document) -> Self {
        let mut allows = Self::default();
        allows.text.extend(codes(&document.header.trivia));
        let mut walk = |trivia: &Trivia| {
            let found: Vec<String> = codes(trivia).collect();
            if !found.is_empty() {
                allows.lines.entry(trivia.span.line).or_default().extend(found);
            }
        };
        each_trivia(document, &mut walk);
        allows
    }

    /// Whether a diagnostic with `code` on `line` is turned off.
    pub fn permits(&self, code: &str, line: u32) -> bool {
        self.text.contains(code) || self.lines.get(&line).is_some_and(|codes| codes.contains(code))
    }

    /// The codes turned off on `line`, those of the whole text included, in
    /// order.
    pub fn on_line(&self, line: u32) -> Vec<&str> {
        let mut codes: Vec<&str> = self.text.iter().chain(self.lines.get(&line).into_iter().flatten()).map(String::as_str).collect();
        codes.sort_unstable();
        codes.dedup();
        codes
    }
}

/// The codes of the `allow` comments of one item: `-- allow L004 L006` or
/// `-- allow L004, L006`.
fn codes(trivia: &Trivia) -> impl Iterator<Item = String> + '_ {
    trivia
        .comments
        .iter()
        .chain(&trivia.trailing)
        .filter_map(|comment| comment.trim().strip_prefix("allow "))
        .flat_map(|rest| rest.split([' ', ',']).filter(|word| !word.is_empty()).map(str::to_owned))
}

fn each_trivia(document: &Document, walk: &mut dyn FnMut(&Trivia)) {
    each_body(&document.root, walk);
    for item in &document.graph {
        match item {
            Item::Node(node) => {
                walk(&node.trivia);
                each_body(&node.inserts, walk);
            }
            Item::Wire(wire) => walk(&wire.trivia),
        }
    }
    if let Some(checks) = &document.checks {
        walk(&checks.trivia);
        checks.lines.iter().for_each(|check| walk(&check.trivia));
    }
}

fn each_body(body: &Body, walk: &mut dyn FnMut(&Trivia)) {
    let nodes: &[Node] = match &body.content {
        Content::Nodes(nodes) => nodes,
        Content::Branches(_) => &[],
    };
    for branch in body.branches() {
        walk(&branch.trivia);
        each_nodes(&branch.nodes, walk);
    }
    each_nodes(nodes, walk);
    if let Some(mods) = &body.mods {
        walk(&mods.trivia);
        mods.modulators.iter().for_each(|modulator| walk(&modulator.trivia));
    }
}

fn each_nodes(nodes: &[Node], walk: &mut dyn FnMut(&Trivia)) {
    for node in nodes {
        walk(&node.trivia);
        each_body(&node.body, walk);
    }
}

struct Linter<'s> {
    schema: &'s Schema,
    context: Option<&'s Context>,
    text: &'s str,
    out: Vec<Diagnostic>,
}

impl Linter<'_> {
    fn push(&mut self, diagnostic: Diagnostic) {
        self.out.push(diagnostic);
    }

    /// A body of a split or of a strip. `distorted` tells that a node with
    /// distortion comes before the body in its chain.
    fn body(&mut self, body: &Body, distorted: bool) {
        match &body.content {
            Content::Nodes(nodes) => self.series(nodes, distorted),
            Content::Branches(branches) => {
                for branch in branches {
                    self.series(&branch.nodes, distorted);
                }
            }
        }
        if let Some(mods) = &body.mods {
            for modulator in &mods.modulators {
                if let Some(kind) = self.schema.modulator(&modulator.kind) {
                    self.defaults(&modulator.fields, &kind.params);
                }
            }
        }
    }

    /// Nodes in series: the order of a gate after a distortion, and of a
    /// limiter before another node.
    fn series(&mut self, nodes: &[Node], mut distorted: bool) {
        for (index, node) in nodes.iter().enumerate() {
            let kind = self.schema.insert(&node.kind);
            if let Some(kind) = kind {
                if kind.has(Trait::Gate) && distorted {
                    self.gate_without_key(node, kind);
                }
                if kind.has(Trait::Limiter) && index + 1 < nodes.len() {
                    let message = format!("`{}` is a limiter, and nodes come after it: they can raise the peaks again", node.kind);
                    self.push(Diagnostic::new(Code::LimiterNotLast, node.trivia.span, message));
                }
            }
            self.node(node, kind, distorted);
            distorted |= self.distorts(node);
        }
    }

    fn distorts(&self, node: &Node) -> bool {
        self.schema.insert(&node.kind).is_some_and(|kind| kind.has(Trait::Distortion))
            || node.body.nodes().into_iter().any(|inner| self.distorts(inner))
    }

    fn gate_without_key(&mut self, node: &Node, kind: &Kind) {
        let key = kind.params.iter().find(|param| matches!(param.value, ParamValue::Source { .. }));
        if key.is_some_and(|key| node.fields.iter().any(|field| field.key == key.key)) {
            return;
        }
        let message = format!("`{}` comes after a distortion and has no key: it opens on the noise of the distortion", node.kind);
        let mut diagnostic = Diagnostic::new(Code::GateAfterDistortion, node.trivia.span, message);
        if let Some(key) = key {
            let edit = Edit { start: node.trivia.span.end, end: node.trivia.span.end, text: format!(" {}=@in", key.key) };
            diagnostic = diagnostic.with_fix(format!("Set `{}=@in`", key.key), vec![edit]);
        }
        self.push(diagnostic);
    }

    fn node(&mut self, node: &Node, kind: Option<&Kind>, distorted: bool) {
        if let Some(split) = self.schema.split(&node.kind) {
            self.defaults(&node.fields, &split.params);
            self.split(node, split);
            self.body(&node.body, distorted);
            return;
        }
        let Some(kind) = kind else { return };
        self.defaults(&node.fields, &kind.params);
        for key in &kind.fill {
            if !node.fields.iter().any(|field| &field.key == key) {
                let message = format!("`{key}` of `{}` has no value: choose one", node.kind);
                self.push(Diagnostic::new(Code::NotFilled, node.trivia.span, message));
            }
        }
        for field in &node.fields {
            if let Value::Reference(Reference::Outside(path)) = &field.value
                && let Some(outside) = self.context.and_then(|context| context.outside(path))
                && outside.silent
            {
                let message = format!("`{}` takes its key from `@\"{path}\"`, which gives no sound now", field.key);
                self.push(Diagnostic::new(Code::SilentKey, field.span.0, message));
            }
        }
    }

    fn split(&mut self, node: &Node, split: &SplitKind) {
        let branches = node.body.branches();
        for branch in branches {
            self.defaults(&branch.fields, &split.branch_params);
        }
        if node.body.nodes().is_empty() && node.body.mods.is_none() {
            let message = format!("`{}` holds nothing", node.kind);
            let edit = Edit { start: line_start(self.text, node.trivia.span.start), end: line_end(self.text, extent(node)), text: String::new() };
            self.push(Diagnostic::new(Code::EmptyContainer, node.trivia.span, message).with_fix("Remove it", vec![edit]));
            return;
        }
        if let [branch] = branches {
            self.one_branch(node, branch);
        }
        if let Some(key) = &split.sum {
            self.loud_sum(node, branches, key);
        }
        if branches.len() > 1 {
            for inner in branches.iter().flat_map(|branch| &branch.nodes).flat_map(|node| {
                let mut all = vec![node];
                all.extend(node.body.nodes());
                all
            }) {
                if self.schema.insert(&inner.kind).is_some_and(|kind| kind.has(Trait::Lookahead)) {
                    let message = format!("`{}` looks ahead in one branch of `{}`: each branch waits for it", inner.kind, node.kind);
                    self.push(Diagnostic::new(Code::LookaheadInBranch, inner.trivia.span, message));
                }
            }
        }
    }

    /// L001, with a fix that makes the split the kind of one branch in
    /// series when the schema has one and the split and its branch set no
    /// field.
    fn one_branch(&mut self, node: &Node, branch: &Branch) {
        let message = format!("`{}` has one branch: a split of one branch in series says the same", node.kind);
        let mut diagnostic = Diagnostic::new(Code::OneBranch, node.trivia.span, message);
        let serial = self.schema.splits.iter().find(|kind| kind.branches.min == 1 && kind.branches.max == 1);
        if let Some(serial) = serial
            && serial.kind != node.kind
            && node.fields.is_empty()
            && branch.fields.is_empty()
        {
            let start = node.trivia.span.start;
            let kind = Edit { start, end: start + node.kind.len(), text: serial.kind.clone() };
            let head = Edit { start: line_start(self.text, branch.trivia.span.start), end: line_end(self.text, branch.trivia.span.end), text: String::new() };
            let under_start = head.end;
            let under_end = line_end(self.text, extent(node));
            let mut edits = vec![kind, head];
            if under_start < under_end {
                edits.push(Edit { start: under_start, end: under_end, text: dedent(&self.text[under_start..under_end]) });
            }
            diagnostic = diagnostic.with_fix(format!("Make it a `{}`", serial.kind), edits);
        }
        self.push(diagnostic);
    }

    /// L003: two or more branches added at 0 dB each.
    fn loud_sum(&mut self, node: &Node, branches: &[Branch], key: &str) {
        let count = branches.len();
        let at_zero = |branch: &Branch| {
            branch.fields.iter().find(|field| field.key == key).is_none_or(|field| matches!(&field.value, Value::Number(number) if number.value == 0.0))
        };
        if count < 2 || !branches.iter().all(at_zero) {
            return;
        }
        #[expect(clippy::cast_precision_loss, reason = "a split has at most a few branches")]
        let level = (-20.0 * (count as f64).log10() * 10.0).round() / 10.0;
        let field = format!("{key}={}dB", trim_number(level));
        let edits = branches
            .iter()
            .map(|branch| match branch.fields.iter().find(|field| field.key == key) {
                Some(found) => Edit { start: found.span.0.start, end: found.span.0.end, text: field.clone() },
                None => Edit { start: branch.trivia.span.end, end: branch.trivia.span.end, text: format!(" {field}") },
            })
            .collect();
        let message = format!("the {count} branches of `{}` each play at 0 dB: their sum is up to {} dB louder", node.kind, trim_number(-level));
        self.push(Diagnostic::new(Code::LoudSum, node.trivia.span, message).with_fix(format!("Set each branch to `{field}`"), edits));
    }

    /// L004: each field at the default of its parameter.
    fn defaults(&mut self, fields: &[Field], params: &[Param]) {
        for field in fields {
            let Some(param) = params.iter().find(|param| param.key == field.key) else { continue };
            if default(param).is_some_and(|default| default == field.value) {
                let span = field.span.0;
                let message = format!("`{}={}` is the default: the field says nothing", field.key, value_text(&field.value));
                let start = self.text[..span.start].trim_end_matches(' ').len();
                let edit = Edit { start, end: span.end, text: String::new() };
                self.push(Diagnostic::new(Code::DefaultValue, span, message).with_fix("Remove the field", vec![edit]));
            }
        }
    }
}

/// The end of the last line under `node`, at any depth.
fn extent(node: &Node) -> usize {
    let mut end = node.trivia.span.end;
    for branch in node.body.branches() {
        end = end.max(branch.trivia.span.end);
    }
    if let Some(mods) = &node.body.mods {
        end = end.max(mods.trivia.span.end);
        end = mods.modulators.iter().map(|modulator| modulator.trivia.span.end).fold(end, usize::max);
    }
    for inner in node.body.nodes() {
        end = end.max(inner.trivia.span.end);
    }
    end
}

fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |newline| newline + 1)
}

fn line_end(text: &str, at: usize) -> usize {
    text[at..].find('\n').map_or(text.len(), |newline| at + newline + 1)
}

/// `text` with one step of indent less on each line that has it.
fn dedent(text: &str) -> String {
    text.split_inclusive('\n').map(|line| line.strip_prefix("  ").unwrap_or(line)).collect()
}

fn trim_number(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").map_or(text.clone(), str::to_owned)
}
