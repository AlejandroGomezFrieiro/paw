//! The messages the main thread sends the audio thread, and what goes back to be freed.

use paw_types::{EventKind, TempoMap};
use rtrb::Producer;

use crate::automation::Automation;
use crate::clip::ClipSet;
use crate::device::Device;
use crate::launch::{Launch, Slots};
use crate::midi_filter::MidiFilter;
use crate::midi_out::{ClockPorts, MidiOutQueue};
use crate::pool::Pool;
use crate::preview::Preview;
use crate::record::Take;
use crate::plan::GraphPlan;
use crate::plan::modulation::ModTarget;
use crate::slot::{DeviceSlot, ProcessorSlot, PartSlot};

use super::device_rt::{KeyBuf, OutBufs};
use super::schedule::Schedule;
use super::part::PartRt;

pub enum Msg {
    InsertPart {
        slot: PartSlot,
        part: Box<PartRt>,
    },
    RemovePart {
        slot: PartSlot,
    },
    SetSchedule(Box<Schedule>),
    SetMix {
        slot: PartSlot,
        gain: f32,
        pan: f32,
        mute: bool,
        /// Silenced by another part's solo (see `PartRt::quiet`).
        quiet: bool,
        /// The part takes one channel: the converter `mono` sums what
        /// plays into it before its devices.
        mono: bool,
    },
    /// Put a device in a slot. [`Msg::insert_device`] makes it.
    InsertDevice {
        slot: DeviceSlot,
        device: Box<dyn Device>,
        loudness: DeviceLoudness,
    },
    /// Give a device a buffer for its side-chain, which the part it listens
    /// to fills each block, or take it away with `None`.
    SetKey {
        device: DeviceSlot,
        key: Option<Box<KeyBuf>>,
    },
    /// Give a device buffers for its further output pairs, as many as are
    /// routed somewhere, or take them away with `None`.
    SetOutputs {
        device: DeviceSlot,
        outs: Option<Box<OutBufs>>,
    },
    RemoveDevice {
        slot: DeviceSlot,
    },
    /// The plan of the chain a processor runs (see [`crate::plan`]). A
    /// plan of another shape fades the old one out and itself in while the
    /// song plays; a plan of the same shape (other values) goes on from
    /// the state of the old one.
    SetGraph {
        slot: ProcessorSlot,
        plan: Box<GraphPlan>,
    },
    /// The part's own time, which its devices see (a subproject's bars),
    /// or `None` for the song's.
    SetLocalTime {
        part: PartSlot,
        time: Option<Box<crate::LocalTime>>,
    },
    SetParam {
        device: DeviceSlot,
        param: u32,
        value: f32,
    },
    SetBypass {
        device: DeviceSlot,
        bypass: bool,
    },
    /// The wet/dry mix and gain the host puts around a device (see `host`).
    SetHost {
        device: DeviceSlot,
        path: Box<crate::host::HostPath>,
    },
    /// The parameters of a device that links of its chain move, each with
    /// its base value (see [`crate::plan::modulation`]); `None` for none.
    SetModTargets {
        device: DeviceSlot,
        targets: Option<Box<[ModTarget]>>,
    },
    /// Frames the device's output is behind its input, for the dry signal.
    SetDeviceLatency {
        device: DeviceSlot,
        frames: u32,
    },
    SetClips {
        part: PartSlot,
        clips: Box<ClipSet>,
    },
    /// Take out and put in some of the pieces of a part's clips (see
    /// [`ClipSet::edit`]): what an edit of a few clips sends.
    EditClips {
        part: PartSlot,
        edit: Box<crate::clip::PieceEdit>,
    },
    /// While playing, the lanes set the part's fader, pan and device
    /// parameters at the start of each block, over whatever was set directly.
    SetAutomation {
        part: PartSlot,
        automation: Box<Automation>,
    },
    /// The devices already hold the states their state lanes give at the
    /// play position (a render gave them before it started): the next
    /// `Play` does not give them again.
    StatesHeld,
    /// Follow a new tempo map from the next block on.
    SetTempoMap(Box<TempoMap>),
    /// Change the first tempo of the map, keeping its other points.
    SetTempo(f64),
    /// Change the first signature of the map, keeping its other points.
    SetTimeSig {
        num: u32,
        den: u32,
    },
    SetLoop {
        enabled: bool,
        start: f64,
        end: f64,
    },
    SetMetronome(bool),
    /// The metronome's gain (1 for its own level), whether the first beat
    /// of a bar is higher, and the first output channel (from 1) of the
    /// pair it plays on, or 0 for with the song.
    SetClick {
        gain: f32,
        accent: bool,
        output: u16,
    },
    Play,
    /// Count in, then play: click `clicks` times, `every` frames apart and
    /// the first of every `per_bar` higher, and start playing on the frame
    /// `frames` from now, where the next click would have been. The clicks
    /// are heard as late as the song is (the schedule's latency), so that
    /// they lead into it evenly. [`Msg::Stop`] calls it off.
    CountIn {
        frames: u64,
        every: f64,
        clicks: u32,
        per_bar: u32,
    },
    Stop,
    Seek(f64),
    /// A note played live rather than from a clip, delivered at the next block.
    Live {
        part: PartSlot,
        event: EventKind,
    },
    /// Which input channels a part takes (`channels` is 0 for none), whether
    /// they are heard, and whether the part records them (`armed`).
    SetInput {
        part: PartSlot,
        first: usize,
        channels: usize,
        monitor: bool,
        armed: bool,
    },
    /// Which MIDI input a part takes: a port's key
    /// ([`crate::midi::port_key`]) or 0 for all, a channel from 1 to 16 or 0
    /// for all; whether it plays that input (`heard`), and whether it
    /// records it (`armed`).
    SetMidiInput {
        part: PartSlot,
        port: u32,
        channel: u8,
        heard: bool,
        armed: bool,
    },
    /// The MIDI output port a part sends what it plays to, by its key (0
    /// for none), on a channel from 1 to 16 or 0 for each message's own,
    /// in a form for ports that take no MIDI 2.0.
    SetMidiOutput {
        part: PartSlot,
        port: u32,
        channel: u8,
        form: paw_types::midi_form::Form,
    },
    /// Where MIDI output goes: the queue a sender thread reads (see
    /// [`EngineHandle::midi_output`]), or nowhere.
    SetMidiOut(Option<Box<MidiOutQueue>>),
    /// The ports that get the song's clock: ticks while the song plays,
    /// and Start, Continue, Stop and the song position as it starts, stops
    /// and jumps. Empty for none.
    SetClockOut(ClockPorts),
    /// Start capturing into a take, or stop with `None`.
    SetTake(Option<Box<Take>>),
    /// A note as if it came from a MIDI input port, by its key (0 for none
    /// in particular, which only parts that take every port hear).
    MidiIn {
        port: u32,
        kind: EventKind,
    },
    /// The controls of MIDI input that parts do not get (see
    /// [`crate::midi_filter`]), in place of those before.
    SetMidiFilter(Box<MidiFilter>),
    /// Worker threads to process parts on, or `None` for the audio thread alone.
    SetPool(Option<Box<Pool>>),
    /// The clips in a part's slots, to be launched.
    SetSlots {
        part: PartSlot,
        slots: Box<Slots>,
    },
    /// Launch slots, stop them or go back to the arrangement, each part on
    /// the first boundary of its quantize from where the engine is when it
    /// takes the message (at once while stopped). Launches sent together
    /// are timed together.
    Launch(Box<[Launch]>),
    /// Where a copy of what is played goes, left and right interleaved, for
    /// someone listening elsewhere (see [`EngineHandle::monitor`]), or nowhere.
    SetMonitor(Option<Box<Producer<f32>>>),
    /// A sound file to hear over everything else, outside the project (see
    /// [`crate::preview`]), or silence with `None`. What played before fades
    /// out.
    SetPreview(Option<Box<Preview>>),
    /// The level of the file being heard, as a linear gain.
    SetPreviewGain(f32),
    /// Whether devices at rest are left asleep through silent blocks (see
    /// [`Device::resting`]). The sound is the same either way.
    SetSleep(bool),
    /// The quality the built-in devices play at, from the next block on
    /// (see [`Quality`](crate::Quality)). Only the live engine takes it: an
    /// engine made for a render stays at full quality.
    SetQuality(crate::Quality),
    /// What the meter of each strip reads, from the next block on (see
    /// [`StripMeter`](crate::StripMeter)).
    SetStripMeter(crate::StripMeter),
}

/// The window that measures the loudness of a device's output. The thread
/// that sends the device makes it and the garbage takes it back, so the
/// audio thread does not write new memory for it, and a slot of the table
/// of devices stays small.
pub struct DeviceLoudness(pub(super) Box<crate::plan::LoudnessWindow>);

impl Msg {
    /// Put `device` in `slot`, with an empty loudness window.
    pub fn insert_device(slot: DeviceSlot, device: Box<dyn Device>) -> Self {
        Self::InsertDevice { slot, device, loudness: DeviceLoudness(Box::default()) }
    }
}

/// A value that the audio thread lets go of. The garbage queue takes it to
/// another thread, which drops it there, so that the audio thread frees no
/// memory. A box of any sized type, or of a device, becomes one with no
/// allocation: its pointer moves.
#[expect(dead_code, reason = "held only to be dropped off the audio thread")]
pub(super) enum Garbage {
    Boxed(Box<dyn Send>),
    ModTargets(Box<[ModTarget]>),
    Launches(Box<[Launch]>),
}

impl<T: Send + 'static> From<Box<T>> for Garbage {
    fn from(value: Box<T>) -> Self {
        Self::Boxed(value)
    }
}

impl From<Box<dyn Device>> for Garbage {
    fn from(device: Box<dyn Device>) -> Self {
        Self::Boxed(device)
    }
}

impl From<Box<[ModTarget]>> for Garbage {
    fn from(targets: Box<[ModTarget]>) -> Self {
        Self::ModTargets(targets)
    }
}

impl From<Box<[Launch]>> for Garbage {
    fn from(launches: Box<[Launch]>) -> Self {
        Self::Launches(launches)
    }
}
