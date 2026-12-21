//! The main-thread half of a VST3 plugin: its parameters, the processing
//! mode, and the changes its controller reports.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::cast_possible_wrap, reason = "debt: pay down"))]

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use anyhow::Result;
use paw_engine::device::Change;
use paw_engine::{Controller, HiddenParams, ParamInfo, Ports};
use vst3::ComPtr;
use vst3::Steinberg::Vst::*;

use super::edits::{Edit, Taken};
use super::editor::Editor;
use super::host::RestartFlags;
use super::shared::Shared;
use super::state::{Stream, stream_ptr};
use super::{OFFLINE, OK, REALTIME, SAMPLE_32, wide};
use crate::echo::Echo;

/// The main-thread half of a VST3 plugin, which the engine's controller
/// calls are made on.
pub(super) struct Vst3Controller {
    pub(super) shared: Arc<Shared>,
    /// Where this plugin's `.vstpreset` files are, and the class id they name.
    pub(super) preset_dirs: Vec<PathBuf>,
    pub(super) class: String,
    pub(super) edits: rtrb::Producer<(u32, f32)>,
    /// The edits taken from the host and not passed on yet, and the
    /// parameters inside a gesture.
    pub(super) taken: Taken,
    /// The last value seen for each parameter, to tell what a rescan changed.
    pub(super) known: Vec<f64>,
    /// Tells the echo of a state from an edit.
    pub(super) echo: Echo,
    /// When it was last given a state, the mark of its blocks: the
    /// controller reads the state again once a block after it is done.
    pub(super) reread: Option<u64>,
    /// Values a state gave the controller, to report as its echo.
    pub(super) reported: Vec<Change>,
    pub(super) editor: Option<Editor>,
    /// What the person did in the editor since the pointer came into it.
    pub(super) visit: Visit,
    pub(super) ports: Ports,
    /// The parameters that `params` does not give, by the reason.
    pub(super) hidden: HiddenParams,
    /// The frames by which its output is behind its input, as the processor
    /// said when it was last set up.
    pub(super) latency: u32,
}

/// What a person did in the editor in one visit of the pointer.
#[derive(Default)]
pub(super) struct Visit {
    /// A button was pressed in the editor, and the pointer left it.
    pub(super) used: bool,
    /// The plugin told an edit of a parameter.
    pub(super) edited: bool,
}

impl Visit {
    /// Whether the visit changed what no edit tells: it was used, and the
    /// plugin told no edit. The use is taken once; the next visit starts
    /// clean.
    fn take_use(&mut self) -> bool {
        std::mem::take(&mut self.used) && !std::mem::take(&mut self.edited)
    }
}

impl Vst3Controller {
    /// What the controller holds now is what the plugin tells of its
    /// values for the echo of a state.
    pub(super) fn expect_values(&mut self) {
        let values: Vec<Option<f64>> = (0..self.known.len()).map(|i| self.value(i)).collect();
        self.echo.given(values);
    }
}

impl Vst3Controller {
    /// Set the processor up again in `mode`, and read its latency again.
    /// Give whether the plugin took the setup. Main thread.
    fn set_up_again(&mut self, mode: Processing) -> bool {
        crate::debug_assert_main_thread();
        let shared = &self.shared;
        let _held = shared.run.lock().unwrap_or_else(|e| e.into_inner());
        let (block, rate) = (shared.max_block, shared.sample_rate);
        // SAFETY: The call is on the main thread with the plugin's live objects, and `shared.run` is
        // held, so the audio thread is not in `process` while the processor is set up again.
        unsafe {
            let took = set_up_again(&shared.component, &shared.processor, block, rate, mode);
            self.latency = shared.processor.getLatencySamples();
            took
        }
    }

    /// The processing mode that the processor has now.
    fn mode(&self) -> Processing {
        if self.shared.offline.load(Ordering::Relaxed) { Processing::Offline } else { Processing::Realtime }
    }
}

impl Drop for Vst3Controller {
    fn drop(&mut self) {
        self.close_editor();
    }
}

impl Controller for Vst3Controller {
    fn ports(&self) -> Ports {
        self.ports.clone()
    }

    fn set_offline(&mut self, offline: bool) {
        let mode = if offline { Processing::Offline } else { Processing::Realtime };
        if self.set_up_again(mode) {
            self.shared.offline.store(offline, Ordering::Relaxed);
        }
    }

    fn latency(&self) -> u32 {
        self.latency
    }

    fn params(&self) -> Vec<ParamInfo> {
        self.shared.params.clone()
    }

    fn hidden_params(&self) -> Option<&HiddenParams> {
        Some(&self.hidden).filter(|hidden| !hidden.is_empty())
    }

    fn value_text(&mut self, index: usize, value: f64) -> Option<String> {
        let id = *self.shared.param_ids.get(index)?;
        let controller = self.shared.controller.as_ref()?;
        let mut text: String128 = [0; 128];
        // SAFETY: `controller` is live and `text` is a `String128` that the plugin fills; main thread.
        unsafe {
            (controller.getParamStringByValue(id, value, &raw mut text) == OK)
                .then(|| wide(&text))
                .filter(|t| !t.is_empty())
        }
    }

    fn text_value(&mut self, index: usize, text: &str) -> Option<f64> {
        let id = *self.shared.param_ids.get(index)?;
        let controller = self.shared.controller.as_ref()?;
        let mut units: Vec<TChar> = text.encode_utf16().map(|u| u as TChar).collect();
        units.push(0);
        let mut value = 0.0;
        // SAFETY: `controller` is live; `units` is NUL-terminated and lives through the call.
        unsafe {
            (controller.getParamValueByString(id, units.as_mut_ptr(), &raw mut value) == OK)
                .then_some(value)
                .filter(|v| v.is_finite())
        }
    }

    fn value(&self, index: usize) -> Option<f64> {
        let id = *self.shared.param_ids.get(index)?;
        // SAFETY: `controller` is a live COM object, called on the main thread.
        Some(unsafe { self.shared.controller.as_ref()?.getParamNormalized(id) })
    }

    fn set_value(&mut self, index: usize, value: f64) {
        if let (Some(&id), Some(controller)) =
            (self.shared.param_ids.get(index), &self.shared.controller)
        {
            // SAFETY: `controller` is a live COM object, called on the main thread.
            unsafe { controller.setParamNormalized(id, value) };
        }
        if let Some(known) = self.known.get_mut(index) {
            *known = value;
        }
        self.echo.host_set(index, value);
    }

    fn gesture_held(&self) -> bool {
        self.taken.held()
    }

    /// The plugin marked its state as changed, or a person used its
    /// editor and the plugin told no edit of a parameter: a change that
    /// no edit tells (a model of MODO BASS 2) is then in the state only,
    /// and the session keeps the whole state as one step.
    fn take_dirty(&mut self) -> bool {
        let used = self.visit.take_use();
        self.shared.host.take_dirty() || used
    }

    #[expect(clippy::float_cmp, reason = "a value is sent to the plugin when it differs from the known one at all")]
    fn idle(&mut self) {
        self.shared.host.watches.run();
        self.run_editor();
        // A processor that takes a state on in its next block (JUCE queues
        // it there) has its new values only then: the controller, which
        // read them from it as it was given the state, reads them again.
        // What changed is the echo of the state: the processor has it.
        if let Some(mark) = self.reread
            && self.shared.host.blocks.after(mark)
        {
            self.reread = None;
            if let Some(controller) = &self.shared.controller {
                // The edits told before this read are kept.
                self.taken.take(&self.shared.host.edits, &self.shared.param_ids);
                // SAFETY: `component` and `controller` are live COM objects, called on the main thread; the
                // streams live through the calls.
                unsafe {
                    let state = Stream::new(Vec::new());
                    if self.shared.component.getState(stream_ptr(&state)) == OK {
                        state.pos.set(0);
                        controller.setComponentState(stream_ptr(&state));
                    }
                }
                // What the controller told of the state as it read it is
                // its echo, read below.
                self.taken.take_echo(&self.shared.host.edits, &self.shared.param_ids);
            }
            for index in 0..self.known.len() {
                if let Some(value) = self.value(index)
                    && value != self.known[index]
                {
                    let first = self.known[index].is_nan();
                    self.known[index] = value;
                    if !first {
                        self.reported.push(Change::echo(index, value));
                    }
                }
            }
            self.expect_values();
        }
    }

    #[expect(clippy::float_cmp, reason = "a value is sent to the plugin when it differs from the known one at all")]
    fn take_changes(&mut self) -> Vec<Change> {
        let mut out = std::mem::take(&mut self.reported);
        // An echo of a state is not passed on to the processor, which has
        // the state already: an echo of a state given before an undo would
        // play the old value.
        let restart = self.shared.host.take_restart();
        if restart.intersects(RestartFlags::ACTIVATE_AGAIN) {
            self.set_up_again(self.mode());
        }
        let lost = self.shared.host.take_lost();
        self.taken.take(&self.shared.host.edits, &self.shared.param_ids);
        if lost {
            self.taken.let_go();
        }
        for Edit { index, value, gesture } in std::mem::take(&mut self.taken.edits) {
            let change = self.echo.change(index, value, gesture);
            // The controller already has the value; the processor does not.
            if change.edit {
                let _ = self.edits.push((index as u32, value as f32));
            }
            self.visit.edited |= change.edit;
            let before = Some(self.known[index]).filter(|known| !known.is_nan());
            self.known[index] = value;
            out.push(Change { before, ..change });
        }
        if restart.contains(RestartFlags::PARAM_VALUES_CHANGED) {
            for index in 0..self.known.len() {
                if let Some(value) = self.value(index)
                    && value != self.known[index]
                {
                    // The first reading only records where things stand.
                    let first = self.known[index].is_nan();
                    let before = self.known[index];
                    self.known[index] = value;
                    if !first {
                        let change = Change { before: Some(before), ..self.echo.change(index, value, false) };
                        if change.edit {
                            let _ = self.edits.push((index as u32, value as f32));
                        }
                        out.push(change);
                    }
                }
            }
        }
        out
    }

    fn set_bell(&mut self, bell: paw_engine::Bell) {
        self.shared.host.set_bell(bell);
    }

    fn wants_idle(&self) -> bool {
        self.editor_open() || self.state_pending() || self.shared.host.has_news()
    }

    fn has_editor(&self) -> bool {
        // Whether a view can actually be made is only known by trying.
        self.shared.controller.is_some()
    }

    fn editor_open(&self) -> bool {
        self.editor.is_some()
    }


    fn open_editor(&mut self, title: &str) -> Result<()> {
        self.open_window(title)
    }

    fn close_editor(&mut self) {
        self.close_window();
    }

    fn call(&mut self, method: &str, data: &[u8]) -> Result<Vec<u8>> {
        self.preset_call(method, data)
    }

    fn save_state(&mut self) -> Result<Option<Vec<u8>>> {
        self.save_plugin_state()
    }

    fn load_state(&mut self, state: &[u8]) -> Result<()> {
        self.load_plugin_state(state)
    }
}

/// The processing mode of a VST3 setup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Processing {
    /// `kRealtime`: blocks come at the speed of the sound.
    Realtime,
    /// `kOffline`: a render, where blocks come as fast as they are made.
    Offline,
}

/// Set the processor up again for blocks of at most `max_block` frames at
/// `sample_rate`, in `mode`, and give whether the plugin took the setup.
/// VST3 changes a processing setup only while the processor is stopped and
/// the component is inactive, so this stops both first and starts them
/// again after, also when the plugin refuses the setup.
///
/// # Safety
/// Call it on the main thread, with live objects of one plugin, while the
/// audio thread is not in `process` (hold `Shared::run`).
unsafe fn set_up_again(
    component: &ComPtr<IComponent>,
    processor: &ComPtr<IAudioProcessor>,
    max_block: i32,
    sample_rate: f64,
    mode: Processing,
) -> bool {
    let mut setup = ProcessSetup {
        processMode: match mode {
            Processing::Offline => OFFLINE,
            Processing::Realtime => REALTIME,
        },
        symbolicSampleSize: SAMPLE_32,
        maxSamplesPerBlock: max_block,
        sampleRate: sample_rate,
    };
    // SAFETY: The caller keeps the contract above; `setup` lives through the call.
    unsafe {
        processor.setProcessing(0);
        component.setActive(0);
        let took = processor.setupProcessing(&raw mut setup) == OK;
        component.setActive(1);
        processor.setProcessing(1);
        took
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use vst3::Steinberg::Vst::ProcessModes_::{kOffline, kRealtime};
    use vst3::Steinberg::*;
    use vst3::{Class, ComWrapper};

    use super::*;

    #[test]
    fn only_a_used_visit_with_no_edit_marks_the_state_and_only_once() {
        let rows = [(false, false, false), (false, true, false), (true, true, false), (true, false, true)];
        for (used, edited, marks) in rows {
            let mut visit = Visit { used, edited };
            assert_eq!([visit.take_use(), visit.take_use()], [marks, false], "used {used}, edited {edited}");
        }
    }

    /// A call of the host to the fake plugin.
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Call {
        Processing(bool),
        Active(bool),
        Setup(i32),
    }

    /// A plugin that records the calls that set up its processing (a spy),
    /// and does not implement the other calls.
    #[derive(Default)]
    struct Spy {
        calls: RefCell<Vec<Call>>,
    }

    impl Spy {
        fn push(&self, call: Call) -> tresult {
            self.calls.borrow_mut().push(call);
            OK
        }
    }

    impl Class for Spy {
        type Interfaces = (IComponent, IAudioProcessor);
    }

    impl IPluginBaseTrait for Spy {
        unsafe fn initialize(&self, _context: *mut FUnknown) -> tresult {
            OK
        }
        unsafe fn terminate(&self) -> tresult {
            OK
        }
    }

    impl IComponentTrait for Spy {
        unsafe fn getControllerClassId(&self, _class_id: *mut TUID) -> tresult {
            kNotImplemented
        }
        unsafe fn setIoMode(&self, _mode: IoMode) -> tresult {
            kNotImplemented
        }
        unsafe fn getBusCount(&self, _kind: MediaType, _dir: BusDirection) -> int32 {
            0
        }
        unsafe fn getBusInfo(
            &self,
            _kind: MediaType,
            _dir: BusDirection,
            _index: int32,
            _bus: *mut BusInfo,
        ) -> tresult {
            kNotImplemented
        }
        unsafe fn getRoutingInfo(&self, _in: *mut RoutingInfo, _out: *mut RoutingInfo) -> tresult {
            kNotImplemented
        }
        unsafe fn activateBus(
            &self,
            _kind: MediaType,
            _dir: BusDirection,
            _index: int32,
            _state: TBool,
        ) -> tresult {
            kNotImplemented
        }
        unsafe fn setActive(&self, state: TBool) -> tresult {
            self.push(Call::Active(state != 0))
        }
        unsafe fn setState(&self, _state: *mut IBStream) -> tresult {
            kNotImplemented
        }
        unsafe fn getState(&self, _state: *mut IBStream) -> tresult {
            kNotImplemented
        }
    }

    impl IAudioProcessorTrait for Spy {
        unsafe fn setBusArrangements(
            &self,
            _inputs: *mut SpeakerArrangement,
            _ins: int32,
            _outputs: *mut SpeakerArrangement,
            _outs: int32,
        ) -> tresult {
            kNotImplemented
        }
        unsafe fn getBusArrangement(
            &self,
            _dir: BusDirection,
            _index: int32,
            _arrangement: *mut SpeakerArrangement,
        ) -> tresult {
            kNotImplemented
        }
        unsafe fn canProcessSampleSize(&self, _size: int32) -> tresult {
            OK
        }
        unsafe fn getLatencySamples(&self) -> uint32 {
            0
        }
        unsafe fn setupProcessing(&self, setup: *mut ProcessSetup) -> tresult {
            // SAFETY: The host gives a live setup for the length of the call.
            self.push(Call::Setup(unsafe { (*setup).processMode }))
        }
        unsafe fn setProcessing(&self, state: TBool) -> tresult {
            self.push(Call::Processing(state != 0))
        }
        unsafe fn process(&self, _data: *mut ProcessData) -> tresult {
            kNotImplemented
        }
        unsafe fn getTailSamples(&self) -> uint32 {
            0
        }
    }

    /// The calls that a plugin gets when `Vst3Controller::set_offline`
    /// sets it up in `mode`.
    fn calls_to_set_up(mode: Processing) -> Vec<Call> {
        let spy = ComWrapper::new(Spy::default());
        let component = spy.to_com_ptr::<IComponent>().unwrap();
        let processor = spy.to_com_ptr::<IAudioProcessor>().unwrap();
        // SAFETY: The test thread is the only thread, and the objects are live.
        assert!(unsafe { set_up_again(&component, &processor, 512, 48000.0, mode) });
        spy.calls.take()
    }

    #[test]
    fn a_render_sets_the_processor_up_offline_and_then_realtime_again() {
        let stop = [Call::Processing(false), Call::Active(false)];
        let start = [Call::Active(true), Call::Processing(true)];
        for (mode, vst3_mode) in [(Processing::Offline, kOffline), (Processing::Realtime, kRealtime)] {
            let want = [&stop[..], &[Call::Setup(vst3_mode as i32)], &start[..]].concat();
            assert_eq!(calls_to_set_up(mode), want, "set up in {mode:?}");
        }
    }
}
