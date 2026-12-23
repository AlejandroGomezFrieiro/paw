//! What the files of a project name in the parts that a read left out
//! ([`BrokenPart::LeaveOut`]). The project cannot hold these ends, because
//! the other end is not there: the read keeps them as the files have them,
//! and [`Kept::for_save`] gives the ones that a save writes back. So the
//! files that a save writes name the part as before, and its links come
//! back with it.

use super::*;
use super::left_out::Since;
use crate::model::graph::{Made, Routes, made_of};
use crate::model::ids::{DefId, NodeId};
use crate::model::Id;

/// A part that the project does not have, as a file names it.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct FarPart {
    /// Its id, when the files of the part still give it.
    pub id: Option<Id>,
    /// The path that the file has.
    pub path: String,
}

/// A send node that no part takes: the file of the part that takes it
/// holds the wire, and that file cannot be read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct KeptSend {
    pub index: usize,
    pub level: f64,
    pub pre: bool,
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
    /// The part that the head feeds by a wire of the files, when it is the
    /// default without the group of the part: the project holds no wire for
    /// a default, and the group makes another default.
    pub output: Option<Id>,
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
}

/// What a read of a project folder kept for the parts that it left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Kept {
    ends: KeptEnds,
    /// The parts left out whose id the files give, with their names.
    absent: Vec<(Id, String)>,
    /// The parts that were read, as the files of the parts left out name
    /// them.
    then: BTreeMap<Id, Then>,
    /// The names of the files in `linked/notes/`, in small letters, each
    /// with the definition of the open project that has the file: another
    /// definition does not write over it.
    links: BTreeMap<String, Option<DefId<NotesDef>>>,
}

/// A part of the project at the read.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Then {
    name: String,
    /// The name alone named the part.
    alone: bool,
    /// The head fed its default, as far as the files that were read tell.
    by_default: bool,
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
    /// `left_out`. `links` are the paths of the files in `linked/notes/`.
    pub(super) fn new(project: &Project, ends: KeptEnds, left_out: &[LeftOut], links: impl IntoIterator<Item = PathBuf>) -> Self {
        let absent = absent_of(left_out);
        let routes = Routes::of(project);
        let counts = counts(project.all_parts().map(|part| part.name.as_str()).chain(absent.iter().map(|(_, name)| name.as_str())));
        let then = project
            .all_parts()
            .map(|part| {
                let then = Then {
                    name: part.name.clone(),
                    alone: counts.get(part.name.as_str()) == Some(&1),
                    by_default: !routes.output_wire(part.id()).is_some(),
                };
                (part.id(), then)
            })
            .collect();
        let links = links.into_iter().filter_map(|file| Some((file.file_stem()?.to_str()?.to_lowercase(), None))).collect();
        let mut kept = Self { ends, absent, then, links };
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
        self.ends.keys.retain(|_, far| !far.id.as_ref().is_some_and(here));
        self.ends.outs.retain(|_, far| !far.id.as_ref().is_some_and(here));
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
            let part = project.part(*id).filter(|part| part.source.is_none())?;
            let mut links = links.clone();
            links.parent = links.parent.filter(|_| part.parent.is_none());
            links.output = links.output.filter(|to| links.parent.is_some() && !routes.output_wire(*id).is_some() && project.default_output(*id) == *to);
            if part.graph.head.is_none() {
                links.sends.clear();
            }
            links.lane_wires.retain(|wire| {
                !links.sends.is_empty() && part.curve_lane(wire.lane).is_some() && part.graph.lane_wires.iter().all(|now| now.lane != wire.lane)
            });
            (!links.is_empty()).then_some((*id, links))
        });
        KeptEnds {
            parts: parts.collect(),
            keys: self.ends.keys.iter().filter(|(id, _)| free(id, &|d| d.sidechain.is_some())).map(|(id, far)| (*id, far.clone())).collect(),
            outs: self
                .ends
                .outs
                .iter()
                .filter(|((id, pair), _)| free(id, &|d| d.outputs.contains_key(pair)))
                .map(|(at, far)| (*at, far.clone()))
                .collect(),
        }
    }

    /// What the files of a part left out get wrong when they are read after
    /// a save of `project`: the parts that have another name than `before`
    /// or the read gives, or whose name another part has too, the parts that
    /// are gone, and the parts that got an output since. `None` when they
    /// get nothing wrong.
    pub(super) fn since(&self, project: &Project, before: Option<&Since>) -> Option<Since> {
        let mut since = before.cloned().unwrap_or_default();
        let now = counts(project.all_parts().map(|part| part.name.as_str()).chain(self.absent.iter().map(|(_, name)| name.as_str())));
        let routes = Routes::of(project);
        let is_same = |id: Id, then: &Then| {
            let alone = now.get(then.name.as_str()) == Some(&1);
            project.part(id).is_some_and(|part| part.name == then.name && (!then.alone || alone))
        };
        let changed: BTreeSet<&str> = self.then.iter().filter(|(id, then)| !is_same(**id, then)).map(|(_, then)| then.name.as_str()).collect();
        for (id, then) in &self.then {
            if changed.contains(then.name.as_str()) {
                since.names.entry(id.to_string()).or_insert_with(|| then.name.clone());
            }
            if then.by_default && routes.output_wire(*id).is_some() && !since.routed.contains(id) {
                since.routed.push(*id);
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
mod tests;
