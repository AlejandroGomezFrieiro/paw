//! The links of a part whose folder is outside the project. paw writes no
//! file of that folder, so the entry of the part in the list of parts holds
//! what no other file of the project can hold: the group of the part, its
//! send nodes, and its routes into other parts from outside. The wire into a
//! part of the project is in the file of that part, as each wire is.

use std::collections::BTreeMap;

use chain_syntax::{End as TextEnd, Item, VERSION, Wire as TextWire};

use super::Paths;
use super::read::send_index;
use crate::model::graph::{End, Made, made_of, made_word, owner_of, send_id};
use crate::model::ids::NodeId;
use crate::model::{Id, Part};
use crate::session::folder::kept::node_in_text;

/// The links that the entry of a part from outside holds.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
pub(crate) struct OutsideLinks {
    /// The name by which the files of the project name the part: the folder
    /// can give it another one later.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<Id>,
    /// The part that the head feeds, when that part is from outside too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<Id>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub sends: BTreeMap<SendWord, OutsideSend>,
}

/// The place of a send of a part, written as a path names it: `s1`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) struct SendWord(pub usize);

impl From<SendWord> for String {
    fn from(SendWord(index): SendWord) -> Self {
        made_word(Made::Send(index))
    }
}

impl TryFrom<String> for SendWord {
    type Error = String;

    fn try_from(word: String) -> Result<Self, String> {
        send_index(&word).map(Self).ok_or_else(|| format!("a send is s1, s2 and so on, not {word:?}"))
    }
}

/// A send node of a part from outside.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OutsideSend {
    #[serde(default)]
    pub level: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub pre: bool,
    /// The part that takes the send, when that part is from outside too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<Id>,
}

/// The wire of the text from the head (`None`) or a send of the part `part`
/// into the part of `path`.
pub(super) fn wire_out(part: Id, send: Option<usize>, path: String) -> TextWire {
    let id = send.map_or_else(|| part.to_string(), |index| made_word(Made::Send(index)));
    TextWire { from: TextEnd::Node { id, port: None }, arrow: chain_syntax::Arrow::Live, to: TextEnd::Outside(path), trivia: Default::default() }
}

impl Paths {
    /// What the entry of `part`, a part from outside, holds.
    pub(in crate::session::folder) fn outside_links(&self, part: &Part) -> OutsideLinks {
        let id = part.id();
        let own = part.send_nodes().filter_map(|(node, send)| {
            let Some(Made::Send(index)) = made_of(node_in_text(node, &self.kept.parts)) else { return None };
            Some((SendWord(index), OutsideSend { level: send.level_db, pre: send.pre, to: None }))
        });
        let kept = self.sends(id).iter().map(|send| (SendWord(send.index), OutsideSend { level: send.level, pre: send.pre, to: None }));
        let mut links = OutsideLinks {
            name: Some(part.name.clone()),
            parent: part.parent.or_else(|| self.parent(id)),
            output: None,
            sends: own.chain(kept).collect(),
        };
        let of_project = self.outgoing(id).iter().map(|wire| (node_in_text(wire.from.end.node(), &self.kept.parts), &wire.to.end));
        let of_files = self.kept_outgoing.get(&id).into_iter().flatten().map(|wire| (wire.from.end.node(), &wire.to.end));
        let routes = of_project.chain(of_files).filter_map(|(from, to)| match to {
            End::Node(to) => Some((from, owner_of(*to))),
            End::Param(..) => None,
        });
        for (from, to) in routes.chain(self.wires(id).filter_map(|line| self.absent_route(id, line))) {
            match made_of(from) {
                Some(Made::Send(index)) => links.sends.entry(SendWord(index)).or_default().to = Some(to),
                Some(_) => {}
                None => links.output = Some(to),
            }
        }
        links
    }

    /// The node of the part `part` that `line`, a wire of [`wire_out`], comes
    /// from, and the part left out that it goes to.
    fn absent_route(&self, part: Id, line: &str) -> Option<(NodeId, Id)> {
        let mut document = chain_syntax::parse(&format!("chain {VERSION}\n{line}\n")).document;
        let Some(Item::Wire(TextWire { from: TextEnd::Node { id, port: None }, to: TextEnd::Outside(path), .. })) = document.graph.pop() else { return None };
        let from = send_index(&id).map_or(NodeId::new(part), |index| send_id(part, index));
        Some((from, self.absent_node(&path)?.get()))
    }
}
