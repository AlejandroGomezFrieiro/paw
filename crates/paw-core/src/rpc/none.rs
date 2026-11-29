//! The connections of a build without a control socket: there are none.

use serde_json::Value;

use super::ClientId;

/// The open connections: none, in a build without the feature `native`.
#[derive(Clone, Default)]
pub struct Clients {}

impl Clients {
    /// Queue a line for a connection: false, as no connection is open.
    pub fn send(&self, _id: ClientId, _line: String) -> bool {
        false
    }

    /// Push an event to a connection: false, as no connection is open.
    pub fn push(&self, _id: ClientId, _event: &str, _payload: &Value) -> bool {
        false
    }

    /// The connections that are open: none.
    pub fn ids(&self) -> Vec<ClientId> {
        Vec::new()
    }
}
