//! Which part gives its sound to which other parts, and the loops that such
//! feeds make. [`Feeds`] is the one place that answers "does this route
//! make a loop": an edit that asks for a route, an edit that changes the
//! default output of a part, the check of a whole project and the read of a
//! folder all ask it.
//!
//! An edit counts each feed ([`Project::feeds`]). The check and the read
//! count only the outputs and the sends ([`Project::feeds_of_heads`]), so a
//! song with an older loop through a side-chain or an output pair opens and
//! plays, with a notice ([`Project::loop_notice`]).

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use petgraph::algo::tarjan_scc;
use petgraph::graphmap::DiGraphMap;

use super::{Role, Routes};
use crate::model::{Id, Part, Project};

/// The parts that each part feeds. A part is there once.
#[derive(Clone, Debug, Default)]
pub struct Feeds {
    parts: Vec<Id>,
    targets: HashMap<Id, Vec<Id>>,
}

impl FromIterator<(Id, Vec<Id>)> for Feeds {
    fn from_iter<I: IntoIterator<Item = (Id, Vec<Id>)>>(feeds: I) -> Self {
        let mut all = Self::default();
        for (part, targets) in feeds {
            all.parts.push(part);
            all.targets.insert(part, targets);
        }
        all
    }
}

impl Feeds {
    /// The parts that `part` feeds.
    pub fn of(&self, part: Id) -> &[Id] {
        self.targets.get(&part).map_or(&[], Vec::as_slice)
    }

    /// Add a feed of `part`, unless `part` feeds nothing here or is `to`.
    fn add(&mut self, part: Id, to: Id) {
        if let Some(targets) = self.targets.get_mut(&part).filter(|_| part != to) {
            targets.push(to);
        }
    }

    /// Each feed: the part that gives its sound and the part that takes it.
    fn all(&self) -> impl Iterator<Item = (Id, Id)> {
        self.parts.iter().flat_map(|part| self.of(*part).iter().map(|to| (*part, *to)))
    }

    /// The parts that are on a loop, by their loops.
    pub(crate) fn loops(&self) -> PartLoops {
        let graph: DiGraphMap<Id, ()> = DiGraphMap::from_edges(self.all());
        PartLoops(tarjan_scc(&graph).into_iter().filter(|parts| parts.len() > 1).map(HashSet::from_iter).collect())
    }

    /// The parts of the loop that a feed from `from` into `to` makes: `to`,
    /// each part that it feeds on the shortest way, and `from`. `None` when
    /// the feed makes no loop.
    pub fn loop_with(&self, from: Id, to: Id) -> Option<Vec<Id>> {
        let mut before: HashMap<Id, Id> = HashMap::new();
        let mut seen = HashSet::from([to]);
        let mut queue = VecDeque::from([to]);
        while let Some(part) = queue.pop_front() {
            if part == from {
                let mut path: Vec<Id> = std::iter::successors(Some(from), |at| before.get(at).copied()).collect();
                path.reverse();
                return Some(path);
            }
            for next in self.of(part) {
                if seen.insert(*next) {
                    before.insert(*next, part);
                    queue.push_back(*next);
                }
            }
        }
        None
    }

    /// The first loop, by the order of the parts: each part feeds the next
    /// one, and the last one the first.
    pub fn find_loop(&self) -> Option<Vec<Id>> {
        let mut done: HashSet<Id> = HashSet::new();
        for start in &self.parts {
            let mut path: Vec<(Id, &[Id])> = Vec::new();
            let mut places: HashMap<Id, usize> = HashMap::new();
            let mut enter = Some(*start).filter(|part| !done.contains(part));
            loop {
                if let Some(part) = enter.take() {
                    places.insert(part, path.len());
                    path.push((part, self.of(part)));
                }
                let Some((part, next)) = path.last_mut() else { break };
                match next.split_last() {
                    Some((to, _)) if places.contains_key(to) => return Some(path[places[to]..].iter().map(|(part, _)| *part).collect()),
                    Some((to, rest)) => {
                        *next = rest;
                        enter = Some(*to).filter(|part| !done.contains(part));
                    }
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

/// Groups of parts: each part of a group feeds each other one, directly or
/// through the others.
pub(crate) struct PartLoops(pub Vec<HashSet<Id>>);

impl PartLoops {
    /// The group with both `from` and `to`.
    fn with(&self, from: Id, to: Id) -> Option<&HashSet<Id>> {
        self.0.iter().find(|parts| parts.contains(&from) && parts.contains(&to))
    }
}

/// The project before an edit, to tell the loops that the edit makes from
/// the ones that were there.
struct Before<'a> {
    project: &'a Project,
    loops: PartLoops,
}

impl<'a> Before<'a> {
    fn of(project: &'a Project) -> Self {
        Self { project, loops: project.feeds().loops() }
    }

    /// Whether the feed from `from` into `to` makes a loop in `now` that the
    /// edit made: the two parts were on no loop together. A loop that has
    /// only new parts came with them, from a file or a copy. A loop of outputs
    /// and sends is always new, because no project holds one.
    fn is_new_loop(&self, now: &Project, from: Id, to: Id) -> bool {
        let known = |parts: &HashSet<Id>| parts.iter().any(|id| self.project.part(*id).is_some());
        now.feeds_of_heads().loops().with(from, to).is_some()
            || (self.loops.with(from, to).is_none() && now.feeds().loops().with(from, to).is_some_and(known))
    }
}

/// A part that paw sent past its group, because its default output made a
/// loop.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct MovedOutput {
    pub part: Id,
    /// The part that its head feeds by default.
    group: Id,
    /// The part that its head feeds now.
    pub to: Id,
    /// The parts of the loop, from the group to the part.
    parts: Vec<Id>,
}

impl MovedOutput {
    /// The words of the message: `Strings plays into Master now: into its
    /// group Bass it makes a loop: Bass, Strings, Bass`.
    pub(crate) fn said(&self, project: &Project) -> String {
        format!(
            "{} plays into {} now: into its group {} it makes a loop: {}",
            project.name_of(self.part),
            project.name_of(self.to),
            project.name_of(self.group),
            project.circle_words(&self.parts)
        )
    }
}

impl Project {
    /// The feeds of the project: the output of each part, its sends, the
    /// further output pairs of its devices, and each part with a device that
    /// listens to it. The master of the song and a VCA feed nothing. An output
    /// into the root part of a place is left out ([`Project::output`]), but
    /// not an output pair into it.
    pub fn feeds(&self) -> Feeds {
        let mut feeds = self.feeds_of_heads();
        for part in self.all_parts() {
            for device in part.devices() {
                device.outputs.values().for_each(|to| feeds.add(part.id(), *to));
                device.sidechain.into_iter().for_each(|source| feeds.add(source, part.id()));
            }
        }
        feeds
    }

    /// The feeds of the heads: the output of each part and its sends, as
    /// [`Project::feeds`] gives them.
    pub fn feeds_of_heads(&self) -> Feeds {
        let master = self.master.id();
        let routes = Routes::of(self);
        let of_part = |part: &Arc<Part>| {
            let id = part.id();
            let sends = routes.sends(part).into_iter().map(|send| send.target);
            (id, self.output_with(&routes, id).into_iter().chain(sends).filter(|to| *to != id).collect())
        };
        self.all_parts().filter(|part| part.id() != master && part.role() != Some(Role::Vca)).map(of_part).collect()
    }

    /// Whether an edit from `before` can make a loop: a feed between two
    /// heads can differ, or a side-chain or an output pair of a device does.
    pub(crate) fn can_loop_since(&self, before: &Project) -> bool {
        let links = |part: &Part| part.devices().iter().map(|d| (d.id, d.sidechain, d.outputs.clone())).collect::<Vec<_>>();
        self.feeds_may_change_since(before)
            || self.all_parts().zip(before.all_parts()).any(|(now, was)| !Arc::ptr_eq(now, was) && links(now) != links(was))
    }

    /// Why paw refuses to route `from` into `to`, by the names of the
    /// parts: `Reverb into Bass makes a loop: Bass, Reverb, Bass`. `None`
    /// when the route makes no loop. When `from` feeds `to` already, only a
    /// loop of outputs and sends counts: an older loop does not stop a change
    /// of its sends.
    pub(crate) fn loop_refusal(&self, from: Id, to: Id) -> Option<String> {
        let mut feeds = self.feeds();
        if feeds.of(from).contains(&to) {
            feeds = self.feeds_of_heads();
        }
        Some(self.loop_words(from, to, &feeds.loop_with(from, to)?))
    }

    /// The words of the first loop of outputs and sends.
    pub(crate) fn loop_of_heads(&self) -> Option<String> {
        let parts = self.feeds_of_heads().find_loop()?;
        Some(self.loop_words(*parts.last()?, *parts.first()?, &parts))
    }

    /// The words of the first loop that an edit from `before` made.
    pub(crate) fn new_loop(&self, before: &Project) -> Option<String> {
        let feeds = self.feeds();
        feeds.find_loop()?;
        let added = |now: &Feeds, old: &Feeds| now.all().filter(|(from, to)| !old.of(*from).contains(to)).collect::<Vec<_>>();
        let mut routes = added(&self.feeds_of_heads(), &before.feeds_of_heads());
        routes.extend(added(&feeds, &before.feeds()));
        let before = Before::of(before);
        let (from, to) = routes.into_iter().find(|(from, to)| before.is_new_loop(self, *from, *to))?;
        Some(self.loop_words(from, to, &feeds.loop_with(from, to)?))
    }

    /// What to tell the user of a song that opened with a loop: a loop
    /// through a side-chain or an output pair, from a paw that did not refuse
    /// it.
    pub fn loop_notice(&self) -> Option<String> {
        let parts = self.feeds().find_loop()?;
        Some(format!(
            "the routes of the song make a loop: {}. The song has them all, but one of them gives no sound. To end the loop, remove a side-chain, an output pair, a send or an output of it",
            self.circle_words(&parts)
        ))
    }

    fn loop_words(&self, from: Id, to: Id, parts: &[Id]) -> String {
        format!("{} into {} makes a loop: {}", self.name_of(from), self.name_of(to), self.circle_words(parts))
    }

    /// The names of the parts of a loop, with the first one again at the
    /// end.
    fn circle_words(&self, parts: &[Id]) -> String {
        let names: Vec<String> = parts.iter().chain(parts.first()).map(|id| self.name_of(*id)).collect();
        names.join(", ")
    }

    fn name_of(&self, id: Id) -> String {
        self.part(id).map_or_else(|| format!("part {id}"), |part| part.name.clone())
    }

    /// Move each default output that is new since `before` and makes a loop
    /// that the edit made to the next place that makes none: where the group
    /// plays, then where that part plays, and in the end the root part of the
    /// place, which feeds nothing. A default output is new when the part that a
    /// wire went to is gone, or when the part has another group. The routes
    /// that the user made stay as they are, and so does an older loop.
    pub(crate) fn move_looped_defaults(&mut self, before: &Project) -> Vec<MovedOutput> {
        if self.feeds().find_loop().is_none() {
            return Vec::new();
        }
        let before = Before::of(before);
        let ids: Vec<Id> = self.parts.iter().map(|part| part.id()).collect();
        ids.into_iter().filter_map(|part| self.move_looped_default(part, &before)).collect()
    }

    fn move_looped_default(&mut self, part: Id, before: &Before<'_>) -> Option<MovedOutput> {
        let group = self.output(part).filter(|to| *to == self.default_output(part))?;
        if before.project.part(part).is_some() && before.project.output(part) == Some(group) {
            return None;
        }
        if !before.is_new_loop(self, part, group) {
            return None;
        }
        let feeds = self.feeds();
        let parts = feeds.loop_with(part, group)?;
        let next = |at: &Id| self.output(*at);
        let free = |to: &Id| feeds.loop_with(part, *to).is_none() && self.check_feed(part, *to).is_ok();
        let to = std::iter::successors(next(&group), next).take(self.parts.len()).find(free).unwrap_or_else(|| self.root_of(part));
        self.set_output(part, Some(to));
        Some(MovedOutput { part, group, to, parts })
    }
}
