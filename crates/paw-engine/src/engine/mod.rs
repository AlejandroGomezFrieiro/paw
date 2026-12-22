//! The audio-thread side of the engine and the handle the main thread drives it with.
//!
//! Ownership rule: anything the audio thread uses is built on the main thread,
//! sent over as a `Box`, and sent back through the garbage queue when replaced.
//! The audio thread itself never allocates or frees.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

mod apply;
mod click;
mod clock;
mod clock_out;
mod device_rt;
mod graph;
mod guarded;
mod handle;
mod msg;
mod process;
mod regions;
mod rest;
mod schedule;
mod shared;
mod stats;
mod strip_meter;
mod part;
mod work;

use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;

use paw_types::{Ctl, EventKind, TempoMap, automation::next_point};
use rtrb::{Consumer, Producer, PushError, RingBuffer};

use crate::midi_filter::MidiFilter;
use crate::midi_out::MidiOutQueue;
use crate::pool::Pool;
use crate::preview::Preview;
use crate::record::{MidiCapture, Take};
use crate::slot::{DeviceSlot, PartSlot};

use clock::PlayHead;

pub use device_rt::{KeyBuf, OutBufs, key_buf, out_bufs};
pub use handle::{EngineHandle, Patience, QueueFull};
pub use msg::{DeviceLoudness, Msg};
pub use rest::Waker;
pub use schedule::{SchedEntry, Schedule, WorkClock};
pub use shared::Shared;
pub use strip_meter::StripMeter;
pub use stats::{BLOCK_BUCKETS, BLOCK_STATS_FLOOR_NS, BlockStats, BlockSummary};
pub use part::{Delay, KeyRt, MAX_DELAY, OutRt, SendRt, PartRt};

pub(crate) use regions::mix_audio_constant;

use click::{CLICK_FRAMES, Click, Count};
use clock_out::ClockOut;
use device_rt::DeviceRt;
use guarded::Guarded;
use msg::Garbage;
use rest::Rest;

/// Largest block handed to devices. Longer callbacks are split.
pub const MAX_BLOCK: usize = 1024;
/// Processors the engine has room for: one for each strip, bus and master
/// node of the project graph.
pub const MAX_SLOTS: usize = 1024;
pub const MAX_DEVICES: usize = 8192;
/// Input channels beyond this many are ignored.
pub const MAX_INPUTS: usize = 32;

const MSG_CAPACITY: usize = 16384;
const GARBAGE_CAPACITY: usize = 16384;
const MIDI_IN_CAPACITY: usize = 4096;
const METER_FALL_SECONDS: f32 = 0.3;
/// The time over which a loudness meter takes the mean power of a signal.
const LOUDNESS_SECONDS: f64 = 3.0;
/// How long a plan of another shape fades out, and the new one in.
const PLAN_FADE_SECONDS: f64 = 0.005;

/// `Engine::new` writes a slot of the device table for each of the
/// `MAX_DEVICES` slots, at each start and for each offline render. A large
/// state of a device goes behind a `Box` that the main thread makes.
const _: () = assert!(
    size_of::<Guarded<Option<DeviceRt>>>() <= 128,
    "a slot of the device table is over 128 bytes"
);

#[expect(clippy::struct_excessive_bools, reason = "independent flags of the engine; one bitflags type for them is open work")]
pub struct Engine {
    sample_rate: f64,
    /// The K-weighting and the parts of a loudness window at this rate.
    loudness: crate::plan::LoudnessSpec,
    /// The windows of the strip meters at this rate.
    strip_spec: strip_meter::StripSpec,
    parts: Vec<Guarded<Option<Box<PartRt>>>>,
    devices: Vec<Guarded<Option<DeviceRt>>>,
    pool: Option<Box<Pool>>,
    schedule: Option<Box<Schedule>>,
    rx: Consumer<Msg>,
    garbage: Producer<Garbage>,
    shared: Arc<Shared>,
    /// Taken out while a block is processed, so that the parts can read
    /// it while the engine is borrowed; always there between blocks.
    map: Option<Box<TempoMap>>,
    playing: bool,
    /// Where the song plays: a frame count from an anchor beat (see
    /// [`PlayHead`]).
    head: PlayHead,
    loop_enabled: bool,
    loop_start: f64,
    loop_end: f64,
    metronome: bool,
    /// The metronome's gain, accent and output (see [`Msg::SetClick`]).
    click_gain: f32,
    click_accent: bool,
    click_output: u16,
    /// The clicks of the frames of a call, when they go to an output of
    /// their own; and where in them the block under way starts.
    click_buf: [Vec<f32>; 2],
    click_at: usize,
    flush_notes: bool,
    /// Playback is about to start somewhere new: notes already under way at
    /// that position need to be started.
    chase: bool,
    /// Automated parameters must be sent again even if their value has not
    /// moved, because something else may have set them since.
    reapply: bool,
    /// The song starts to play: state lanes give their states again.
    restate: bool,
    /// Some part has a state lane or a lane of a switch: blocks end on its
    /// points.
    has_steps: bool,
    /// The devices hold their lanes' states already (see [`Msg::StatesHeld`]).
    states_held: bool,
    seeks: u32,
    click: Click,
    /// The current block of input, one buffer per channel.
    inputs: Vec<Vec<f32>>,
    input_count: usize,
    take: Option<Box<Take>>,
    midi_rx: Consumer<(u32, EventKind)>,
    /// The controls of MIDI input that parts do not get.
    midi_filter: Box<MidiFilter>,
    /// A count-in under way, or whose last clicks are still to be heard.
    count: Option<Count>,
    /// Where parts' MIDI output goes, when something sends it on.
    midi_out: Option<Box<MidiOutQueue>>,
    /// The ports that get the song's clock, through `midi_out`.
    clock_out: ClockOut,
    /// Where a copy of the output goes, while someone listens elsewhere.
    monitor: Option<Box<Producer<f32>>>,
    /// When the block being made is heard, on [`midi_out::clock_ns`].
    ///
    /// [`midi_out::clock_ns`]: crate::midi_out::clock_ns
    heard_ns: u64,
    /// Some part has a launch queued.
    launching: bool,
    /// The sound file being heard on its own, and the one before it while
    /// it fades out.
    preview: Option<Box<Preview>>,
    preview_leaving: Option<Box<Preview>>,
    /// Devices at rest sleep through silent blocks (see [`Msg::SetSleep`]),
    /// and the engine rests when nothing sounds.
    sleep: bool,
    /// What each block's devices read as `ProcessCtx::quality`. Only
    /// [`Msg::SetQuality`] changes it, so an engine made for a render keeps
    /// [`Quality::Full`](crate::Quality::Full).
    quality: crate::Quality,
    /// What the meter of each strip reads. Only [`Msg::SetStripMeter`]
    /// changes it.
    strip_meter: StripMeter,
    /// How near the engine is to rest, or whether it rests.
    rest: Rest,
    /// Some part hears an audio input: the engine does not rest.
    listening: bool,
    /// Woken from outside the message queue (a plugin asked for a block):
    /// the next callback does not rest.
    waker: Waker,
    /// Rendering to a file, as fast as it goes: work is shared between
    /// threads whenever that is faster. Live, only when one thread could
    /// come near the time a block has.
    offline: bool,
    /// How the work of a part is counted for the choice to share a group.
    work_clock: WorkClock,
}

impl Engine {
    /// An engine at `sample_rate` frames a second, and its handle. Fails
    /// when the rate is not a number above 0.
    pub fn new(sample_rate: f64) -> anyhow::Result<(Engine, EngineHandle)> {
        if !(sample_rate.is_finite() && sample_rate > 0.0) {
            anyhow::bail!("a sample rate of {sample_rate} is not supported: it must be above 0");
        }
        let (tx, rx) = RingBuffer::new(MSG_CAPACITY);
        let (garbage_tx, garbage_rx) = RingBuffer::new(GARBAGE_CAPACITY);
        let (midi_tx, midi_rx) = RingBuffer::new(MIDI_IN_CAPACITY);
        let shared = Arc::new(Shared::new());
        let mut parts: Vec<Guarded<Option<Box<PartRt>>>> =
            (0..MAX_SLOTS).map(|_| Guarded::new(None)).collect();
        *parts[PartSlot::MASTER.index()].get_mut() = Some(PartRt::new());
        let schedule = Schedule::new(vec![SchedEntry::new(PartSlot::MASTER, PartSlot::NONE)], 0);
        let waker = Waker::default();
        let loudness = crate::plan::LoudnessSpec::new(sample_rate, LOUDNESS_SECONDS);
        let engine = Engine {
            sample_rate,
            loudness,
            strip_spec: strip_meter::StripSpec::new(sample_rate),
            parts,
            devices: (0..MAX_DEVICES).map(|_| Guarded::new(None)).collect(),
            pool: None,
            schedule: Some(Box::new(schedule)),
            rx,
            garbage: garbage_tx,
            shared: shared.clone(),
            map: Some(Box::new(TempoMap::default())),
            playing: false,
            head: PlayHead::default(),
            loop_enabled: false,
            loop_start: 0.0,
            loop_end: 4.0,
            metronome: false,
            click_gain: 1.0,
            click_accent: true,
            click_output: 0,
            click_buf: [vec![0.0; CLICK_FRAMES], vec![0.0; CLICK_FRAMES]],
            click_at: 0,
            flush_notes: false,
            chase: false,
            reapply: false,
            restate: false,
            has_steps: false,
            states_held: false,
            seeks: 0,
            click: Click::default(),
            inputs: (0..MAX_INPUTS).map(|_| vec![0.0; MAX_BLOCK]).collect(),
            input_count: 0,
            take: None,
            midi_rx,
            midi_filter: Box::default(),
            count: None,
            midi_out: None,
            clock_out: ClockOut::default(),
            monitor: None,
            heard_ns: 0,
            launching: false,
            preview: None,
            preview_leaving: None,
            sleep: true,
            quality: crate::Quality::Full,
            strip_meter: StripMeter::Peak,
            rest: Rest::default(),
            listening: false,
            waker: waker.clone(),
            offline: false,
            work_clock: WorkClock::Wall,
        };
        Ok((
            engine,
            EngineHandle {
                tx,
                garbage: garbage_rx,
                shared,
                sample_rate,
                midi_tx: Some(midi_tx),
                waker,
                outbox: handle::Outbox::default(),
            },
        ))
    }

    pub fn sample_rate(&self) -> f64 {
        self.sample_rate
    }

    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    /// The clips that the part in `slot` plays, for the owner of an engine
    /// that no audio thread runs.
    pub fn clips(&mut self, slot: PartSlot) -> Option<&crate::ClipSet> {
        self.parts.get_mut(slot.index())?.get_mut().as_deref().map(|part| &*part.clips)
    }

    /// Process parts on the threads of a pool as well as on the calling
    /// thread, or with `None` on the calling thread alone. For an engine not
    /// yet handed to an audio thread; one that has been takes [`Msg::SetPool`].
    pub fn set_pool(&mut self, pool: Option<Box<Pool>>) -> Option<Box<Pool>> {
        let threads = pool.as_ref().map_or(1, |pool| pool.threads());
        self.shared.threads.store(threads as u32, Relaxed);
        std::mem::replace(&mut self.pool, pool)
    }

    /// Whether devices at rest sleep through silent blocks, for an engine
    /// not yet handed to an audio thread; one that has been takes
    /// [`Msg::SetSleep`].
    pub fn set_sleep(&mut self, sleep: bool) {
        self.sleep = sleep;
    }

    /// Say that the engine renders to a file, as fast as it can, rather
    /// than live: then parts are shared between threads whenever that is
    /// faster, where live they are only when one thread would take a good
    /// part of the time a block has, and the other threads' time is saved.
    pub fn set_offline(&mut self, offline: bool) {
        self.offline = offline;
    }

    /// Count the work of each part with `clock`, for an engine not yet
    /// handed to an audio thread. A test gives [`WorkClock::PerPart`], so
    /// that the groups that are shared do not depend on the load.
    pub fn set_work_clock(&mut self, clock: WorkClock) {
        self.work_clock = clock;
    }

    /// Send `garbage` to be dropped on another thread.
    fn discard(&mut self, garbage: impl Into<Garbage>) {
        if let Err(PushError::Full(garbage)) = self.garbage.push(garbage.into()) {
            // Freeing here would block the audio thread, so leak instead.
            std::mem::forget(garbage);
            self.shared.leaked.fetch_add(1, Relaxed);
        }
    }

    fn discard_some(&mut self, garbage: Option<impl Into<Garbage>>) {
        if let Some(garbage) = garbage {
            self.discard(garbage);
        }
    }

    /// Apply every queued message. Called at the start of each [`process`](Self::process).
    pub fn pump(&mut self) {
        self.take_messages();
    }

    /// Apply every queued message and MIDI input event. True if there
    /// was one.
    fn take_messages(&mut self) -> bool {
        let mut any = false;
        while let Ok(msg) = self.rx.pop() {
            self.apply(msg);
            any = true;
        }
        while let Ok((port, kind)) = self.midi_rx.pop() {
            self.midi_in(port, kind);
            any = true;
        }
        any
    }

    /// Move every queued launch to the first boundary from `beat`, where
    /// the song has jumped to.
    fn requantize(&mut self, beat: f64) {
        if !self.launching {
            return;
        }
        let Some(map) = self.map.take() else {
            return;
        };
        for t in self.parts.iter_mut() {
            if let Some(t) = t.get_mut().as_deref_mut() {
                t.launcher.requantize(&map, beat);
            }
        }
        self.map = Some(map);
    }

    /// The first beat after `start` on which a queued launch happens, to
    /// end the block there. Notes whether any launch is still queued.
    fn next_launch(&mut self, start: f64) -> Option<f64> {
        let schedule = self.schedule.take()?;
        let (mut next, mut any) = (None::<f64>, false);
        for entry in &schedule.entries {
            if let Some(at) = self
                .parts
                .get_mut(entry.slot.index())
                .and_then(|t| t.get_mut().as_deref())
                .and_then(|t| t.launcher.queued_at())
            {
                any = true;
                if at > start {
                    next = Some(next.map_or(at, |n: f64| n.min(at)));
                }
            }
        }
        self.schedule = Some(schedule);
        self.launching = any;
        next
    }

    /// Deliver a note from MIDI input to every part that takes it, and
    /// capture it for the take when recording. A control of the filter
    /// reaches no part, except the release of a key that a part still
    /// holds (the filter changed while it was down), so that no note hangs.
    fn midi_in(&mut self, port: u32, kind: EventKind) {
        let filtered = self.midi_filter.matches(port, &kind);
        let Some(schedule) = self.schedule.take() else {
            return;
        };
        let position = self.head.beat();
        let mut capture = self
            .take
            .as_deref_mut()
            .filter(|take| self.playing && take.captures_at(position));
        for entry in &schedule.entries {
            let Some(t) = self
                .parts
                .get_mut(entry.slot.index())
                .and_then(|t| t.get_mut().as_deref_mut())
            else {
                continue;
            };
            if !t.hears(port, &kind) || filtered && !t.releases(&kind) {
                continue;
            }
            match kind {
                EventKind::NoteOn { key, .. } => t.held |= 1 << (key & 127),
                EventKind::NoteOff { key, .. } => t.held &= !(1 << (key & 127)),
                EventKind::AllNotesOff => t.held = 0,
                _ => {}
            }
            if t.live.len() < t.live.capacity() {
                t.live.push(kind);
            }
            // A part that is only monitored plays what comes in, but
            // records nothing.
            if let Some(take) = capture.as_deref_mut().filter(|_| t.midi_armed) {
                take.shared.begin(self.head.beat());
                let _ = take.midi.push(MidiCapture {
                    slot: entry.slot,
                    beat: self.head.beat(),
                    kind,
                    pass: take.pass,
                });
            }
        }
        self.schedule = Some(schedule);
    }

    /// Copy `n` frames of input, starting at frame `at`, out of an interleaved buffer.
    ///
    /// Each channel's level is metered here, whatever takes it, so that a
    /// signal can be seen arriving before a part is armed or monitored.
    fn load_input(&mut self, input: &[f32], channels: usize, at: usize, n: usize) {
        self.input_count = channels.min(MAX_INPUTS);
        let fall = (-(n as f32) / (self.sample_rate as f32 * METER_FALL_SECONDS)).exp();
        for (ch, buf) in self.inputs[..self.input_count].iter_mut().enumerate() {
            let mut peak = 0.0f32;
            for (i, s) in buf[..n].iter_mut().enumerate() {
                *s = input.get((at + i) * channels + ch).copied().unwrap_or(0.0);
                peak = peak.max(s.abs());
            }
            let meter = &self.shared.input_meters[ch];
            let held = crate::plan::fallen(meter.load(Relaxed), fall);
            meter.store(peak.max(held), Relaxed);
        }
        // Channels the device no longer has fall silent.
        for meter in &self.shared.input_meters[self.input_count..] {
            if meter.load(Relaxed) != 0.0 {
                meter.store(0.0, Relaxed);
            }
        }
    }

    /// Copy this block's input into the take, for every part it records.
    fn capture(&mut self, n: usize, start: f64) {
        let Self {
            take,
            inputs,
            input_count,
            playing,
            ..
        } = self;
        let Some(take) = take
            .as_deref_mut()
            .filter(|take| *playing && take.captures_at(start))
        else {
            return;
        };
        take.shared.begin(start);
        let at = take.frames;
        take.frames += n as u64;
        take.shared.captured_to(take.frames);
        for cap in &mut take.audio {
            let lost = cap.capture(at, n, &inputs[..*input_count]);
            if lost > 0 {
                take.shared.add_dropped(lost);
            }
        }
    }

    fn part_mut(&mut self, slot: PartSlot) -> Option<&mut PartRt> {
        self.parts.get_mut(slot.index())?.get_mut().as_deref_mut()
    }

    fn device_mut(&mut self, slot: DeviceSlot) -> Option<&mut DeviceRt> {
        self.devices.get_mut(slot.index())?.get_mut().as_mut()
    }

    /// Look again whether any part has a state lane or a lane of a switch
    /// (after its automation or the parts changed): a message, not a block,
    /// does this.
    fn note_steps(&mut self) {
        self.has_steps = self.parts.iter_mut().any(|t| {
            t.get_mut().as_deref().is_some_and(|t| {
                t.automation.states.iter().any(|s| !s.points.is_empty())
                    || t.automation.lanes.iter().any(|l| l.target.is_switch() && !l.points.is_empty())
            })
        });
    }

    /// The first point of a state lane or of a lane of a switch after
    /// `beat`, on any part: a block ends there, so that the change lands on
    /// the point's own frame.
    fn next_step_point(&self, beat: f64) -> Option<f64> {
        let mut next: Option<f64> = None;
        let mut take = |at: Option<f64>| {
            if let Some(at) = at {
                next = Some(next.map_or(at, |n| n.min(at)));
            }
        };
        for t in self.parts.iter() {
            let Some(claim) = t.claim() else { continue };
            let Some(t) = claim.as_deref() else { continue };
            for lane in &t.automation.states {
                take(next_point(&lane.points, beat));
            }
            for lane in t.automation.lanes.iter().filter(|l| l.target.is_switch()) {
                take(next_point(&lane.points, beat));
            }
        }
        next
    }

    /// The metronome's clicks of the last call to [`process_input`], when
    /// they go to an output pair of their own: the first channel of the
    /// pair (from 0), and the left and right frames.
    ///
    /// [`process_input`]: Self::process_input
    pub fn click_output(&self, frames: usize) -> Option<(usize, &[f32], &[f32])> {
        (self.click_output > 0 && frames <= CLICK_FRAMES).then(|| {
            (
                self.click_output as usize - 1,
                &self.click_buf[0][..frames],
                &self.click_buf[1][..frames],
            )
        })
    }
}

/// Where a controller is kept while chasing: the 128 control changes, then
/// the pitch wheel and pressure. Registered and assignable controllers are
/// settings more than performance, and are not chased.
pub(crate) fn ctl_index(ctl: Ctl) -> Option<usize> {
    match ctl {
        Ctl::Cc(number) => Some((number & 127) as usize),
        Ctl::Bend => Some(128),
        Ctl::Pressure => Some(129),
        Ctl::Registered(..) | Ctl::Assignable(..) => None,
    }
}

pub(crate) fn ctl_at(index: usize) -> Ctl {
    match index {
        128 => Ctl::Bend,
        129 => Ctl::Pressure,
        number => Ctl::Cc(number as u8),
    }
}

#[cfg(test)]
mod tests {

    use paw_types::Attr;

    use super::*;
    use crate::midi_filter::{Control, Rule};

    fn on(key: u8) -> EventKind {
        EventKind::NoteOn {
            key,
            vel: 0.5,
            ch: 0,
            attr: Attr::NONE,
        }
    }

    #[test]
    fn an_engine_refuses_a_sample_rate_that_is_not_above_0() {
        for rate in [0.0, -48000.0, f64::NAN, f64::INFINITY] {
            let Err(error) = Engine::new(rate) else { panic!("an engine at {rate} Hz") };
            assert!(error.to_string().contains("must be above 0"), "{error}");
        }
    }

    /// An engine with one monitored part that takes MIDI input.
    fn engine() -> (Engine, EngineHandle, PartSlot) {
        let (mut engine, mut handle) = Engine::new(48000.0).unwrap();
        let slot = PartSlot(1);
        for msg in [
            Msg::InsertPart {
                slot,
                part: PartRt::new(),
            },
            Msg::SetSchedule(Box::new(Schedule::new(
                vec![
                    SchedEntry::new(slot, PartSlot::MASTER),
                    SchedEntry::new(PartSlot::MASTER, PartSlot::NONE),
                ],
                0,
            ))),
            Msg::SetMidiInput {
                part: slot,
                port: 0,
                channel: 0,
                heard: true,
                armed: false,
            },
        ] {
            handle.send_while(msg, &mut engine);
        }
        engine.pump();
        (engine, handle, slot)
    }

    fn live(engine: &mut Engine, slot: PartSlot) -> Vec<EventKind> {
        let part = engine.parts[slot.index()].get_mut().as_deref_mut().unwrap();
        part.live.split_off(0)
    }

    #[test]
    fn a_control_of_the_filter_reaches_no_part_but_a_held_key_is_released() {
        let (mut engine, mut handle, slot) = engine();
        engine.midi_in(5, on(60));
        let pad = Rule {
            port: 5,
            channel: 0,
            control: Control::Note(60),
        };
        let filter = MidiFilter::try_from(vec![pad]).unwrap();
        handle.send_while(Msg::SetMidiFilter(Box::new(filter)), &mut engine);
        engine.pump();
        assert_eq!(live(&mut engine, slot), [on(60)]);

        // Held before the filter took it: its release still arrives.
        engine.midi_in(5, EventKind::NoteOff { key: 60, ch: 0 });
        assert_eq!(live(&mut engine, slot), [EventKind::NoteOff { key: 60, ch: 0 }]);
        // Then the key is the filter's: neither its press nor its release.
        engine.midi_in(5, on(60));
        engine.midi_in(5, EventKind::NoteOff { key: 60, ch: 0 });
        assert_eq!(live(&mut engine, slot), []);
        // Other keys, and the same key from another port, still play.
        engine.midi_in(5, on(62));
        engine.midi_in(6, on(60));
        assert_eq!(live(&mut engine, slot), [on(62), on(60)]);
    }

    /// A synth that plays notes into a saturation at 4x with 24 dB of
    /// drive, on one part.
    fn saturated() -> (Engine, EngineHandle) {
        let (mut engine, mut handle) = Engine::new(48000.0).unwrap();
        let registry = crate::Registry::with_builtins();
        let slot = PartSlot(1);
        handle.send_while(Msg::InsertPart { slot, part: PartRt::new() }, &mut engine);
        let mut chain = Vec::new();
        for (n, kind) in ["synth", "saturation"].into_iter().enumerate() {
            let device = registry.get(kind).unwrap().create(48000.0, MAX_BLOCK).unwrap().device;
            let dev = DeviceSlot(n as u32);
            handle.send_while(Msg::insert_device(dev, device), &mut engine);
            chain.push(dev);
        }
        let mut clips = crate::ClipSet::default();
        for step in 0..16u8 {
            let at = f64::from(step) * 0.25;
            clips.push_note(at, at + 0.2, 48 + step * 3, 0.9);
        }
        clips.finish();
        // The saturation's parameters 0 and 2: the drive in dB and the
        // oversampling (1 is 4x).
        for msg in [
            Msg::SetGraph { slot: slot.into(), plan: crate::GraphPlan::serial(&chain) },
            Msg::SetParam { device: DeviceSlot(1), param: 0, value: 24.0 },
            Msg::SetParam { device: DeviceSlot(1), param: 2, value: 1.0 },
            Msg::SetClips { part: slot, clips: Box::new(clips) },
            Msg::SetSchedule(Box::new(Schedule::new(
                vec![
                    SchedEntry::new(slot, PartSlot::MASTER),
                    SchedEntry::new(PartSlot::MASTER, PartSlot::NONE),
                ],
                0,
            ))),
            Msg::Play,
        ] {
            handle.send_while(msg, &mut engine);
        }
        (engine, handle)
    }

    /// Twelve blocks of the left channel, bit for bit, with the quality
    /// set before the block `at`.
    fn play_with_quality(at: usize, quality: crate::Quality) -> Vec<Vec<u32>> {
        let (mut engine, mut handle) = saturated();
        let (mut left, mut right) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        (0..12)
            .map(|block| {
                if block == at {
                    handle.send_while(Msg::SetQuality(quality), &mut engine);
                }
                engine.process(&mut left, &mut right);
                left.iter().map(|v| v.to_bits()).collect()
            })
            .collect()
    }

    #[test]
    fn a_change_of_quality_takes_effect_from_the_next_block() {
        use crate::Quality::{Edit, Full};
        let full = play_with_quality(0, Full);
        let edit = play_with_quality(0, Edit);
        let switched = play_with_quality(4, Edit);
        // Edit quality sounds different: the saturation does not oversample.
        assert_ne!(edit[4..], full[4..], "edit quality sounds as full quality");
        // Until the block of the change, full quality; from it on, edit
        // quality. Without oversampling, the saturation's sound depends only
        // on its input, so it is the same as an engine in edit quality from
        // the start.
        assert_eq!(switched[..4], full[..4], "the blocks before the change");
        assert_eq!(switched[4..], edit[4..], "the blocks from the change on");
    }
}
