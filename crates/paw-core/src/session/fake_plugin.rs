//! Fake plugins for the tests of the session. `late` takes a call on in
//! its next block, as an LV2 plugin takes a property in its `run`, and
//! tells whether a thread of its own works, as the sandbox does. It
//! refuses the state `[REFUSED]`. `slow`
//! is silent until a thread of its own prepared its sound, as a plugin
//! that loads a model is. `phased` has a thread that runs at one look in
//! [`PHASES`], at a look of its own, as a host of many plugins has a thread
//! that runs at most looks. `knobs` has two parameters and a window, and the
//! test makes what a person does in the window.

use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use paw_engine::backend::BackendChoice;
use paw_engine::device::{Change, Controller, Device, DeviceFactory, DeviceInfo, Instance, Io, ParamInfo};
use paw_engine::{ProcessCtx, Registry};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use super::Session;
use crate::model::Id;
use crate::document::PartOpts;
use super::{LoadCall, PresetLoad};

/// What a call asks for, and what the plugin holds: a block copies the
/// first to the second, as an LV2 plugin takes a property in its `run`.
/// `busy` is what the plugin says of its own threads. `work` is the count
/// of looks of the main thread that the thread of `slow` still works for,
/// and `quieter` the percent that `slow` takes off its level. `made`
/// counts the instances of `phased`: each takes the next phase.
#[derive(Clone, Default)]
pub(crate) struct Values {
    pub asked: Arc<AtomicU8>,
    pub held: Arc<AtomicU8>,
    pub busy: Arc<AtomicBool>,
    pub work: Arc<AtomicU32>,
    pub quieter: Arc<AtomicU8>,
    pub made: Arc<AtomicU32>,
    pub knobs: Knobs,
}

struct LateDevice(Values);

impl Device for LateDevice {
    fn process(&mut self, _ctx: &ProcessCtx, _io: &mut Io) {
        self.0.held.store(self.0.asked.load(Ordering::Relaxed), Ordering::Relaxed);
    }
    fn set_param(&mut self, _index: u32, _value: f32) {}
}

struct LateController(Values);

/// The state that `late` refuses, with the words [`REFUSED_WORDS`].
pub(crate) const REFUSED: u8 = 255;
pub(crate) const REFUSED_WORDS: &str = "late: this state is refused";

impl Controller for LateController {
    fn params(&self) -> Vec<ParamInfo> {
        Vec::new()
    }
    fn value(&self, _index: usize) -> Option<f64> {
        None
    }
    fn save_state(&mut self) -> anyhow::Result<Option<Vec<u8>>> {
        Ok(Some(vec![self.0.held.load(Ordering::Relaxed)]))
    }
    fn load_state(&mut self, state: &[u8]) -> anyhow::Result<()> {
        let value = state.first().copied().unwrap_or(0);
        if value == REFUSED {
            anyhow::bail!(REFUSED_WORDS);
        }
        self.0.asked.store(value, Ordering::Relaxed);
        self.0.held.store(value, Ordering::Relaxed);
        Ok(())
    }
    fn call(&mut self, _method: &str, data: &[u8]) -> anyhow::Result<Vec<u8>> {
        self.0.asked.store(data.first().copied().unwrap_or(0), Ordering::Relaxed);
        Ok(Vec::new())
    }
    fn threads_working(&self) -> Option<bool> {
        Some(self.0.busy.load(Ordering::Relaxed))
    }
}

/// A plugin that takes a call on in its next block (a fake).
struct Late(Values, DeviceInfo);

impl DeviceFactory for Late {
    fn info(&self) -> &DeviceInfo {
        &self.1
    }
    fn create(&self, _sample_rate: f32, _max_block: usize) -> anyhow::Result<Instance> {
        Ok(Instance {
            device: Box::new(LateDevice(self.0.clone())),
            controller: Some(Box::new(LateController(self.0.clone()))),
        })
    }
}

/// The looks of one turn of the thread of `phased`.
pub(crate) const PHASES: u32 = 4;

/// The controller of `phased`: its thread runs at the look whose number,
/// with its phase, is a turn of [`PHASES`].
struct PhasedController {
    phase: u32,
    looks: AtomicU32,
}

impl Controller for PhasedController {
    fn params(&self) -> Vec<ParamInfo> {
        Vec::new()
    }
    fn value(&self, _index: usize) -> Option<f64> {
        None
    }
    fn save_state(&mut self) -> anyhow::Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn load_state(&mut self, _state: &[u8]) -> anyhow::Result<()> {
        Ok(())
    }
    fn threads_working(&self) -> Option<bool> {
        Some((self.looks.fetch_add(1, Ordering::Relaxed) + self.phase).is_multiple_of(PHASES))
    }
}

/// A plugin whose thread runs at one look in [`PHASES`] (a fake).
struct Phased(Values, DeviceInfo);

impl DeviceFactory for Phased {
    fn info(&self) -> &DeviceInfo {
        &self.1
    }
    fn create(&self, _sample_rate: f32, _max_block: usize) -> anyhow::Result<Instance> {
        let phase = self.0.made.fetch_add(1, Ordering::Relaxed) % PHASES;
        Ok(Instance {
            device: Box::new(LateDevice(self.0.clone())),
            controller: Some(Box::new(PhasedController { phase, looks: AtomicU32::new(0) })),
        })
    }
}

/// The device of `slow`: a saw wave once its thread prepared it, and
/// silence before.
struct SlowDevice {
    values: Values,
    phase: u16,
}

impl Device for SlowDevice {
    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        if self.values.work.load(Ordering::Relaxed) > 0 {
            return;
        }
        let level = f32::from(100 - self.values.quieter.load(Ordering::Relaxed).min(100)) / 100.0;
        for (left, right) in io.left.iter_mut().zip(io.right.iter_mut()) {
            self.phase = (self.phase + 1) % 100;
            *left = (f32::from(self.phase) / 200.0 - 0.25) * level;
            *right = -*left;
        }
    }
    fn set_param(&mut self, _index: u32, _value: f32) {}
}

/// The controller of `slow`: each look at its threads is one step of
/// their work. A state `[looks, quieter]` starts that many steps of work
/// again, as a new model does, and sets the level of the new model.
struct SlowController(Values);

impl Controller for SlowController {
    fn params(&self) -> Vec<ParamInfo> {
        Vec::new()
    }
    fn value(&self, _index: usize) -> Option<f64> {
        None
    }
    fn save_state(&mut self) -> anyhow::Result<Option<Vec<u8>>> {
        Ok(None)
    }
    fn load_state(&mut self, state: &[u8]) -> anyhow::Result<()> {
        self.0.work.store(u32::from(state.first().copied().unwrap_or(0)), Ordering::Relaxed);
        self.0.quieter.store(state.get(1).copied().unwrap_or(0), Ordering::Relaxed);
        Ok(())
    }
    fn threads_working(&self) -> Option<bool> {
        Some(self.0.work.try_update(Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(1)).is_ok())
    }
}

/// A plugin that is silent until its thread prepared its sound (a fake).
struct Slow(Values, DeviceInfo);

impl DeviceFactory for Slow {
    fn info(&self) -> &DeviceInfo {
        &self.1
    }
    fn create(&self, _sample_rate: f32, _max_block: usize) -> anyhow::Result<Instance> {
        Ok(Instance {
            device: Box::new(SlowDevice { values: self.0.clone(), phase: 0 }),
            controller: Some(Box::new(SlowController(self.0.clone()))),
        })
    }
}

/// What the fake plugin `knobs` holds: two parameters, a byte of state
/// that no parameter tells, and what it tells the host next.
#[derive(Default)]
pub(crate) struct KnobsHeld {
    pub values: [f64; 2],
    pub secret: u8,
    /// The level of its sound, silence at first: a part
    /// of its state that no parameter tells.
    pub level: u8,
    /// What the file that it plays takes off its level: not in its state.
    pub file: u8,
    /// The changes it tells at the next look.
    pub news: Vec<Change>,
    /// A person holds a control of its window.
    pub held: bool,
    /// It marked its state as changed.
    pub dirty: bool,
    /// Its window is open.
    pub open: bool,
    /// How many times the host asked for its state.
    pub saves: usize,
    /// Its state ends with a byte that is new at each read, as the state
    /// of MODO BASS 2 has.
    pub noisy: bool,
    /// It puts out sound in each block, with no event.
    pub hum: bool,
    /// What happens to it right after the read of its state with this
    /// count.
    pub then: Option<(usize, Then)>,
}

/// What happens to `knobs` right after a read of its state.
pub(crate) type Then = Box<dyn FnOnce(&mut KnobsHeld) + Send>;

/// The fake plugin `knobs`, shared by its device, its controller and the
/// test.
#[derive(Clone, Default)]
pub(crate) struct Knobs(pub Arc<Mutex<KnobsHeld>>);

impl Knobs {
    pub(crate) fn held(&self) -> MutexGuard<'_, KnobsHeld> {
        self.0.lock().expect("a test thread panicked while it held the knobs")
    }

    /// A person moves parameter `index` to `value` in the window, inside a
    /// gesture or not: the plugin tells it at the next look.
    pub(crate) fn turn(&self, index: usize, value: f64, gesture: bool) {
        let mut held = self.held();
        let before = Some(held.values[index]);
        held.values[index] = value;
        held.news.push(Change { index, value, edit: true, gesture, before });
    }
}

struct KnobsDevice(Knobs);

impl Device for KnobsDevice {
    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        let level = {
            let held = self.0.held();
            if held.hum { 0.1 } else { f32::from(held.level.saturating_sub(held.file)) / 510.0 }
        };
        if level > 0.0 {
            io.left.fill(level);
            io.right.fill(level);
        }
    }
    fn set_param(&mut self, index: u32, value: f32) {
        if let Some(slot) = self.0.held().values.get_mut(index as usize) {
            *slot = f64::from(value);
        }
    }
}

struct KnobsController(Knobs);

impl Controller for KnobsController {
    fn params(&self) -> Vec<ParamInfo> {
        ["Cutoff", "Resonance"]
            .iter()
            .map(|name| ParamInfo { key: name.to_lowercase(), name: (*name).into(), min: 0.0, max: 1.0, default: 0.5, ..Default::default() })
            .collect()
    }
    fn value(&self, index: usize) -> Option<f64> {
        self.0.held().values.get(index).copied()
    }
    fn set_value(&mut self, index: usize, value: f64) {
        if let Some(slot) = self.0.held().values.get_mut(index) {
            *slot = value;
        }
    }
    fn save_state(&mut self) -> anyhow::Result<Option<Vec<u8>>> {
        let mut held = self.0.held();
        held.saves += 1;
        let mut bytes: Vec<u8> = held.values.iter().flat_map(|v| v.to_le_bytes()).collect();
        bytes.extend([held.secret, held.level]);
        if held.noisy {
            bytes.push(held.saves.to_le_bytes()[0]);
        }
        if held.then.as_ref().is_some_and(|(at, _)| *at == held.saves)
            && let Some((_, then)) = held.then.take()
        {
            then(&mut held);
        }
        Ok(Some(bytes))
    }
    fn load_state(&mut self, state: &[u8]) -> anyhow::Result<()> {
        let mut held = self.0.held();
        for (slot, bytes) in held.values.iter_mut().zip(state.as_chunks::<8>().0) {
            *slot = f64::from_le_bytes(*bytes);
        }
        held.secret = state.get(16).copied().unwrap_or(0);
        held.level = state.get(17).copied().unwrap_or(0);
        Ok(())
    }
    fn call(&mut self, method: &str, data: &[u8]) -> anyhow::Result<Vec<u8>> {
        anyhow::ensure!(method == "file", "knobs takes no call `{method}`");
        self.0.held().file = data.first().copied().unwrap_or(0);
        Ok(Vec::new())
    }
    fn take_changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.0.held().news)
    }
    fn gesture_held(&self) -> bool {
        self.0.held().held
    }
    fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.0.held().dirty)
    }
    fn has_editor(&self) -> bool {
        true
    }
    fn editor_open(&self) -> bool {
        self.0.held().open
    }
    fn open_editor(&mut self, _title: &str) -> anyhow::Result<()> {
        self.0.held().open = true;
        Ok(())
    }
    fn close_editor(&mut self) {
        self.0.held().open = false;
    }
}

/// A plugin with two parameters and a window (a fake).
struct KnobsFactory(Knobs, DeviceInfo);

impl DeviceFactory for KnobsFactory {
    fn info(&self) -> &DeviceInfo {
        &self.1
    }
    fn create(&self, _sample_rate: f32, _max_block: usize) -> anyhow::Result<Instance> {
        let mut held = self.0.held();
        *held = KnobsHeld { values: [0.5, 0.5], file: held.file, ..KnobsHeld::default() };
        drop(held);
        Ok(Instance {
            device: Box::new(KnobsDevice(self.0.clone())),
            controller: Some(Box::new(KnobsController(self.0.clone()))),
        })
    }
}

/// A session on the stepped backend with one fake plugin on a part.
pub(crate) struct Setup {
    pub session: Session,
    pub part: Id,
    pub id: Id,
    pub values: Values,
}

/// The built-in devices and the fake plugin, which reads and writes `values`.
pub(super) fn registry(values: &Values) -> Registry {
    let mut registry = Registry::with_builtins();
    let info = DeviceInfo { kind: "late".into(), name: "Late".into(), ..Default::default() };
    registry.register(Rc::new(Late(values.clone(), info)));
    let info = DeviceInfo { kind: "slow".into(), name: "Slow".into(), ..Default::default() };
    registry.register(Rc::new(Slow(values.clone(), info)));
    let info = DeviceInfo { kind: "phased".into(), name: "Phased".into(), ..Default::default() };
    registry.register(Rc::new(Phased(values.clone(), info)));
    let info = DeviceInfo { kind: "knobs".into(), name: "Knobs".into(), ..Default::default() };
    registry.register(Rc::new(KnobsFactory(values.knobs.clone(), info)));
    registry
}

/// A session on the stepped backend that has the fake plugin registered.
pub(super) fn session_with(values: &Values) -> Session {
    Session::for_test(BackendChoice::Step, registry(values))
}

pub(super) fn setup() -> Setup {
    setup_with("late")
}

/// A session on the stepped backend with the fake plugin `kind` on a part.
pub(crate) fn setup_with(kind: &str) -> Setup {
    let values = Values::default();
    let mut session = session_with(&values);
    let part = session.doc.part_add(PartOpts::default()).unwrap();
    let id = session.device_add(part, kind, Default::default()).unwrap();
    session.flush();
    session.checkpoint();
    Setup { session, part, id, values }
}

impl Setup {
    /// Ask the plugin for `value` with a call, as one step.
    pub(super) fn load(&mut self, value: u8) {
        let call = LoadCall { method: "set".into(), data: String::from(char::from(value)) };
        self.session.device_load(self.id, PresetLoad { call: Some(call), ..Default::default() }).unwrap();
        self.session.checkpoint();
    }

    /// Play `blocks` blocks, and do one turn.
    pub(super) fn play(&mut self, blocks: u64) {
        let end = self.session.stepped_end_of(blocks).unwrap();
        self.session.set_now(end);
        self.session.flush();
        self.session.idle();
    }

    /// The blocks of one second.
    pub(super) fn second(&self) -> u64 {
        let info = &self.session.engine.stream.info;
        u64::from(info.sample_rate.div_ceil(info.buffer_size.max(1)))
    }

    /// The value of parameter `index` of the fake `knobs`, to two places:
    /// a value that went through the engine is an `f32`.
    pub(super) fn knob(&self, index: usize) -> String {
        format!("{:.2}", self.values.knobs.held().values[index])
    }

    pub(super) fn state(&self) -> Option<String> {
        self.session.doc.project.device(self.id).and_then(|d| d.state.clone())
    }
}

pub(super) fn held(value: u8) -> Option<String> {
    Some(BASE64.encode([value]))
}
