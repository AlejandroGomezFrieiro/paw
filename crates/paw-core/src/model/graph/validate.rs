//! The rules that each set of part graphs obeys (ADR 0055): a VCA carries
//! no sound, and only a VCA controls the gain of a head.

use std::collections::HashMap;

use anyhow::{Result, bail};

use super::today::Today;
use super::{Body, End, PartGraph, PortRef, Wire};
use crate::model::Project;
use crate::model::ids::NodeId;

/// The nodes of a set of part graphs by id, with the name that a message
/// gives each one: the name of its part for a head.
struct Names<'g> {
    nodes: HashMap<NodeId, (&'g Body, String)>,
}

impl<'g> Names<'g> {
    fn of(graphs: &[(&'g PartGraph, &str)]) -> Self {
        let mut nodes = HashMap::new();
        for (graph, part) in graphs {
            for (id, node) in &graph.nodes {
                let name = if graph.head == Some(*id) { (*part).to_owned() } else { node.name.clone() };
                nodes.insert(*id, (&node.body, name));
            }
        }
        Self { nodes }
    }

    fn body(&self, id: NodeId) -> Option<&Body> {
        self.nodes.get(&id).map(|(body, _)| *body)
    }

    fn name(&self, id: NodeId) -> String {
        self.nodes.get(&id).map_or_else(|| format!("#{}", id.get()), |(_, name)| name.clone())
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

/// The first wire of `graphs` (each with the name of its part) that breaks
/// a rule, as an error that names it.
pub(crate) fn validate(graphs: &[(&PartGraph, &str)]) -> Result<()> {
    let names = Names::of(graphs);
    for wire in graphs.iter().flat_map(|(graph, _)| &graph.wires) {
        match (&wire.from.end, &wire.to.end) {
            (_, End::Node(to)) if names.is_vca(*to) => {
                bail!("{}: {} is a VCA, and a VCA takes no sound", names.wire(wire), names.name(*to));
            }
            (End::Node(from), End::Param(..)) if !names.is_vca(*from) => {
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
    /// The part graphs of the project obey the rules of [`validate`].
    pub(crate) fn validate_mix(&self) -> Result<()> {
        let today = Today::of(self);
        let graphs: Vec<(PartGraph, &str)> = self.all_parts().map(|t| (today.graph(t), t.name.as_str())).collect();
        let refs: Vec<(&PartGraph, &str)> = graphs.iter().map(|(g, n)| (g, *n)).collect();
        validate(&refs)
    }
}
