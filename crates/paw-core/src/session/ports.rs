//! What a device takes and gives besides its main stereo pair: whether it
//! listens to a side-chain and the names of its output pairs, as the
//! running instance says. Where its further pairs are routed is the
//! document's (`document/devices.rs`).

use paw_engine::Ports;

use super::Session;
use crate::model::Id;

impl Session {
    /// Refuse a further output pair that the running device does not have.
    /// A device that does not run now has no pairs known: nothing is
    /// refused.
    pub(crate) fn check_pairs(&self, device: Id, pairs: impl IntoIterator<Item = u32>) -> anyhow::Result<()> {
        if !self.host.live.contains_key(&device) {
            return Ok(());
        }
        let count = self.device_ports(device).outputs.len().max(1);
        for pair in pairs {
            if pair as usize > count {
                let name = self.doc.project.device(device).map_or_else(String::new, |d| d.name.clone().filter(|name| !name.is_empty()).unwrap_or_else(|| d.kind.clone()));
                anyhow::bail!("{name} has {count} pair{}; out{pair} is not one", if count == 1 { "" } else { "s" });
            }
        }
        Ok(())
    }

    /// The ports of a device as it runs; none known for one that is not
    /// running (not made yet, offline, or missing).
    pub(crate) fn device_ports(&self, id: Id) -> Ports {
        let Some(live) = self.host.live.get(&id) else {
            return Ports::default();
        };
        match &live.controller {
            Some(controller) => controller.ports(),
            None => self
                .doc.project
                .device(id)
                .and_then(|d| self.host.registry.get(&d.kind))
                .map(|factory| factory.ports())
                .unwrap_or_default(),
        }
    }
}
