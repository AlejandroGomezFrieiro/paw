//! Fake plugins for the tests of the session. `late` takes a call on in
//! its next block, as an LV2 plugin takes a property in its `run`, and
//! tells whether a thread of its own works, as the sandbox does. `slow`
//! is silent until a thread of its own prepared its sound, as a plugin
//! that loads a model is.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU32, Ordering};

use paw_engine::backend::{BackendChoice, BackendOptions};
use paw_engine::device::{Controller, Device, DeviceFactory, DeviceInfo, Instance, Io, ParamInfo};
use paw_engine::{ProcessCtx, Registry};

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as BASE64;

use super::Session;
use crate::model::Id;
use super::document::PartOpts;
use super::{LoadCall, PresetLoad};

/// What a call asks for, and what the plugin holds: a block copies the
/// first to the second, as an LV2 plugin takes a property in its `run`.
/// `busy` is what the plugin says of its own threads. `work` is the count
/// of looks of the main thread that the thread of `slow` still works for,
/// and `quieter` the percent that `slow` takes off its level.
#[derive(Clone, Default)]
pub(crate) struct Values {
    pub asked: Arc<AtomicU8>,
    pub held: Arc<AtomicU8>,
    pub busy: Arc<AtomicBool>,
    pub work: Arc<AtomicU32>,
    pub quieter: Arc<AtomicU8>,
}

struct LateDevice(Values);

impl Device for LateDevice {
    fn process(&mut self, _ctx: &ProcessCtx, _io: &mut Io) {
        self.0.held.store(self.0.asked.load(Ordering::Relaxed), Ordering::Relaxed);
    }
    fn set_param(&mut self, _index: u32, _value: f32) {}
}

struct LateController(Values);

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
        Some(self.0.work.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |left| left.checked_sub(1)).is_ok())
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
    registry
}

/// A session on the stepped backend that has the fake plugin registered.
pub(super) fn session_with(values: &Values) -> Session {
    let backend = BackendOptions { backend: BackendChoice::Step, ..Default::default() };
    Session::new(&backend, registry(values)).unwrap()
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

    pub(super) fn state(&self) -> Option<String> {
        self.session.doc.project.device(self.id).and_then(|d| d.state.clone())
    }
}

pub(super) fn held(value: u8) -> Option<String> {
    Some(BASE64.encode([value]))
}
