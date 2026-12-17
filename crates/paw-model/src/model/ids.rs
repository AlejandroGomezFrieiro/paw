//! Typed ids of the model. Each is the number that the files hold, so a
//! file does not change, and each names one kind of thing, so a device id
//! cannot stand where a definition goes.
//!
//! The ids of parts, devices and the nodes of a chain come from the
//! project's one space of ids: one number names one thing of the project.
//! The ids that a chain names ([`DeviceId`], [`NodeId`], [`ParamKey`]) are
//! of `paw-types`, so that the engine reads the same chain.

use std::fmt;
use std::marker::PhantomData;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub use paw_types::ids::{DeviceId, NodeId, ParamKey};

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident;)*) => {
        $(
            $(#[$doc])*
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, schemars::JsonSchema)]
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
    /// A part: the owner of a chain.
    PartId;
    /// A clip lane of a part.
    LaneId;
    /// A take of a clip lane.
    TakeId;
}

macro_rules! walked {
    ($($name:ident),*) => {
        $(
            impl $name {
                /// The number, for the walk of the ids (`model/walk.rs`).
                pub(crate) const fn raw(&self) -> &u64 {
                    &self.0
                }

                /// The number to change, for the walk of the ids.
                pub(crate) const fn raw_mut(&mut self) -> &mut u64 {
                    &mut self.0
                }
            }
        )*
    };
}

walked!(LaneId, TakeId);

/// The id of a linked definition of the kind `D` (a rack definition).
pub struct DefId<D> {
    raw: u64,
    def: PhantomData<fn() -> D>,
}

impl<D> DefId<D> {
    pub const fn new(raw: u64) -> Self {
        Self { raw, def: PhantomData }
    }

    /// The number that the files hold.
    pub const fn get(self) -> u64 {
        self.raw
    }

    /// The number, for the walk of the ids (`model/walk.rs`).
    pub(crate) const fn raw(&self) -> &u64 {
        &self.raw
    }

    /// The number to change, for the walk of the ids.
    pub(crate) const fn raw_mut(&mut self) -> &mut u64 {
        &mut self.raw
    }
}

// By hand: a derive would ask `D` for each trait, and the id holds no `D`.
impl<D> Clone for DefId<D> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<D> Copy for DefId<D> {}

impl<D> PartialEq for DefId<D> {
    fn eq(&self, other: &Self) -> bool {
        self.raw == other.raw
    }
}

impl<D> Eq for DefId<D> {}

impl<D> PartialOrd for DefId<D> {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl<D> Ord for DefId<D> {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.raw.cmp(&other.raw)
    }
}

impl<D> std::hash::Hash for DefId<D> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.raw.hash(state);
    }
}

impl<D> fmt::Debug for DefId<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "DefId({})", self.raw)
    }
}

impl<D> fmt::Display for DefId<D> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.raw.fmt(f)
    }
}

/// The id is a number in the files and in Lua.
impl<D> schemars::JsonSchema for DefId<D> {
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        "DefId".into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        <u64 as schemars::JsonSchema>::json_schema(generator)
    }
}

impl<D> Serialize for DefId<D> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u64(self.raw)
    }
}

impl<'de, D> Deserialize<'de> for DefId<D> {
    fn deserialize<De: Deserializer<'de>>(deserializer: De) -> Result<Self, De::Error> {
        u64::deserialize(deserializer).map(Self::new)
    }
}
