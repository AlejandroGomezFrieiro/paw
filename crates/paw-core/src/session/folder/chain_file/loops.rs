//! The loops that the links of the parts of a folder make. A file can hold
//! links that the project cannot have together: a part that was left out
//! comes back with the routes from before the user made others, two
//! branches of git each add a route, or a person edits a file. The read
//! leaves out as few links as it can ([`Loops::open`]), and the save keeps
//! them in the files.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::model::Id;
use crate::model::graph::{Local, Made, default_feed, local_word, made_word};

/// Which link of a part to another part: its group, one of its sends by the
/// index, or its output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, serde::Serialize, serde::Deserialize)]
#[serde(try_from = "String", into = "String")]
pub(crate) enum LinkKind {
    Group,
    Send(usize),
    Output,
}

impl From<LinkKind> for String {
    fn from(kind: LinkKind) -> Self {
        match kind {
            LinkKind::Group => "group".into(),
            LinkKind::Send(index) => made_word(Made::Send(index)),
            LinkKind::Output => "output".into(),
        }
    }
}

impl TryFrom<String> for LinkKind {
    type Error = String;

    fn try_from(word: String) -> Result<Self, String> {
        match (word.as_str(), local_word(&word)) {
            ("group", _) => Ok(Self::Group),
            ("output", _) => Ok(Self::Output),
            (_, Some(Local::Made(Made::Send(index)))) => Ok(Self::Send(index)),
            _ => Err(format!("a link is \"group\", \"output\" or a send such as \"s1\", not {word:?}")),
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
pub(super) struct LeftOutLink {
    pub link: PartLink,
    pub to: Id,
    pub parts: Vec<Id>,
}

impl LeftOutLink {
    /// The words of the problem, with the names that `name` gives.
    pub(super) fn problem(&self, name: impl Fn(Id) -> String) -> String {
        let (from, to) = (name(self.link.part), name(self.to));
        let parts: Vec<String> = self.parts.iter().chain(self.parts.first()).map(|id| name(*id)).collect();
        let parts = parts.join(" > ");
        let (what, other) = match self.link.link {
            LinkKind::Group => (format!("{from} is not in the group {to}"), "group or route"),
            LinkKind::Send(_) => (format!("the send from {from} to {to} is left out"), "route"),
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
    pub(super) fn open(&self, links: &mut PartLinks) -> Vec<LeftOutLink> {
        let mut out: PartLinks = self.left_out.iter().filter_map(|link| links.remove_entry(link)).collect();
        while let Some(circle) = self.find(links) {
            out.extend(self.weakest(links, &circle).iter().filter_map(|link| links.remove_entry(link)));
        }
        let mut again: Vec<(PartLink, Id)> = out.into_iter().collect();
        again.sort_by_key(|(link, to)| std::cmp::Reverse(self.strength(*link, *to)));
        again
            .into_iter()
            .filter_map(|(link, to)| {
                links.insert(link, to);
                let Circle { mut parts, .. } = self.find(links)?;
                links.remove(&link);
                let at = parts.iter().position(|part| *part == link.part).unwrap_or(0);
                parts.rotate_left(at);
                Some(LeftOutLink { link, to, parts })
            })
            .collect()
    }

    /// The order of the links in a loop, the weakest first: a link of a part
    /// that comes back, then a send before an output before a group, then the
    /// lower id.
    fn strength(&self, link: PartLink, to: Id) -> (bool, u8, PartLink) {
        let is_older = self.back.contains(&link.part) || self.back.contains(&to);
        let kind = match link.link {
            LinkKind::Send(_) => 0,
            LinkKind::Output => 1,
            LinkKind::Group => 2,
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
        let groups = |part: Id| links_of(links, part).filter(|(link, _)| is_group(link)).map(|(_, to)| to).collect();
        let routes = |part: Id| {
            let own = links_of(links, part).filter(|(link, _)| !is_group(link)).map(|(_, to)| to);
            self.feed_by_group(links, part).into_iter().chain(own).collect()
        };
        let of = |is_of_groups| move |parts| Circle { parts, is_of_groups };
        self.circle(groups).map(of(true)).or_else(|| self.circle(routes).map(of(false)))
    }

    /// The parts of the first circle that the steps `next_of` make.
    fn circle(&self, next_of: impl Fn(Id) -> Vec<Id>) -> Option<Vec<Id>> {
        let mut done: HashSet<Id> = HashSet::new();
        for start in self.parts {
            let mut path: Vec<(Id, Vec<Id>)> = Vec::new();
            let mut places: HashMap<Id, usize> = HashMap::new();
            let mut enter = Some(*start).filter(|part| !done.contains(part));
            loop {
                if let Some(part) = enter.take() {
                    places.insert(part, path.len());
                    path.push((part, next_of(part)));
                }
                let Some((part, next)) = path.last_mut() else { break };
                match next.pop() {
                    Some(to) if places.contains_key(&to) => return Some(path[places[&to]..].iter().map(|(part, _)| *part).collect()),
                    Some(to) => enter = Some(to).filter(|part| !done.contains(part)),
                    None => {
                        done.insert(*part);
                        places.remove(part);
                        path.pop();
                    }
                }
            }
        }
        None
    }
}

/// The links that start at `part`, each with the part that it goes to.
fn links_of(links: &PartLinks, part: Id) -> impl Iterator<Item = (PartLink, Id)> + '_ {
    let range = PartLink { part, link: LinkKind::Group }..=PartLink { part, link: LinkKind::Output };
    links.range(range).map(|(link, to)| (*link, *to))
}
