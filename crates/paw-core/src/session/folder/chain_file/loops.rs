//! The loops that the links of the parts of a folder make. A file can hold
//! links that the project cannot have together: a part that was left out
//! comes back with the routes from before the user made others, two
//! branches of git each add a route, or a person edits a file. The read
//! leaves out as few links as it can ([`Loops::open`]), and the save keeps
//! them in the files.

use std::collections::{BTreeMap, HashSet};

use crate::model::Id;
use crate::model::graph::{Feeds, Local, Made, default_feed, local_word, made_word};

/// Which link of a part to another part: its group, one of its sends by the
/// index, the side-chain of the device of the other part that listens to it,
/// a further output pair of one of its devices, or its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) enum LinkKind {
    Group,
    Send(usize),
    Key(Id),
    Pair(Id, u32),
    Output,
}

impl From<LinkKind> for String {
    fn from(kind: LinkKind) -> Self {
        match kind {
            LinkKind::Group => "group".into(),
            LinkKind::Send(index) => made_word(Made::Send(index)),
            LinkKind::Key(device) => format!("key {device}"),
            LinkKind::Pair(device, pair) => format!("pair {device}.{pair}"),
            LinkKind::Output => "output".into(),
        }
    }
}

impl TryFrom<String> for LinkKind {
    type Error = String;

    fn try_from(word: String) -> Result<Self, String> {
        let key = || Some(Self::Key(word.strip_prefix("key ")?.parse().ok()?));
        let pair = || {
            let (device, pair) = word.strip_prefix("pair ")?.split_once('.')?;
            Some(Self::Pair(device.parse().ok()?, pair.parse().ok()?))
        };
        match (word.as_str(), local_word(&word)) {
            ("group", _) => Ok(Self::Group),
            ("output", _) => Ok(Self::Output),
            (_, Some(Local::Made(Made::Send(index)))) => Ok(Self::Send(index)),
            _ => key().or_else(pair).ok_or_else(|| {
                format!("a link is \"group\", \"output\", a send such as \"s1\", a side-chain such as \"key 12\" or an output pair such as \"pair 12.2\", not {word:?}")
            }),
        }
    }
}

/// A link that starts at the part `part`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
pub(crate) struct PartLink {
    pub part: Id,
    pub link: LinkKind,
}

/// The links of the parts, each with the part that it goes to.
pub(super) type PartLinks = BTreeMap<PartLink, Id>;

/// A link that a read left out, and the parts of the loop that it makes with
/// the links of the project: its own part first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LeftOutLink {
    pub link: PartLink,
    pub to: Id,
    pub parts: Vec<Id>,
}

impl LeftOutLink {
    /// The words of the problem, with the names that `name` gives.
    pub(crate) fn problem(&self, name: impl Fn(Id) -> String) -> String {
        let (from, to) = (name(self.link.part), name(self.to));
        let parts: Vec<String> = self.parts.iter().chain(self.parts.first()).map(|id| name(*id)).collect();
        let parts = parts.join(" > ");
        let (what, other) = match self.link.link {
            LinkKind::Group => (format!("{from} is not in the group {to}"), "group or route"),
            LinkKind::Send(_) => (format!("the send from {from} to {to} is left out"), "route"),
            LinkKind::Key(_) => (format!("the side-chain from {from} into {to} is left out"), "route"),
            LinkKind::Pair(_, pair) => (format!("the output pair {pair} of a device from {from} to {to} is left out"), "route"),
            LinkKind::Output => (format!("the output from {from} to {to} is left out"), "route"),
        };
        format!(
            "{what}, because it makes a loop: {parts}. The files keep it. To have it back, remove another {other} of the loop, type `:w`, then `:e!`"
        )
    }
}

/// Parts that each are in the next one, or feed the next one, and the last one
/// the first.
struct Circle {
    parts: Vec<Id>,
    is_of_groups: bool,
}

/// How a read selects the links to leave out of the loops.
pub(super) struct Loops<'a, T: Fn(Id) -> bool> {
    /// The parts, in the order of the project.
    pub parts: &'a [Id],
    /// Whether the head of a part takes the sound of the parts in it.
    pub takes_children: T,
    /// The links that the last save left out ([`PartLink`]).
    pub left_out: &'a [PartLink],
    /// The parts that come back after saves without them: their links are
    /// older than the other links.
    pub back: &'a HashSet<Id>,
}

impl<T: Fn(Id) -> bool> Loops<'_, T> {
    /// Take the links that make loops out of `links`: first the ones that
    /// the last save left out, then the weakest link of each loop. A link
    /// that makes no loop with the rest goes back in. So the next read of
    /// the same files leaves out the same links, and a link comes back when
    /// the user removes another link of its loop.
    ///
    /// An output that goes back in takes the part out of the sound of its
    /// group, so a link that made a loop before can make none after it. The
    /// links are tried again until none of them goes in.
    pub(super) fn open(&self, links: &mut PartLinks) -> Vec<LeftOutLink> {
        let mut out: PartLinks = self.left_out.iter().filter_map(|link| links.remove_entry(link)).collect();
        while let Some(circle) = self.find(links) {
            out.extend(self.weakest(links, &circle).iter().filter_map(|link| links.remove_entry(link)));
        }
        let mut waiting: Vec<(PartLink, Id)> = out.into_iter().collect();
        waiting.sort_by_key(|(link, to)| std::cmp::Reverse(self.strength(*link, *to)));
        loop {
            let before = waiting.len();
            let still_out: Vec<LeftOutLink> = waiting.iter().filter_map(|(link, to)| self.put_back(links, *link, *to)).collect();
            if still_out.len() == before {
                return still_out;
            }
            waiting = still_out.iter().map(|out| (out.link, out.to)).collect();
        }
    }

    /// Put `link` back in `links`, unless it makes a loop with them.
    fn put_back(&self, links: &mut PartLinks, link: PartLink, to: Id) -> Option<LeftOutLink> {
        links.insert(link, to);
        let Circle { mut parts, .. } = self.find(links)?;
        links.remove(&link);
        let at = parts.iter().position(|part| *part == link.part).unwrap_or(0);
        parts.rotate_left(at);
        Some(LeftOutLink { link, to, parts })
    }

    /// The order of the links in a loop, the weakest first: a link of a part
    /// that comes back, then a send, a side-chain, an output pair, an output
    /// and a group, then the lower id.
    fn strength(&self, link: PartLink, to: Id) -> (bool, u8, PartLink) {
        let is_older = self.back.contains(&link.part) || self.back.contains(&to);
        let kind = match link.link {
            LinkKind::Send(_) => 0,
            LinkKind::Key(_) => 1,
            LinkKind::Pair(..) => 2,
            LinkKind::Output => 3,
            LinkKind::Group => 4,
        };
        (!is_older, kind, link)
    }

    /// The links to remove so that the loop of `parts` is open: all links
    /// that take one of the parts to the next.
    fn weakest(&self, links: &PartLinks, Circle { parts, is_of_groups }: &Circle) -> Vec<PartLink> {
        let steps = parts.iter().zip(parts.iter().cycle().skip(1));
        let of_step = |(from, to): (&Id, &Id)| -> Vec<PartLink> {
            let group = PartLink { part: *from, link: LinkKind::Group };
            let by_group = (*is_of_groups || self.feed_by_group(links, *from) == Some(*to)).then_some(group);
            let routes = links_of(links, *from).filter(|(link, target)| !is_of_groups && *link != group && target == to);
            routes.map(|(link, _)| link).chain(by_group).collect()
        };
        let strongest = |step: &Vec<PartLink>| step.iter().map(|link| self.strength(*link, links[link])).max();
        steps.map(of_step).min_by_key(strongest).unwrap_or_default()
    }

    /// The part that `part` feeds because of its group: it has no output
    /// link, and a group over it takes its sound.
    fn feed_by_group(&self, links: &PartLinks, part: Id) -> Option<Id> {
        const ROOT: Id = Id::MAX;
        if links.contains_key(&PartLink { part, link: LinkKind::Output }) {
            return None;
        }
        let group_of = |part: Id| links.get(&PartLink { part, link: LinkKind::Group }).copied();
        Some(default_feed(part, self.parts.len(), group_of, &self.takes_children, ROOT)).filter(|to| *to != ROOT)
    }

    /// The first circle of groups, else the first one of routes.
    fn find(&self, links: &PartLinks) -> Option<Circle> {
        let is_group = |link: &PartLink| link.link == LinkKind::Group;
        let of_part = |part: Id, group: bool| links_of(links, part).filter(move |(link, _)| is_group(link) == group).map(|(_, to)| to);
        let groups: Feeds = self.parts.iter().map(|part| (*part, of_part(*part, true).collect())).collect();
        let routes = || self.parts.iter().map(|part| (*part, self.feed_by_group(links, *part).into_iter().chain(of_part(*part, false)).collect())).collect::<Feeds>();
        let of = |is_of_groups| move |parts| Circle { parts, is_of_groups };
        groups.find_loop().map(of(true)).or_else(|| routes().find_loop().map(of(false)))
    }
}

/// The links that start at `part`, each with the part that it goes to.
fn links_of(links: &PartLinks, part: Id) -> impl Iterator<Item = (PartLink, Id)> + '_ {
    let range = PartLink { part, link: LinkKind::Group }..=PartLink { part, link: LinkKind::Output };
    links.range(range).map(|(link, to)| (*link, *to))
}
