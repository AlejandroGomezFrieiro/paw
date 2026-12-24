//! The kinds of device that the session can make, and the devices that
//! the engine runs.

use paw_engine::Registry;

use super::statelanes;
use crate::sync::LiveDevices;

/// The kinds of device, and the parameters, controllers and states of the
/// devices that the engine runs.
pub(crate) struct DeviceHost {
    /// The kinds of device that the session can make.
    pub(crate) registry: Registry,
    /// Parameters and controllers of the devices the engine is running.
    pub(super) live: LiveDevices,
    /// The state each state lane last gave its device from the main
    /// thread: see `session/statelanes.rs`.
    pub(super) state_given: statelanes::Given,
    /// The count of changes of the project when it took the states of all
    /// plugins last.
    pub(super) states_at: Option<u64>,
}

impl DeviceHost {
    pub(super) fn new(registry: Registry) -> Self {
        Self { registry, live: LiveDevices::new(), state_given: statelanes::Given::default(), states_at: None }
    }
}
