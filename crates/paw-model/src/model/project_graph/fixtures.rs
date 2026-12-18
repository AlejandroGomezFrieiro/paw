//! The project graph as text, for the snapshots of the tests of
//! paw-model and of paw-core.

use super::{Edge, ProjectGraph};
use crate::model::ids::NodeId;

/// The composed graph as text, one line for each node of the order, edge
/// and fader: a head is named by its part, another node by its id.
pub fn graph_text(graph: &ProjectGraph) -> String {
    use std::fmt::Write as _;
    let name = |node: NodeId| match graph.part_of(node).and_then(|id| graph.part(id)) {
        Some(part) if graph.head_of(part.id()) == Some(node) => part.name.clone(),
        _ => format!("#{}", node.get() & 0xfff),
    };
    let mut out = String::from("order\n");
    for node in graph.order().iter() {
        let _ = writeln!(out, "  {}", name(*node));
    }
    out.push_str("edges\n");
    for edge in graph.edges().iter() {
        let _ = match edge {
            Edge::Output { from, to } => writeln!(out, "  {} -> {}", name(*from), to.map_or("nowhere".into(), name)),
            Edge::Send { from, to, level_db, pre, .. } => {
                writeln!(out, "  {} -> {} send {level_db} dB{}", name(*from), name(*to), if *pre { " pre" } else { "" })
            }
            Edge::Key { from, device, to, pre } => {
                writeln!(out, "  {} -> {} key of device {}{}", name(*from), name(*to), device.get(), if *pre { " pre" } else { "" })
            }
            Edge::Out { from, device, pair, to } => {
                writeln!(out, "  {} -> {} pair {pair} of device {}", name(*from), name(*to), device.get())
            }
        };
    }
    out.push_str("faders\n");
    for (node, mix) in graph.mix().iter() {
        let flags = [(mix.mute, " mute"), (mix.quiet, " quiet")].iter().filter(|(on, _)| *on).map(|(_, f)| *f).collect::<String>();
        let _ = writeln!(out, "  {} {} dB pan {}{flags}", name(*node), mix.gain_db, mix.pan);
    }
    out.push_str("inserts\n");
    for piece in graph.pieces.values() {
        let Some(strip) = piece.graph.head_node().and_then(|node| node.body.strip()) else { continue };
        let devices = strip.inserts.devices.iter().map(|d| format!(" {} {}", d.kind, d.id)).collect::<String>();
        let chain = if strip.inserts.chain.is_some() { " chain" } else { "" };
        let _ = writeln!(out, "  {}{devices}{chain} automation {:?}", piece.part.name, strip.automation);
    }
    out
}
