//! The linked racks of a part graph text: `link "Name"` on the line of an
//! instance, and `keeps` on each line whose values the instance overrides.
//!
//! The text names the definition by the name of its `RackDef`, and each
//! override by the id of the instance and the key of the line. The model
//! keeps the overrides by the ids of the definition (`ValueKey`), so the
//! print and the read go through the map of the ids of the instance.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

use anyhow::{Result, bail};
use chain_syntax::{Body, Content, Definition, Keeps, Node as TextNode, Schema, Spanned};

use crate::model::chain::{Chain, RackLink, Split, SplitKinds};
use crate::model::ids::{DeviceId, NodeId};
use crate::model::linked::{Defs, Keyed};
use crate::model::racks::{Field, RackDef, ValueKey};

/// Each line of a body under a split, with its id and its `keeps`.
fn each_line(body: &mut Body, f: &mut dyn FnMut(Option<&str>, &mut Option<Keeps>)) {
    match &mut body.content {
        Content::Nodes(nodes) => nodes.iter_mut().for_each(|node| each_line_of(node, f)),
        Content::Branches(branches) => {
            for branch in branches {
                f(branch.id.as_deref(), &mut branch.keeps);
                branch.nodes.iter_mut().for_each(|node| each_line_of(node, f));
            }
        }
    }
    for modulator in body.mods.iter_mut().flat_map(|mods| mods.modulators.iter_mut()) {
        f(modulator.id.as_deref(), &mut modulator.keeps);
    }
}

fn each_line_of(node: &mut TextNode, f: &mut dyn FnMut(Option<&str>, &mut Option<Keeps>)) {
    f(node.id.as_deref(), &mut node.keeps);
    each_line(&mut node.body, f);
}

/// Call `f` on each node of `body`, at any depth: the nodes inside each
/// split too.
pub(super) fn each_node(body: &mut Body, f: &mut dyn FnMut(&mut TextNode)) {
    let nodes: Vec<&mut TextNode> = match &mut body.content {
        Content::Nodes(nodes) => nodes.iter_mut().collect(),
        Content::Branches(branches) => branches.iter_mut().flat_map(|branch| branch.nodes.iter_mut()).collect(),
    };
    for node in nodes {
        f(node);
        each_node(&mut node.body, f);
    }
}

/// The words of a split's values that the schema of its kind has: the
/// keys that stand for `Field::Values` in the text.
fn value_words(split: &Split, schema: &Schema, kinds: &SplitKinds) -> Vec<String> {
    let params = schema.split(kinds.text_of(&split.kind)).map_or(&[][..], |kind| kind.params.as_slice());
    params.iter().filter(|param| split.values.contains_key(&param.key)).map(|param| param.key.clone()).collect()
}

/// The words of `keeps` on each line of the instance `split`, by the id
/// of the line in the instance.
fn kept_words(split: &Split, link: &RackLink, schema: &Schema, kinds: &SplitKinds) -> BTreeMap<NodeId, Vec<String>> {
    let mut out: BTreeMap<NodeId, Vec<String>> = BTreeMap::new();
    for key in &link.overrides.values.0 {
        let (node, words) = match key {
            ValueKey::Field { node, field: Field::Values } => {
                let Some(here) = link.overrides.ids.get(node) else { continue };
                let words = split.split(*here).map(|inner| value_words(inner, schema, kinds)).unwrap_or_default();
                (*node, words)
            }
            ValueKey::Field { node, field } => (*node, vec![field.word().to_owned()]),
            ValueKey::Bypass { device } => (NodeId::from(*device), vec!["bypass".to_owned()]),
            ValueKey::Param { device, param } => (NodeId::from(*device), vec![param.to_string()]),
        };
        if let Some(here) = link.overrides.ids.get(&node) {
            out.entry(*here).or_default().extend(words);
        }
    }
    out
}

/// Write `link` on each linked rack of `chain` in `inserts`, the text of
/// its inserts, and `keeps` on each line whose values it overrides.
pub(super) fn print(inserts: &mut Body, chain: &Chain, racks: &Defs<RackDef>, schema: &Schema, kinds: &SplitKinds) {
    let mut names = HashMap::new();
    let mut kept = BTreeMap::new();
    for (id, link) in chain.root.linked() {
        let Some(def) = racks.get(link.of) else { continue };
        names.insert(id.to_string(), def.name.clone());
        if let Some(split) = chain.root.split(id) {
            kept.extend(kept_words(split, link, schema, kinds));
        }
    }
    each_node(inserts, &mut |node| {
        if let Some(name) = node.id.as_ref().and_then(|id| names.get(id)) {
            node.link = Some(Definition { name: name.clone(), span: Spanned::default() });
        }
    });
    let kept: HashMap<String, Vec<String>> = kept.into_iter().map(|(id, words)| (id.to_string(), words)).collect();
    each_line(inserts, &mut |id, keeps| {
        if let Some(keys) = id.and_then(|id| kept.get(id)).filter(|keys| !keys.is_empty()) {
            *keeps = Some(Keeps { keys: keys.clone(), span: Spanned::default() });
        }
    });
}

/// What a line of a linked rack is, for the keys of its `keeps`.
#[derive(Clone, Copy)]
enum LineKind {
    Split,
    Device,
    Branch,
    Macro,
    Modulator,
}

impl LineKind {
    /// The key of the value `word` of the line `node` (an id of the
    /// definition), or why paw cannot keep it.
    fn key(self, node: NodeId, word: &str) -> Result<ValueKey, String> {
        let field = |field| Ok(ValueKey::Field { node, field });
        match (self, word) {
            (Self::Split, "mix") => field(Field::Mix),
            (Self::Split, "gain") => field(Field::Gain),
            (Self::Split, _) => field(Field::Values),
            (Self::Device, "bypass") => Ok(ValueKey::Bypass { device: DeviceId::new(node.get()) }),
            (Self::Device, param) => Ok(ValueKey::Param { device: DeviceId::new(node.get()), param: param.into() }),
            (Self::Branch, word) => match Field::of(word) {
                Some(found @ (Field::Gain | Field::Pan | Field::Mute | Field::Solo | Field::Zone)) => field(found),
                _ => Err(format!("a branch keeps its gain, pan, mute, solo or zone, not `{word}`")),
            },
            (Self::Macro, "value") => field(Field::Value),
            (Self::Macro, word) => Err(format!("a macro keeps its value, not `{word}`")),
            (Self::Modulator, _) => Err("paw keeps the value of a macro, and no value of another modulator".into()),
        }
    }
}

/// One line of a text with `keeps`: its line number, its id, its kind and
/// its keys.
struct KeptLine {
    line: u32,
    id: Option<String>,
    kind: LineKind,
    keys: Vec<String>,
}

/// Each line of the split `node` and under it, with the ids of all its
/// lines and the lines that have `keeps`.
fn kept_lines(node: &TextNode, schema: &Schema) -> (HashSet<String>, Vec<KeptLine>) {
    let mut ids = HashSet::new();
    let mut lines = Vec::new();
    let mut add = |line: u32, id: &Option<String>, kind: LineKind, keeps: &Option<Keeps>| {
        ids.extend(id.clone());
        if let Some(keeps) = keeps {
            lines.push(KeptLine { line, id: id.clone(), kind, keys: keeps.keys.clone() });
        }
    };
    let mut stack = vec![node];
    while let Some(node) = stack.pop() {
        let kind = if schema.split(&node.kind).is_some() { LineKind::Split } else { LineKind::Device };
        add(node.trivia.span.line, &node.id, kind, &node.keeps);
        match &node.body.content {
            Content::Nodes(nodes) => stack.extend(nodes),
            Content::Branches(branches) => {
                for branch in branches {
                    add(branch.trivia.span.line, &branch.id, LineKind::Branch, &branch.keeps);
                    stack.extend(&branch.nodes);
                }
            }
        }
        for modulator in node.body.mods.iter().flat_map(|mods| &mods.modulators) {
            let kind = if super::values::is_macro(modulator) { LineKind::Macro } else { LineKind::Modulator };
            add(modulator.trivia.span.line, &modulator.id, kind, &modulator.keeps);
        }
    }
    (ids, lines)
}

/// The link that the split `node` of a text of version 2 asks for, from
/// the link of the split now (`old`): the same link with the overrides of
/// its `keeps`, or none. A change goes in `changes` in words. A text keeps
/// a link and does not make one.
pub(super) fn read(
    node: &TextNode,
    old: Option<&Split>,
    racks: &Defs<RackDef>,
    schema: &Schema,
    changes: &mut Vec<String>,
) -> Result<Option<RackLink>> {
    let line = node.trivia.span.line;
    let now = old.and_then(|old| Some((old.id, old.linked.as_ref()?)));
    let def_name = |link: &RackLink| racks.get(link.of).map_or_else(|| link.of.to_string(), |def| def.name.clone());
    let (id, link) = match (&node.link, now) {
        (None, None) => return Ok(None),
        (None, Some((id, link))) => {
            changes.push(format!("unlinked {} #{id} from {}", node.kind, def_name(link)));
            return Ok(None);
        }
        (Some(asked), Some((id, link))) if asked.name == def_name(link) => (id, link),
        (Some(asked), Some((_, link))) => {
            bail!("line {line}: this rack follows {}, and a text cannot link it to {}", def_name(link), asked.name)
        }
        (Some(asked), None) => {
            bail!("line {line}: a text keeps the link of a rack and does not make one: remove `link \"{}\"`, or add a linked rack with :rack.link", asked.name)
        }
    };
    let def_of: HashMap<String, NodeId> = link.overrides.ids.iter().map(|(def, here)| (here.to_string(), *def)).collect();
    let (shown, lines) = kept_lines(node, schema);
    let mut values: BTreeSet<ValueKey> = link
        .overrides
        .values
        .0
        .iter()
        .filter(|key| link.overrides.ids.get(&key.node()).is_some_and(|here| !shown.contains(&here.to_string())))
        .cloned()
        .collect();
    for kept in lines {
        let at = kept.line;
        let Some(def) = kept.id.as_ref().and_then(|id| def_of.get(id)) else {
            bail!("line {at}: `keeps` names the values of a line of {}, and this line is not in it yet: apply the text without `keeps` first", def_name(link));
        };
        for word in &kept.keys {
            values.insert(kept.kind.key(*def, word).map_err(|message| anyhow::anyhow!("line {at}: {message}"))?);
        }
    }
    let mut made = link.clone();
    made.overrides.values = Keyed(values);
    if made != *link {
        changes.push(format!("changed what {} #{id} keeps of {}", node.kind, def_name(link)));
    }
    Ok(Some(made))
}
