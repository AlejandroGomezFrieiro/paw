//! What the files of a project name in the parts that a read left out
//! ([`BrokenPart::LeaveOut`]), and the links that a read left out because
//! they make a loop. The project cannot hold these ends: the read keeps them
//! as the files have them, and [`Kept::for_save`] gives the ones that a save
//! writes back. So the files that a save writes name the part as before, and
//! its links come back with it.

use super::*;
use super::chain_file::{LeftOutLink, LinkKind, PartLink};
use super::left_out::Since;
use crate::model::graph::{Made, Routes, made_of, made_word};
use crate::model::ids::{DefId, NodeId};
use crate::model::{Id, NestId};

/// A part that the project does not have, as a file names it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct FarPart {
    /// Its id, when the files of the part still give it.
    pub id: Option<Id>,
    /// The path that the file has.
    pub path: String,
}

/// A send node that the project does not have, because no part takes it (the
/// file of the part that takes it holds the wire, and that file cannot be
/// read), or because it makes a loop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct KeptSend {
    pub index: usize,
    pub level: f64,
    pub pre: bool,
    /// The part that takes it, for a send that makes a loop.
    pub to: Option<Id>,
}

/// The wire of a lane into a parameter of a [`KeptSend`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct KeptLaneWire {
    /// Its place among the wires of the lanes of the part.
    pub place: usize,
    pub lane: Id,
    /// The end as the file writes it: `s2.level`.
    pub to: String,
}

impl KeptLaneWire {
    pub(super) fn is_into(&self, send: &KeptSend) -> bool {
        self.to.split_once('.').is_some_and(|(node, _)| node == made_word(Made::Send(send.index)))
    }
}

/// The ends of one part that the project cannot hold.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct KeptLinks {
    pub parent: Option<Id>,
    /// In the order of their indexes.
    pub sends: Vec<KeptSend>,
    pub lane_wires: Vec<KeptLaneWire>,
    /// The other wires of the file that name a node of a part left out, as
    /// the lines of the file.
    pub wires: Vec<String>,
    /// The line of the wire from the head to a part left out from outside
    /// the project: the file of such a part does not hold its wires.
    pub outside_output: Option<String>,
    /// The part that the head feeds by a wire of the files, when it is the
    /// default without the group of the part: the project holds no wire for
    /// a default, and the group makes another default.
    pub output: Option<Id>,
    /// The part that the head feeds by a wire of the files, when that wire
    /// makes a loop.
    pub loop_output: Option<Id>,
}

impl KeptLinks {
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// What a read kept of each part and of each device.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct KeptEnds {
    pub parts: BTreeMap<Id, KeptLinks>,
    /// The part of the side-chain of a device.
    pub keys: BTreeMap<Id, FarPart>,
    /// The part of a further output pair of a device.
    pub outs: BTreeMap<(Id, u32), FarPart>,
    /// The links that a read left out because they make a loop: the other
    /// fields hold them.
    pub loops: Vec<LeftOutLink>,
}

impl KeptEnds {
    pub(super) fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Whether these hold the group of `part` because it makes a loop.
    fn has_loop_group(&self, part: Id) -> bool {
        self.loops.iter().any(|out| out.link == PartLink { part, link: LinkKind::Group })
    }

    /// Whether these hold the side-chain of `device` because it makes a loop.
    fn has_loop_key(&self, device: Id) -> bool {
        self.loops.iter().any(|out| out.link.link == LinkKind::Key(device))
    }

    /// Whether these hold the output pair `pair` of `device` because it makes
    /// a loop.
    fn has_loop_pair(&self, device: Id, pair: u32) -> bool {
        self.loops.iter().any(|out| out.link.link == LinkKind::Pair(device, pair))
    }

    /// The links that these still hold because they make a loop.
    pub(super) fn loops(&self) -> Vec<PartLink> {
        let of_part = |(part, links): (&Id, &KeptLinks)| -> Vec<PartLink> {
            let group = (links.parent.is_some() && self.has_loop_group(*part)).then_some(LinkKind::Group);
            let sends = links.sends.iter().filter(|send| send.to.is_some()).map(|send| LinkKind::Send(send.index));
            let output = links.loop_output.map(|_| LinkKind::Output);
            group.into_iter().chain(sends).chain(output).map(|link| PartLink { part: *part, link }).collect()
        };
        let is_held = |out: &&LeftOutLink| match out.link.link {
            LinkKind::Key(device) => self.keys.contains_key(&device),
            LinkKind::Pair(device, pair) => self.outs.contains_key(&(device, pair)),
            LinkKind::Group | LinkKind::Send(_) | LinkKind::Output => false,
        };
        self.parts.iter().flat_map(of_part).chain(self.loops.iter().filter(is_held).map(|out| out.link)).collect()
    }
}

/// What a read of a project folder kept for the parts that it left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept {
    ends: KeptEnds,
    /// The parts left out whose id the files give, with their names.
    absent: Vec<(Id, String)>,
    /// The parts of the project and the parts left out, as the files name
    /// them.
    then: BTreeMap<Id, Then>,
    /// The subprojects in `nests/` that no part plays: a part left out can.
    nests_of_absent: BTreeSet<NestId>,
    /// The other subprojects in `nests/`.
    nests: BTreeSet<NestId>,
    /// The links that the last save left out because of a loop.
    loops: Vec<PartLink>,
    /// The names of the files in `linked/notes/`, in small letters, each
    /// with the definition of the open project that has the file: another
    /// definition does not write over it.
    links: BTreeMap<String, Option<DefId<NotesDef>>>,
}

/// A part of the project at the read, as far as the files that were read
/// tell, or a part left out with its name only.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Then {
    name: String,
    /// The name alone named the part.
    alone: bool,
    parent: Option<Id>,
    /// The part that its head fed by a wire.
    output: Option<Id>,
    /// The parts that it fed, by default too.
    fed: BTreeSet<Id>,
}

impl Then {
    /// Whether the user gave the part another output since the read, or put
    /// it in another group or out of its group: the output from before is not
    /// for it any more. A part whose group is gone was not moved.
    fn is_rerouted(&self, part: &Part, project: &Project, routes: &Routes) -> bool {
        let is_moved = part.parent != self.parent && (part.parent.is_some() || self.parent.is_none_or(|group| project.part(group).is_some()));
        is_moved || routes.output_wire(part.id()) != self.output
    }
}

/// The parts that each part of `project` feeds, but for its root part.
fn fed_by(project: &Project) -> HashMap<Id, BTreeSet<Id>> {
    let feeds = project.feeds();
    project.all_parts().map(|part| (part.id(), feeds.of(part.id()).iter().copied().collect())).collect()
}

/// How many parts have each name.
fn counts<'a>(names: impl Iterator<Item = &'a str>) -> HashMap<&'a str, usize> {
    let mut counts = HashMap::new();
    for name in names {
        *counts.entry(name).or_default() += 1;
    }
    counts
}

impl Kept {
    /// What the read that gave `project` and `ends` kept, without the parts
    /// `left_out`. `loops` are the links that the save before left out, and
    /// `links` the paths of the files in `linked/notes/`.
    pub(super) fn new(project: &Project, ends: KeptEnds, left_out: &[LeftOut], loops: Vec<PartLink>, links: impl IntoIterator<Item = PathBuf>) -> Self {
        let absent = absent_of(left_out);
        let routes = Routes::of(project);
        let counts = counts(project.all_parts().map(|part| part.name.as_str()).chain(absent.iter().map(|(_, name)| name.as_str())));
        let mut fed = fed_by(project);
        let mut then = |id: Id, name: &str, parent: Option<Id>| {
            let alone = counts.get(name) == Some(&1);
            (id, Then { name: name.to_owned(), alone, parent, output: routes.output_wire(id), fed: fed.remove(&id).unwrap_or_default() })
        };
        let there: Vec<_> = project.all_parts().map(|part| then(part.id(), &part.name, part.parent)).collect();
        let then = absent.iter().map(|(id, name)| then(*id, name, None)).chain(there).collect();
        let in_use = project.nests_in_use();
        let (nests, nests_of_absent) = project.nests.keys().copied().partition(|nest| in_use.contains(nest));
        let links = links.into_iter().filter_map(|file| Some((file.file_stem()?.to_str()?.to_lowercase(), None))).collect();
        let mut kept = Self { ends, absent, then, nests_of_absent, nests, loops, links };
        kept.give_links(project);
        kept
    }

    /// Take the definitions of `project` for the owners of the files that
    /// have their names: `project` is the project after a read, or the open
    /// project that took the read in.
    pub(crate) fn give_links(&mut self, project: &Project) {
        for def in project.linked_notes.iter() {
            if let Some(owner) = self.links.get_mut(&def.name.to_lowercase()) {
                *owner = Some(def.id);
            }
        }
    }

    /// Forget what the read kept for the parts that `project` has: a safety
    /// copy brought them.
    pub(super) fn forget_parts_of(&mut self, project: &Project) {
        let here = |id: &Id| project.part(*id).is_some();
        self.absent.retain(|(id, _)| !here(id));
        let is_back = |far: &FarPart| far.id.as_ref().is_some_and(here);
        let (mut keys, mut outs) = (std::mem::take(&mut self.ends.keys), std::mem::take(&mut self.ends.outs));
        keys.retain(|device, far| self.ends.has_loop_key(*device) || !is_back(far));
        outs.retain(|(device, pair), far| self.ends.has_loop_pair(*device, *pair) || !is_back(far));
        (self.ends.keys, self.ends.outs) = (keys, outs);
    }

    /// Forget what the read kept for parts that it left out: the project has
    /// each part now.
    pub(super) fn keep_loops_only(&mut self) {
        let mut parts = std::mem::take(&mut self.ends.parts);
        for (id, links) in &mut parts {
            links.sends.retain(|send| send.to.is_some());
            let sends = std::mem::take(&mut links.sends);
            *links = KeptLinks {
                parent: links.parent.filter(|_| self.ends.has_loop_group(*id)),
                lane_wires: links.lane_wires.iter().filter(|wire| sends.iter().any(|send| wire.is_into(send))).cloned().collect(),
                sends,
                loop_output: links.loop_output,
                ..KeptLinks::default()
            };
        }
        parts.retain(|_, links| !links.is_empty());
        self.absent.clear();
        let (mut keys, mut outs) = (std::mem::take(&mut self.ends.keys), std::mem::take(&mut self.ends.outs));
        keys.retain(|device, _| self.ends.has_loop_key(*device));
        outs.retain(|(device, pair), _| self.ends.has_loop_pair(*device, *pair));
        self.ends = KeptEnds { parts, keys, outs, loops: std::mem::take(&mut self.ends.loops) };
    }

    /// Whether there is nothing in the files that the project does not have.
    pub(super) fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// The links that a save leaves out because they make a loop: those of
    /// the last save too while a part is left out (`misses_parts`), as such a
    /// loop can go through it. `ends` is what the save keeps.
    pub(super) fn loops(&self, ends: &KeptEnds, misses_parts: bool) -> BTreeSet<PartLink> {
        let before = self.loops.iter().filter(|_| misses_parts).copied();
        ends.loops().into_iter().chain(before).collect()
    }

    /// The words of the open for each link that the project is without
    /// because it makes a loop, while a save of `project` keeps the link.
    pub(super) fn routes_left_out(&self, project: &Project) -> Vec<String> {
        let kept: BTreeSet<PartLink> = self.for_save(project).loops().into_iter().collect();
        let name = |id: Id| project.part(id).map(|part| &part.name).or(self.then.get(&id).map(|then| &then.name)).cloned().unwrap_or_default();
        self.ends.loops.iter().filter(|out| kept.contains(&out.link)).map(|out| out.problem(name)).collect()
    }

    /// The subprojects that a save of `project` writes to `nests/`: those
    /// that the song plays, and those that a part left out can play.
    pub(super) fn nests(&self, project: &Project) -> BTreeSet<NestId> {
        project.nests_from(&self.nests_of_absent)
    }

    /// The parts left out whose id is known, with their names.
    pub(super) fn absent(&self) -> &[(Id, String)] {
        &self.absent
    }

    /// What the files of a save of `project` hold of this. An end is not
    /// written when the project has an end in its place now: the user gave
    /// the device another side-chain, the part another group.
    pub(super) fn for_save(&self, project: &Project) -> KeptEnds {
        let devices: HashMap<Id, &DeviceInst> = project.all_parts().flat_map(|part| part.devices()).map(|d| (d.id, &**d)).collect();
        let free = |id: &Id, taken: &dyn Fn(&DeviceInst) -> bool| devices.get(id).is_some_and(|d| !taken(d));
        let routes = Routes::of(project);
        let parts = self.ends.parts.iter().filter_map(|(id, links)| {
            let part = project.part(*id)?;
            let mut links = links.clone();
            let is_deleted = |group: &Id| self.then.contains_key(group) && self.absent.iter().all(|(id, _)| id != group) && project.part(*group).is_none();
            links.parent = links.parent.filter(|group| part.parent.is_none() && !is_deleted(group));
            links.output = links.output.filter(|to| links.parent.is_some() && !routes.output_wire(*id).is_some() && project.default_output(*id) == *to);
            if self.then.get(id).is_some_and(|then| then.is_rerouted(part, project, &routes)) {
                (links.outside_output, links.loop_output) = (None, None);
            }
            let takes_sound = |to: Id| project.part(to).is_some_and(|part| part.graph.head.is_some());
            links.loop_output = links.loop_output.filter(|to| takes_sound(*to));
            let sends = routes.sends(part);
            links.sends.retain(|send| {
                part.graph.head.is_some() && send.to.is_none_or(|to| takes_sound(to) && sends.iter().all(|now| now.target != to))
            });
            links.lane_wires.retain(|wire| {
                links.sends.iter().any(|send| wire.is_into(send)) && part.curve_lane(wire.lane).is_some() && part.graph.lane_wires.iter().all(|now| now.lane != wire.lane)
            });
            (!links.is_empty()).then_some((*id, links))
        });
        let is_there = |far: &FarPart| far.id.is_some_and(|id| project.part(id).is_some());
        let keeps_key = |id: Id, far: &FarPart| free(&id, &|d| d.sidechain.is_some()) && (is_there(far) || !self.ends.has_loop_key(id));
        let keeps_pair = |id: Id, pair: u32, far: &FarPart| {
            free(&id, &|d| d.outputs.contains_key(&pair)) && (is_there(far) || !self.ends.has_loop_pair(id, pair))
        };
        KeptEnds {
            loops: self.ends.loops.clone(),
            parts: parts.collect(),
            keys: self.ends.keys.iter().filter(|(id, far)| keeps_key(**id, far)).map(|(id, far)| (*id, far.clone())).collect(),
            outs: self
                .ends
                .outs
                .iter()
                .filter(|((id, pair), far)| keeps_pair(*id, *pair, far))
                .map(|(at, far)| (*at, far.clone()))
                .collect(),
        }
    }

    /// What the files of a part left out get wrong when they are read after
    /// a save of `project`: the parts that have another name than at the
    /// read, or whose name another part has too, the parts that are gone, the
    /// new routes, and the subprojects that the save does not write to
    /// `nests/`. `None` when they get nothing wrong. `before` is what an
    /// earlier save found: a name there is of the oldest parts that had it,
    /// which are the parts that the files know.
    pub(super) fn since(&self, project: &Project, before: Option<&Since>) -> Option<Since> {
        let mut since = before.cloned().unwrap_or_default();
        let known: BTreeSet<String> = since.names.values().cloned().collect();
        let nests = self.nests(project);
        since.nests = since.nests.iter().copied().chain(self.nests.iter().map(|nest| nest.0)).filter(|nest| !nests.contains(&NestId(*nest))).collect();
        let now = counts(project.all_parts().map(|part| part.name.as_str()).chain(self.absent.iter().map(|(_, name)| name.as_str())));
        let routes = Routes::of(project);
        let is_same = |id: Id, then: &Then| {
            let alone = now.get(then.name.as_str()) == Some(&1);
            let is_absent = self.absent.iter().any(|(absent, _)| *absent == id);
            (is_absent || project.part(id).is_some_and(|part| part.name == then.name)) && (!then.alone || alone)
        };
        let changed: BTreeSet<&str> = self.then.iter().filter(|(id, then)| !is_same(**id, then)).map(|(_, then)| then.name.as_str()).collect();
        let mut fed = fed_by(project);
        for (id, then) in &self.then {
            if changed.contains(then.name.as_str()) && !known.contains(&then.name) {
                since.names.entry(id.to_string()).or_insert_with(|| then.name.clone());
            }
            let Some(part) = project.part(*id) else { continue };
            if then.is_rerouted(part, project, &routes) {
                since.routed.insert(*id);
            }
            if fed.remove(id).is_some_and(|now| !now.is_subset(&then.fed)) {
                since.new_routes = true;
            }
        }
        (since != Since::default()).then_some(since)
    }

    /// The name of the file of each definition of linked notes of
    /// `project`: its own name, or the next free one when a definition that
    /// the project does not have any more, or never had, has the file.
    pub(super) fn link_files(&self, project: &Project) -> HashMap<DefId<NotesDef>, String> {
        let mut taken: BTreeSet<String> = self.links.keys().cloned().chain(project.linked_notes.iter().map(|def| def.name.to_lowercase())).collect();
        project
            .linked_notes
            .iter()
            .map(|def| {
                let owner = self.links.get(&def.name.to_lowercase());
                let is_own = owner.is_none_or(|owner| *owner == Some(def.id));
                (def.id, if is_own { def.name.clone() } else { unique(&mut taken, &def.name, "") })
            })
            .collect()
    }
}

/// The parts of `left_out` whose id the files give, with their names.
pub(super) fn absent_of(left_out: &[LeftOut]) -> Vec<(Id, String)> {
    left_out.iter().filter_map(|part| part.known.clone()).collect()
}

/// The place in a text of the send that has the place `index` in the
/// project, when the text also has the sends `kept`, in the order of their
/// indexes: the project closes the gaps that they leave.
pub(super) fn place_of_send(index: usize, kept: &[KeptSend]) -> usize {
    kept.iter().fold(index, |at, send| if send.index <= at { at + 1 } else { at })
}

/// The node `node` with the place that its send has in the texts, by the
/// sends that the texts have for each part.
pub(super) fn node_in_text(node: NodeId, kept: &BTreeMap<Id, KeptLinks>) -> NodeId {
    let owner = crate::model::graph::owner_of(node);
    match (made_of(node), kept.get(&owner)) {
        (Some(Made::Send(index)), Some(links)) => crate::model::graph::send_id(owner, place_of_send(index, &links.sends)),
        _ => node,
    }
}

#[cfg(test)]
mod props;
#[cfg(test)]
mod tests;
