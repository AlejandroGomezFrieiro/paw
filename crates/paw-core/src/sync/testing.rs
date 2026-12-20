//! What the tests of the sync share: the context of a sync on the main
//! thread, made once and lent to each sync.

use paw_engine::{Msg, Registry};

use super::{AudioCache, LiveDevices, Mapper, SyncCtx, sync};
use crate::model::Project;
use crate::model::chain::SplitKinds;
use crate::model::modifiers::{ModKinds, builtin_kinds};

/// The registry, the sound files, the live devices and the kinds that a
/// sync reads, for a render (`offline`) unless a test says otherwise.
pub(super) struct Syncs {
    pub registry: Registry,
    pub sources: crate::media::Sources,
    pub audio: AudioCache,
    pub live: LiveDevices,
    pub warnings: Vec<String>,
    pub splits: SplitKinds,
    pub modifiers: ModKinds,
    pub offline: bool,
}

impl Default for Syncs {
    fn default() -> Self {
        Self {
            registry: Registry::with_builtins(),
            sources: crate::media::Sources::default(),
            audio: AudioCache::default(),
            live: LiveDevices::new(),
            warnings: Vec::new(),
            splits: SplitKinds::builtin(),
            modifiers: builtin_kinds(),
            offline: true,
        }
    }
}

impl Syncs {
    /// Bring `map` from `old` to `new`, and give each message to `sent`.
    pub(super) fn sync(&mut self, old: &Project, new: &Project, map: &mut Mapper, sent: &mut dyn FnMut(Msg)) {
        let mut ctx = SyncCtx {
            registry: &self.registry,
            sources: &self.sources,
            audio: &mut self.audio,
            live: &mut self.live,
            sample_rate: 48000.0,
            warnings: &mut self.warnings,
            offline: self.offline,
            waker: paw_engine::Waker::default(),
            bell: paw_engine::Bell::none(),
            now: crate::clock::ScheduleTime::ZERO,
            kinds: &self.splits,
            modifiers: &self.modifiers,
        };
        sync(old, new, map, &mut ctx, sent, &mut Vec::new());
    }

    /// Put the device `id` of `project`, made apart from the sync, in place
    /// of its stand-in, as the session does when its load ends.
    pub(super) fn install(&mut self, project: &Project, id: crate::model::Id, map: &Mapper, sent: &mut dyn FnMut(Msg)) {
        let device = project.device(id).expect("the device is in the project").clone();
        let slot = *map.device_slots().get(&id).expect("the device has a slot");
        let instance = self.registry.get(&device.kind).expect("its factory").create(48000.0, paw_engine::MAX_BLOCK).expect("it is made");
        let mut ctx = SyncCtx {
            registry: &self.registry,
            sources: &self.sources,
            audio: &mut self.audio,
            live: &mut self.live,
            sample_rate: 48000.0,
            warnings: &mut self.warnings,
            offline: self.offline,
            waker: paw_engine::Waker::default(),
            bell: paw_engine::Bell::none(),
            now: crate::clock::ScheduleTime::ZERO,
            kinds: &self.splits,
            modifiers: &self.modifiers,
        };
        super::devices::install(&device, instance, slot, &mut ctx, sent);
    }

    /// A new mapper brought through each of `states` in turn from an empty
    /// project. `each` gets the mapper after each sync and what it sent.
    pub(super) fn through(&mut self, states: &[&Project], mut each: impl FnMut(&Mapper, Vec<Msg>)) -> Mapper {
        let mut map = Mapper::new();
        let empty = Project::default();
        let mut old = &empty;
        for state in states {
            let mut sent = Vec::new();
            self.sync(old, state, &mut map, &mut |msg| sent.push(msg));
            each(&map, sent);
            old = state;
        }
        map
    }
}
