//! One change of a device in many copies of the project: the project, the
//! open undo step and each step of the undo tree.
//!
//! The copies share a part, its graph and its device through `Arc` while
//! nothing changed them. `Arc::make_mut` in each copy would make one new
//! part, graph and device for each copy: a device with a large plugin state
//! then costs its state once for each step. [`DeviceRewrite`] makes one new
//! version for each version that it finds, and gives it to each copy that
//! shared the old one. So the copies still share after the change, and the
//! cost does not grow with the number of steps.

use std::collections::HashMap;
use std::sync::Arc;

use super::graph::PartGraph;
use super::{DeviceInst, Id, Part, Project};

/// The new version of each part, graph and device, by the address of the
/// old one. The old ones are kept until the rewrite ends, so that no new
/// value gets the address of an old one.
#[derive(Default)]
struct Versions {
    parts: HashMap<*const Part, Arc<Part>>,
    graphs: HashMap<*const PartGraph, Arc<PartGraph>>,
    devices: HashMap<*const DeviceInst, Option<Arc<DeviceInst>>>,
    old_parts: Vec<Arc<Part>>,
    old_graphs: Vec<Arc<PartGraph>>,
}

/// A change of device `id` to put into many copies of the project.
pub struct DeviceRewrite<F> {
    id: Id,
    change: F,
    versions: Versions,
}

impl<F: FnMut(&DeviceInst) -> Option<DeviceInst>> DeviceRewrite<F> {
    /// `change` gives the new device for a device that the rewrite changes,
    /// and `None` for a device that it leaves as it is. It is called once
    /// for each version of the device.
    pub fn new(id: Id, change: F) -> Self {
        Self { id, change, versions: Versions::default() }
    }

    /// Change the device in `project`. True when the copy changed.
    pub fn apply(&mut self, project: &mut Project) -> bool {
        let Self { id, change, versions } = self;
        let slot = std::iter::once(&mut project.master)
            .chain(project.parts.iter_mut())
            .find_map(|part| part.devices().iter().position(|d| d.id == *id).map(|at| (part, at)));
        let Some((part, at)) = slot else {
            return false;
        };
        let old_part = Arc::as_ptr(part);
        if let Some(new) = versions.parts.get(&old_part) {
            *part = new.clone();
            return true;
        }
        versions.old_parts.push(part.clone());
        let old_device = Arc::as_ptr(&part.devices()[at]);
        let device = versions
            .devices
            .entry(old_device)
            .or_insert_with(|| change(&part.devices()[at]).map(Arc::new))
            .clone();
        let Some(device) = device else {
            return false;
        };
        let mut copy = (**part).clone();
        let old_graph = Arc::as_ptr(&copy.graph);
        match versions.graphs.get(&old_graph) {
            Some(graph) => copy.graph = graph.clone(),
            None => {
                versions.old_graphs.push(copy.graph.clone());
                copy.devices_in_place_mut()[at] = device;
                versions.graphs.insert(old_graph, copy.graph.clone());
            }
        }
        let copy = Arc::new(copy);
        versions.parts.insert(old_part, copy.clone());
        *part = copy;
        true
    }
}
