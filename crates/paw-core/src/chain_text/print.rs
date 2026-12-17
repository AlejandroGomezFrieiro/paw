//! The chain of an owner as a document of the chain language, version 1:
//! the inserts of the owner's strip, with the fields that differ from
//! their defaults and the `rev` of the chain in the header.

use std::sync::Arc;

use chain_syntax::{
    Body, Branch as TextBranch, Content, Document, Field, Header, Link as TextLink, Mods, Modulator as TextModulator,
    Node as TextNode, Number, Param, Schema, Spanned, Value, VERSION_1,
};
use serde_json::{Map, Value as Json};

use super::values::{MACRO, of_depth, of_json, of_number, switch};
use crate::model::DeviceInst;
use crate::model::chain::{Branch, BuiltinSplit, Link, Node, Split, SplitKinds};

/// The text of the chain of devices `root` (or of `devices` in series
/// when the owner has no chain), as a document with the header name
/// `name`. Its header has no `rev` yet.
pub(crate) fn document(name: &str, root: Option<&Split>, devices: &[Arc<DeviceInst>], schema: &Schema, kinds: &SplitKinds) -> Document {
    let printer = Printer { devices, schema, kinds };
    let root = match root {
        Some(root) => printer.body_of(root, true),
        None => Body {
            content: Content::Nodes(devices.iter().map(|device| printer.device(device)).collect()),
            mods: None,
        },
    };
    let mut document = Document {
        header: Header { version: VERSION_1, name: Some(name.to_owned()), ..Header::default() },
        root,
        ..Document::default()
    };
    chain_syntax::normalize(&mut document, schema);
    document
}

pub(crate) fn field(key: &str, value: Value) -> Field {
    Field { key: key.to_owned(), value, span: Spanned::default() }
}

struct Printer<'a> {
    devices: &'a [Arc<DeviceInst>],
    schema: &'a Schema,
    kinds: &'a SplitKinds,
}

impl Printer<'_> {
    fn node(&self, node: &Node) -> Option<TextNode> {
        match node {
            Node::Device(id) => self.devices.iter().find(|device| device.id == id.get()).map(|device| self.device(device)),
            Node::Split(split) => Some(self.split(split)),
        }
    }

    fn device(&self, device: &DeviceInst) -> TextNode {
        let params = self.schema.insert(&device.kind).map_or(&[][..], |kind| kind.params.as_slice());
        let fields = device
            .params
            .iter()
            .map(|(key, value)| field(key, of_number(params.iter().find(|param| &param.key == key), *value)))
            .collect();
        TextNode {
            kind: device.kind.clone(),
            id: Some(device.id.to_string()),
            name: None,
            link: None,
            fields,
            keeps: None,
            body: Body::default(),
            trivia: Default::default(),
        }
    }

    fn split(&self, split: &Split) -> TextNode {
        let word = self.kinds.text_of(&split.kind);
        let params = self.schema.split(word).map_or(&[][..], |kind| kind.params.as_slice());
        let mut fields = vec![
            field("mix", Value::Number(Number::with(split.mix.0 * 100.0, chain_syntax::Dimension::Percent))),
            field("gain", Value::Number(Number::with(split.gain, chain_syntax::Dimension::Gain))),
        ];
        fields.extend(values(&split.values, params));
        TextNode {
            kind: word.to_owned(),
            id: Some(split.id.to_string()),
            name: (!split.name.is_empty()).then(|| split.name.clone()),
            link: None,
            fields,
            keeps: None,
            body: self.body_of(split, false),
            trivia: Default::default(),
        }
    }

    /// What is under a split: its one branch as nodes in series when the
    /// branch has the defaults (always for the root), else its branches.
    fn body_of(&self, split: &Split, root: bool) -> Body {
        let plain = |branch: &Branch| {
            branch.name.is_empty() && branch.gain == 0.0 && branch.pan == 0.0 && !branch.mute && !branch.solo && branch.zone.is_none()
        };
        let content = match split.branches.as_slice() {
            [branch] if root || (split.kind == BuiltinSplit::CHAIN.kind() && plain(branch)) => {
                Content::Nodes(branch.nodes.iter().filter_map(|node| self.node(node)).collect())
            }
            branches => Content::Branches(branches.iter().map(|branch| self.branch(branch)).collect()),
        };
        Body { content, mods: self.mods(split) }
    }

    fn branch(&self, branch: &Branch) -> TextBranch {
        let mut fields = vec![
            field("gain", Value::Number(Number::with(branch.gain, chain_syntax::Dimension::Gain))),
            field("pan", Value::Number(Number::plain(branch.pan))),
            field("mute", switch(branch.mute)),
            field("solo", switch(branch.solo)),
        ];
        if let Some(zone) = branch.zone {
            fields.push(field("zone", Value::Text(format!("{}-{}", zone.low, zone.high))));
        }
        TextBranch {
            name: (!branch.name.is_empty()).then(|| branch.name.clone()),
            id: Some(branch.id.to_string()),
            fields,
            keeps: None,
            nodes: branch.nodes.iter().filter_map(|node| self.node(node)).collect(),
            trivia: Default::default(),
        }
    }

    fn link(&self, link: &Link) -> TextLink {
        let param = self
            .devices
            .iter()
            .find(|device| device.id == link.device.get())
            .and_then(|device| self.schema.insert(&device.kind))
            .and_then(|kind| kind.params.iter().find(|param| param.key == link.param.as_str()));
        TextLink {
            target: link.device.to_string(),
            key: link.param.to_string(),
            depth: of_depth(param, link.depth),
            span: Spanned::default(),
        }
    }

    fn mods(&self, split: &Split) -> Option<Mods> {
        let links = |source| -> Vec<TextLink> {
            split.links.iter().filter(|link| link.source == source).map(|link| self.link(link)).collect()
        };
        let macros = split.macros.iter().map(|m| TextModulator {
            kind: MACRO.into(),
            id: Some(m.id.to_string()),
            name: Some(m.name.clone()),
            fields: vec![field("value", Value::Number(Number::with(m.value * 100.0, chain_syntax::Dimension::Percent)))],
            keeps: None,
            links: links(m.id),
            trivia: Default::default(),
        });
        let modulators = split.modulators.iter().map(|m| {
            let params = self.schema.modulator(m.kind.as_str()).map_or(&[][..], |kind| kind.params.as_slice());
            TextModulator {
                kind: m.kind.as_str().to_owned(),
                id: Some(m.id.to_string()),
                name: (!m.name.is_empty()).then(|| m.name.clone()),
                fields: values(&m.values, params),
                keeps: None,
                links: links(m.id),
                trivia: Default::default(),
            }
        });
        let modulators: Vec<TextModulator> = macros.chain(modulators).collect();
        (!modulators.is_empty()).then(|| Mods { modulators, trivia: Default::default() })
    }
}

/// The JSON values of a split or a modulator that its kind has as
/// parameters, in the language. The `index` of a selector counts from 1 in
/// the text and from 0 in the model.
pub(super) fn values(values: &Map<String, Json>, params: &[Param]) -> Vec<Field> {
    params
        .iter()
        .filter_map(|param| {
            let json = values.get(&param.key)?;
            let json = match (param.key.as_str(), json.as_f64()) {
                ("index", Some(index)) => Json::from(index + 1.0),
                _ => json.clone(),
            };
            Some(field(&param.key, of_json(Some(param), &json)?))
        })
        .collect()
}
