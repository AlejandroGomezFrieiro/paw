//! The chain of the model: the tree of `paw_types::chain`, whose splits
//! can follow a rack definition ([`RackLink`]), and its edits.
//!
//! The tree, its checks and the table of the kinds of split are of
//! `paw-types`, so that the engine compiles the same tree
//! (`paw_engine::plan::compile`). The sync gives the engine the slots of
//! the devices (`sync/chains.rs`).
//!
//! Each edit is a pure function in `chain/edit.rs`: it takes a chain and
//! gives a new one, or a [`ChainError`].

use std::collections::BTreeMap;

use paw_types::chain;
pub use paw_types::chain::{
    BuiltinModulator, BuiltinSplit, ChainError, Fields, KindSpec, Link, MAX_BRANCHES, Macro, Modulator, ModulatorKind,
    SplitImpl, SplitKind, SplitKinds, SplitLink, Tap, Zone, default_crossovers,
};

use super::DeviceInst;
use super::ids::NodeId;
use super::linked::Linked;
use super::racks::RackDef;

pub mod edit;

#[cfg(test)]
pub(crate) mod props;

/// What an apply of a chain text changes: the new chain, the devices it
/// adds, the new values of the devices that stay, and each change in
/// words.
pub(crate) struct Plan {
    pub chain: Chain,
    pub added: Vec<DeviceInst>,
    pub params: Vec<(u64, BTreeMap<String, f64>)>,
    pub changes: Vec<String>,
}

/// The link of a split of the model: the rack definition it follows.
pub type RackLink = Linked<RackDef>;

/// A chain of the model.
pub type Chain = chain::Chain<RackLink>;
/// A split of the model, which can follow a rack definition.
pub type Split = chain::Split<RackLink>;
/// A branch of the model.
pub type Branch = chain::Branch<RackLink>;
/// A node of the model.
pub type Node = chain::Node<RackLink>;

/// The ids of an instance of a rack: each id of the definition that it
/// stands for, and the id that stands for it.
impl SplitLink for RackLink {
    fn each_id(&self, f: &mut dyn FnMut(NodeId)) {
        for id in self.overrides.ids.values() {
            f(*id);
        }
    }

    fn map_ids(&mut self, f: &mut dyn FnMut(NodeId) -> NodeId) {
        for id in self.overrides.ids.values_mut() {
            *id = f(*id);
        }
    }
}
