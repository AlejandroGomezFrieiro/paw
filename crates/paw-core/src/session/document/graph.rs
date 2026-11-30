//! The part graph through `paw.api`: the view of the graph of a part, the
//! nodes, and the wires (ADR 0055).
//!
//! The heads of the parts are nodes with the roles of the mix. The control
//! wires from a VCA to the gain of a head are the wires that a script can
//! add and remove. The outputs and the sends stay fields of the parts until
//! they are wires of the stored graph.

use anyhow::{Context, Result, anyhow, bail};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::Document;
use super::values::finite;
use crate::model::graph::{Body, End, Port, PortRef, Role, Wire, gain_param};
use crate::model::ids::NodeId;
use crate::model::{Id, Part, Project};

/// The part graph of a part, as `paw.api.part_get(id).graph` gives it.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "PartGraph")]
pub(crate) struct GraphView {
    /// The node that the row of the part controls; nil for a folder.
    head: Option<Id>,
    nodes: Vec<NodeView>,
    /// Each wire that ends in the part.
    wires: Vec<WireView>,
}

impl GraphView {
    pub(crate) fn of(part: &Part) -> Self {
        Self {
            head: part.graph.head.map(NodeId::get),
            nodes: part.graph.nodes.keys().filter_map(|id| NodeView::of(part, *id)).collect(),
            wires: part.graph.wires.iter().map(WireView::of).collect(),
        }
    }
}

/// A node of a part graph, as `paw.api.node_get(id)` gives it. `gain` is
/// in dB and `pan` from -1 to 1; a field that the role has not is nil.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "GraphNode")]
pub(crate) struct NodeView {
    id: Id,
    /// The part that owns the node.
    part: Id,
    /// The name of the node: the name of its part for the head.
    name: String,
    /// `strip`, `bus`, `master` or `vca` for a head.
    role: Option<Role>,
    mute: bool,
    gain: Option<f64>,
    pan: Option<f64>,
    solo: Option<bool>,
}

impl NodeView {
    fn of(part: &Part, id: NodeId) -> Option<Self> {
        let node = part.graph.nodes.get(&id)?;
        let name = if part.graph.head == Some(id) { part.name.clone() } else { node.name.clone() };
        let (gain, pan, solo) = match &node.body {
            Body::Strip(s) | Body::Bus(s) | Body::Master(s) => (Some(s.gain_db), Some(s.pan), Some(s.solo)),
            Body::Vca(vca) => (Some(vca.gain_db), None, Some(vca.solo)),
            Body::Send(_) | Body::Io(_) => (None, None, None),
        };
        Some(Self { id: id.get(), part: part.id(), name, role: Role::of(&node.body), mute: node.mute, gain, pan, solo })
    }
}

/// A wire of a part graph: from one end to another.
#[derive(Debug, Serialize, JsonSchema)]
#[schemars(rename = "GraphWire")]
pub(crate) struct WireView {
    from: WireEnd,
    to: WireEnd,
}

impl WireView {
    fn of(wire: &Wire) -> Self {
        Self { from: WireEnd::of(&wire.from), to: WireEnd::of(&wire.to) }
    }
}

/// One end of a wire: `{ node = id }`, `{ node = id, port = "pre" }`,
/// `{ lane = id }` or `{ node = id, param = "gain" }`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "WireEnd")]
pub(crate) struct WireEnd {
    #[serde(skip_serializing_if = "Option::is_none")]
    node: Option<Id>,
    #[serde(skip_serializing_if = "Option::is_none")]
    lane: Option<Id>,
    /// A parameter of the node: `gain`.
    #[serde(skip_serializing_if = "Option::is_none")]
    param: Option<String>,
    /// A port of the node: `notes`, `pre`, `midi` or `key`; nil for its
    /// main port.
    #[serde(skip_serializing_if = "Option::is_none")]
    port: Option<String>,
}

impl WireEnd {
    fn of(end: &PortRef) -> Self {
        let port = end.port.map(|port| match port {
            Port::Notes => "notes".to_owned(),
            Port::Pre => "pre".to_owned(),
            Port::Midi => "midi".to_owned(),
            Port::Key => "key".to_owned(),
            Port::Pair(n) => n.to_string(),
        });
        match &end.end {
            End::Lane(lane) => Self { lane: Some(lane.get()), port, ..Self::default() },
            End::Node(node) => Self { node: Some(node.get()), port, ..Self::default() },
            End::Param(node, key) => Self { node: Some(node.get()), param: Some(key.to_string()), port, ..Self::default() },
        }
    }
}

/// What `paw.api.node_set` changes in a node: what is left out stays.
#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "NodeChanges")]
pub(crate) struct NodePatch {
    /// The role of a head: `strip`, `bus` or `vca`. A strip and a bus keep
    /// their devices; a part with devices does not become a VCA.
    role: Option<Role>,
    mute: Option<bool>,
    solo: Option<bool>,
    /// The fader in dB, from -120 to 24.
    gain: Option<f64>,
    /// From -1 (left) to 1 (right).
    pan: Option<f64>,
}

/// The part whose head is `node`.
fn head_owner(p: &Project, node: Id) -> Result<Id> {
    p.all_parts().find(|t| t.graph.head == Some(NodeId::new(node))).map(|t| t.id()).with_context(|| format!("no node {node}"))
}

/// A head as a message names it: the name of its part.
fn head_name(p: &Project, node: NodeId) -> String {
    p.all_parts().find(|t| t.graph.head == Some(node)).map_or_else(|| format!("#{}", node.get()), |t| t.name.clone())
}

/// The wire from the VCA head `from` to the gain of the head `to`, as a
/// message names it.
fn wire_name(p: &Project, from: NodeId, to: NodeId) -> String {
    format!("{} -> {}.gain", head_name(p, from), head_name(p, to))
}

/// The heads of a control wire from a VCA: `from` must be a node, and `to`
/// the gain of a node.
fn vca_wire_ends(from: &WireEnd, to: &WireEnd) -> Result<(NodeId, NodeId)> {
    let (Some(vca), None, None, None) = (from.node, from.lane, &from.param, &from.port) else {
        bail!("a wire to the gain of a head starts at a VCA: give its end as {{ node = id }}");
    };
    let (Some(member), None, Some(param), None) = (to.node, to.lane, &to.param, &to.port) else {
        bail!("paw takes only the wire from a VCA to the gain of a head: give its end as {{ node = id, param = \"gain\" }}");
    };
    if *param != gain_param().to_string() {
        bail!("a VCA controls the gain of a head, not its {param}");
    }
    Ok((NodeId::new(vca), NodeId::new(member)))
}

impl Document {
    /// Node `id` as `paw.api.node_get` gives it.
    pub(crate) fn node_view(&self, id: Id) -> Result<NodeView> {
        self.project.all_parts().find_map(|t| NodeView::of(t, NodeId::new(id))).with_context(|| format!("no node {id}"))
    }

    /// Change the head `id` by `patch`, as one undo step. A patch that
    /// changes nothing makes no step.
    pub(crate) fn node_set(&mut self, id: Id, patch: NodePatch) -> Result<()> {
        let part = head_owner(&self.project, id)?;
        let gain = patch.gain.map(|g| finite("gain", g).map(|g| g.clamp(-120.0, 24.0))).transpose()?;
        let pan = patch.pan.map(|p| finite("pan", p).map(|p| p.clamp(-1.0, 1.0))).transpose()?;
        let t = self.project.part(part).context("no part")?;
        if pan.is_some() && patch.role.or(t.role()) == Some(Role::Vca) {
            bail!("{} is a VCA, and a VCA has no pan", t.name);
        }
        let same = patch.role.is_none_or(|r| t.role() == Some(r))
            && patch.mute.is_none_or(|m| t.is_muted() == m)
            && patch.solo.is_none_or(|s| t.solo() == s)
            && gain.is_none_or(|g| t.volume().to_bits() == g.to_bits())
            && pan.is_none_or(|p| t.pan().to_bits() == p.to_bits());
        if same {
            return Ok(());
        }
        if let Some(role) = patch.role {
            let mut trial = self.project.clone();
            trial.part_mut(part).context("no part")?.set_role(role)?;
            trial.validate_mix(&[part])?;
        }
        self.edit(|p| {
            let t = p.part_mut(part).context("no part")?;
            if let Some(role) = patch.role {
                t.set_role(role)?;
            }
            if let Some(mute) = patch.mute {
                t.set_mute(mute);
            }
            if let Some(solo) = patch.solo {
                t.set_solo(solo);
            }
            if let Some(gain) = gain {
                t.set_volume(gain);
            }
            if let Some(pan) = pan {
                t.set_pan(pan);
            }
            Ok(())
        })
    }

    /// Add the wire from `from` to `to`, as one undo step: the control
    /// wire from a VCA to the gain of a head, kept in the part of the head.
    /// Gives whether the wire is new.
    pub(crate) fn wire_add(&mut self, from: &WireEnd, to: &WireEnd) -> Result<bool> {
        let (vca, member) = vca_wire_ends(from, to)?;
        let p = &self.project;
        let name = wire_name(p, vca, member);
        let source = head_owner(p, vca.get()).with_context(|| format!("{name}: no node {}", vca.get()))?;
        let part = head_owner(p, member.get()).with_context(|| format!("{name}: no node {}", member.get()))?;
        if p.part(source).and_then(|t| t.role()) != Some(Role::Vca) {
            bail!("{name}: {} is not a VCA", head_name(p, vca));
        }
        if p.part(part).is_some_and(|t| t.vcas().any(|v| v == vca.get())) {
            return Ok(false);
        }
        self.edit(|p| {
            let t = p.part_mut(part).context("no part")?;
            t.add_vca(vca).map_err(|e| anyhow!("{name}: {e}"))
        })
    }

    /// Remove the wire from `from` to `to`, as one undo step. Gives
    /// whether there was such a wire.
    pub(crate) fn wire_remove(&mut self, from: &WireEnd, to: &WireEnd) -> Result<bool> {
        let (vca, member) = vca_wire_ends(from, to)?;
        let Ok(part) = head_owner(&self.project, member.get()) else { return Ok(false) };
        if !self.project.part(part).is_some_and(|t| t.vcas().any(|v| v == vca.get())) {
            return Ok(false);
        }
        self.edit(|p| Ok(p.part_mut(part).context("no part")?.remove_vca(vca)))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::clock::ScheduleTime;
    use super::super::parts::PartChange;

    fn doc_of(parts: &[(&str, Option<Role>)]) -> (Document, Vec<Id>) {
        let mut doc = Document::default();
        let ids: Vec<Id> = parts.iter().map(|_| doc.new_id()).collect();
        doc.edit(|p| {
            for ((name, role), id) in parts.iter().zip(&ids) {
                let mut t = Part::new(*id);
                t.name = (*name).to_owned();
                if let Some(role) = role {
                    t.set_role(*role)?;
                }
                p.parts.push(Arc::new(t));
            }
            Ok(())
        })
        .unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        (doc, ids)
    }

    fn end(node: Id, param: Option<&str>) -> WireEnd {
        WireEnd { node: Some(node), param: param.map(str::to_owned), ..WireEnd::default() }
    }

    #[test]
    fn a_wire_from_a_vca_to_the_gain_of_a_head_is_one_undo_step_and_is_added_once() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca)), ("Kick", None)]);
        let (vca, kick) = (ids[0], ids[1]);
        assert!(doc.wire_add(&end(vca, None), &end(kick, Some("gain"))).unwrap(), "the wire is new");
        assert!(doc.checkpoint(ScheduleTime::ZERO, 0.0), "the wire makes an undo step");
        assert!(!doc.wire_add(&end(vca, None), &end(kick, Some("gain"))).unwrap(), "a second add finds the wire");
        assert_eq!(doc.project.part(kick).unwrap().vcas().collect::<Vec<_>>(), [vca]);
        assert!(doc.undo(), "the step is undone");
        assert_eq!(doc.project.part(kick).unwrap().vcas().count(), 0, "the undo takes the wire away");
        assert!(doc.redo());
        assert!(doc.wire_remove(&end(vca, None), &end(kick, Some("gain"))).unwrap(), "there was a wire");
        assert!(!doc.wire_remove(&end(vca, None), &end(kick, Some("gain"))).unwrap(), "and now there is none");
    }

    #[test]
    fn a_wire_that_is_not_from_a_vca_to_a_gain_is_refused_with_its_name() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca)), ("Kick", None), ("Bass", None)]);
        let (vca, kick, bass) = (ids[0], ids[1], ids[2]);
        let error = |doc: &mut Document, from: WireEnd, to: WireEnd| doc.wire_add(&from, &to).unwrap_err().to_string();
        assert_eq!(error(&mut doc, end(bass, None), end(kick, Some("gain"))), "Bass -> Kick.gain: Bass is not a VCA");
        assert_eq!(error(&mut doc, end(kick, None), end(vca, Some("gain"))), "Kick -> Drums.gain: Kick is not a VCA");
        assert_eq!(error(&mut doc, end(vca, None), end(kick, Some("pan"))), "a VCA controls the gain of a head, not its pan");
        assert_eq!(
            error(&mut doc, end(vca, None), end(kick, None)),
            "paw takes only the wire from a VCA to the gain of a head: give its end as { node = id, param = \"gain\" }"
        );
        assert_eq!(doc.project.part(kick).unwrap().vcas().count(), 0, "no wire is added");
    }

    #[test]
    fn a_node_takes_a_role_as_one_undo_step_and_a_vca_does_not_go_under_a_vca() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca)), ("Kick", None)]);
        let (vca, kick) = (ids[0], ids[1]);
        doc.wire_add(&end(vca, None), &end(kick, Some("gain"))).unwrap();
        doc.checkpoint(ScheduleTime::ZERO, 0.0);
        let patch = |role| NodePatch { role: Some(role), ..NodePatch::default() };
        let error = doc.node_set(kick, patch(Role::Vca)).unwrap_err().to_string();
        assert_eq!(error, "Kick is in a VCA, and a VCA cannot be put under a VCA");
        doc.node_set(kick, patch(Role::Bus)).unwrap();
        assert!(doc.checkpoint(ScheduleTime::ZERO, 0.0), "the role makes an undo step");
        assert_eq!(doc.node_view(kick).unwrap().role, Some(Role::Bus));
        assert!(doc.undo());
        assert_eq!(doc.node_view(kick).unwrap().role, Some(Role::Strip), "the undo gives the strip back");
        doc.node_set(kick, patch(Role::Strip)).unwrap();
        assert!(!doc.checkpoint(ScheduleTime::ZERO, 0.0), "a role it has makes no step");
    }

    #[test]
    fn no_part_plays_into_a_vca_and_the_message_names_the_wire() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca)), ("Kick", None), ("Room", None)]);
        let (vca, kick, room) = (ids[0], ids[1], ids[2]);
        let output = |doc: &mut Document, to| {
            doc.part_set(kick, PartChange::Output(Some(to))).map(|_| ()).unwrap_err().to_string()
        };
        assert_eq!(output(&mut doc, vca), "Kick -> Drums: Drums is a VCA, and a VCA takes no sound");
        assert_eq!(doc.project.part(kick).unwrap().output, None, "the output stays");
        doc.part_set(kick, PartChange::Output(Some(room))).unwrap();
        let error = doc.node_set(room, NodePatch { role: Some(Role::Vca), ..NodePatch::default() }).unwrap_err();
        assert_eq!(error.to_string(), "Kick -> Room: Room is a VCA, and a VCA takes no sound");
        assert_eq!(doc.node_view(room).unwrap().role, Some(Role::Strip), "the role stays");
    }

    #[test]
    fn a_vca_refuses_a_pan_an_automation_mode_and_an_attribute_map_by_name() {
        let (mut doc, ids) = doc_of(&[("Drums", Some(Role::Vca))]);
        let vca = ids[0];
        let refused = |doc: &mut Document, change| doc.part_set(vca, change).map(|_| ()).unwrap_err().to_string();
        assert_eq!(refused(&mut doc, PartChange::Pan(0.5)), "Drums is a VCA, and a VCA has no pan");
        assert_eq!(
            refused(&mut doc, PartChange::Automation(crate::model::AutoMode::Touch)),
            "Drums is a VCA, and a VCA has no automation mode"
        );
        let pan = NodePatch { pan: Some(0.5), ..NodePatch::default() };
        assert_eq!(doc.node_set(vca, pan).unwrap_err().to_string(), "Drums is a VCA, and a VCA has no pan");
        assert!(!doc.checkpoint(ScheduleTime::ZERO, 0.0), "nothing changed");
    }
}
