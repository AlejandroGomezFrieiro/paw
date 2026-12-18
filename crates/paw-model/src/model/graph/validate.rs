//! The rules that each set of part graphs obeys (ADR 0055): a VCA carries
//! no sound, and only a VCA controls the gain of a head. A control wire
//! from a node that no part has does nothing, and breaks no rule.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};

use super::Role;
#[cfg(any(test, feature = "test-support"))]
use super::{Body, End, PartGraph, PortRef, Wire};
use crate::model::{Id, Project};
use crate::model::ids::NodeId;

/// A part graph with the id and the name of its part.
#[cfg(any(test, feature = "test-support"))]
pub(crate) struct Owned<'g> {
    pub graph: &'g PartGraph,
    pub part: Id,
    pub name: &'g str,
}

/// The nodes of a set of part graphs by id, with the part that owns each
/// one and the name that a message gives it: the name of its part for a
/// head.
#[cfg(any(test, feature = "test-support"))]
struct Names<'g> {
    nodes: HashMap<NodeId, (&'g Body, Id, String)>,
}

#[cfg(any(test, feature = "test-support"))]
impl<'g> Names<'g> {
    fn of(graphs: &[Owned<'g>]) -> Self {
        let mut nodes = HashMap::new();
        for owned in graphs {
            for (id, node) in &owned.graph.nodes {
                let name = if owned.graph.head == Some(*id) { owned.name.to_owned() } else { node.name.clone() };
                nodes.insert(*id, (&node.body, owned.part, name));
            }
        }
        Self { nodes }
    }

    fn owner(&self, end: &PortRef) -> Option<Id> {
        self.nodes.get(&end.end.node()).map(|(_, part, _)| *part)
    }

    fn body(&self, id: NodeId) -> Option<&Body> {
        self.nodes.get(&id).map(|(body, _, _)| *body)
    }

    fn name(&self, id: NodeId) -> String {
        self.nodes.get(&id).map_or_else(|| format!("#{}", id.get()), |(_, _, name)| name.clone())
    }

    fn end(&self, end: &PortRef) -> String {
        match &end.end {
            End::Node(id) => self.name(*id),
            End::Param(id, key) => format!("{}.{key}", self.name(*id)),
        }
    }

    fn wire(&self, wire: &Wire) -> String {
        format!("{} -> {}", self.end(&wire.from), self.end(&wire.to))
    }

    fn is_vca(&self, id: NodeId) -> bool {
        matches!(self.body(id), Some(Body::Vca(_)))
    }
}

/// The first wire of `graphs` that breaks a rule and touches a node of a
/// part that `touched` takes, as an error that names it.
#[cfg(any(test, feature = "test-support"))]
pub(crate) fn validate(graphs: &[Owned<'_>], touched: impl Fn(Id) -> bool) -> Result<()> {
    let names = Names::of(graphs);
    let touches = |wire: &Wire| [&wire.from, &wire.to].into_iter().any(|end| names.owner(end).is_some_and(&touched));
    for wire in graphs.iter().flat_map(|owned| &owned.graph.wires).filter(|wire| touches(wire)) {
        match (&wire.from.end, &wire.to.end) {
            (_, End::Node(to)) if names.is_vca(*to) => {
                bail!("{}: {} is a VCA, and a VCA takes no sound", names.wire(wire), names.name(*to));
            }
            (End::Node(from), End::Param(..)) if names.body(*from).is_some() && !names.is_vca(*from) => {
                bail!("{}: {} is not a VCA, and only a VCA controls a gain", names.wire(wire), names.name(*from));
            }
            (End::Node(_), End::Param(to, _)) if names.is_vca(*to) => {
                bail!("{}: a VCA cannot be put under a VCA", names.wire(wire));
            }
            _ => {}
        }
    }
    Ok(())
}

impl Project {
    /// Make the part graphs that a file gives obey the rules of the mix,
    /// as a file edited by hand or by an older paw can break them: remove
    /// each control wire from a node that is not the head of a VCA, each
    /// control wire into a VCA, each output or send into a VCA, and each
    /// further output of a device into a VCA. Gives a line for each, for
    /// the problems of the reading: a file that breaks a rule opens.
    pub(crate) fn keep_the_mix_rules(&mut self) -> Vec<String> {
        let mut problems = self.drop_broken_vca_wires();
        let vcas: Vec<Id> = self.all_parts().filter(|t| t.role() == Some(Role::Vca)).map(|t| t.id()).collect();
        for vca in &vcas {
            let Some(part) = self.part_mut(*vca) else { continue };
            let Some(head) = part.graph.head else { continue };
            let under: Vec<Id> = part.vcas().collect();
            for over in under {
                part.remove_vca(NodeId::new(over));
                problems.push(format!("{} is a VCA, and a VCA cannot be put under a VCA: #{over} is left out", part.name));
            }
            let fed: Vec<NodeId> = part.graph.wires.iter().filter_map(|w| super::routes::feed_of(w, head)).collect();
            if !fed.is_empty() {
                let name = part.name.clone();
                std::sync::Arc::make_mut(&mut part.graph).wires.retain(|w| super::routes::feed_of(w, head).is_none());
                for from in fed {
                    let source = self.part(super::owner_of(from)).map_or_else(|| format!("#{}", from.get()), |t| t.name.clone());
                    problems.push(format!("{source} -> {name}: {name} is a VCA, and a VCA takes no sound: it is left out"));
                }
            }
        }
        self.drop_dangling_sends();
        let into_vca: Vec<(Id, Id, u32, Id)> = self
            .all_parts()
            .flat_map(|t| {
                t.devices().iter().flat_map(move |d| d.outputs.iter().map(move |(pair, to)| (t.id(), d.id, *pair, *to)))
            })
            .filter(|(_, _, _, to)| vcas.contains(to))
            .collect();
        for (part, device, pair, to) in into_vca {
            let target = self.part(to).map_or_else(String::new, |t| t.name.clone());
            if let Some(d) = self.device_mut(device) {
                d.outputs.remove(&pair);
            }
            let name = self.part(part).map_or_else(String::new, |t| t.name.clone());
            problems.push(format!("{name}: output pair {pair} of device {device} plays into {target}, a VCA, which takes no sound: it is left out"));
        }
        problems
    }

    /// Remove each control wire from a node that is not the head of a VCA,
    /// as a file can name a VCA that is gone. Gives a line for each,
    /// for the problems of the reading.
    fn drop_broken_vca_wires(&mut self) -> Vec<String> {
        let vcas: HashMap<NodeId, &str> = self
            .all_parts()
            .filter(|t| t.role() == Some(Role::Vca))
            .filter_map(|t| Some((t.graph.head?, t.name.as_str())))
            .collect();
        let broken: Vec<(crate::model::Id, NodeId)> = self
            .all_parts()
            .flat_map(|t| t.vcas().map(|v| (t.id(), NodeId::new(v))))
            .filter(|(_, v)| !vcas.contains_key(v))
            .collect();
        let mut problems = Vec::new();
        for (part, vca) in broken {
            if let Some(t) = self.part_mut(part) {
                t.remove_vca(vca);
                problems.push(format!("{} is under #{}, which is not a VCA: it is left out", t.name, vca.get()));
            }
        }
        problems
    }

    /// The wires of the part graphs of the project that touch a node of a
    /// part in `parts` obey the rules of [`validate`], and no further
    /// output of a device plays into a VCA. An empty `parts` checks each
    /// wire.
    #[cfg(any(test, feature = "test-support"))]
    pub fn validate_mix(&self, parts: &[Id]) -> Result<()> {
        let owned: Vec<Owned<'_>> =
            self.all_parts().map(|t| Owned { graph: &t.graph, part: t.id(), name: t.name.as_str() }).collect();
        let touched = |part: Id| parts.is_empty() || parts.contains(&part);
        validate(&owned, touched)?;
        for t in self.all_parts() {
            for to in t.devices().iter().flat_map(|d| d.outputs.values()) {
                if touched(t.id()) || touched(*to) {
                    self.check_feed(t.id(), *to)?;
                }
            }
        }
        Ok(())
    }

    /// Part `from` may play into part `to`: `to` is not a VCA or a folder,
    /// and the types of their sound join.
    pub(crate) fn check_feed(&self, from: Id, to: Id) -> Result<()> {
        let Some(target) = self.part(to) else { return Ok(()) };
        let name = self.part(from).map_or("?", |t| t.name.as_str());
        if target.role() == Some(Role::Vca) {
            bail!("{name} -> {}: {} is a VCA, and a VCA takes no sound", target.name, target.name);
        }
        if target.is_folder() {
            bail!("{name} -> {}: {} is a folder, and a folder has no strip to take sound", target.name, target.name);
        }
        self.check_feed_type(from, to)
    }

    /// The parts that sound for the parts `ids`: each part that is not a
    /// folder, and in place of a folder the parts in it, through each
    /// folder in it. A folder plays nothing of its own: its parts are where
    /// it plays.
    pub fn sounding_parts(&self, ids: &[Id]) -> Vec<Id> {
        let mut out = Vec::new();
        for &id in ids {
            match self.part(id) {
                Some(t) if t.is_folder() => {
                    let inside: Vec<Id> = self.all_parts().filter(|c| c.parent == Some(id)).map(|c| c.id()).collect();
                    out.extend(self.sounding_parts(&inside));
                }
                _ => out.push(id),
            }
        }
        out
    }

    /// The head of part `id` may go, so that the part becomes a folder: the
    /// part is not a root part or a VCA, and its head holds nothing that
    /// the part would lose. A folder plays no clips, so the part has none.
    ///
    /// # Errors
    ///
    /// When the part is a folder, a root part or a VCA, and else with each
    /// thing that the head holds, in one message.
    pub(crate) fn check_folder(&self, id: Id) -> Result<()> {
        let part = self.part(id).with_context(|| format!("no part {id}"))?;
        let head = part.graph.head.with_context(|| format!("{} is a folder already", part.name))?;
        if self.is_root(id) {
            bail!("{} is the master, and the master keeps its strip", part.name);
        }
        if part.role() == Some(Role::Vca) {
            bail!("{} is a VCA, and a VCA does not become a folder", part.name);
        }
        let routes = super::Routes::of(self);
        let fed = part.graph.wires.iter().any(|w| super::routes::feed_of(w, head).is_some())
            || self.all_parts().any(|t| t.devices().iter().any(|d| d.outputs.values().any(|o| *o == id)));
        let holds = [
            ("clips", !part.clips.is_empty()),
            ("devices", !part.devices().is_empty() || part.chain().is_some()),
            ("sends", !routes.sends(part).is_empty()),
            ("an output", routes.output_wire(id).is_some()),
            ("a MIDI output", part.midi_output().is_some()),
            ("a VCA over it", part.vcas().next().is_some()),
            ("parts that play into it", fed),
            ("lanes wired to it", !part.graph.lane_wires.is_empty()),
            ("lane strips", part.lane_strips().next().is_some()),
            ("a fader that is not at 0 dB", part.volume() != 0.0),
            ("a pan that is not centered", part.pan() != 0.0),
            ("mute", part.is_muted()),
            ("solo", part.solo()),
            ("an armed lane", part.armed()),
            ("a lane that hears its input", part.monitor()),
            ("an attribute map", part.attr_map().is_some()),
            ("an automation mode that is not read", part.automation() != crate::model::AutoMode::default()),
            ("producers", part.graph.producers().next().is_some()),
            ("channels that are not stereo", part.channels() != super::Channels::default()),
        ];
        let held: Vec<&str> = holds.into_iter().filter_map(|(what, held)| held.then_some(what)).collect();
        if !held.is_empty() {
            bail!("{} has {}, and a folder has no strip to keep them", part.name, held.join(", "));
        }
        Ok(())
    }

    /// The head of part `id` may take the role `role` with the wires that
    /// it has: a VCA takes no sound and sends none, and a head that stops
    /// being a VCA leaves no control wire behind.
    pub(crate) fn check_role(&self, id: Id, role: Role) -> Result<()> {
        let part = self.part(id).with_context(|| format!("no part {id}"))?;
        let head = part.graph.head.with_context(|| format!("{} has no head", part.name))?;
        let name = |id: Id| self.part(id).map_or_else(|| format!("#{id}"), |t| t.name.clone());
        if role == Role::Vca {
            let routes = super::Routes::of(self);
            if let Some(from) = part.graph.wires.iter().find_map(|w| super::routes::feed_of(w, head)) {
                bail!("{} -> {}: {} is a VCA, and a VCA takes no sound", name(super::owner_of(from)), part.name, part.name);
            }
            if let Some(from) = self.all_parts().find(|t| t.id() != id && self.output_with(&routes, t.id()) == Some(id)) {
                bail!("{} -> {}: {} is a VCA, and a VCA takes no sound", from.name, part.name, part.name);
            }
            if let Some(from) = self.all_parts().find(|t| t.devices().iter().any(|d| d.outputs.values().any(|o| *o == id))) {
                bail!("{} -> {}: {} is a VCA, and a VCA takes no sound", from.name, part.name, part.name);
            }
            if !routes.sends(part).is_empty() || routes.output_wire(id).is_some() {
                bail!("{} plays into other parts, and a VCA plays no sound: remove its output and sends first", part.name);
            }
        } else if let Some(member) = self.all_parts().find(|t| t.vcas().any(|v| v == head.get())) {
            bail!("{} -> {}.gain: {} is not a VCA, and only a VCA controls a gain", part.name, member.name, part.name);
        }
        Ok(())
    }
}
