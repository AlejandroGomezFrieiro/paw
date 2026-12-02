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

use crate::events::{DeviceReady, DeviceTrouble, Item, KernelEvent as E};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;
use paw_engine::MAX_BLOCK;
use paw_engine::Bell;
use paw_engine::device::{Spawner, StartTest, Starting, test_deadline};

use super::Session;
use crate::doorbell::Woken;
use crate::jobs::Jobs;
use crate::model::Id;
use crate::sync::install;

/// How many plugins are made at the same time.
const AT_ONCE: usize = 4;

/// Longer than any plugin is let take to be made and load its state: the
/// helper's own limits end it before this.
const LONGEST: Duration = Duration::from_secs(120);

pub(super) enum Load {
    /// Waiting for its turn.
    Queued,
    Starting(Box<dyn Starting>),
    /// It could not be made, for this reason.
    Failed(String),
}

/// What a test asked of one device while it loads (`sandbox.hold`,
/// `sandbox.hang`, `sandbox.deadline`).
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct LoadTest {
    /// Kept back when it is made, until `sandbox.release`: it stays a
    /// stand-in, and is no work in flight for [`Session::work`].
    held: bool,
    /// Given to the factory when the device starts.
    start: StartTest,
}

#[derive(Default)]
pub(super) struct Loads {
    /// Whether devices are made apart (see [`Session::set_load_apart`]).
    pub on: bool,
    /// By id, which is also the order they were added in.
    pub devices: BTreeMap<Id, Load>,
    /// What tests asked of devices that load, by id. An entry goes with
    /// the load: a device made again starts with none.
    tests: BTreeMap<Id, LoadTest>,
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
        self.tests.get(&id).is_some_and(|test| test.held)
    }

    /// Why the device could not be made, if that is what happened to it.
    pub(super) fn failed(&self, id: Id) -> Option<&str> {
        match self.devices.get(&id) {
            Some(Load::Failed(why)) => Some(why),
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
        self.devices
            .iter()
            .filter(|(id, load)| !matches!(load, Load::Failed(_)) && !self.held(**id))
            .count()
    }
}

impl Session {
    /// Make plugins apart from the main loop from now on (see the module's
    /// description), or wait for each as it is added, as scripts do unless
    /// they ask otherwise. Returns what it was.
    pub(crate) fn set_load_apart(&mut self, on: bool) -> bool {
        self.flush();
        self.engine.mirror.map.set_defer(on);
        std::mem::replace(&mut self.loads.on, on)
    }

    /// Take note of the devices the last sync gave stand-ins, and forget
    /// those that are no longer in the engine. Called after every sync.
    pub(super) fn note_deferred(&mut self) {
        for id in self.engine.mirror.map.take_deferred() {
            // A device made again (restarted, or undone and done again)
            // starts over: dropping what was under way ends its helper.
            self.loads.devices.insert(id, Load::Queued);
            self.loads.tests.remove(&id);
        }
        let map = &self.engine.mirror.map;
        self.loads
            .devices
            .retain(|id, _| map.device_slots().contains_key(id));
        let loads = &self.loads.devices;
        self.loads.tests.retain(|id, _| loads.contains_key(id));
    }

    /// A test command for a device that is loading, which the session
    /// answers itself: none for another device or command. `sandbox.hold`
    /// keeps the device back when it is made, until `sandbox.release`.
    /// `sandbox.hang` and `sandbox.deadline <ms>` are for a device that has
    /// not started yet (it starts in the next turn): it is not made, and
    /// it is given up on after the deadline.
    pub(super) fn load_test(&mut self, id: Id, method: &str, data: &[u8]) -> Option<Result<Vec<u8>>> {
        const COMMANDS: [&str; 4] = ["sandbox.hold", "sandbox.release", "sandbox.hang", "sandbox.deadline"];
        if !self.loads.loading(id) || !COMMANDS.contains(&method) {
            return None;
        }
        let queued = matches!(self.loads.devices.get(&id), Some(Load::Queued));
        let test = self.loads.tests.entry(id).or_default();
        let answer = match method {
            "sandbox.hold" => {
                test.held = true;
                Ok(())
            }
            "sandbox.release" => {
                test.held = false;
                Ok(())
            }
            "sandbox.hang" | "sandbox.deadline" if !queued => {
                Err(anyhow::anyhow!("{method}: the device is being made already"))
            }
            "sandbox.hang" => {
                test.start.hang = data != b"0";
                Ok(())
            }
            _ => test_deadline(data).map(|deadline| test.start.deadline = deadline),
        };
        Some(answer.map(|()| Vec::new()))
    }

    /// The first device under way that no test holds: the load that
    /// [`await_loads`](Self::await_loads) waits for next. A queued device
    /// starts in [`poll_loads`](Self::poll_loads) when a load before it ends.
    fn next_load_to_wait_for(&self) -> Option<Id> {
        self.loads
            .devices
            .iter()
            .find(|(id, load)| matches!(load, Load::Starting(_)) && !self.loads.held(**id))
            .map(|(id, _)| *id)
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
            if self.loads.tests.get(id).is_some_and(|test| test.held) {
                continue;
            }
            if let Load::Starting(starting) = load
                && let Some(outcome) = starting.poll()
            {
                match outcome {
                    Ok(instance) => ready.push((*id, instance)),
                    Err(err) => {
                        let why = format!("{err:#}");
                        failed.push((*id, why.clone()));
                        *load = Load::Failed(why);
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
        let waiting: Vec<Id> = self
            .loads
            .devices
            .iter()
            .filter(|(_, load)| matches!(load, Load::Queued))
            .map(|(id, _)| *id)
            .take(AT_ONCE.saturating_sub(running))
            .collect();
        for id in waiting {
            if let Some(why) = self.start_load(id) {
                failed.push((id, why));
            }
        }
        for (id, instance) in ready {
            let Some(device) = self.doc.project.device(id).cloned() else {
                continue;
            };
            if let Some(&slot) = self.engine.mirror.map.device_slots().get(&id) {
                let target = self.live_target();
                let mut sent = Vec::new();
                install(&device, instance, slot, &mut self.sync_ctx(None, target), &mut |msg| sent.push(msg));
                for msg in sent {
                    self.engine.handle.send(msg);
                }
            }
            let part = self.doc.project.find_device(id).map(|(part, _)| part);
            if let Some(part) = part {
                self.engine.mirror.map.deliver_clips_to(part);
            }
            let name = self.device_name(&device.kind);
            self.doc.emit(E::DeviceReady(DeviceReady { id, part, name }));
            self.doc.emit(E::DeviceChanged(Item::on(id, part)));
            self.doc.emit(E::changed());
            // Its latency lines the parts up again.
            self.doc.dirty = true;
        }
        for (id, why) in failed {
            self.loads.tests.remove(&id);
            let Some((part, _)) = self.doc.project.find_device(id) else {
                continue;
            };
            let kind = self.doc.project.device(id).map_or("", |d| d.kind.as_str());
            let name = self.device_name(kind);
            self.doc.emit(E::DeviceStopped(DeviceTrouble { device: id, part, name, reason: Some(why), loading: true }));
            self.doc.emit(E::DeviceChanged(Item::on(id, Some(part))));
            self.doc.emit(E::changed());
        }
        self.flush();
        news
    }

    /// Begin making a device that was waiting. Returns why it could not
    /// even begin, having marked it failed.
    fn start_load(&mut self, id: Id) -> Option<String> {
        let device = self.doc.project.device(id)?;
        let state = device.state.as_deref().map(|text| BASE64.decode(text));
        let why = match (self.host.registry.get(&device.kind), state) {
            (_, Some(Err(err))) => format!("its saved state is not base64: {err}"),
            (Some(factory), state) => {
                let state = state.and_then(Result::ok);
                let test = self.loads.tests.get(&id).map(|test| test.start).unwrap_or_default();
                let jobs = LoadJobs { jobs: self.clock.jobs.clone(), ready: self.clock.bell.bell(Woken::LOADS) };
                match factory.start(self.engine.handle.sample_rate as f32, MAX_BLOCK, state, test, &jobs) {
                    Some(starting) => {
                        self.loads.devices.insert(id, Load::Starting(starting));
                        return None;
                    }
                    None => "it cannot be made apart".into(),
                }
            }
            (None, _) => format!("`{}` is not installed", device.kind),
        };
        self.loads.devices.insert(id, Load::Failed(why.clone()));
        Some(why)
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
    #[expect(clippy::disallowed_methods, reason = "a budget of wall time for a plugin load on another thread")]
    pub(super) fn await_device(&mut self, id: Id) {
        let deadline = Instant::now() + LONGEST;
        while self.loads.loading(id) && !self.loads.held(id) {
            if matches!(self.loads.devices.get(&id), Some(Load::Queued))
                && let Some(why) = self.start_load(id)
            {
                self.doc.warnings.push(why);
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || !self.wait_for_load(id, left) {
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
    /// not ready, if one is not. For rendering, which needs them all. The
    /// wait is for the answer of each load in turn. A device that a test
    /// holds is not waited for: it is still loading.
    #[expect(clippy::disallowed_methods, reason = "a budget of wall time for the plugin loads on other threads")]
    pub(crate) fn await_loads(&mut self, limit: Duration) -> Result<()> {
        self.flush();
        let deadline = Instant::now() + limit;
        loop {
            self.poll_loads();
            let Some(id) = self.next_load_to_wait_for() else { break };
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() || !self.wait_for_load(id, left) {
                break;
            }
        }
        let describe = |session: &Session, id: Id| {
            let device = session.doc.project.device(id);
            let name = session.device_name(device.map_or("", |d| d.kind.as_str()));
            let part = session
                .doc.project
                .find_device(id)
                .and_then(|(part, _)| session.doc.project.part(part))
                .map_or(String::new(), |t| t.name.clone());
            format!("{name} on {part}")
        };
        match self.loads.devices.iter().next() {
            Some((id, Load::Failed(why))) => bail!(
                "{} did not load ({why}): restart it or set it offline first",
                describe(self, *id)
            ),
            Some((id, _)) => bail!("{} is still loading", describe(self, *id)),
            None => Ok(()),
        }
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

    use paw_engine::backend::{BackendChoice, BackendOptions};
    use paw_engine::device::{Device, DeviceFactory, DeviceInfo, Instance, Io, StartTest, Starting};
    use paw_engine::{ProcessCtx, Registry};

    use super::*;
    use crate::session::document::PartOpts;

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
        fn poll(&mut self) -> Option<Result<Instance>> {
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
        let backend = BackendOptions { backend: BackendChoice::Step, ..Default::default() };
        let mut session = Session::new(&backend, registry).unwrap();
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

    #[test]
    fn a_render_waits_for_the_answer_of_each_load() {
        let (mut session, id, opener) = gated();
        assert!(session.loads.loading(id), "the gate is made apart");
        session.await_loads(LONGEST).unwrap();
        assert!(!session.loads.loading(id), "made when its answer came");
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
