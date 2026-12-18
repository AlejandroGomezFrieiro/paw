//! The value that the state of a plugin gives a parameter, kept in each
//! step of the load.
//!
//! The project keeps a plugin as its state (a blob) and an override for
//! each parameter that paw or the plugin's window set. A parameter with no
//! override has the value that the blob gives, the same in each step of the
//! load (the device's `loaded` id). When the first override of a parameter
//! comes, an undo to a step with no override must set the value of the
//! blob, not the default of the parameter. So before the first override of
//! a key on a load, the value before goes into each copy of the project that
//! has the device with that load and no override of the key: the project,
//! the open step, the engine's copy and each step of the undo tree
//! ([`DeviceRewrite`] keeps them shared). A step that is only in the undo
//! file gets it when it is read.

use std::collections::BTreeMap;

use super::Session;
use crate::model::{DeviceInst, DeviceRewrite, Id, Project};

/// The values that the session put into the steps of each load, by device,
/// load id and key, for the steps that are read from the undo file later.
#[derive(Default)]
pub(super) struct ParamBases(BTreeMap<(Id, u32, String), f64>);

impl ParamBases {
    /// Give `project`, a step read from the undo file, each value that the
    /// steps of its loads got.
    pub(super) fn fill(&self, project: &mut Project) {
        for ((id, loaded, key), value) in &self.0 {
            let lacks = project.device(*id).is_some_and(|d| d.loaded == *loaded && !d.params.contains_key(key));
            if lacks && let Some(device) = project.device_mut(*id) {
                device.params.insert(key.clone(), *value);
            }
        }
    }
}

impl Session {
    /// The value that the plugin of device `id` holds for `key` now. None
    /// for a device that is no running plugin, or that follows its state
    /// (the project says what its state is).
    pub(super) fn plugin_value(&self, id: Id, key: &str) -> Option<f64> {
        let live = self.host.live.get(&id)?;
        let controller = live.controller.as_ref().filter(|c| !c.follows_state())?;
        let index = live.params.iter().position(|p| p.key == key)?;
        if crate::sync::is_host(&live.params, index) {
            return None;
        }
        controller.value(index)
    }

    /// Device `id` gets its first override of `key` on its load: put
    /// `value`, what the plugin held before, into each copy of the project
    /// with that load and no override of `key`. Nothing happens when the
    /// project has an override of `key` already.
    pub(super) fn keep_param_base(&mut self, id: Id, key: &str, value: f64) {
        let Some(loaded) = self.doc.project.device(id).filter(|d| !d.params.contains_key(key)).map(|d| d.loaded) else {
            return;
        };
        let mut rewrite = DeviceRewrite::new(id, |device: &DeviceInst| {
            (device.loaded == loaded && !device.params.contains_key(key)).then(|| {
                let mut device = device.clone();
                device.params.insert(key.to_string(), value);
                device
            })
        });
        rewrite.apply(&mut self.doc.project);
        rewrite.apply(&mut self.doc.undo.checkpoint);
        self.engine.mirror.rewrite(|project| rewrite.apply(project));
        self.doc.undo.history.change_snapshots(|project| rewrite.apply(project));
        self.param_bases.0.insert((id, loaded, key.to_string()), value);
    }
}

#[cfg(test)]
mod tests {
    use crate::document::PartOpts;
    use crate::session::fake_plugin::setup_with;

    #[test]
    fn an_undo_of_the_first_set_of_a_parameter_gives_the_value_of_the_state_not_the_default() {
        let mut s = setup_with("knobs");
        s.values.knobs.held().values[0] = 0.25;
        s.session.doc.part_add(PartOpts::default()).unwrap();
        s.session.checkpoint();

        s.session.device_set_param(s.id, "cutoff", 0.75).unwrap();
        s.session.checkpoint();
        assert!(s.session.undo(), "undo of the set");
        s.play(1);
        assert_eq!(s.knob(0), "0.25", "the value that the plugin had, in the step of the set");
        assert!(s.session.undo(), "undo of the step before the set");
        s.play(1);
        assert_eq!(s.knob(0), "0.25", "the value of the state, also two steps back");
        assert!(s.session.redo() && s.session.redo());
        s.play(1);
        assert_eq!(s.knob(0), "0.75", "the redo gives the set again");
    }
}
