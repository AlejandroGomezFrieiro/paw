//! The plan of an apply: a checked document of version 1 against the chain
//! of its owner now. A node with an id keeps that node, a node with no id
//! is new, and a node of the chain that the text does not name goes. The
//! plan says each change in words, as the message of the apply.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use anyhow::{Context, Result, bail};
use chain_syntax::{
    Body, Branch as TextBranch, Content, Document, Field, Mods, Node as TextNode, Param, Schema, Value, value_text,
};
use serde_json::{Map, Value as Json};

use super::values::{is_macro, is_on, of_number, to_depth, to_json, to_number};
use crate::model::DeviceInst;
use crate::model::chain::{Branch, Chain, Link, Plan, Macro, Modulator, Node, Split, SplitKind, SplitKinds, Zone};
use crate::model::ids::{DeviceId, NodeId, ParamKey};
use crate::model::linked::Defs;
use crate::model::racks::RackDef;
use crate::model::serde_util::Factor;

/// What the plan reads of paw.
pub(crate) struct Inputs<'a> {
    pub now: &'a Chain,
    pub devices: &'a [Arc<DeviceInst>],
    pub schema: &'a Schema,
    pub kinds: &'a SplitKinds,
    /// The name of a plugin of a kind, kept for when it is not installed.
    pub plugin_name: &'a dyn Fn(&str) -> Option<String>,
    /// Make each node of the text new, and read each `#id` of the text
    /// only as the name of its node for the links: for a text of another
    /// project, such as a template.
    pub fresh: bool,
    /// The rack definitions of the project, when the text names the link
    /// of each linked rack (`link` and `keeps`, version 2). None for a text
    /// of version 1: a split keeps its link by its id.
    pub racks: Option<&'a Defs<RackDef>>,
}

pub(crate) fn plan(document: &Document, inputs: &Inputs, new_id: &mut dyn FnMut() -> NodeId) -> Result<Plan> {
    if document.header.version != chain_syntax::VERSION_1 {
        bail!("paw applies a text of version 1, the inserts of one part: start it with `chain 1`");
    }
    let mut planner = Planner {
        inputs,
        new_id,
        added: Vec::new(),
        params: Vec::new(),
        changes: Vec::new(),
        devices: HashSet::new(),
        splits: HashSet::new(),
        renamed: HashMap::new(),
    };
    let now = &inputs.now.root;
    let nodes = planner.nodes(&document.root)?;
    let (macros, modulators, links) = planner.mods(document.root.mods.as_ref())?;
    let root = Split {
        branches: vec![Branch { nodes, ..now.branches.first().cloned().unwrap_or_else(|| Branch::new((planner.new_id)())) }],
        macros,
        modulators,
        links,
        ..now.clone()
    };
    if mods_differ(now, &root) {
        planner.changes.push("changed the modulators of the chain".into());
    }
    for device in inputs.devices.iter().filter(|device| !planner.devices.contains(&device.id)) {
        planner.changes.push(format!("removed {} #{}", device.kind, device.id));
    }
    let mut gone = Vec::new();
    now.each_split(&mut |split| {
        if split.id != now.id && !planner.splits.contains(&split.id) {
            gone.push(format!("removed {} #{}", inputs.kinds.text_of(&split.kind), split.id));
        }
    });
    planner.changes.extend(gone);
    let moved = moves(now, &root, &|id| planner.label(id));
    planner.changes.extend(moved);
    let kept: HashSet<DeviceId> = root.devices().into_iter().collect();
    let taps = inputs.now.taps.iter().filter(|tap| kept.contains(&tap.device)).cloned().collect();
    Ok(Plan { chain: Chain { root, taps }, added: planner.added, params: planner.params, changes: planner.changes })
}

struct Planner<'a, 'b> {
    inputs: &'a Inputs<'a>,
    new_id: &'b mut dyn FnMut() -> NodeId,
    added: Vec<DeviceInst>,
    params: Vec<(u64, BTreeMap<String, f64>)>,
    changes: Vec<String>,
    /// The devices of the owner that the text names.
    devices: HashSet<u64>,
    /// The splits of the chain now that the text names.
    splits: HashSet<NodeId>,
    /// For a fresh apply: the new id of each device by its `#id` in the
    /// text.
    renamed: HashMap<String, u64>,
}

/// The number of an `#id`, or None for a line with no id.
fn id_of(id: Option<&str>, line: u32) -> Result<Option<u64>> {
    id.map(|id| id.parse().with_context(|| format!("line {line}: `#{id}` is not an id of paw, which are numbers"))).transpose()
}

fn param<'p>(params: &'p [Param], key: &str) -> Option<&'p Param> {
    params.iter().find(|param| param.key == key)
}

/// The field `key` as a number, or `default` when the line does not set it.
fn number(fields: &[Field], key: &str, default: f64) -> f64 {
    match fields.iter().find(|field| field.key == key).map(|field| &field.value) {
        Some(Value::Number(number)) => number.value,
        _ => default,
    }
}

fn on(fields: &[Field], key: &str) -> bool {
    fields.iter().find(|field| field.key == key).is_some_and(|field| is_on(&field.value))
}

impl Planner<'_, '_> {
    /// A node in the words of a change: the name of its plugin, else its
    /// kind, and its id.
    fn label(&self, id: u64) -> String {
        let device = self.inputs.devices.iter().find(|device| device.id == id);
        if let Some(device) = device {
            let name = (self.inputs.plugin_name)(&device.kind).unwrap_or_else(|| device.kind.clone());
            return format!("{name} #{id}");
        }
        match self.inputs.now.root.split(NodeId::new(id)) {
            Some(split) => format!("{} #{id}", self.inputs.kinds.text_of(&split.kind)),
            None => format!("#{id}"),
        }
    }

    fn new_id(&mut self) -> NodeId {
        (self.new_id)()
    }

    /// The id of a node of the chain that the line names: none for a new
    /// node, and for each node of a fresh apply.
    fn id(&self, id: Option<&str>, line: u32) -> Result<Option<u64>> {
        if self.inputs.fresh { Ok(None) } else { id_of(id, line) }
    }

    fn nodes(&mut self, body: &Body) -> Result<Vec<Node>> {
        match &body.content {
            Content::Nodes(nodes) => nodes.iter().map(|node| self.node(node)).collect(),
            Content::Branches(_) => bail!("the inserts of a part are nodes in series, not branches"),
        }
    }

    fn node(&mut self, node: &TextNode) -> Result<Node> {
        if self.inputs.schema.split(&node.kind).is_some() {
            Ok(Node::Split(Box::new(self.split(node)?)))
        } else {
            self.device(node).map(Node::Device)
        }
    }

    fn device(&mut self, node: &TextNode) -> Result<DeviceId> {
        let line = node.trivia.span.line;
        let params = self.inputs.schema.insert(&node.kind).map_or(&[][..], |kind| kind.params.as_slice());
        let mut values = BTreeMap::new();
        for field in &node.fields {
            let value = to_number(param(params, &field.key), &field.key, &field.value).with_context(|| format!("line {line}"))?;
            values.insert(field.key.clone(), value);
        }
        let Some(id) = self.id(node.id.as_deref(), line)? else {
            return self.add_device(node, values);
        };
        let old = self.inputs.devices.iter().find(|device| device.id == id).with_context(|| format!("line {line}: the part has no device #{id}"))?;
        if old.kind != node.kind {
            bail!("line {line}: #{id} is a `{}`, not a `{}`: leave out the id to add a new device", old.kind, node.kind);
        }
        self.devices.insert(id);
        for (key, value) in &old.params {
            if param(params, key).is_none() {
                values.entry(key.clone()).or_insert(*value);
            }
        }
        let value = |map: &BTreeMap<String, f64>, key: &str| map.get(key).copied().or_else(|| param_default(param(params, key)));
        let say = |value: Option<f64>, key: &str| value_text(&of_number(param(params, key), value.unwrap_or_default()));
        let keys: std::collections::BTreeSet<&String> = values.keys().chain(old.params.keys()).collect();
        let mut changed = false;
        for key in keys {
            let (before, after) = (value(&old.params, key), value(&values, key));
            if before != after {
                changed = true;
                self.changes.push(format!("changed #{id} {key} {} to {}", say(before, key), say(after, key)));
            }
        }
        if changed {
            self.params.push((id, values));
        }
        Ok(DeviceId::new(id))
    }

    fn add_device(&mut self, node: &TextNode, params: BTreeMap<String, f64>) -> Result<DeviceId> {
        let line = node.trivia.span.line;
        if self.inputs.schema.insert(&node.kind).is_none() {
            bail!("line {line}: `{}` is not installed, so paw cannot add it", node.kind);
        }
        let id = self.new_id().get();
        if let Some(name) = &node.id {
            self.renamed.insert(name.clone(), id);
        }
        self.changes.push(format!("added {} #{id}", node.kind));
        self.devices.insert(id);
        self.added.push(DeviceInst {
            id,
            kind: node.kind.clone(),
            bypass: false,
            params,
            state: None,
            meta: Map::new(),
            loaded: 0,
            name: (self.inputs.plugin_name)(&node.kind),
            offline: false,
            sidechain: None,
            sidechain_pre: false,
            outputs: BTreeMap::new(),
            param_ids: BTreeMap::new(),
            files: BTreeMap::new(),
        });
        Ok(DeviceId::new(id))
    }

    fn split(&mut self, node: &TextNode) -> Result<Split> {
        let line = node.trivia.span.line;
        let word = self.inputs.kinds.word_of_text(&node.kind).unwrap_or(&node.kind);
        let kind: SplitKind = word.parse()?;
        if self.inputs.kinds.get(&kind).is_none() {
            bail!("line {line}: no kind of split is called `{}`", node.kind);
        }
        let old = match self.id(node.id.as_deref(), line)? {
            Some(id) => {
                let id = NodeId::new(id);
                let old = self.inputs.now.root.split(id).with_context(|| format!("line {line}: the chain has no split #{id}"))?;
                self.splits.insert(id);
                Some(old.clone())
            }
            None => None,
        };
        let id = match &old {
            Some(old) => old.id,
            None => self.new_id(),
        };
        let params = self.inputs.schema.split(&node.kind).map_or(&[][..], |kind| kind.params.as_slice());
        let mut values = old.as_ref().map(|old| old.values.clone()).unwrap_or_default();
        values.retain(|key, _| param(params, key).is_none());
        for field in node.fields.iter().filter(|field| field.key != "mix" && field.key != "gain") {
            let mut json = to_json(param(params, &field.key), &field.key, &field.value).with_context(|| format!("line {line}"))?;
            if field.key == "index" {
                json = Json::from(json.as_f64().unwrap_or(1.0) - 1.0);
            }
            values.insert(field.key.clone(), json);
        }
        let branches = self.branches(&node.body, old.as_ref())?;
        let (macros, modulators, links) = self.mods(node.body.mods.as_ref())?;
        let split = Split {
            id,
            kind,
            values,
            name: node.name.clone().unwrap_or_default(),
            mix: Factor(number(&node.fields, "mix", 100.0) / 100.0),
            gain: number(&node.fields, "gain", 0.0),
            branches,
            macros,
            modulators,
            links,
            linked: match self.inputs.racks {
                Some(racks) => super::racks::read(node, old.as_ref(), racks, self.inputs.schema, &mut self.changes)?,
                None => old.as_ref().and_then(|old| old.linked.clone()),
            },
        };
        match &old {
            None => self.changes.push(format!("added {} #{id}", node.kind)),
            Some(old) if own(old) != own(&split) => self.changes.push(format!("changed {} #{id}", node.kind)),
            Some(old) if mods_differ(old, &split) => self.changes.push(format!("changed the modulators of {} #{id}", node.kind)),
            Some(_) => {}
        }
        Ok(split)
    }

    fn branches(&mut self, body: &Body, old: Option<&Split>) -> Result<Vec<Branch>> {
        match &body.content {
            Content::Nodes(nodes) => {
                let id = match old.map(|old| old.branches.as_slice()) {
                    Some([only]) => only.id,
                    _ => self.new_id(),
                };
                let nodes = nodes.iter().map(|node| self.node(node)).collect::<Result<_>>()?;
                Ok(vec![Branch { nodes, ..Branch::new(id) }])
            }
            Content::Branches(branches) => branches.iter().map(|branch| self.branch(branch, old)).collect(),
        }
    }

    fn branch(&mut self, branch: &TextBranch, old: Option<&Split>) -> Result<Branch> {
        let line = branch.trivia.span.line;
        let id = match self.id(branch.id.as_deref(), line)? {
            Some(id) => {
                let id = NodeId::new(id);
                if !old.is_some_and(|old| old.branches.iter().any(|b| b.id == id)) {
                    bail!("line {line}: the split has no branch #{id}");
                }
                id
            }
            None => self.new_id(),
        };
        let zone = match branch.fields.iter().find(|field| field.key == "zone").map(|field| &field.value) {
            Some(Value::Text(text)) => Some(zone(text).with_context(|| format!("line {line}: a zone is two numbers from 0 to 127, such as `36-59`"))?),
            _ => None,
        };
        Ok(Branch {
            id,
            name: branch.name.clone().unwrap_or_default(),
            gain: number(&branch.fields, "gain", 0.0),
            pan: number(&branch.fields, "pan", 0.0),
            mute: on(&branch.fields, "mute"),
            solo: on(&branch.fields, "solo"),
            zone,
            nodes: branch.nodes.iter().map(|node| self.node(node)).collect::<Result<_>>()?,
        })
    }

    /// The parameter `key` of the device `device`, from the schema of its kind.
    fn target_param(&self, device: u64, key: &str) -> Option<&Param> {
        let kind = match self.inputs.devices.iter().find(|inst| inst.id == device) {
            Some(inst) => &inst.kind,
            None => &self.added.iter().find(|inst| inst.id == device)?.kind,
        };
        param(&self.inputs.schema.insert(kind)?.params, key)
    }

    fn mods(&mut self, mods: Option<&Mods>) -> Result<(Vec<Macro>, Vec<Modulator>, Vec<Link>)> {
        let (mut macros, mut modulators, mut links) = (Vec::new(), Vec::new(), Vec::new());
        for modulator in mods.map_or(&[][..], |mods| mods.modulators.as_slice()) {
            let line = modulator.trivia.span.line;
            let id = match self.id(modulator.id.as_deref(), line)? {
                Some(id) => NodeId::new(id),
                None => self.new_id(),
            };
            if is_macro(modulator) {
                let name = modulator.name.clone().unwrap_or_default();
                macros.push(Macro { id, name, value: number(&modulator.fields, "value", 0.0) / 100.0 });
            } else {
                let params = self.inputs.schema.modulator(&modulator.kind).map_or(&[][..], |kind| kind.params.as_slice());
                let mut values = Map::new();
                for field in &modulator.fields {
                    values.insert(field.key.clone(), to_json(param(params, &field.key), &field.key, &field.value).with_context(|| format!("line {line}"))?);
                }
                let kind = modulator.kind.parse().map_err(|error| anyhow::anyhow!("line {line}: {error}"))?;
                modulators.push(Modulator { id, kind, name: modulator.name.clone().unwrap_or_default(), values });
            }
            for link in &modulator.links {
                let device = match self.renamed.get(&link.target) {
                    Some(id) => *id,
                    None => id_of(Some(&link.target), line)?.context("a link names a device")?,
                };
                let target = self.target_param(device, &link.key);
                let depth = to_depth(target, &link.key, &link.depth).with_context(|| format!("line {line}"))?;
                links.push(Link { source: id, device: DeviceId::new(device), param: ParamKey::from(link.key.as_str()), depth });
            }
        }
        Ok((macros, modulators, links))
    }
}

/// The id of a node: its device, or its split.
fn node_id(node: &Node) -> u64 {
    match node {
        Node::Device(device) => device.get(),
        Node::Split(split) => split.id.get(),
    }
}

/// The nodes of each branch of `split` and of the splits in it, in their
/// order, by the id of the branch.
fn branch_nodes(split: &Split, out: &mut HashMap<NodeId, Vec<u64>>) {
    for branch in &split.branches {
        out.insert(branch.id, branch.nodes.iter().map(node_id).collect());
        for node in &branch.nodes {
            if let Node::Split(inner) = node {
                branch_nodes(inner, out);
            }
        }
    }
}

/// The nodes of `now` that `root` keeps in another place, each in the
/// words of a change: a node that goes to another branch, and in one
/// branch the fewest nodes whose move gives the new order (the others
/// keep their order, as the longest run of them in the old order).
fn moves(now: &Split, root: &Split, label: &dyn Fn(u64) -> String) -> Vec<String> {
    let (mut before, mut after) = (HashMap::new(), HashMap::new());
    branch_nodes(now, &mut before);
    branch_nodes(root, &mut after);
    let branch_of: HashMap<u64, NodeId> = before.iter().flat_map(|(branch, nodes)| nodes.iter().map(|node| (*node, *branch))).collect();
    let mut changes = Vec::new();
    let mut branches: Vec<_> = after.iter().collect();
    branches.sort_by_key(|(branch, _)| branch.get());
    for (branch, nodes) in branches {
        let old = before.get(branch).map_or(&[][..], Vec::as_slice);
        let stayed: Vec<(usize, usize)> = nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| branch_of.get(node) == Some(branch))
            .filter_map(|(at, node)| Some((at, old.iter().position(|o| o == node)?)))
            .collect();
        let in_order = longest_rising(&stayed.iter().map(|(_, old_at)| *old_at).collect::<Vec<_>>());
        for (at, node) in nodes.iter().enumerate() {
            let from_elsewhere = branch_of.get(node).is_some_and(|b| b != branch);
            let out_of_order = stayed.iter().position(|(new_at, _)| *new_at == at).is_some_and(|i| !in_order.contains(&i));
            if from_elsewhere || out_of_order {
                let place = match nodes.get(at + 1) {
                    Some(next) => format!("before {}", label(*next)),
                    None => "to the end".into(),
                };
                changes.push(format!("moved {} {place}", label(*node)));
            }
        }
    }
    changes
}

/// The indexes of a longest rising run (not always next to each other)
/// of `values`.
fn longest_rising(values: &[usize]) -> HashSet<usize> {
    let mut length = vec![1usize; values.len()];
    let mut previous: Vec<Option<usize>> = vec![None; values.len()];
    for i in 0..values.len() {
        for j in 0..i {
            if values[j] < values[i] && length[j] + 1 > length[i] {
                length[i] = length[j] + 1;
                previous[i] = Some(j);
            }
        }
    }
    let mut out = HashSet::new();
    let mut at = (0..values.len()).max_by_key(|i| (length[*i], std::cmp::Reverse(*i)));
    while let Some(i) = at {
        out.insert(i);
        at = previous[i];
    }
    out
}

/// A value of a split as a number of `f64` where it is a number: a text
/// gives `120.0` for the `120` that Lua set, and they are the same value.
fn as_floats(value: &Json) -> Json {
    match value {
        Json::Number(number) => number.as_f64().map_or_else(|| value.clone(), Json::from),
        Json::Array(items) => Json::Array(items.iter().map(as_floats).collect()),
        Json::Object(map) => Json::Object(map.iter().map(|(key, value)| (key.clone(), as_floats(value))).collect()),
        _ => value.clone(),
    }
}

/// Whether the macros, the modulators or their links differ between `a`
/// and `b`: a text that changes only them still changes the chain.
fn mods_differ(a: &Split, b: &Split) -> bool {
    a.macros != b.macros || a.modulators != b.modulators || a.links != b.links
}

/// The split without what it holds: a change of what is left is a change
/// of the split itself.
fn own(split: &Split) -> Split {
    Split {
        branches: split.branches.iter().map(|branch| Branch { nodes: Vec::new(), ..branch.clone() }).collect(),
        macros: Vec::new(),
        modulators: Vec::new(),
        links: Vec::new(),
        linked: None,
        values: split.values.iter().map(|(key, value)| (key.clone(), as_floats(value))).collect(),
        ..split.clone()
    }
}

fn zone(text: &str) -> Option<Zone> {
    let (low, high) = text.split_once('-')?;
    let zone = Zone { low: low.trim().parse().ok()?, high: high.trim().parse().ok()? };
    (zone.low <= zone.high && zone.high <= 127).then_some(zone)
}

/// The default of a parameter of a device as the number that the device
/// keeps: in its unit, the step of a choice, 0 or 1 for a switch.
fn param_default(param: Option<&Param>) -> Option<f64> {
    match &param?.value {
        chain_syntax::ParamValue::Number { default, .. } => *default,
        chain_syntax::ParamValue::Switch { default } => default.map(|on| if on { 1.0 } else { 0.0 }),
        chain_syntax::ParamValue::Choice { choices, default } => {
            let at = choices.iter().position(|choice| Some(choice) == default.as_ref())?;
            u32::try_from(at).ok().map(f64::from)
        }
        _ => None,
    }
}
