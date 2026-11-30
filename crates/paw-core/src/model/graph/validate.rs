//! The rules that each set of part graphs obeys (ADR 0055): a VCA carries
//! no sound, and only a VCA controls the gain of a head. A control wire
//! from a node that no part has does nothing, and breaks no rule.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};

use super::Role;
#[cfg(test)]
use super::{Body, End, PartGraph, PortRef, Wire};
use crate::model::{Id, Project};
use crate::model::ids::NodeId;

/// A part graph with the id and the name of its part.
#[cfg(test)]
pub(crate) struct Owned<'g> {
    pub graph: &'g PartGraph,
    pub part: Id,
    pub name: &'g str,
}

/// The nodes of a set of part graphs by id, with the part that owns each
/// one and the name that a message gives it: the name of its part for a
/// head.
#[cfg(test)]
struct Names<'g> {
    nodes: HashMap<NodeId, (&'g Body, Id, String)>,
}

#[cfg(test)]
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
        match &end.end {
            End::Node(id) | End::Param(id, _) => self.nodes.get(id).map(|(_, part, _)| *part),
            End::Lane(_) => None,
        }
    }

    fn body(&self, id: NodeId) -> Option<&Body> {
        self.nodes.get(&id).map(|(body, _, _)| *body)
    }

    fn name(&self, id: NodeId) -> String {
        self.nodes.get(&id).map_or_else(|| format!("#{}", id.get()), |(_, _, name)| name.clone())
    }

    fn end(&self, end: &PortRef) -> String {
        match &end.end {
            End::Lane(lane) => format!("lane {}", lane.get()),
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
#[cfg(test)]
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
    /// Remove each control wire from a node that is not the head of a VCA,
    /// as an old file can name a VCA that is gone. Gives a line for each,
    /// for the problems of the reading.
    pub(crate) fn drop_broken_vca_wires(&mut self) -> Vec<String> {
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
    #[cfg(test)]
    pub(crate) fn validate_mix(&self, parts: &[Id]) -> Result<()> {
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

    /// Part `from` may play into part `to`: `to` is not a VCA.
    pub(crate) fn check_feed(&self, from: Id, to: Id) -> Result<()> {
        let Some(target) = self.part(to) else { return Ok(()) };
        if target.role() == Some(Role::Vca) {
            let name = self.part(from).map_or("?", |t| t.name.as_str());
            bail!("{name} -> {}: {} is a VCA, and a VCA takes no sound", target.name, target.name);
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
