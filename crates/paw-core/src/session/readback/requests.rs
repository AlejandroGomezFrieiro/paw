//! The requests to plugins whose new state the session waits for, and the
//! rules of one look at them. The glue in `session/readback.rs` gives each
//! look the count of blocks, the `loaded` id of each device in the project
//! and the live devices, and keeps the states that a look finds.

use std::collections::{BTreeMap, HashSet};

use paw_engine::device::BUSY;

use crate::model::Id;
use crate::sync::{LiveDevice, LiveDevices};

/// How long a plugin may show no new state after a request, in seconds of
/// its blocks while no thread of its own works: then the request changed
/// nothing.
const IDLE_SECONDS: u64 = 1;
/// How long a read back lasts at most, in seconds of blocks, also while a
/// thread of the plugin works: a thread that never rests (an editor that
/// draws, a worker that polls) does not keep the wait open for ever.
pub(in crate::session) const MOST_SECONDS: u64 = 30;

/// A request to a plugin that it takes on later: a call or one of its own
/// presets.
#[derive(Clone, Debug)]
pub(crate) struct Request {
    pub method: String,
    pub data: Vec<u8>,
}

/// The engine's count of blocks now, and the blocks of one second.
#[derive(Clone, Copy)]
pub(in crate::session) struct Blocks {
    pub now: u64,
    pub second: u64,
}

/// A request whose new state the session waits for.
struct Readback {
    /// What the plugin held before the request.
    before: Option<Vec<u8>>,
    request: Request,
    /// The device's `loaded` id in the step of the load: no other load of
    /// the session has it. An undo, a redo or another load changes the
    /// project's id: the plugin then holds another step's state.
    loaded: u32,
    /// The engine's count of blocks at the last look.
    seen: u64,
    /// The blocks that ran while no thread of the plugin worked.
    idle: u64,
    /// All the blocks that ran since the request.
    ran: u64,
    /// The blocks of one second.
    second: u64,
}

/// A new state that a plugin holds after the request of a load: the glue
/// keeps it in each step of the load.
pub(in crate::session) struct Found {
    pub id: Id,
    /// The `loaded` id of the load.
    pub loaded: u32,
    /// What the plugin held before the request.
    pub before: Option<Vec<u8>>,
    pub state: Vec<u8>,
}

/// What one look at a read back found.
enum Look {
    /// No block ran since the last look, or the plugin still works.
    Wait,
    /// The plugin holds a new state: keep it.
    Changed(Vec<u8>),
    /// The undo tree left the step of the load.
    Left,
    /// The device is gone, or the request changed nothing.
    Drop,
}

/// The requests whose new state is not read back yet, by device.
#[derive(Default)]
pub(in crate::session) struct Readbacks {
    /// The requests that the session looks at.
    active: BTreeMap<Id, Readback>,
    /// The requests whose step was left (an undo) before the plugin showed
    /// the new state. When the undo tree comes back to that step (a redo),
    /// the session asks the plugin again.
    left: BTreeMap<Id, Readback>,
    /// The devices that do not know the call [`BUSY`].
    no_busy: HashSet<Id>,
    /// The last load id given ([`Readbacks::next_load_id`]).
    last_load: u32,
}

impl Readbacks {
    /// The devices that owe the session their new state.
    pub(in crate::session) fn len(&self) -> usize {
        self.active.len()
    }

    /// Wait for the state of device `id` after `request`, which it takes
    /// on later: `before` is what it held before the request, and `loaded`
    /// the device's `loaded` id in the step of the load.
    pub(in crate::session) fn wait(&mut self, id: Id, before: Option<Vec<u8>>, request: Request, loaded: u32, blocks: Blocks) {
        self.left.remove(&id);
        let readback = Readback { before, request, loaded, seen: blocks.now, idle: 0, ran: 0, second: blocks.second };
        self.active.insert(id, readback);
    }

    /// An id for a new load that no other load of this session has, also
    /// on another branch of the undo tree: `held` is the largest id that a
    /// copy of the project holds for the device.
    pub(in crate::session) fn next_load_id(&mut self, held: u32) -> u32 {
        self.last_load = self.last_load.max(held).wrapping_add(1);
        self.last_load
    }

    /// Stop each read back of device `id`: a new load replaces it.
    pub(in crate::session) fn forget(&mut self, id: Id) {
        self.active.remove(&id);
        self.left.remove(&id);
    }

    /// Look at each read back once: give each new state that a plugin holds
    /// now, and set aside each request whose step the undo tree left.
    /// `loaded` gives the `loaded` id of a device in the project.
    pub(in crate::session) fn look(&mut self, blocks: u64, loaded: impl Fn(Id) -> Option<u32>, live: &mut LiveDevices) -> Vec<Found> {
        let ids: Vec<Id> = self.active.keys().copied().collect();
        let mut found = Vec::new();
        for id in ids {
            let look = match (self.active.get_mut(&id), loaded(id), live.get_mut(&id)) {
                (Some(readback), Some(loaded), Some(device)) => readback.look(loaded, blocks, device),
                _ => Look::Drop,
            };
            match look {
                Look::Wait => {}
                Look::Changed(state) => {
                    if let Some(readback) = self.active.remove(&id) {
                        found.push(Found { id, loaded: readback.loaded, before: readback.before, state });
                    }
                }
                Look::Left => {
                    if let Some(readback) = self.active.remove(&id) {
                        self.left.insert(id, readback);
                    }
                }
                Look::Drop => {
                    self.active.remove(&id);
                }
            }
        }
        found
    }

    /// Ask each plugin again for a request whose step the undo tree came
    /// back to, once the engine holds that step's state: `loaded` gives the
    /// `loaded` id of a device in the project, and `synced` in the engine's
    /// copy. A request that the plugin takes waits again from `blocks`.
    pub(in crate::session) fn ask_again(
        &mut self,
        loaded: impl Fn(Id) -> Option<u32>,
        synced: impl Fn(Id) -> Option<u32>,
        live: &mut LiveDevices,
        blocks: impl Fn() -> Blocks,
    ) {
        let ids: Vec<Id> = self.left.keys().copied().collect();
        for id in ids {
            let Some(now) = loaded(id) else {
                self.left.remove(&id);
                continue;
            };
            if self.left.get(&id).is_none_or(|r| now != r.loaded || synced(id) != Some(r.loaded)) {
                continue;
            }
            let Some(readback) = self.left.remove(&id) else { continue };
            let Some(controller) = live
                .get_mut(&id)
                .filter(|live| live.stopped.is_none())
                .and_then(|live| live.controller.as_mut())
            else {
                continue;
            };
            if controller.call(&readback.request.method, &readback.request.data).is_err() {
                continue;
            }
            self.wait(id, readback.before, readback.request, now, blocks());
        }
    }

    /// The live plugins that work on something that they show in a later
    /// block: see [`works`].
    pub(in crate::session) fn busy(&mut self, live: &mut LiveDevices) -> usize {
        live.iter_mut().map(|(id, device)| works(*id, device, &mut self.no_busy)).filter(|&busy| busy).count()
    }
}

impl Readback {
    fn look(&mut self, loaded: u32, blocks: u64, live: &mut LiveDevice) -> Look {
        let Some(controller) = live.controller.as_mut().filter(|_| live.stopped.is_none()) else {
            return Look::Drop;
        };
        if loaded != self.loaded {
            return Look::Left;
        }
        if blocks == self.seen {
            return Look::Wait;
        }
        let ran = blocks.saturating_sub(self.seen);
        self.seen = blocks;
        self.ran += ran;
        let busy = controller.threads_working() == Some(true);
        let state = match controller.save_state() {
            Ok(state) => state,
            Err(_) => return Look::Drop,
        };
        if state != self.before {
            return state.map_or(Look::Drop, Look::Changed);
        }
        // The plugin's own threads work on what the request started: those
        // blocks count only against the larger limit.
        if !busy {
            self.idle += ran;
        }
        let over = self.idle >= IDLE_SECONDS * self.second || self.ran >= MOST_SECONDS * self.second;
        if over { Look::Drop } else { Look::Wait }
    }
}

/// Whether a live plugin works on something that it shows in a later
/// block: a thread of its own works now, or an attachment says that its
/// plugin works ([`BUSY`]). A device that does not know [`BUSY`] is put in
/// `no_busy`, and not asked again.
pub(in crate::session) fn works(id: Id, live: &mut LiveDevice, no_busy: &mut HashSet<Id>) -> bool {
    let attached = live.attached;
    let Some(controller) = live.controller.as_mut().filter(|_| live.stopped.is_none()) else {
        return false;
    };
    if controller.threads_working() == Some(true) {
        return true;
    }
    if !attached || no_busy.contains(&id) {
        return false;
    }
    match controller.call(BUSY, &[]) {
        Ok(answer) => answer == b"1",
        Err(_) => {
            no_busy.insert(id);
            false
        }
    }
}
