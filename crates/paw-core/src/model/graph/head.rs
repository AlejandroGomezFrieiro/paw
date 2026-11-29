//! The fields of the mix of a part, read from and written to the head
//! node of its part graph.
//!
//! The head of a part is a strip until the roles move into the graph, so
//! each part has inserts. A read of a head with no field of that name
//! gives the value of a new strip.

use std::sync::Arc;

use super::{Body, Inserts, Node, Strip};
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

    /// Give the head the id of the part again, after the id of the part
    /// changed from `was`. A part keeps the head that it got when it was
    /// made, with the id of the part.
    pub(crate) fn follow_id(&mut self, was: Id) {
        let old = NodeId::new(was);
        if self.id == was || self.graph.head != Some(old) {
            return;
        }
        let graph = Arc::make_mut(&mut self.graph);
        if let Some(mut node) = graph.nodes.remove(&old) {
            let id = NodeId::new(self.id);
            node.id = id;
            graph.nodes.insert(id, node);
            graph.head = Some(id);
        }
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
    /// # Panics
    ///
    /// When the head is not a strip, a bus or a master. Each part has a
    /// head strip until the roles move into the graph.
    pub(crate) fn inserts_mut(&mut self) -> &mut Inserts {
        &mut self.strip_mut().expect("each part has a head strip").inserts
    }

    /// Each device of the head strip, in signal order when there is no
    /// chain.
    pub(crate) fn devices(&self) -> &[Arc<DeviceInst>] {
        self.inserts().map_or(&[], |i| i.devices.as_slice())
    }

    /// The devices of the head strip, to change.
    pub(crate) fn devices_mut(&mut self) -> &mut Vec<Arc<DeviceInst>> {
        &mut self.inserts_mut().devices
    }

    /// The chain of the devices of the head strip: `None` plays them in
    /// series.
    pub(crate) fn chain(&self) -> Option<&Arc<Chain>> {
        self.inserts().and_then(|i| i.chain.as_ref())
    }

    /// The chain of the head strip, to change.
    pub(crate) fn chain_mut(&mut self) -> &mut Option<Arc<Chain>> {
        &mut self.inserts_mut().chain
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
}

impl Body {
    /// The fields of a strip, a bus or a master.
    pub(crate) fn strip(&self) -> Option<&Strip> {
        match self {
            Body::Strip(s) | Body::Bus(s) | Body::Master(s) => Some(s),
            Body::Send(_) | Body::Vca(_) | Body::Io(_) => None,
        }
    }

    /// The fields of a strip, a bus or a master, to change.
    pub(crate) fn strip_mut(&mut self) -> Option<&mut Strip> {
        match self {
            Body::Strip(s) | Body::Bus(s) | Body::Master(s) => Some(s),
            Body::Send(_) | Body::Vca(_) | Body::Io(_) => None,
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
        *self.devices_mut() = devices;
        self
    }

    pub(crate) fn with_chain(mut self, chain: Option<Arc<Chain>>) -> Self {
        *self.chain_mut() = chain;
        self
    }

    pub(crate) fn with_automation(mut self, automation: AutoMode) -> Self {
        self.set_automation(automation);
        self
    }

    pub(crate) fn with_attr_map(mut self, attr_map: Option<AttrMap>) -> Self {
        self.set_attr_map(attr_map);
        self
    }
}
