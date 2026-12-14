//! A fake plugin for the tests of the session: it takes a call on in its
//! next block, as an LV2 plugin takes a property in its `run`, and tells
//! whether a thread of its own works, as the sandbox does.

use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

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
/// `busy` is what the plugin says of its own threads.
#[derive(Clone, Default)]
pub(super) struct Values {
    pub asked: Arc<AtomicU8>,
    pub held: Arc<AtomicU8>,
    pub busy: Arc<AtomicBool>,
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

/// A session on the stepped backend with one fake plugin on a part.
pub(super) struct Setup {
    pub session: Session,
    pub id: Id,
    pub values: Values,
}

/// The built-in devices and the fake plugin, which reads and writes `values`.
pub(super) fn registry(values: &Values) -> Registry {
    let mut registry = Registry::with_builtins();
    let info = DeviceInfo { kind: "late".into(), name: "Late".into(), ..Default::default() };
    registry.register(Rc::new(Late(values.clone(), info)));
    registry
}

/// A session on the stepped backend that has the fake plugin registered.
pub(super) fn session_with(values: &Values) -> Session {
    let backend = BackendOptions { backend: BackendChoice::Step, ..Default::default() };
    Session::new(&backend, registry(values)).unwrap()
}

pub(super) fn setup() -> Setup {
    let values = Values::default();
    let mut session = session_with(&values);
    let part = session.doc.part_add(PartOpts::default()).unwrap();
    let id = session.device_add(part, "late", Default::default()).unwrap();
    session.flush();
    session.checkpoint();
    Setup { session, id, values }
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
