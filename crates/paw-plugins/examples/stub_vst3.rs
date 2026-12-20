//! A VST3 instrument for tests, built as `libstub_vst3.so` by `cargo test
//! -p paw-plugins` (or `cargo build --example stub_vst3`). The test puts it
//! in a bundle `stub.vst3` as `Contents/x86_64-linux/stub.so`. It is one
//! object that is the component, the processor and the edit controller,
//! with two parameters: `Level` (id 100), the level it puts out on both
//! channels, and `Tone` (id 200), which does nothing.
//!
//! It calls the host from a thread of its own, as a plugin behind a bridge
//! such as yabridge does. When the host gives it the component handler, it
//! asks for a restart (`kParamValuesChanged`) and tells of its level with
//! no gesture from a new thread. `stub_vst3_move` sets both values in its
//! controller, as a person who moves them in its window, and tells the host
//! from a new thread: the level in a gesture, the tone with a restart.
//! `stub_vst3_foreign_calls` counts the host's calls of its controller that
//! came on another thread than the one that created it.
//! `stub_vst3_long_gesture` tells of a gesture with many edits in it.
//! `stub_vst3_restart` sets the latency of the processor and asks for a
//! restart, and `stub_vst3_activations` counts the activations.
//! `stub_vst3_dirty` marks the state as changed.
//!
//! A second class, `Paw Stub MIDI`, is played by MIDI only, as a JUCE
//! instrument with no parameters of its own: it has a hidden `Bypass`
//! and a parameter `MIDI CC <channel>|<controller>` for each of the 16
//! channels and 130 controllers, which `IMidiMapping` assigns. It puts out
//! the value of controller 1 on the second channel (`MOD_ON_2`), from
//! the frame of each point of the parameter's queue. It is keyswitched as
//! SFZ's `sw_last` is: a key below 32 chooses what the notes after it
//! play, and while a note sounds its right side puts out the key that was
//! chosen when the note started, / 128, in place of the level.

#![expect(clippy::unwrap_used, reason = "the stub plugin of the tests: a failed unwrap is a failed test")]
#![expect(clippy::cast_possible_truncation, reason = "a level of 0 to 1 as a sample")]

use std::ffi::{c_char, c_void};
use std::ptr;
use std::sync::atomic::AtomicU32;
use std::sync::atomic::AtomicU64;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Mutex, OnceLock};
use std::thread::ThreadId;

use vst3::Steinberg::Vst::BusInfo_::BusFlags_::kDefaultActive;
use vst3::Steinberg::Vst::RestartFlags_::kParamValuesChanged;
use vst3::Steinberg::Vst::SpeakerArr::kStereo;
use vst3::Steinberg::Vst::*;
use vst3::Steinberg::*;
use vst3::{Class, ComPtr, ComRef, ComWrapper, Interface};

const AUDIO: MediaType = 0;
const EVENT: MediaType = 1;
const INPUT: BusDirection = 0;
const OUTPUT: BusDirection = 1;
const MAIN: BusType = 0;
const LEVEL: ParamID = 100;
const TONE: ParamID = 200;
const CLASS: TUID = [7; 16];
const MIDI_CLASS: TUID = [8; 16];
/// The id of the hidden bypass of `Paw Stub MIDI`.
const BYPASS: ParamID = 1;
/// The id of the first `MIDI CC` parameter: channel 0, controller 0.
const FIRST_CC: ParamID = 1000;
/// MIDI channels, and controllers on each (128, aftertouch and the pitch wheel).
const CHANNELS: i32 = 16;
const CONTROLLERS: i32 = 130;
/// The parameter of controller 1 on the second channel.
const MOD_ON_2: ParamID = FIRST_CC + CONTROLLERS as ParamID + 1;

fn cc_param(channel: i32, controller: i32) -> ParamID {
    FIRST_CC + ParamID::try_from(channel * CONTROLLERS + controller).unwrap()
}

/// The controller's values of `LEVEL` and `TONE`, as `f64` bits.
static VALUES: [AtomicU64; 2] = [AtomicU64::new(0x3FE0_0000_0000_0000), AtomicU64::new(0x3FE0_0000_0000_0000)];
/// The processor's level, as `f64` bits.
static PLAYED: AtomicU64 = AtomicU64::new(0x3FE0_0000_0000_0000);
static HANDLER: Mutex<Option<ComPtr<IComponentHandler>>> = Mutex::new(None);
static CREATOR: OnceLock<ThreadId> = OnceLock::new();
static FOREIGN_CALLS: AtomicU32 = AtomicU32::new(0);
/// The frames of latency that the processor says it has.
static LATENCY: AtomicU32 = AtomicU32::new(0);
/// The times the component was activated.
static ACTIVATIONS: AtomicU32 = AtomicU32::new(0);
/// The keys below this one are keyswitches of `Paw Stub MIDI`.
const LOWEST_NOTE: i16 = 32;
/// The keyswitch chosen last, and the one that the sounding note started
/// with: `u32::MAX` while no note sounds.
static CHOSEN: AtomicU32 = AtomicU32::new(0);
static SOUNDING: AtomicU32 = AtomicU32::new(u32::MAX);

fn slot(id: ParamID) -> Option<&'static AtomicU64> {
    match id {
        LEVEL => Some(&VALUES[0]),
        TONE => Some(&VALUES[1]),
        _ => None,
    }
}

fn value(id: ParamID) -> f64 {
    slot(id).map_or(0.0, |slot| f64::from_bits(slot.load(Relaxed)))
}

/// Count a call of the controller that comes on another thread than the
/// creator's.
fn controller_call() {
    if CREATOR.get() != Some(&std::thread::current().id()) {
        FOREIGN_CALLS.fetch_add(1, Relaxed);
    }
}

/// Make `calls` with the host's component handler on a new thread, and
/// wait for it.
fn from_another_thread(calls: impl FnOnce(&ComPtr<IComponentHandler>) + Send) {
    let Some(handler) = HANDLER.lock().unwrap().clone() else {
        return;
    };
    std::thread::scope(|scope| {
        scope.spawn(|| calls(&handler)).join().unwrap();
    });
}

/// Tell the host of the level in a gesture.
///
/// # Safety
/// `handler` is the host's live component handler.
unsafe fn tell_level(handler: &ComPtr<IComponentHandler>) {
    // SAFETY: The caller gives a live handler.
    unsafe {
        handler.beginEdit(LEVEL);
        handler.performEdit(LEVEL, value(LEVEL));
        handler.endEdit(LEVEL);
    }
}

/// Set the level and the tone in the controller, and tell the host from
/// another thread: the level in a gesture, the tone with a restart.
#[unsafe(no_mangle)]
pub extern "C" fn stub_vst3_move(level: f64, tone: f64) {
    VALUES[0].store(level.to_bits(), Relaxed);
    VALUES[1].store(tone.to_bits(), Relaxed);
    from_another_thread(|handler| {
        // SAFETY: The handler is the host's, which lives while the plugin does.
        unsafe {
            tell_level(handler);
            handler.restartComponent(kParamValuesChanged);
        }
    });
}

/// Tell the host, from another thread, of a gesture on the level with
/// `edits` values in it: more than the host's queue holds loses its end.
#[unsafe(no_mangle)]
pub extern "C" fn stub_vst3_long_gesture(edits: u32) {
    from_another_thread(|handler| {
        // SAFETY: The handler is the host's, which lives while the plugin does.
        unsafe {
            handler.beginEdit(LEVEL);
            for _ in 0..edits {
                handler.performEdit(LEVEL, value(LEVEL));
            }
            handler.endEdit(LEVEL);
        }
    });
}

/// Set the latency of the processor, and ask the host for a restart with
/// `flags` from another thread.
#[unsafe(no_mangle)]
pub extern "C" fn stub_vst3_restart(flags: i32, latency: u32) {
    LATENCY.store(latency, Relaxed);
    from_another_thread(|handler| {
        // SAFETY: The handler is the host's, which lives while the plugin does.
        unsafe { handler.restartComponent(flags) };
    });
}

/// Say to the host with `IComponentHandler2::setDirty`, from another
/// thread, that the state changed, as a plugin that shows no parameter
/// says of a change in its window.
#[unsafe(no_mangle)]
pub extern "C" fn stub_vst3_dirty() {
    from_another_thread(|handler| {
        if let Some(handler) = handler.cast::<IComponentHandler2>() {
            // SAFETY: The handler is the host's, which lives while the plugin does.
            unsafe { handler.setDirty(1) };
        }
    });
}

/// How many times the host activated the component.
#[unsafe(no_mangle)]
pub extern "C" fn stub_vst3_activations() -> u32 {
    ACTIVATIONS.load(Relaxed)
}

/// How many calls of the controller came on another thread than the one
/// that created the plugin.
#[unsafe(no_mangle)]
pub extern "C" fn stub_vst3_foreign_calls() -> u32 {
    FOREIGN_CALLS.load(Relaxed)
}

/// Copy `text` into a NUL-terminated array of C characters.
fn put_chars(to: &mut [c_char], text: &str) {
    for (slot, byte) in to.iter_mut().zip(text.bytes().chain([0])) {
        *slot = byte.cast_signed();
    }
}

/// Copy `text` into a NUL-terminated array of UTF-16 units.
fn put_wide(to: &mut [TChar], text: &str) {
    for (slot, unit) in to.iter_mut().zip(text.encode_utf16().chain([0])) {
        *slot = unit as TChar;
    }
}

/// The plugin. `midi` is the class `Paw Stub MIDI`.
struct Stub {
    midi: bool,
}

impl Class for Stub {
    type Interfaces = (IComponent, IAudioProcessor, IEditController, IMidiMapping);
}

impl IMidiMappingTrait for Stub {
    unsafe fn getMidiControllerAssignment(
        &self,
        bus: int32,
        channel: int16,
        controller: CtrlNumber,
        id: *mut ParamID,
    ) -> tresult {
        let (channel, controller) = (i32::from(channel), i32::from(controller));
        if !self.midi || bus != 0 || !(0..CHANNELS).contains(&channel) || !(0..CONTROLLERS).contains(&controller) {
            return kResultFalse;
        }
        // SAFETY: The host gives a `ParamID` to fill.
        unsafe { *id = cc_param(channel, controller) };
        kResultOk
    }
}

impl IPluginBaseTrait for Stub {
    unsafe fn initialize(&self, _context: *mut FUnknown) -> tresult {
        kResultOk
    }

    unsafe fn terminate(&self) -> tresult {
        *HANDLER.lock().unwrap() = None;
        kResultOk
    }
}

impl IComponentTrait for Stub {
    unsafe fn getControllerClassId(&self, _class_id: *mut TUID) -> tresult {
        kNotImplemented
    }

    unsafe fn setIoMode(&self, _mode: IoMode) -> tresult {
        kResultOk
    }

    unsafe fn getBusCount(&self, kind: MediaType, dir: BusDirection) -> int32 {
        i32::from(kind == AUDIO && dir == OUTPUT || self.midi && kind == EVENT && dir == INPUT)
    }

    unsafe fn getBusInfo(&self, kind: MediaType, dir: BusDirection, index: int32, bus: *mut BusInfo) -> tresult {
        // SAFETY: `getBusCount` reads only the fields of the stub.
        if index != 0 || unsafe { self.getBusCount(kind, dir) } == 0 {
            return kInvalidArgument;
        }
        // SAFETY: The host gives a `BusInfo` to fill.
        let bus = unsafe { &mut *bus };
        bus.mediaType = kind;
        bus.direction = dir;
        bus.channelCount = if kind == EVENT { 16 } else { 2 };
        put_wide(&mut bus.name, if kind == EVENT { "MIDI" } else { "Out" });
        bus.busType = MAIN;
        bus.flags = kDefaultActive;
        kResultOk
    }

    unsafe fn getRoutingInfo(&self, _in: *mut RoutingInfo, _out: *mut RoutingInfo) -> tresult {
        kNotImplemented
    }

    unsafe fn activateBus(&self, _kind: MediaType, _dir: BusDirection, _index: int32, _state: TBool) -> tresult {
        kResultOk
    }

    unsafe fn setActive(&self, state: TBool) -> tresult {
        if state != 0 {
            ACTIVATIONS.fetch_add(1, Relaxed);
        }
        kResultOk
    }

    unsafe fn setState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn getState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }
}

impl IAudioProcessorTrait for Stub {
    unsafe fn setBusArrangements(
        &self,
        _inputs: *mut SpeakerArrangement,
        _ins: int32,
        _outputs: *mut SpeakerArrangement,
        _outs: int32,
    ) -> tresult {
        kResultOk
    }

    unsafe fn getBusArrangement(&self, _dir: BusDirection, index: int32, arrangement: *mut SpeakerArrangement) -> tresult {
        if index != 0 {
            return kInvalidArgument;
        }
        // SAFETY: The host gives a `SpeakerArrangement` to fill.
        unsafe { *arrangement = kStereo };
        kResultOk
    }

    unsafe fn canProcessSampleSize(&self, size: int32) -> tresult {
        if size == 0 { kResultOk } else { kResultFalse }
    }

    unsafe fn getLatencySamples(&self) -> uint32 {
        LATENCY.load(Relaxed)
    }

    unsafe fn setupProcessing(&self, _setup: *mut ProcessSetup) -> tresult {
        kResultOk
    }

    unsafe fn setProcessing(&self, _state: TBool) -> tresult {
        kResultOk
    }

    unsafe fn process(&self, data: *mut ProcessData) -> tresult {
        let mut points = Vec::new();
        // SAFETY: The host gives live process data, with its parameter changes and output buses, for the call.
        unsafe {
            let data = &*data;
            if let Some(changes) = ComRef::from_raw(data.inputParameterChanges) {
                for index in 0..changes.getParameterCount() {
                    let Some(queue) = ComRef::from_raw(changes.getParameterData(index)) else {
                        continue;
                    };
                    if queue.getParameterId() == self.played_param() {
                        for point in 0..queue.getPointCount() {
                            let (mut offset, mut value) = (0, 0.0);
                            if queue.getPoint(point, &raw mut offset, &raw mut value) == kResultOk {
                                points.push((usize::try_from(offset).unwrap_or(0), value));
                            }
                        }
                    }
                }
            }
            let frames = usize::try_from(data.numSamples).unwrap_or(0);
            let switched = if self.midi { keyswitched(data.inputEvents, frames) } else { Vec::new() };
            if data.numOutputs > 0 {
                let out = &*data.outputs;
                let mut levels = vec![f64::from_bits(PLAYED.load(Relaxed)) as f32; frames];
                for &(offset, value) in &points {
                    levels[offset.min(frames)..].fill(value as f32);
                    PLAYED.store(value.to_bits(), Relaxed);
                }
                for channel in 0..usize::try_from(out.numChannels).unwrap_or(0) {
                    let buffer = *out.__field0.channelBuffers32.add(channel);
                    let played = std::slice::from_raw_parts_mut(buffer, frames);
                    played.copy_from_slice(&levels);
                    if channel == 1 {
                        for (sample, key) in played.iter_mut().zip(&switched) {
                            *sample = key.unwrap_or(*sample);
                        }
                    }
                }
            }
        }
        kResultOk
    }

    unsafe fn getTailSamples(&self) -> uint32 {
        0
    }
}

impl IEditControllerTrait for Stub {
    unsafe fn setComponentState(&self, _state: *mut IBStream) -> tresult {
        controller_call();
        kResultOk
    }

    unsafe fn setState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn getState(&self, _state: *mut IBStream) -> tresult {
        kResultOk
    }

    unsafe fn getParameterCount(&self) -> int32 {
        if self.midi { 1 + CHANNELS * CONTROLLERS } else { 2 }
    }

    unsafe fn getParameterInfo(&self, index: int32, info: *mut ParameterInfo) -> tresult {
        use ParameterInfo_::ParameterFlags_::{kCanAutomate, kIsBypass, kIsHidden};
        let (id, title, flags) = match (self.midi, index) {
            (false, 0) => (LEVEL, "Level".to_owned(), kCanAutomate),
            (false, 1) => (TONE, "Tone".to_owned(), kCanAutomate),
            (true, 0) => (BYPASS, "Bypass".to_owned(), kIsBypass | kIsHidden),
            (true, 1..) if index <= CHANNELS * CONTROLLERS => {
                let (channel, controller) = ((index - 1) / CONTROLLERS, (index - 1) % CONTROLLERS);
                (cc_param(channel, controller), format!("MIDI CC {channel}|{controller}"), 0)
            }
            _ => return kInvalidArgument,
        };
        // SAFETY: The host gives a `ParameterInfo` to fill.
        let info = unsafe { &mut *info };
        info.id = id;
        put_wide(&mut info.title, &title);
        put_wide(&mut info.shortTitle, &title);
        info.defaultNormalizedValue = 0.5;
        info.flags = flags as int32;
        kResultOk
    }

    unsafe fn getParamStringByValue(&self, _id: ParamID, _value: ParamValue, _string: *mut String128) -> tresult {
        kNotImplemented
    }

    unsafe fn getParamValueByString(&self, _id: ParamID, _string: *mut TChar, _value: *mut ParamValue) -> tresult {
        kNotImplemented
    }

    unsafe fn normalizedParamToPlain(&self, _id: ParamID, value: ParamValue) -> ParamValue {
        value
    }

    unsafe fn plainParamToNormalized(&self, _id: ParamID, value: ParamValue) -> ParamValue {
        value
    }

    unsafe fn getParamNormalized(&self, id: ParamID) -> ParamValue {
        controller_call();
        value(id)
    }

    unsafe fn setParamNormalized(&self, id: ParamID, value: ParamValue) -> tresult {
        controller_call();
        match slot(id) {
            Some(slot) => {
                slot.store(value.to_bits(), Relaxed);
                kResultOk
            }
            None => kInvalidArgument,
        }
    }

    unsafe fn setComponentHandler(&self, handler: *mut IComponentHandler) -> tresult {
        controller_call();
        // SAFETY: The host gives its live handler, or null.
        *HANDLER.lock().unwrap() = unsafe { ComRef::from_raw(handler) }.map(|handler| handler.to_com_ptr());
        from_another_thread(|handler| {
            // SAFETY: The handler is the host's, which lives while the plugin does.
            unsafe {
                handler.restartComponent(kParamValuesChanged);
                handler.performEdit(LEVEL, value(LEVEL));
            }
        });
        kResultOk
    }

    unsafe fn createView(&self, _name: FIDString) -> *mut IPlugView {
        ptr::null_mut()
    }
}

impl Stub {
    /// The parameter whose value it puts out.
    fn played_param(&self) -> ParamID {
        if self.midi { MOD_ON_2 } else { LEVEL }
    }
}

/// What `Paw Stub MIDI` puts out on its right side for each frame of a
/// block of `frames` with the note events of `events`: the keyswitch that
/// the sounding note started with / 128, from the frame of each event, or
/// `None` while no note sounds.
///
/// # Safety
/// `events` is the host's live event list of the block, or null.
unsafe fn keyswitched(events: *mut IEventList, frames: usize) -> Vec<Option<f32>> {
    let level = || match SOUNDING.load(Relaxed) {
        u32::MAX => None,
        key => Some(u8::try_from(key).map_or(0.0, f32::from) / 128.0),
    };
    let mut out = vec![level(); frames];
    // SAFETY: The caller gives the host's live list or null.
    let Some(events) = (unsafe { ComRef::from_raw(events) }) else {
        return out;
    };
    // SAFETY: The list lives for the call of `process`; each `Event` is written by the host.
    unsafe {
        for index in 0..events.getEventCount() {
            let mut event: Event = std::mem::zeroed();
            if events.getEvent(index, &raw mut event) != kResultOk {
                continue;
            }
            let at = usize::try_from(event.sampleOffset).unwrap_or(0).min(frames);
            match u32::from(event.r#type) {
                Event_::EventTypes_::kNoteOnEvent => {
                    let pitch = event.__field0.noteOn.pitch;
                    if pitch < LOWEST_NOTE {
                        CHOSEN.store(u32::try_from(pitch).unwrap_or(0), Relaxed);
                    } else {
                        SOUNDING.store(CHOSEN.load(Relaxed), Relaxed);
                    }
                }
                Event_::EventTypes_::kNoteOffEvent if event.__field0.noteOff.pitch >= LOWEST_NOTE => {
                    SOUNDING.store(u32::MAX, Relaxed);
                }
                _ => continue,
            }
            out[at..].fill(level());
        }
    }
    out
}

struct Factory;

/// The classes of the module: their ids and names.
const CLASSES: [(TUID, &str); 2] = [(CLASS, "Paw Stub"), (MIDI_CLASS, "Paw Stub MIDI")];

impl Class for Factory {
    type Interfaces = (IPluginFactory, IPluginFactory2);
}

impl IPluginFactoryTrait for Factory {
    unsafe fn getFactoryInfo(&self, info: *mut PFactoryInfo) -> tresult {
        // SAFETY: The host gives a `PFactoryInfo` to fill.
        let info = unsafe { &mut *info };
        put_chars(&mut info.vendor, "paw tests");
        kResultOk
    }

    unsafe fn countClasses(&self) -> int32 {
        int32::try_from(CLASSES.len()).unwrap()
    }

    unsafe fn getClassInfo(&self, index: int32, info: *mut PClassInfo) -> tresult {
        let Some(&(cid, name)) = usize::try_from(index).ok().and_then(|i| CLASSES.get(i)) else {
            return kInvalidArgument;
        };
        // SAFETY: The host gives a `PClassInfo` to fill.
        let info = unsafe { &mut *info };
        info.cid = cid;
        info.cardinality = PClassInfo_::ClassCardinality_::kManyInstances.cast_signed();
        put_chars(&mut info.category, "Audio Module Class");
        put_chars(&mut info.name, name);
        kResultOk
    }

    unsafe fn createInstance(&self, cid: FIDString, iid: FIDString, obj: *mut *mut c_void) -> tresult {
        // SAFETY: The host gives a class id and an interface id of 16 bytes each, and a place for the object.
        unsafe {
            *obj = ptr::null_mut();
            let cid = *cid.cast::<TUID>();
            if !CLASSES.iter().any(|&(class, _)| class == cid) {
                return kInvalidArgument;
            }
            let _ = CREATOR.set(std::thread::current().id());
            let stub = ComWrapper::new(Stub { midi: cid == MIDI_CLASS });
            let iid = (*iid.cast::<TUID>()).map(i8::cast_unsigned);
            if iid == IComponent::IID {
                *obj = stub.to_com_ptr::<IComponent>().unwrap().into_raw().cast();
            } else if iid == IEditController::IID {
                *obj = stub.to_com_ptr::<IEditController>().unwrap().into_raw().cast();
            } else {
                return kNoInterface;
            }
        }
        kResultOk
    }
}

impl IPluginFactory2Trait for Factory {
    unsafe fn getClassInfo2(&self, index: int32, info: *mut PClassInfo2) -> tresult {
        let Some(&(cid, name)) = usize::try_from(index).ok().and_then(|i| CLASSES.get(i)) else {
            return kInvalidArgument;
        };
        // SAFETY: The host gives a `PClassInfo2` to fill.
        let info = unsafe { &mut *info };
        info.cid = cid;
        put_chars(&mut info.category, "Audio Module Class");
        put_chars(&mut info.name, name);
        put_chars(&mut info.subCategories, "Instrument");
        put_chars(&mut info.vendor, "paw tests");
        put_chars(&mut info.version, "1.0");
        kResultOk
    }
}

/// The entry of a VST3 module.
#[unsafe(no_mangle)]
pub extern "system" fn GetPluginFactory() -> *mut IPluginFactory {
    ComWrapper::new(Factory).to_com_ptr::<IPluginFactory>().unwrap().into_raw()
}
