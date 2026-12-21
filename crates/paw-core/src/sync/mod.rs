//! Turns the difference between two project snapshots into engine messages and
//! change events.
//!
//! This is the only place that tells the engine what the project looks like.
//! Edits, undo, loading a project and offline rendering all end up here, so
//! none of them can leave the engine out of step with the model.
//!
//! [`sync`] composes the project graph (`model/project_graph.rs`), then runs the
//! domains of the sync in the order of [`domains::ORDER`]. Each domain owns
//! what it last sent and sends only what changed.
//!
//! - `domains.rs`: the domains, their order, and what they tell each other;
//! - `mapper.rs`: the slots and the caches that more than one domain reads;
//! - `song.rs`, `slots.rs`, `parts.rs`, `mix.rs`, `inputs.rs`,
//!   `latency.rs`, `plans.rs`, `routing.rs`, `schedule.rs`, `removals.rs`:
//!   one domain each; `devices.rs`, `items.rs` and `nests.rs` hold one too;
//! - `audio.rs`: decoded files, shared between clips;
//! - `clips.rs`: clips compiled and sent whole or in parts;
//! - `stacks.rs`: what a clip with a modifier stack plays, kept by key;
//! - `automation.rs`: lanes, VCA faders, and what a lane gives back;
//! - `mirror.rs`: the engine's copy of the project, and what a sync reads
//!   beside it.

mod audio;
mod automation;
mod chains;
mod clips;
mod decode;
mod devices;
mod domains;
mod inputs;
mod items;
mod lane_strips;
mod latency;
mod mapper;
mod mirror;
mod mix;
mod onsets;
mod nests;
mod parts;
mod plans;
mod removals;
mod routing;
mod schedule;
mod slots;
mod song;
mod stacks;
#[cfg(test)]
mod counts;
#[cfg(test)]
mod props;
#[cfg(test)]
mod testing;
#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::sync::Arc;

use paw_engine::{Controller, Msg, ParamInfo, Registry};

pub use self::audio::AudioCache;
pub(crate) use self::audio::{Ask, Correction, PlayedKey};
pub(crate) use self::onsets::{FileOnsets, Sliced};
pub(crate) use self::onsets::measure as measure_onsets;
pub(crate) use self::decode::{Decode, Decoded};
#[cfg(test)]
pub(crate) use self::decode::an_mp3_with_no_length;
pub(crate) use self::automation::is_active;
pub(crate) use self::devices::{TakesClips, install, is_host};
pub use self::mapper::Mapper;
pub use self::mirror::Mirror;
pub(crate) use self::mirror::{SyncTarget, World};
pub(crate) use self::stacks::{Generations, Reading, Results};
pub(crate) use self::mapper::{Follow, Settings};
pub use crate::events::ModelEvent;

use self::domains::{ORDER, Told, Turn};
use crate::events::KernelEvent as E;
use crate::model::nest::Placed;
use crate::model::{Id, Part, Project};

/// What is kept on the main thread for a device the engine is running.
pub struct LiveDevice {
    /// The parameters of this instance, in the order the device numbers them.
    pub params: Arc<Vec<ParamInfo>>,
    /// The main-thread side of the device, for hosted plugins.
    pub controller: Option<Box<dyn Controller>>,
    /// Frames by which the device's output is behind its input.
    pub latency: u32,
    /// Why the device has stopped working, once it has (see
    /// [`Controller::health`]).
    pub stopped: Option<String>,
    /// It keeps files beside its state (an attachment took the plugin): it
    /// answered [`paw_engine::device::FILE_LOAD`] when it was made.
    pub attached: bool,
    /// Whether it takes its part's clips, and what it was given.
    pub(crate) clips: TakesClips,
    /// The states given to it since it was made ([`load_state`](Self::load_state)),
    /// and the number of the last that the session told it took on
    /// (`device.state_applied`). `states_told` is never more than
    /// `states_given`.
    pub(crate) states_given: u64,
    pub(crate) states_told: u64,
    /// When the session reads its state again.
    pub(crate) watch: crate::session::plugin_states::StateWatch,
}

impl LiveDevice {
    /// Give the running device a whole state, as its controller saved it.
    /// The session tells when it took it on (`device.state_applied`).
    pub(crate) fn load_state(&mut self, state: &[u8]) -> anyhow::Result<()> {
        let controller = self
            .controller
            .as_mut()
            .ok_or_else(|| anyhow::anyhow!("the device takes no saved state"))?;
        controller.load_state(state)?;
        self.states_given += 1;
        Ok(())
    }

    /// The number of the last state given that the device took on, once,
    /// when it is newer than the last told: a device takes a state on when
    /// no state is pending in its controller.
    pub(crate) fn take_state_applied(&mut self) -> Option<u64> {
        let pending = self.controller.as_ref().is_some_and(|c| c.state_pending());
        if self.states_told == self.states_given || pending {
            return None;
        }
        self.states_told = self.states_given;
        Some(self.states_told)
    }
}

pub type LiveDevices = std::collections::BTreeMap<Id, LiveDevice>;

pub struct SyncCtx<'a> {
    pub registry: &'a Registry,
    /// The hashes of the files, which name stretched versions.
    pub sources: &'a crate::media::Sources,
    pub audio: &'a mut AudioCache,
    pub live: &'a mut LiveDevices,
    pub sample_rate: f32,
    pub warnings: &'a mut Vec<String>,
    /// The engine being built renders to a file, not to be heard as it plays.
    pub offline: bool,
    /// Wakes the engine from rest: each new device keeps it
    /// ([`Controller::set_waker`](paw_engine::Controller::set_waker)), and
    /// a state given to a device wakes it.
    pub waker: paw_engine::Waker,
    /// Tells the kernel's loop that a plugin asked for a call on the main
    /// thread: each new controller keeps it
    /// ([`Controller::set_bell`](paw_engine::Controller::set_bell)).
    pub bell: paw_engine::Bell,
    /// The schedule time of the turn: a bake asked for waits its settle
    /// from it.
    pub now: crate::clock::ScheduleTime,
    /// The kinds of split, which tell how each split of a chain plays.
    pub kinds: &'a crate::model::chain::SplitKinds,
    /// The kinds of modifier, which run the stack of each clip.
    pub modifiers: &'a crate::model::modifiers::ModKinds,
}

/// Bring the engine from `old` to `new`.
pub fn sync(
    old: &Project,
    new: &Project,
    map: &mut Mapper,
    ctx: &mut SyncCtx,
    send: &mut dyn FnMut(Msg),
    events: &mut Vec<ModelEvent>,
) {
    let before = events.len();
    let Mapper { settings, ledger, domains } = map;
    let composed_before = ledger.graph.is_some();
    let graph = crate::model::project_graph::compose(new, ledger.graph.as_ref());
    // Nest parts play their clips placed in the song (`nests.rs`).
    let placed = Placed::of(new);
    let old_shown: HashMap<Id, Arc<Part>> = ledger.expanded.iter().map(|(id, e)| (*id, e.part.clone())).collect();
    let shown = nests::expand(new, &placed, std::mem::take(&mut ledger.expanded));
    let mut turn = Turn {
        old,
        new,
        graph: &graph,
        shown: &shown,
        old_shown: &old_shown,
        placed: &placed,
        old_parts: old.all_parts().map(|t| (t.id(), t)).collect(),
        composed_before,
        old_devices: old.all_parts().flat_map(|t| t.devices().iter().map(move |d| (d.id, (t.id(), d)))).collect(),
        asked: settings,
        map: ledger,
        ctx,
        send,
        events,
        removals: Vec::new(),
        told: Told::default(),
    };
    for step in ORDER {
        step(domains).reconcile(&mut turn);
    }
    let Turn { send, removals, map: ledger, .. } = turn;
    ledger.compiled.stacks.synced();
    removals.into_iter().for_each(&mut *send);
    ledger.expanded = shown;
    ledger.graph = Some(graph);
    if events.len() > before {
        events.push(E::changed().into());
    }
}
