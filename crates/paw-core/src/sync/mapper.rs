//! Which engine slot each node and device lives in, what the engine holds
//! of each part, and what each domain of the sync last sent.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use paw_engine::device::LoadFailure;
use paw_engine::{DeviceSlot, MAX_DEVICES, MAX_SLOTS, MidiEv, PartSlot};

use super::clips::{Compiled, Pieces};
use crate::model::project_graph::ProjectGraph;
use super::domains::Domains;
use crate::model::freeze::Played;
use crate::model::ids::NodeId;
use crate::model::{Clip, Id, Lane};

/// A clip off the timeline as compiled for the engine.
pub(super) struct CueEvents {
    pub clip: Arc<Clip>,
    pub events: Arc<[MidiEv]>,
    /// The stack of the lane of the clip when it was compiled.
    pub lane: crate::model::Stack,
}

/// What the engine was told, kept between two syncs: the shared slots and
/// caches ([`Ledger`]), the record of each domain ([`Domains`]), and what
/// the session sets beside the project ([`Settings`]).
pub struct Mapper {
    pub(super) settings: Settings,
    pub(super) ledger: Ledger,
    pub(super) domains: Domains,
}

/// What the session sets beside the project, that the domains of the sync
/// read. The settings stay when the engine starts again
/// ([`Mirror::restart`](super::Mirror::restart)), and an offline render
/// starts with none of them.
#[derive(Default)]
pub(crate) struct Settings {
    /// Parts the session plays from a file for now, as if they were
    /// frozen, without the project saying so (see [`crate::model::freeze`]).
    pub held_files: HashMap<Id, PathBuf>,
    /// When set, only these parts are heard, with what they pass through,
    /// as if they were soloed. The project does not change.
    pub audible: Option<HashSet<Id>>,
    /// The part that plays MIDI input as if it were monitored, without
    /// the project saying so.
    pub follow: Follow,
    /// The parts whose chain measures its loudness: someone watches it.
    pub measured: HashSet<Id>,
}

/// The slots and the caches that more than one domain of the sync reads.
pub(crate) struct Ledger {
    /// The slot of each strip, bus and master node of the composed graph.
    pub(super) slots: HashMap<NodeId, PartSlot>,
    /// The slot of the head of each part that has one: the same slots as
    /// `slots`, by part.
    pub(super) parts: HashMap<Id, PartSlot>,
    pub(super) devices: HashMap<Id, DeviceSlot>,
    pub(super) free_parts: Vec<PartSlot>,
    pub(super) free_devices: Vec<DeviceSlot>,
    next_part: u32,
    next_device: u32,
    /// The project graph of the last sync: compose keeps what did not
    /// change since.
    pub(super) graph: Option<ProjectGraph>,
    /// The latency in frames of the chain of each part, as last compiled.
    pub(super) chain_latency: HashMap<Id, u32>,
    /// The devices of each part that hear a tap of its tree.
    pub(super) tapped: HashMap<Id, Vec<Id>>,
    /// What the engine was sent of each part's clips, one piece for each
    /// (see [`Pieces`]), so that an edit compiles and sends only the clips
    /// it changed. Parts whose clips are sent as one list have none.
    pub(super) pieces: HashMap<Id, Pieces>,
    /// The events of every MIDI clip sent, by what they are compiled from:
    /// copies of a clip anywhere share them (see [`Compiled`]).
    pub(super) compiled: Compiled,
    /// Make devices whose factories can ([`DeviceFactory::starts_apart`])
    /// without waiting for them: each gets a stand-in, and its id is put
    /// in [`deferred`](Self::deferred) for the session to make it.
    ///
    /// [`DeviceFactory::starts_apart`]: paw_engine::DeviceFactory::starts_apart
    pub(super) defer: bool,
    /// Devices given a stand-in since the session last looked.
    pub(super) deferred: Vec<Id>,
    /// Devices whose plugin could not be made, given a stand-in since the
    /// session last looked, with why.
    pub(super) failed: Vec<(Id, LoadFailure)>,
    /// What the engine was last told to play of each part that is not live.
    pub(super) played: HashMap<Id, Played>,
    /// The clip in each of a part's cue rows in the engine, so that a
    /// clip keeps its row (and goes on playing) while others come and go.
    pub(super) cue_rows: HashMap<Id, Vec<Option<Id>>>,
    /// Each part's MIDI clips off the timeline as engine events, so that
    /// a change of one compiles only that one.
    pub(super) cue_events: HashMap<Id, HashMap<Id, CueEvents>>,
    /// For each state lane the engine has, by the lane's id: which of its
    /// states need the main thread (a whole saved state, or a request the
    /// device could not prepare for its audio side). The session loads
    /// those as the song plays, and a render stops on their points.
    pub(super) state_main: HashMap<Id, Vec<bool>>,
    /// The nest parts as last sent: their clips placed in the song for
    /// each place of their nest (see `nests.rs`).
    pub(super) expanded: super::nests::ExpandedParts,
    /// The parts whose fader the engine must be told again: a lane that
    /// moved it stopped.
    pub(super) remix: Vec<Id>,
    /// The parts with a device that reads whole clips that was made apart
    /// from the sync, and is not given its clips yet.
    pub(super) deliver: HashSet<Id>,
    /// The parts with a device that was made apart from the sync: the
    /// lanes of its parameters were left out while it had no parameters,
    /// and are built again at the next sync.
    pub(super) relane: HashSet<Id>,
}

/// The part that plays MIDI input as if it were monitored, without the
/// project saying so.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Follow {
    /// The selected part, while no part is armed
    /// (`paw.opt.midi_follows_selection`).
    pub selected: Option<Id>,
    /// A part that plays it also while another part is armed, in place
    /// of `selected`: the part of the clip that step input enters into.
    pub always: Option<Id>,
}

impl Follow {
    /// The part that plays MIDI input now, if any.
    pub(crate) fn part(&self, any_armed: bool) -> Option<Id> {
        self.always.or(self.selected.filter(|_| !any_armed))
    }
}

impl Default for Mapper {
    fn default() -> Self {
        Self::new()
    }
}

impl Mapper {
    pub fn new() -> Self {
        Self::with_settings(Settings::default())
    }

    /// A new mapper that keeps `settings`, for a new engine.
    pub(super) fn with_settings(settings: Settings) -> Self {
        Self { settings, ledger: Ledger::new(), domains: Domains::default() }
    }

    /// A new mapper for an offline render, with the kept results of the
    /// stacks of `live`: an entry of a kind of an extension renders the
    /// result of its last run, as it plays.
    pub(crate) fn rendering(live: &Mapper) -> Self {
        let mut map = Self::new();
        map.ledger.compiled.stacks = live.ledger.compiled.stacks.kept_only();
        map
    }

    /// The results of the modifier stacks, with the jobs that wait.
    pub(crate) fn stacks(&self) -> &super::Results {
        &self.ledger.compiled.stacks
    }

    pub(super) fn stacks_mut(&mut self) -> &mut super::Results {
        &mut self.ledger.compiled.stacks
    }

    /// What the session sets beside the project.
    pub(crate) fn settings(&self) -> &Settings {
        &self.settings
    }

    /// The slot of the head of part `part`, when the engine has one.
    pub(crate) fn part_slot(&self, part: Id) -> Option<PartSlot> {
        self.ledger.parts.get(&part).copied()
    }

    /// Whether the part `part` is silent in the mix of the last sync: its
    /// fader is muted, by itself or by a VCA, or a solo elsewhere leaves it
    /// quiet. A part with no fader of its own is not silent.
    pub(crate) fn silent(&self, part: Id) -> bool {
        let Some(graph) = &self.ledger.graph else { return false };
        graph.slot_head(part).and_then(|node| graph.mix().get(&node)).is_some_and(|mix| mix.mute || mix.quiet)
    }

    /// Whether the fader of part `part` is muted in the mix of the last
    /// sync, by itself or by a VCA.
    pub(crate) fn muted(&self, part: Id) -> bool {
        let Some(graph) = &self.ledger.graph else { return false };
        graph.slot_head(part).and_then(|node| graph.mix().get(&node)).is_some_and(|mix| mix.mute)
    }

    /// Whether part `part` plays a file in place of its clips and its
    /// devices, or rests for the file of another part: it is frozen, held
    /// from a file, or in a frozen group.
    pub(crate) fn plays_a_file(&self, part: Id) -> bool {
        self.ledger.played.contains_key(&part)
    }

    /// The slot of node `node`: a head, a lane strip, a bus or a master.
    pub(crate) fn node_slot(&self, node: NodeId) -> Option<PartSlot> {
        self.ledger.slots.get(&node).copied()
    }

    /// The slot of the head of each part that has one.
    pub(crate) fn part_slots(&self) -> &HashMap<Id, PartSlot> {
        &self.ledger.parts
    }

    /// The latency in frames of the chain of part `part`, as last compiled.
    pub(crate) fn chain_latency(&self, part: Id) -> Option<u32> {
        self.ledger.chain_latency.get(&part).copied()
    }

    /// The slot of each device the engine runs.
    pub(crate) fn device_slots(&self) -> &HashMap<Id, DeviceSlot> {
        &self.ledger.devices
    }

    /// Frames by which the output is behind the transport, as last
    /// scheduled.
    pub fn latency(&self) -> u32 {
        self.domains.schedule.latency()
    }

    /// Make devices apart from the sync from now on, or stop (see
    /// [`Ledger::defer`]).
    pub(super) fn set_defer(&mut self, on: bool) {
        self.ledger.defer = on;
    }

    /// The devices given a stand-in since the last call.
    pub(super) fn take_deferred(&mut self) -> Vec<Id> {
        std::mem::take(&mut self.ledger.deferred)
    }

    /// The devices that could not be made since the last call, with why.
    pub(super) fn take_failed(&mut self) -> Vec<(Id, LoadFailure)> {
        std::mem::take(&mut self.ledger.failed)
    }

    /// Which states of each state lane need the main thread, by the id of
    /// the lane (see [`Ledger::state_main`]).
    pub(crate) fn state_main(&self) -> &HashMap<Id, Vec<bool>> {
        &self.ledger.state_main
    }

    /// Lane `lane` of part `part` as the engine plays it, in beats of the
    /// song: at each place of its nest for a part of a nest, else as it is.
    pub(crate) fn played_lane<'a>(&'a self, part: Id, lane: &'a Arc<Lane>) -> &'a Arc<Lane> {
        let shown = self.ledger.expanded.get(&part);
        shown.and_then(|e| e.part.curve_lanes().find(|l| l.id == lane.id)).unwrap_or(lane)
    }

    /// Give the devices of part `part` that read whole clips the clips of
    /// the part at the next sync, and build its lanes again: one was made
    /// apart from the sync.
    pub(super) fn deliver_clips_to(&mut self, part: Id) {
        self.ledger.deliver.insert(part);
        self.ledger.relane.insert(part);
    }

    /// The peak `(left, right)` of the split or branch `node` of the chain
    /// of `part`, as the engine measured it last.
    pub fn chain_peak(&self, part: Id, node: u64) -> Option<(f32, f32)> {
        self.domains.plans.meters(part)?.peak(node)
    }

    /// The loudness of the node `node` of the chain of `part` (or of its
    /// input or output, by the tags of `paw_engine::plan`), as the engine
    /// measured it last.
    pub fn chain_loudness(&self, part: Id, node: u64) -> Option<f32> {
        self.domains.plans.meters(part)?.loudness(node)
    }

    /// Measure the loudness of the chain of `part` and of its devices, or
    /// stop. The plans compiled later for it measure as it says.
    pub(super) fn measure_loudness(&mut self, part: Id, on: bool) {
        if on {
            self.settings.measured.insert(part);
        } else {
            self.settings.measured.remove(&part);
        }
        if let Some(meters) = self.domains.plans.meters(part) {
            meters.measure_loudness(on);
        }
    }

    /// The seconds of sound behind the loudness of the chain of `part`.
    pub fn chain_loudness_seconds(&self, part: Id) -> f32 {
        self.domains.plans.meters(part).map_or(0.0, |m| m.loudness_seconds())
    }

    /// Forget what the engine was told to play of each part that plays one
    /// of `files` (frozen, or held from a file), so that the next sync
    /// builds its clips again from the file as it is now.
    pub(super) fn replay_files(&mut self, files: &[PathBuf]) {
        self.ledger.played.retain(|_, played| !matches!(played, Played::Frozen(file) if files.contains(file)));
    }

    /// The engine's row of a clip off the timeline, if the engine has it.
    pub(crate) fn cue_row(&self, part: Id, clip: Id) -> Option<u32> {
        let rows = self.ledger.cue_rows.get(&part)?;
        rows.iter().position(|c| *c == Some(clip)).map(|r| r as u32)
    }

    /// The clip in a part's cue row in the engine.
    pub(crate) fn cue_clip(&self, part: Id, row: u32) -> Option<Id> {
        *self.ledger.cue_rows.get(&part)?.get(row as usize)?
    }
}

impl Ledger {
    fn new() -> Self {
        Self {
            slots: HashMap::new(),
            parts: HashMap::new(),
            devices: HashMap::new(),
            free_parts: Vec::new(),
            free_devices: Vec::new(),
            next_part: PartSlot::MASTER.0 + 1,
            next_device: 0,
            graph: None,
            chain_latency: HashMap::new(),
            tapped: HashMap::new(),
            pieces: HashMap::new(),
            compiled: Compiled::default(),
            defer: false,
            deferred: Vec::new(),
            failed: Vec::new(),
            played: HashMap::new(),
            cue_rows: HashMap::new(),
            cue_events: HashMap::new(),
            state_main: HashMap::new(),
            expanded: HashMap::new(),
            remix: Vec::new(),
            deliver: HashSet::new(),
            relane: HashSet::new(),
        }
    }

    pub(super) fn alloc_part(&mut self) -> Option<PartSlot> {
        self.free_parts.pop().or_else(|| {
            let slot = PartSlot(self.next_part);
            (slot.index() < MAX_SLOTS).then(|| {
                self.next_part += 1;
                slot
            })
        })
    }

    pub(super) fn alloc_device(&mut self) -> Option<DeviceSlot> {
        self.free_devices.pop().or_else(|| {
            let slot = DeviceSlot(self.next_device);
            (slot.index() < MAX_DEVICES).then(|| {
                self.next_device += 1;
                slot
            })
        })
    }

    /// Forget a device the engine no longer runs, giving its slot back
    /// after `removals` are sent.
    pub(super) fn free_device(&mut self, id: Id, removals: &mut Vec<paw_engine::Msg>) {
        if let Some(slot) = self.devices.remove(&id) {
            removals.push(paw_engine::Msg::RemoveDevice { slot });
            self.free_devices.push(slot);
        }
    }
}
