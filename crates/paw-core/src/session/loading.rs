//! Plugins made apart from the session's main loop.
//!
//! Making a plugin in its helper can take seconds, or hang (a Windows
//! plugin under Wine waiting on a dead network mount). With loading apart
//! on, a device whose factory can do so ([`DeviceFactory::starts_apart`])
//! is given a stand-in in the engine at once (an instrument silent, an
//! effect passing the sound through) and is made while the program carries
//! on: a few at a time, each with its saved state loaded, and put in place
//! of its stand-in when it is ready (`device.ready`). One that fails or
//! takes too long stays a stand-in, stopped, with the reason
//! (`device.stopped`), and keeps its saved state for the next try.
//!
//! [`DeviceFactory::starts_apart`]: paw_engine::DeviceFactory::starts_apart
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use crate::session::deadline::Deadline;
use crate::events::{DeviceReady, DeviceTrouble, Item, KernelEvent as E, LoadsDropped};
use std::collections::BTreeMap;
use std::time::Duration;

use anyhow::Result;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use paw_engine::MAX_BLOCK;
use paw_engine::Bell;
use paw_engine::device::{LoadCause, LoadFailure, Spawner, StartTest, Starting};

use super::Session;
use crate::doorbell::Woken;
use crate::jobs::Jobs;
use crate::model::Id;
use crate::sync::install;

mod load_test;
mod need;
use load_test::LoadTest;

/// How many plugins are made at the same time, until a profile of the
/// machine sets it.
const AT_ONCE: usize = 4;

/// Longer than any plugin is let take to be made and load its state: the
/// helper's own limits end it before this.
const LONGEST: Duration = Duration::from_secs(120);

pub(super) enum Load {
    /// Waiting for its turn.
    Queued,
    Starting(Box<dyn Starting>),
    /// It could not be made: the cause and the words.
    Failed(LoadFailure),
}

pub(super) struct Loads {
    /// Whether devices are made apart (see [`Session::set_load_apart`]).
    pub on: bool,
    /// How many devices are made at the same time.
    at_once: usize,
    /// The part under the cursor of the instance: its instruments load
    /// before the instruments of other parts.
    cursor_part: Option<Id>,
    /// By id, which is also the order they were added in.
    pub devices: BTreeMap<Id, Load>,
    /// What tests asked of devices that load, by id. An entry goes with
    /// the load: a device made again starts with none.
    tests: BTreeMap<Id, LoadTest>,
}

impl Default for Loads {
    fn default() -> Self {
        Self {
            on: false,
            at_once: AT_ONCE,
            cursor_part: None,
            devices: BTreeMap::new(),
            tests: BTreeMap::new(),
        }
    }
}

impl Loads {
    /// Whether the device is waiting or being made.
    pub(super) fn loading(&self, id: Id) -> bool {
        matches!(
            self.devices.get(&id),
            Some(Load::Queued | Load::Starting(_))
        )
    }

    /// Whether a test holds the device back (`sandbox.hold`).
    pub(super) fn held(&self, id: Id) -> bool {
        self.tests.get(&id).is_some_and(LoadTest::held)
    }

    /// Why the device could not be made, if that is what happened to it.
    pub(super) fn failure(&self, id: Id) -> Option<&LoadFailure> {
        match self.devices.get(&id) {
            Some(Load::Failed(failure)) => Some(failure),
            _ => None,
        }
    }

    pub(super) fn busy(&self) -> bool {
        self.count() > 0
    }

    /// How many devices wait or are being made.
    pub(super) fn count(&self) -> usize {
        self.devices
            .values()
            .filter(|load| !matches!(load, Load::Failed(_)))
            .count()
    }

    /// How many devices wait or are being made, and are not held by a
    /// test: the work that the session still does by itself.
    pub(crate) fn in_flight(&self) -> usize {
        self.unheld().filter(|(_, load)| !matches!(load, Load::Failed(_))).count()
    }

    /// Keep the loads of the devices that `keep` names. Returns how many
    /// of those it dropped were waiting or being made.
    pub(super) fn keep(&mut self, keep: impl Fn(Id) -> bool) -> usize {
        let before = self.count();
        self.devices.retain(|id, _| keep(*id));
        let devices = &self.devices;
        self.tests.retain(|id, _| devices.contains_key(id));
        before - self.count()
    }

    /// The loads that no test holds back, by id.
    fn unheld(&self) -> impl Iterator<Item = (Id, &Load)> {
        self.devices.iter().filter(|(id, _)| !self.held(**id)).map(|(id, load)| (*id, load))
    }
}

impl Session {
    /// Make plugins apart from the main loop from now on (see the module's
    /// description), or wait for each as it is added, as scripts do unless
    /// they ask otherwise. Returns what it was.
    pub(crate) fn set_load_apart(&mut self, on: bool) -> bool {
        self.flush();
        self.engine.mirror.set_defer(on);
        std::mem::replace(&mut self.loads.on, on)
    }

    /// Take note of the devices the last sync gave stand-ins, and of those
    /// it could not make, and forget those that are no longer in the engine
    /// or that run. Called after every sync.
    pub(super) fn note_deferred(&mut self) {
        for id in self.engine.mirror.take_deferred() {
            // A device made again (restarted, or undone and done again)
            // starts over: dropping what was under way ends its helper.
            self.loads.devices.insert(id, Load::Queued);
            self.loads.tests.remove(&id);
        }
        for (id, failure) in self.engine.mirror.take_failed() {
            self.loads.devices.insert(id, Load::Failed(failure));
            self.loads.tests.remove(&id);
        }
        let live = &self.host.live;
        self.loads.devices.retain(|id, load| !(matches!(load, Load::Failed(_)) && live.contains_key(id)));
        let map = self.engine.mirror.map();
        let dropped = self.loads.keep(|id| map.device_slots().contains_key(&id));
        self.say_dropped(dropped);
    }

    /// Say how many loads are left when `dropped` loads ended with no
    /// answer, which no `device.ready` or `device.stopped` says.
    pub(super) fn say_dropped(&mut self, dropped: usize) {
        if dropped > 0 {
            self.doc.emit(E::DeviceLoadsDropped(LoadsDropped { left: self.loads.count() }));
        }
    }

    /// Start what is waiting, while there is room, and put in place what
    /// has been made. Called regularly, from [`idle`](Self::idle). Gives
    /// true when a device was made or could not be: the news that the
    /// end of the job that waits for it rings for.
    pub(super) fn poll_loads(&mut self) -> bool {
        if !self.loads.busy() {
            return false;
        }
        let mut ready = Vec::new();
        let mut failed = Vec::new();
        for (id, load) in self.loads.devices.iter_mut() {
            // One that a test holds stays a stand-in, made or not.
            if self.loads.tests.get(id).is_some_and(LoadTest::held) {
                continue;
            }
            if let Load::Starting(starting) = load
                && let Some(outcome) = starting.poll()
            {
                match outcome {
                    Ok(instance) => ready.push((*id, instance)),
                    Err(failure) => {
                        failed.push((*id, failure.clone()));
                        *load = Load::Failed(failure);
                    }
                }
            }
        }
        let news = !ready.is_empty() || !failed.is_empty();
        for (id, _) in &ready {
            self.loads.devices.remove(id);
            self.loads.tests.remove(id);
        }
        let running = self
            .loads
            .devices
            .values()
            .filter(|load| matches!(load, Load::Starting(_)))
            .count();
        let waiting = self.waiting_by_need(self.loads.at_once.saturating_sub(running));
        for id in waiting {
            if let Some(failure) = self.start_load(id) {
                failed.push((id, failure));
            }
        }
        let mut left = self.loads.count() + ready.len() + failed.len();
        for (id, instance) in ready {
            left -= 1;
            let Some(device) = self.doc.project.device(id).cloned() else {
                continue;
            };
            if let Some(&slot) = self.engine.mirror.map().device_slots().get(&id) {
                let target = self.live_target();
                let mut sent = Vec::new();
                install(&device, instance, slot, &mut self.sync_ctx(None, target), &mut |msg| sent.push(msg));
                for msg in sent {
                    self.engine.handle.send(msg);
                }
            }
            let part = self.doc.project.find_device(id).map(|(part, _)| part);
            if let Some(part) = part {
                self.engine.mirror.deliver_clips_to(part);
            }
            let name = self.device_name(&device.kind);
            self.doc.emit(E::DeviceReady(DeviceReady { id, part, name, left }));
            self.doc.emit_no_edit(E::DeviceChanged(Item::on(id, part)));
            self.doc.emit(E::changed());
            // Its latency lines the parts up again.
            self.doc.dirty = true;
        }
        for (id, failure) in failed {
            left -= 1;
            self.loads.tests.remove(&id);
            let Some((part, _)) = self.doc.project.find_device(id) else {
                continue;
            };
            let kind = self.doc.project.device(id).map_or("", |d| d.kind.as_str());
            let name = self.device_name(kind);
            let trouble = DeviceTrouble {
                device: id,
                part,
                name,
                reason: Some(failure.words),
                loading: true,
                cause: Some(failure.cause),
                left: Some(left),
            };
            self.doc.emit(E::DeviceStopped(trouble));
            self.doc.emit_no_edit(E::DeviceChanged(Item::on(id, Some(part))));
            self.doc.emit(E::changed());
        }
        self.flush();
        news
    }

    /// Begin making a device that was waiting. Returns why it could not
    /// even begin, having marked it failed.
    fn start_load(&mut self, id: Id) -> Option<LoadFailure> {
        let device = self.doc.project.device(id)?;
        let test = self.loads.tests.get(&id).map(LoadTest::start).unwrap_or_default();
        let jobs = LoadJobs::new(self.clock.jobs.clone(), self.clock.bell.bell(Woken::LOADS));
        match self.begin_load(device, self.engine.handle.sample_rate as f32, test, &jobs) {
            Ok(starting) => {
                self.loads.devices.insert(id, Load::Starting(starting));
                None
            }
            Err(failure) => {
                self.loads.devices.insert(id, Load::Failed(failure.clone()));
                Some(failure)
            }
        }
    }

    /// Begin to make `device` apart at `sample_rate`, with the jobs `jobs`:
    /// for the session and for the copy of a span. Gives the load that
    /// started, or why it could not start.
    pub(super) fn begin_load(
        &self,
        device: &crate::model::DeviceInst,
        sample_rate: f32,
        test: StartTest,
        jobs: &LoadJobs,
    ) -> Result<Box<dyn Starting>, LoadFailure> {
        let Some(factory) = self.host.registry.get(&device.kind) else {
            let words = match self.host.registry.refused(&device.kind) {
                Some(why) => format!("`{}` is not loaded: {why}", device.kind),
                None => format!("`{}` is not installed", device.kind),
            };
            return Err(LoadFailure { cause: LoadCause::NotFound, words });
        };
        let state = match device.state.as_deref().map(|text| BASE64.decode(text)).transpose() {
            Ok(state) => state,
            Err(err) => return Err(LoadFailure::broken(format!("its saved state is not base64: {err}"))),
        };
        factory.start(sample_rate, MAX_BLOCK, state, test, jobs).ok_or_else(|| LoadFailure::broken("it cannot be made apart"))
    }

    /// The name a device kind is shown with.
    pub(super) fn device_name(&self, kind: &str) -> String {
        self.host.registry
            .get(kind)
            .map_or_else(|| kind.to_string(), |f| f.info().name.clone())
    }

    /// Wait for one device to be made, if it is being made: for what needs
    /// the plugin itself (its parameters, its state, its window). The wait
    /// is for the load's answer, at most [`LONGEST`]. A device that a test
    /// holds is not waited for.
    pub(super) fn await_device(&mut self, id: Id) {
        let deadline = Deadline::after(LONGEST);
        while self.loads.loading(id) && !self.loads.held(id) {
            if matches!(self.loads.devices.get(&id), Some(Load::Queued))
                && let Some(failure) = self.start_load(id)
            {
                self.doc.warnings.push(failure.words);
            }
            if !deadline.left().is_some_and(|left| self.wait_for_load(id, left)) {
                return;
            }
            self.poll_loads();
        }
    }

    /// Block until the load of `id` has its answer, at most `limit`. Gives
    /// false when it has none in that time, or when it is not under way.
    fn wait_for_load(&mut self, id: Id, limit: Duration) -> bool {
        match self.loads.devices.get_mut(&id) {
            Some(Load::Starting(starting)) => starting.wait(limit),
            _ => false,
        }
    }
}

/// The jobs of the session as a factory of devices sees them. The wait
/// for a device made apart is a job beside the kernel thread with both
/// adapters: it waits for a process outside paw, which the manual clock
/// does not step, and a wait for one load ([`Starting::wait`]) cannot
/// wait for the next turn.
pub(super) struct LoadJobs {
    jobs: Jobs,
    ready: Bell,
}

impl LoadJobs {
    /// The jobs of the session for the loads whose end rings `ready`.
    pub(super) fn new(jobs: Jobs, ready: Bell) -> Self {
        Self { jobs, ready }
    }
}

impl Spawner for LoadJobs {
    fn spawn(&self, name: &'static str, work: Box<dyn FnOnce() + Send>) -> std::io::Result<()> {
        self.jobs.beside(Woken::LOADS, name, work).map(drop)
    }

    fn wake(&self) {
        self.ready.ring();
    }
}

/// How the next project opened is to be opened: with every plugin (CLAP,
/// LV2, VST3, and devices written in Lua) offline, or some devices (by id).
/// Taken by the next open.
#[derive(Default, Debug, Clone, serde::Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "OpenOptions")]
pub(crate) struct OpenOpts {
    pub plugins_offline: bool,
    pub offline: Vec<Id>,
    /// Only for `paw.api.project_recover`: the file name that the copy
    /// opens under, in place of the one that its note gives.
    pub as_path: Option<std::path::PathBuf>,
    /// Open the project without the parts of the song that cannot be read
    /// (`paw.api.project_broken_parts`), and not refuse it.
    pub without_broken: bool,
}

impl Session {
    /// Set offline what `opts` says to, in a project about to be opened.
    pub(super) fn apply_open_opts(&mut self, project: &mut crate::model::Project) {
        let opts = std::mem::take(&mut self.opened.open_opts);
        if !opts.plugins_offline && opts.offline.is_empty() {
            return;
        }
        let registry = &self.host.registry;
        let plugin = |kind: &str| {
            use paw_engine::DeviceFormat::{Clap, Lua, Lv2, Vst3};
            registry
                .get(kind)
                .is_some_and(|f| matches!(f.info().format, Clap | Lv2 | Vst3 | Lua))
        };
        for part in project
            .parts
            .iter_mut()
            .chain(std::iter::once(&mut project.master))
        {
            if !part.devices().iter().any(|d| {
                !d.offline
                    && ((opts.plugins_offline && plugin(&d.kind)) || opts.offline.contains(&d.id))
            }) {
                continue;
            }
            let part = std::sync::Arc::make_mut(part);
            for device in part.devices_in_place_mut() {
                if !device.offline
                    && ((opts.plugins_offline && plugin(&device.kind))
                        || opts.offline.contains(&device.id))
                {
                    std::sync::Arc::make_mut(device).offline = true;
                }
            }
        }
    }

    /// Say how the next project is to be opened (see [`OpenOpts`]).
    pub(crate) fn set_open_opts(&mut self, opts: OpenOpts) {
        self.opened.open_opts = opts;
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use paw_engine::backend::BackendChoice;
    use paw_engine::device::{Device, DeviceFactory, DeviceInfo, Instance, Io, StartTest, Starting};
    use paw_engine::{ProcessCtx, Registry};

    use super::*;
    use crate::document::PartOpts;

    struct Silent;

    impl Device for Silent {
        fn process(&mut self, _ctx: &ProcessCtx, _io: &mut Io) {}
        fn set_param(&mut self, _index: u32, _value: f32) {}
    }

    /// A device made apart that has its answer only after a wait for it
    /// began: it tells `entered`, and is made when `go` comes.
    struct Gate {
        entered: Sender<()>,
        go: Receiver<()>,
        made: bool,
    }

    impl Starting for Gate {
        fn poll(&mut self) -> Option<Result<Instance, LoadFailure>> {
            std::mem::take(&mut self.made).then(|| Ok(Instance { device: Box::new(Silent), controller: None }))
        }

        fn wait(&mut self, limit: Duration) -> bool {
            let _ = self.entered.send(());
            self.made |= self.go.recv_timeout(limit).is_ok();
            self.made
        }
    }

    /// The factory of [`Gate`]: it gives the channels of the test to the
    /// device that it starts.
    struct Gates(DeviceInfo, RefCell<Option<(Sender<()>, Receiver<()>)>>);

    impl DeviceFactory for Gates {
        fn info(&self) -> &DeviceInfo {
            &self.0
        }
        fn create(&self, _sample_rate: f32, _max_block: usize) -> Result<Instance> {
            Ok(Instance { device: Box::new(Silent), controller: None })
        }
        fn starts_apart(&self) -> bool {
            true
        }
        fn start(&self, _: f32, _: usize, _: Option<Vec<u8>>, _: StartTest, _: &dyn Spawner) -> Option<Box<dyn Starting>> {
            let (entered, go) = self.1.borrow_mut().take()?;
            Some(Box::new(Gate { entered, go, made: false }))
        }
    }

    /// A session that makes devices apart, with one gate on a part, and
    /// a thread that lets the gate be made once a wait for it began.
    fn gated() -> (Session, Id, std::thread::JoinHandle<()>) {
        let (entered, on_enter) = channel();
        let (open, go) = channel();
        let mut registry = Registry::with_builtins();
        let info = DeviceInfo { kind: "gate".into(), ..Default::default() };
        registry.register(Rc::new(Gates(info, RefCell::new(Some((entered, go))))));
        let mut session = Session::for_test(BackendChoice::Step, registry);
        session.set_load_apart(true);
        let part = session.doc.part_add(PartOpts::default()).unwrap();
        let id = session.device_add(part, "gate", Default::default()).unwrap();
        session.flush();
        let opener = std::thread::spawn(move || {
            if on_enter.recv().is_ok() {
                let _ = open.send(());
            }
        });
        (session, id, opener)
    }

    /// A load that never ends.
    struct Endless;

    impl Starting for Endless {
        fn poll(&mut self) -> Option<Result<Instance, LoadFailure>> {
            None
        }

        fn wait(&mut self, _limit: Duration) -> bool {
            false
        }
    }

    /// A factory that writes its kind in `started` at each start.
    struct Starts(DeviceInfo, Rc<RefCell<Vec<String>>>);

    impl DeviceFactory for Starts {
        fn info(&self) -> &DeviceInfo {
            &self.0
        }
        fn create(&self, _sample_rate: f32, _max_block: usize) -> Result<Instance> {
            Ok(Instance { device: Box::new(Silent), controller: None })
        }
        fn starts_apart(&self) -> bool {
            true
        }
        fn start(&self, _: f32, _: usize, _: Option<Vec<u8>>, _: StartTest, _: &dyn Spawner) -> Option<Box<dyn Starting>> {
            self.1.borrow_mut().push(self.0.kind.clone());
            Some(Box::new(Endless))
        }
    }

    #[test]
    fn devices_load_in_the_order_that_the_song_needs_them() {
        use paw_engine::device::Category;
        let started = Rc::new(RefCell::new(Vec::new()));
        let mut registry = Registry::with_builtins();
        let parts = [
            ("muted", Category::Instrument, Some(0.0)),
            ("none", Category::Instrument, None),
            ("later", Category::Instrument, Some(16.0)),
            ("cursor", Category::Instrument, Some(64.0)),
            ("soon", Category::Instrument, Some(4.0)),
            ("playing", Category::Instrument, Some(1.0)),
            ("fx", Category::Effect, None),
        ];
        for (kind, category, _) in parts {
            let info = DeviceInfo { kind: kind.into(), category, ..Default::default() };
            registry.register(Rc::new(Starts(info, started.clone())));
        }
        let mut session = Session::for_test(BackendChoice::Step, registry);
        session.set_load_apart(true);
        session.loads.at_once = 0;
        for (kind, _, clip) in parts {
            let part = session.doc.part_add(PartOpts::default()).unwrap();
            session.device_add(part, kind, Default::default()).unwrap();
            if let Some(start) = clip {
                session.clip_add(part, crate::session::ClipOpts { start, length: Some(4.0), ..Default::default() }).unwrap();
            }
            match kind {
                "muted" => session.doc.project.part_mut(part).unwrap().set_mute(true),
                "cursor" => session.set_load_cursor(Some(part)),
                _ => {}
            }
        }
        session.flush();
        session.seek(2.0);
        session.loads.at_once = 10;
        session.poll_loads();
        assert_eq!(*started.borrow(), ["fx", "cursor", "playing", "soon", "later", "none", "muted"]);
    }

    #[test]
    fn a_device_that_ends_its_load_is_no_edit() {
        let (mut session, id, opener) = gated();
        session.doc.events.clear();
        session.await_device(id);
        let changed: Vec<bool> = session
            .doc
            .events
            .iter()
            .filter(|e| matches!(&e.event, E::DeviceChanged(item) if item.id == id))
            .map(|e| e.restored)
            .collect();
        assert_eq!(changed, [true], "one change of the device, which no edit made");
        opener.join().unwrap();
    }

    #[test]
    fn a_call_that_needs_the_plugin_waits_for_the_answer_of_its_load() {
        let (mut session, id, opener) = gated();
        session.await_device(id);
        assert!(!session.loads.loading(id), "made when its answer came");
        opener.join().unwrap();
    }

    #[test]
    fn a_device_made_in_the_process_whose_state_is_refused_fails_with_the_words_of_the_plugin() {
        use super::super::PresetLoad;
        use super::super::fake_plugin::{REFUSED, REFUSED_WORDS, held, setup};
        let mut setup = setup();
        let id = setup.id;
        let session = &mut setup.session;
        session.device_load(id, PresetLoad { state: held(REFUSED), ..Default::default() }).unwrap();
        let restarted = session.device_restart(id).map_err(|e| e.to_string());
        let words = session.loads.failure(id).map(|f| f.words.clone());
        let want = format!("could not restore its state: {REFUSED_WORDS}");
        assert_eq!(words.as_deref(), Some(want.as_str()), "the device failed, with the words of the plugin");
        assert!(!session.host.live.contains_key(&id), "and it does not run");
        assert!(restarted.is_err_and(|e| e.contains(REFUSED_WORDS)), "the restart says why");
        let kept = session.doc.project.device(id).and_then(|d| d.state.clone());
        assert_eq!(kept, held(REFUSED), "the project keeps the state");
        session.device_load(id, PresetLoad { state: held(7), ..Default::default() }).unwrap();
        session.device_restart(id).unwrap();
        assert!(session.host.live.contains_key(&id) && session.loads.failure(id).is_none(), "a state it takes starts it again");
    }
}
