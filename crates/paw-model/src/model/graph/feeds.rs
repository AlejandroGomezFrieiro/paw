//! Which part gives its sound to which other parts, and the loops that such
//! feeds make. [`Feeds`] is the one place that answers "does this route
//! make a loop": an edit that asks for a route, an edit that changes the
//! default output of a part, the check of a whole project and the read of a
//! folder all ask it.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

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
    /// listens to it. The master of the song and a VCA feed nothing, and a
    /// feed into the root part of a place is left out, because it makes no
    /// loop.
    pub fn feeds(&self) -> Feeds {
        let master = self.master.id();
        let routes = Routes::of(self);
        let mut listeners: HashMap<Id, Vec<Id>> = HashMap::new();
        for part in self.all_parts() {
            for source in part.devices().iter().filter_map(|device| device.sidechain) {
                listeners.entry(source).or_default().push(part.id());
            }
        }
        let of_part = |part: &Arc<Part>| {
            let id = part.id();
            let output = self.output_with(&routes, id);
            let sends = routes.sends(part).into_iter().map(|send| send.target);
            let pairs = part.devices().iter().flat_map(|device| device.outputs.values().copied());
            let listeners = listeners.remove(&id).unwrap_or_default();
            (id, output.into_iter().chain(sends).chain(pairs).chain(listeners).filter(|to| *to != id).collect())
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
    /// when the route makes no loop.
    pub(crate) fn loop_refusal(&self, from: Id, to: Id) -> Option<String> {
        let parts = self.feeds().loop_with(from, to)?;
        Some(self.loop_words(from, to, &parts))
    }

    /// The words of the first loop of the project.
    pub(crate) fn found_loop(&self) -> Option<String> {
        let parts = self.feeds().find_loop()?;
        Some(self.loop_words(*parts.last()?, *parts.first()?, &parts))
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
    /// to the next place that makes none: where the group plays, then where
    /// that part plays, and in the end the root part of the place, which
    /// feeds nothing. A default output is new when the part that a wire went
    /// to is gone, or when the part has another group. The routes that the
    /// user made stay as they are.
    pub(crate) fn move_looped_defaults(&mut self, before: &Project) -> Vec<MovedOutput> {
        if self.feeds().find_loop().is_none() {
            return Vec::new();
        }
        let ids: Vec<Id> = self.parts.iter().map(|part| part.id()).collect();
        ids.into_iter().filter_map(|part| self.move_looped_default(part, before)).collect()
    }

    fn move_looped_default(&mut self, part: Id, before: &Project) -> Option<MovedOutput> {
        let group = self.output(part).filter(|to| *to == self.default_output(part))?;
        if before.part(part).is_some() && before.output(part) == Some(group) {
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
