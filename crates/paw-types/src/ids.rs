//! The ids that a chain names. Each is the number that the files hold, so
//! a file does not change, and each names one kind of thing, so a device id
//! cannot stand where a node of a chain goes.
//!
//! The ids of devices and of the nodes of a chain come from the project's
//! one space of ids: one number names one thing of the project. So a device
//! is also a node of the chain that holds it, and [`NodeId::from`] a
//! [`DeviceId`] is the same number.

use std::fmt;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident;)*) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
            #[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
            #[serde(transparent)]
            pub struct $name(u64);

            impl $name {
                pub const fn new(raw: u64) -> Self {
                    Self(raw)
                }

                /// The number that the files hold.
                pub const fn get(self) -> u64 {
                    self.0
                }
            }

            impl From<u64> for $name {
                fn from(raw: u64) -> Self {
                    Self(raw)
                }
            }

            impl fmt::Display for $name {
                fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                    self.0.fmt(f)
                }
            }
        )*
    };
}

ids! {
    /// A device of a part.
    DeviceId;
    /// A node of a chain: a split, a branch, a macro, or a device in its
    /// place.
    NodeId;
}

impl From<DeviceId> for NodeId {
    /// A device in its place in a chain.
    fn from(device: DeviceId) -> Self {
        Self(device.0)
    }
}

impl From<NodeId> for DeviceId {
    /// The device of a node that is a device. The number is the same; the
    /// chain says whether the node is one.
    fn from(node: NodeId) -> Self {
        Self(node.0)
    }
}

/// The key of a parameter of a device, as its schema names it (`gain`,
/// `ratio`).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "schemars", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct ParamKey(Arc<str>);

impl ParamKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for ParamKey {
    fn from(key: &str) -> Self {
        Self(key.into())
    }
}

impl From<String> for ParamKey {
    fn from(key: String) -> Self {
        Self(key.into())
    }
}

impl fmt::Display for ParamKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}
