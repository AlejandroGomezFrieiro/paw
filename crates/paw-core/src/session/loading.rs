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

use anyhow::{Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use paw_engine::MAX_BLOCK;
use paw_engine::Bell;
use paw_engine::device::{LoadCause, LoadFailure, Spawner, Starting};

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
    fn held(&self, id: Id) -> bool {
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

    /// The first device under way that no test holds: the load that
    /// [`await_loads`](Self::await_loads) waits for next. A queued device
    /// starts in [`poll_loads`](Self::poll_loads) when a load before it ends.
    fn next_load_to_wait_for(&self) -> Option<Id> {
        self.loads.unheld().find(|(_, load)| matches!(load, Load::Starting(_))).map(|(id, _)| id)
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
        let state = device.state.as_deref().map(|text| BASE64.decode(text));
        let failure = match (self.host.registry.get(&device.kind), state) {
            (_, Some(Err(err))) => LoadFailure::broken(format!("its saved state is not base64: {err}")),
            (Some(factory), state) => {
                let state = state.and_then(Result::ok);
                let test = self.loads.tests.get(&id).map(LoadTest::start).unwrap_or_default();
                let jobs = LoadJobs { jobs: self.clock.jobs.clone(), ready: self.clock.bell.bell(Woken::LOADS) };
                match factory.start(self.engine.handle.sample_rate as f32, MAX_BLOCK, state, test, &jobs) {
                    Some(starting) => {
                        self.loads.devices.insert(id, Load::Starting(starting));
                        return None;
                    }
                    None => LoadFailure::broken("it cannot be made apart"),
                }
            }
            (None, _) => LoadFailure { cause: LoadCause::NotFound, words: format!("`{}` is not installed", device.kind) },
        };
        self.loads.devices.insert(id, Load::Failed(failure.clone()));
        Some(failure)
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

    /// Wait up to `limit` for every device being made; then say which is
    /// still loading, if one is. For rendering, which needs them all. The
    /// wait is for the answer of each load in turn. A device that a test
    /// holds is not waited for: it is still loading. A device whose load
    /// failed is no reason to stop: see
    /// [`leave_out_failed`](Self::leave_out_failed) and
    /// [`refuse_failed_loads`](Self::refuse_failed_loads).
    pub(crate) fn await_loads(&mut self, limit: Duration) -> Result<()> {
        self.flush();
        let deadline = Deadline::after(limit);
        loop {
            self.poll_loads();
            let Some(id) = self.next_load_to_wait_for() else { break };
            if !deadline.left().is_some_and(|left| self.wait_for_load(id, left)) {
                break;
            }
        }
        match self.loads.devices.iter().find(|(_, load)| !matches!(load, Load::Failed(_))) {
            Some((id, _)) => bail!("{} is still loading", self.device_on_part(*id)),
            None => Ok(()),
        }
    }

    /// Refuse when a device did not load: for a freeze, whose file would
    /// keep the sound without it.
    pub(crate) fn refuse_failed_loads(&self) -> Result<()> {
        match self.failed_loads().first() {
            Some((id, why)) => bail!("{} did not load ({why}): restart it or set it offline first", self.device_on_part(*id)),
            None => Ok(()),
        }
    }

    /// Set offline, in `project`, each device whose load failed: a render
    /// of it passes over the device and does not try to make it again. A
    /// warning names each device of a part that `project` has.
    pub(crate) fn leave_out_failed(&mut self, project: &mut crate::model::Project) {
        let failed = self.failed_loads();
        for (id, why) in failed {
            let Some(device) = project.device_mut(id) else { continue };
            device.offline = true;
            let warning = format!("{} did not load ({why}): the render leaves it out", self.device_on_part(id));
            self.doc.warnings.push(warning);
        }
    }

    /// The devices whose load failed, by id, with why.
    fn failed_loads(&self) -> Vec<(Id, String)> {
        self.loads
            .devices
            .iter()
            .filter_map(|(id, load)| match load {
                Load::Failed(failure) => Some((*id, failure.words.clone())),
                _ => None,
            })
            .collect()
    }

    /// A device and its part, in words: `GxCabinet on Gtr L`.
    fn device_on_part(&self, id: Id) -> String {
        let device = self.doc.project.device(id);
        let name = self.device_name(device.map_or("", |d| d.kind.as_str()));
        let part = self
            .doc.project
            .find_device(id)
            .and_then(|(part, _)| self.doc.project.part(part))
            .map_or(String::new(), |t| t.name.clone());
        format!("{name} on {part}")
    }
}

/// The jobs of the session as a factory of devices sees them. The wait
/// for a device made apart is a job beside the kernel thread with both
/// adapters: it waits for a process outside paw, which the manual clock
/// does not step, and a wait for one load ([`Starting::wait`]) cannot
/// wait for the next turn.
struct LoadJobs {
    jobs: Jobs,
    ready: Bell,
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

    /// A device made apart whose load fails at once.
    struct Broken;

    impl Starting for Broken {
        fn poll(&mut self) -> Option<Result<Instance, LoadFailure>> {
            Some(Err(LoadFailure::broken("the library cannot be opened")))
        }

        fn wait(&mut self, _limit: Duration) -> bool {
            true
        }
    }

    struct BrokenFactory(DeviceInfo);

    impl DeviceFactory for BrokenFactory {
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
            Some(Box::new(Broken))
        }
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
    fn a_render_leaves_out_a_device_that_did_not_load_and_a_freeze_refuses_it() {
        let mut registry = Registry::with_builtins();
        let info = DeviceInfo { kind: "broken".into(), name: "Cabinet".into(), ..Default::default() };
        registry.register(Rc::new(BrokenFactory(info)));
        let mut session = Session::for_test(BackendChoice::Step, registry);
        session.set_load_apart(true);
        let part = session.doc.part_add(PartOpts { name: Some("Gtr".into()), ..Default::default() }).unwrap();
        let id = session.device_add(part, "broken", Default::default()).unwrap();
        session.flush();
        session.await_loads(LONGEST).expect("a failed load is no reason to stop a render");
        let mut project = session.doc.project.clone();
        session.doc.warnings.clear();
        session.leave_out_failed(&mut project);
        assert!(project.device(id).unwrap().offline, "the render's copy has the device offline");
        assert!(!session.doc.project.device(id).unwrap().offline, "the project keeps it as it was");
        assert_eq!(
            session.doc.warnings,
            ["Cabinet on Gtr did not load (the library cannot be opened): the render leaves it out"]
        );
        let refused = session.refuse_failed_loads().unwrap_err().to_string();
        assert!(refused.starts_with("Cabinet on Gtr did not load"), "{refused}");
    }

    #[test]
    fn a_render_waits_for_the_answer_of_each_load() {
        let (mut session, id, opener) = gated();
        assert!(session.loads.loading(id), "the gate is made apart");
        session.await_loads(LONGEST).unwrap();
        assert!(!session.loads.loading(id), "made when its answer came");
        opener.join().unwrap();
    }

    #[test]
    fn a_device_that_ends_its_load_is_no_edit() {
        let (mut session, id, opener) = gated();
        session.doc.events.clear();
        session.await_loads(LONGEST).unwrap();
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
}
