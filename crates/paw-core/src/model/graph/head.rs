//! The fields of the mix of a part, read from and written to the head
//! node of its part graph.
//!
//! The head of a part is a strip until the roles move into the graph, so
//! each part has inserts. A read of a head with no field of that name
//! gives the value of a new strip.

use std::sync::Arc;

use anyhow::{Context, Result, bail};

use super::{Body, Channels, End, Inserts, Node, Role, Strip, Vca, gain_param, moved_node, routes::ROOT_END, vca_wire};
use crate::attr_map::AttrMap;
use crate::model::ids::NodeId;
use crate::model::{AutoMode, Chain, DeviceInst, Id, Part};

impl Part {
    /// The head node of the part graph.
    pub(crate) fn head(&self) -> Option<&Node> {
        self.graph.head_node()
    }

    /// The head node of the part graph, to change. The graph is made the
    /// part's own.
    pub(crate) fn head_mut(&mut self) -> Option<&mut Node> {
        let graph = Arc::make_mut(&mut self.graph);
        let id = graph.head?;
        graph.nodes.get_mut(&id)
    }

    /// The id of the part.
    pub fn id(&self) -> Id {
        self.id
    }

    /// Give the part the id `id`. A head with the old id of the part
    /// takes `id` too (ADR 0070), so a copy of a part has a head of its
    /// own.
    pub(crate) fn set_id(&mut self, id: Id) {
        let was = std::mem::replace(&mut self.id, id);
        self.follow_id(was);
    }

    /// Give the head and the made nodes of the part (its sends and its
    /// MIDI output) the id of the part again, after the id of the part
    /// changed from `was`, with the ends of the wires of the part graph.
    pub(in crate::model) fn follow_id(&mut self, was: Id) {
        let now = self.id;
        let moves = |node: NodeId| moved_node(node, was, now);
        if now == was || !self.graph.nodes.keys().any(|id| moves(*id) != *id) {
            return;
        }
        let graph = Arc::make_mut(&mut self.graph);
        graph.nodes = std::mem::take(&mut graph.nodes)
            .into_values()
            .map(|mut node| {
                node.id = moves(node.id);
                (node.id, node)
            })
            .collect();
        graph.head = graph.head.map(moves);
        for strip in graph.lane_feeds.values_mut() {
            *strip = moves(*strip);
        }
        let lane_ends = graph.lane_wires.iter_mut().map(|w| &mut w.to.end);
        for end in graph.wires.iter_mut().flat_map(|w| [&mut w.from.end, &mut w.to.end]).chain(lane_ends) {
            let (End::Node(node) | End::Param(node, _)) = end;
            *node = moves(*node);
        }
    }

    /// The role of the head: `None` for a folder.
    pub(crate) fn role(&self) -> Option<Role> {
        self.head().and_then(|node| Role::of(&node.body))
    }

    /// Give the head the role `role`, with its fader, mute and solo. A
    /// strip and a bus keep their inserts. Gives whether the role changed.
    ///
    /// # Errors
    ///
    /// When the part has no head, when `role` is the master, which only a
    /// root part has, and when a VCA would get devices, lane strips or a
    /// control wire from a VCA.
    pub(crate) fn set_role(&mut self, role: Role) -> Result<bool> {
        let was = self.role().with_context(|| format!("{} has no head to give a role", self.name))?;
        if was == role {
            return Ok(false);
        }
        if role == Role::Master || was == Role::Master {
            bail!("only the root part of a place has the master");
        }
        if role == Role::Vca && !self.devices().is_empty() {
            bail!("{} has devices, and a VCA has none: remove them first", self.name);
        }
        if role == Role::Vca && self.lane_strips().next().is_some() {
            bail!("{} has lane strips, and a VCA plays no lanes: `:lane.strip off` takes them away", self.name);
        }
        if role == Role::Vca && self.vcas().next().is_some() {
            bail!("{} is in a VCA, and a VCA cannot be put under a VCA", self.name);
        }
        let (gain_db, solo) = (self.volume(), self.solo());
        let node = self.head_mut().context("no head")?;
        let strip = match std::mem::replace(&mut node.body, Body::Strip(Strip::default())) {
            Body::Strip(strip) | Body::Bus(strip) => strip,
            _ => Strip { gain_db, solo, ..Strip::default() },
        };
        node.body = match role {
            Role::Strip => Body::Strip(strip),
            Role::Bus => Body::Bus(strip),
            Role::Vca => Body::Vca(Vca { gain_db, solo }),
            Role::Master => unreachable!("refused above"),
        };
        Ok(true)
    }

    /// Whether the part is a folder: a part with no head, whose child parts
    /// play into the part that it would play into (ADR 0051).
    pub(crate) fn is_folder(&self) -> bool {
        self.graph.head.is_none()
    }

    /// Refuse a change of `field`, a field of a head, on a folder.
    ///
    /// # Errors
    ///
    /// When the part is a folder.
    pub(crate) fn head_field(&self, field: &str) -> Result<()> {
        if self.is_folder() {
            bail!("{} is a folder, and a folder has no {field}", self.name);
        }
        Ok(())
    }

    /// Take the head out of the part graph: the part becomes a folder.
    /// [`Project::check_folder`](crate::model::Project::check_folder) first
    /// checks that the head holds nothing that the part would lose.
    pub(crate) fn drop_head(&mut self) {
        let Some(head) = self.graph.head else { return };
        let graph = Arc::make_mut(&mut self.graph);
        graph.nodes.remove(&head);
        graph.head = None;
    }

    /// Give a folder a head with the role `role`: a new strip or bus at
    /// 0 dB, centered, with the id of the part (ADR 0070).
    ///
    /// # Errors
    ///
    /// When the part has a head, and when `role` is not a strip or a bus.
    pub(crate) fn give_head(&mut self, role: Role) -> Result<()> {
        if !self.is_folder() {
            bail!("{} has a head already", self.name);
        }
        let body = match role {
            Role::Strip => Body::Strip(Strip::default()),
            Role::Bus => Body::Bus(Strip::default()),
            Role::Vca | Role::Master => bail!("{} is a folder: it can get a strip or a bus", self.name),
        };
        let id = NodeId::new(self.id);
        let graph = Arc::make_mut(&mut self.graph);
        graph.nodes.insert(id, Node { id, name: String::new(), mute: false, body });
        graph.head = Some(id);
        Ok(())
    }

    /// The master part of a new song: the root part, named "Master", with
    /// the first id.
    pub(crate) fn root_master() -> Part {
        let mut master = Part { name: "Master".into(), ..Part::new(0) };
        master.make_root(true);
        master
    }

    /// Give the head the master when the part is the root part of its
    /// place, and a strip in place of a master when it is not. A strip or a
    /// bus keeps its fields as the master. Gives whether the head changed.
    pub(crate) fn make_root(&mut self, root: bool) -> bool {
        let is_master = self.role() == Some(Role::Master);
        if self.graph.head.is_none() || root == is_master {
            return false;
        }
        let (gain_db, solo) = (self.volume(), self.solo());
        let Some(node) = self.head_mut() else { return false };
        let strip = match std::mem::replace(&mut node.body, Body::Strip(Strip::default())) {
            Body::Strip(strip) | Body::Bus(strip) | Body::Master(strip) => strip,
            Body::Vca(_) | Body::Send(_) | Body::Io(_) | Body::Producer(_) => Strip { gain_db, solo, ..Strip::default() },
        };
        node.body = if root { Body::Master(strip) } else { Body::Strip(strip) };
        true
    }

    /// The VCAs whose control wires go to the gain of the head, by the
    /// ids of their heads, in the order of the wires.
    pub(crate) fn vcas(&self) -> impl Iterator<Item = Id> + '_ {
        let head = self.graph.head;
        self.graph.wires.iter().filter_map(move |wire| match (&wire.from.end, &wire.to.end) {
            (End::Node(vca), End::Param(to, key)) if Some(*to) == head && *key == gain_param() => Some(vca.get()),
            _ => None,
        })
    }

    /// Put the head under the VCA whose head is `vca`. Gives whether the
    /// part was not under it before.
    ///
    /// # Errors
    ///
    /// When the part has no head, or its head is a VCA.
    pub(crate) fn add_vca(&mut self, vca: NodeId) -> Result<bool> {
        let head = self.graph.head.with_context(|| format!("{} is a folder, and a folder has no fader for a VCA", self.name))?;
        if self.role() == Some(Role::Vca) {
            bail!("{} is a VCA, and a VCA cannot be put under a VCA", self.name);
        }
        if self.vcas().any(|v| v == vca.get()) {
            return Ok(false);
        }
        Arc::make_mut(&mut self.graph).wires.push(vca_wire(vca, head));
        Ok(true)
    }

    /// Take the head out of each VCA that it is under. Gives the ids of
    /// their heads.
    pub(crate) fn leave_vcas(&mut self) -> Vec<Id> {
        let vcas: Vec<Id> = self.vcas().collect();
        for vca in &vcas {
            self.remove_vca(NodeId::new(*vca));
        }
        vcas
    }

    /// The ends of the wires of the part graph at nodes of other parts, to
    /// change: the VCAs, outputs and sends that feed the part.
    pub(crate) fn outside_ends_mut(&mut self) -> impl Iterator<Item = &mut NodeId> + '_ {
        let has = self.outside_ends().next().is_some();
        let graph = if has { Some(Arc::make_mut(&mut self.graph)) } else { None };
        graph.into_iter().flat_map(|graph| {
            let nodes = &graph.nodes;
            graph.wires.iter_mut().flat_map(|w| [&mut w.from.end, &mut w.to.end]).filter_map(move |end| match end {
                End::Node(node) | End::Param(node, _) if !nodes.contains_key(node) && *node != ROOT_END => Some(node),
                _ => None,
            })
        })
    }

    /// The ends of the wires of the part graph at nodes of other parts.
    pub(crate) fn outside_ends(&self) -> impl Iterator<Item = NodeId> + '_ {
        let nodes = &self.graph.nodes;
        self.graph.wires.iter().flat_map(|w| [&w.from.end, &w.to.end]).filter_map(move |end| match end {
            End::Node(node) | End::Param(node, _) if !nodes.contains_key(node) && *node != ROOT_END => Some(*node),
            _ => None,
        })
    }

    /// Take the head out of the VCA whose head is `vca`. Gives whether it
    /// was under it.
    pub(crate) fn remove_vca(&mut self, vca: NodeId) -> bool {
        let Some(head) = self.graph.head else { return false };
        let wire = vca_wire(vca, head);
        if !self.graph.wires.contains(&wire) {
            return false;
        }
        Arc::make_mut(&mut self.graph).wires.retain(|w| *w != wire);
        true
    }

    /// The fields of the head when it is a strip, a bus or a master.
    pub(crate) fn strip(&self) -> Option<&Strip> {
        self.head().and_then(|node| node.body.strip())
    }

    /// The fields of the head when it is a strip, a bus or a master, to
    /// change.
    pub(crate) fn strip_mut(&mut self) -> Option<&mut Strip> {
        self.head_mut().and_then(|node| node.body.strip_mut())
    }

    /// The fader of the head, in dB.
    pub(crate) fn volume(&self) -> f64 {
        match self.head().map(|node| &node.body) {
            Some(Body::Strip(s) | Body::Bus(s) | Body::Master(s)) => s.gain_db,
            Some(Body::Vca(vca)) => vca.gain_db,
            _ => 0.0,
        }
    }

    pub(crate) fn set_volume(&mut self, gain_db: f64) {
        match self.head_mut().map(|node| &mut node.body) {
            Some(Body::Strip(s) | Body::Bus(s) | Body::Master(s)) => s.gain_db = gain_db,
            Some(Body::Vca(vca)) => vca.gain_db = gain_db,
            _ => {}
        }
    }

    /// The pan of the head: -1 (left) to 1 (right).
    pub(crate) fn pan(&self) -> f64 {
        self.strip().map_or(0.0, |s| s.pan)
    }

    pub(crate) fn set_pan(&mut self, pan: f64) {
        if let Some(strip) = self.strip_mut() {
            strip.pan = pan;
        }
    }

    /// Whether the head is muted.
    pub(crate) fn is_muted(&self) -> bool {
        self.head().is_some_and(|node| node.mute)
    }

    pub(crate) fn set_mute(&mut self, mute: bool) {
        if let Some(node) = self.head_mut() {
            node.mute = mute;
        }
    }

    /// Whether the head is soloed.
    pub(crate) fn solo(&self) -> bool {
        match self.head().map(|node| &node.body) {
            Some(Body::Strip(s) | Body::Bus(s) | Body::Master(s)) => s.solo,
            Some(Body::Vca(vca)) => vca.solo,
            _ => false,
        }
    }

    pub(crate) fn set_solo(&mut self, solo: bool) {
        match self.head_mut().map(|node| &mut node.body) {
            Some(Body::Strip(s) | Body::Bus(s) | Body::Master(s)) => s.solo = solo,
            Some(Body::Vca(vca)) => vca.solo = solo,
            _ => {}
        }
    }

    /// The inserts of the head strip: none for another head.
    pub(crate) fn inserts(&self) -> Option<&Inserts> {
        self.strip().map(|s| &s.inserts)
    }

    /// The inserts of the head strip, to change.
    ///
    /// # Errors
    ///
    /// Refuse a change of `field`, a field of a strip, when the head of the
    /// part is not a strip, a bus or a master: a VCA has no pan, automation
    /// mode or attribute map.
    pub(crate) fn strip_field(&self, field: &str) -> Result<()> {
        if self.strip().is_none() {
            let role = self.head().map_or("folder", |node| node.body.role());
            bail!("{} is a {role}, and a {role} has no {field}", self.name);
        }
        Ok(())
    }

    /// When the head of the part is not a strip, a bus or a master: a VCA,
    /// a folder and a port have no devices.
    pub(crate) fn inserts_mut(&mut self) -> Result<&mut Inserts> {
        let name = self.name.clone();
        let role = self.head().map_or("folder", |node| node.body.role());
        self.strip_mut().map(|s| &mut s.inserts).with_context(|| format!("{name} is a {role}, and a {role} has no devices"))
    }

    /// Each device of the head strip, in signal order when there is no
    /// chain.
    pub(crate) fn devices(&self) -> &[Arc<DeviceInst>] {
        self.inserts().map_or(&[], |i| i.devices.as_slice())
    }

    /// The devices of the head strip, to change.
    ///
    /// # Errors
    ///
    /// As [`Part::inserts_mut`].
    pub(crate) fn devices_mut(&mut self) -> Result<&mut Vec<Arc<DeviceInst>>> {
        Ok(&mut self.inserts_mut()?.devices)
    }

    /// Keep only the devices of the head strip that `keep` takes. A head
    /// with no inserts has none to keep.
    pub(crate) fn retain_devices(&mut self, keep: impl FnMut(&Arc<DeviceInst>) -> bool) {
        if let Some(strip) = self.strip_mut() {
            strip.inserts.devices.retain(keep);
        }
    }

    /// The devices of the head strip, to change each in its place: none
    /// for a head with no inserts.
    pub(crate) fn devices_in_place_mut(&mut self) -> &mut [Arc<DeviceInst>] {
        self.strip_mut().map_or(&mut [], |s| s.inserts.devices.as_mut_slice())
    }

    /// The chain of the head strip, to change in its place: `None` when
    /// the part has no chain.
    pub(crate) fn chain_in_place_mut(&mut self) -> Option<&mut Arc<Chain>> {
        self.chain()?;
        self.strip_mut().and_then(|s| s.inserts.chain.as_mut())
    }

    /// The chain of the devices of the head strip: `None` plays them in
    /// series.
    pub(crate) fn chain(&self) -> Option<&Arc<Chain>> {
        self.inserts().and_then(|i| i.chain.as_ref())
    }

    /// The chain of the head strip, to change.
    ///
    /// # Errors
    ///
    /// As [`Part::inserts_mut`].
    pub(crate) fn chain_mut(&mut self) -> Result<&mut Option<Arc<Chain>>> {
        Ok(&mut self.inserts_mut()?.chain)
    }

    /// How the MIDI 2.0 attributes of the notes of the part reach an
    /// instrument that does not take them.
    pub(crate) fn attr_map(&self) -> Option<&AttrMap> {
        self.strip().and_then(|s| s.attr_map.as_ref())
    }

    pub(crate) fn set_attr_map(&mut self, attr_map: Option<AttrMap>) {
        if let Some(strip) = self.strip_mut() {
            strip.attr_map = attr_map;
        }
    }

    /// What a move of a fader, the pan or a parameter of the part writes
    /// while the song plays, and whether its lanes play.
    pub(crate) fn automation(&self) -> AutoMode {
        self.strip().map_or_else(AutoMode::default, |s| s.automation)
    }

    pub(crate) fn set_automation(&mut self, automation: AutoMode) {
        if let Some(strip) = self.strip_mut() {
            strip.automation = automation;
        }
    }

    /// The channels of the sound that the head takes and gives: two for a
    /// part with no strip.
    pub(crate) fn channels(&self) -> Channels {
        self.strip().map_or_else(Channels::default, |s| s.channels)
    }

    pub(crate) fn set_channels(&mut self, channels: Channels) {
        if let Some(strip) = self.strip_mut() {
            strip.channels = channels;
        }
    }
}

impl Body {
    /// The name of the role of the node, as a message names it.
    pub(crate) fn role(&self) -> &'static str {
        match self {
            Body::Strip(_) => "strip",
            Body::Bus(_) => "bus",
            Body::Master(_) => "master",
            Body::Send(_) => "send",
            Body::Vca(_) => "VCA",
            Body::Io(_) => "port",
            Body::Producer(_) => "producer",
        }
    }

    /// The fields of a strip, a bus or a master.
    pub(crate) fn strip(&self) -> Option<&Strip> {
        match self {
            Body::Strip(s) | Body::Bus(s) | Body::Master(s) => Some(s),
            Body::Send(_) | Body::Vca(_) | Body::Io(_) | Body::Producer(_) => None,
        }
    }

    /// The fields of a strip, a bus or a master, to change.
    pub(crate) fn strip_mut(&mut self) -> Option<&mut Strip> {
        match self {
            Body::Strip(s) | Body::Bus(s) | Body::Master(s) => Some(s),
            Body::Send(_) | Body::Vca(_) | Body::Io(_) | Body::Producer(_) => None,
        }
    }
}

#[cfg(test)]
impl Part {
    pub(crate) fn with_volume(mut self, gain_db: f64) -> Self {
        self.set_volume(gain_db);
        self
    }

    pub(crate) fn with_pan(mut self, pan: f64) -> Self {
        self.set_pan(pan);
        self
    }

    pub(crate) fn with_mute(mut self, mute: bool) -> Self {
        self.set_mute(mute);
        self
    }

    pub(crate) fn with_solo(mut self, solo: bool) -> Self {
        self.set_solo(solo);
        self
    }

    pub(crate) fn with_devices(mut self, devices: Vec<Arc<DeviceInst>>) -> Self {
        *self.devices_mut().expect("a head strip") = devices;
        self
    }

    pub(crate) fn with_chain(mut self, chain: Option<Arc<Chain>>) -> Self {
        *self.chain_mut().expect("a head strip") = chain;
        self
    }

    pub(crate) fn with_automation(mut self, automation: AutoMode) -> Self {
        self.set_automation(automation);
        self
    }

    pub(crate) fn with_role(mut self, role: Role) -> Self {
        self.set_role(role).expect("a role that the head can take");
        self
    }

    pub(crate) fn with_vcas(mut self, vcas: &[Id]) -> Self {
        for vca in vcas {
            self.add_vca(NodeId::new(*vca)).expect("a head that can be under a VCA");
        }
        self
    }

    pub(crate) fn with_attr_map(mut self, attr_map: Option<AttrMap>) -> Self {
        self.set_attr_map(attr_map);
        self
    }
}
