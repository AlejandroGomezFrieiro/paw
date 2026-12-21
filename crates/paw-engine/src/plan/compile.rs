//! The compiler of a chain: the chain of `paw_types::chain`, which the
//! model keeps, made into the [`Program`] of a plan.
//!
//! The main thread calls [`compile`] with the chain and the [`Devices`]
//! of its owner, which give the slot, the latency and the parameters of
//! each device. The compiler reads the kind of each split in the registry
//! of kinds: the row of a built-in kind gives the [`Sound`] that it plays.
//! A kind that the engine does not play (one that no loaded extension
//! defines, one that an extension defines, or a row with no sound) plays
//! its first branch in series, and [`Compiled::unplayed`] says so.
//!
//! The [`Program`] holds the operations and the values of the plan, but no
//! memory for the sound. Two programs that are equal make the same plan,
//! so the main thread sends a plan only when its program changed.
//! [`Program::plan`] allocates the plan.

use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use atomic_float::AtomicF32;
use paw_types::chain::{Branch, Chain, Node, Sound, Split, SplitKind, SplitKinds, Unplayed};
use paw_types::gain::db_to_gain;
use paw_types::ids::{DeviceId, NodeId};

use super::modulation::{ModLink, ModState, ModTarget, Modulation, Source, narrow, source_of};
use super::{
    Allpass, Buf, Crossover, Ev, Filter, Gain, GraphPlan, INPUT_TAG, LOUDNESS_FLOOR, LoudnessWindow, MAX_PLAN_DELAY,
    OUTPUT_TAG, Op, Part, PlanMeters, Ring,
};
use crate::device::ParamInfo;
use crate::engine::MAX_BLOCK;
use crate::event::EventBuf;
use crate::slot::DeviceSlot;

#[cfg(test)]
mod tests;

/// The devices of the owner of a chain, as the engine runs them.
pub trait Devices {
    /// The slot of `device`; `None` for a device that the engine does not
    /// run (offline).
    fn slot(&self, device: DeviceId) -> Option<DeviceSlot>;
    /// The frames by which the output of `device` is behind its input.
    fn latency(&self, device: DeviceId) -> u32;
    /// The parameters that `device` numbers, for the links of the chain.
    fn params(&self, device: DeviceId) -> Option<Arc<Vec<ParamInfo>>>;
    /// The value of `param` of `device` as the project keeps it, in the
    /// unit of the parameter: the base that the links move from.
    fn base(&self, device: DeviceId, param: &ParamInfo) -> f64;
}

/// What a plan plays.
#[derive(Clone, Copy, Debug)]
pub enum Layout<'a, L> {
    /// The devices in series: an owner with no chain.
    Serial(&'a [DeviceId]),
    Chain(&'a Chain<L>),
}

/// A split that plays its first branch in series, and why: what the user
/// reads as a warning.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnplayedSplit {
    pub split: NodeId,
    pub kind: SplitKind,
    pub why: Unplayed,
}

impl fmt::Display for UnplayedSplit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (split, kind) = (self.split, &self.kind);
        match self.why {
            Unplayed::NotYet => write!(f, "split {split} plays its first branch: the engine does not play the kind `{kind}` yet"),
            Unplayed::Absent => write!(f, "split {split} plays its first branch: no loaded extension defines its kind `{kind}`"),
        }
    }
}

/// A chain compiled: the program of its plan, and what the main thread
/// tells the user and the devices.
#[derive(Debug)]
pub struct Compiled {
    pub program: Program,
    /// The splits that play their first branch, in the order of the chain.
    pub unplayed: Vec<UnplayedSplit>,
    /// The devices that hear a tap in the chain. A tap from a node that
    /// does not play (in a branch that a `select` does not choose) is not
    /// here.
    pub tapped: Vec<DeviceId>,
    /// The parameters that links move, for each device.
    pub targets: HashMap<DeviceSlot, Vec<ModTarget>>,
}

/// The operations of a plan and their values, with no memory for the
/// sound: what [`Program::plan`] allocates.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Program {
    ops: Vec<Op>,
    /// The most work buffers and event lists that one path takes.
    bufs: usize,
    events: usize,
    /// The frequency of each crossover and of each allpass filter, in Hz.
    crossovers: Vec<f32>,
    allpasses: Vec<f32>,
    gains: Vec<Gain>,
    /// The length of each delay line.
    rings: Vec<usize>,
    /// The tag of each meter.
    meters: Vec<u64>,
    /// The sources that a link reads, in any order.
    mods: Vec<Modulation>,
    links: Vec<ModLink>,
    latency: u32,
}

/// The rate a plan with no crossover is compiled at: it uses none.
const SERIAL_RATE: f32 = 48000.0;

impl GraphPlan {
    /// The devices in `slots` in series, with no latency.
    pub fn serial(slots: &[DeviceSlot]) -> Box<Self> {
        Program::serial(slots.iter().map(|&slot| (slot, 0))).plan(SERIAL_RATE)
    }
}

/// Compile `layout` with the devices of its owner and the kinds of split
/// of `kinds`. On the main thread: it allocates.
pub fn compile<L>(layout: Layout<'_, L>, devices: &dyn Devices, kinds: &SplitKinds) -> Compiled {
    let chain = match layout {
        Layout::Chain(chain) => chain,
        Layout::Serial(ids) => {
            let program = Program::serial(ids.iter().filter_map(|&id| Some((devices.slot(id)?, devices.latency(id)))));
            return Compiled { program, unplayed: Vec::new(), tapped: Vec::new(), targets: HashMap::new() };
        }
    };
    let mut modulation = Modulations::default();
    each_played(&chain.root, kinds, &mut |split| modulation.add(split, devices));
    let Modulations { mods, links, targets } = modulation;
    let mut listeners: HashMap<Option<NodeId>, Vec<DeviceId>> = HashMap::new();
    for tap in &chain.taps {
        listeners.entry(tap.from).or_default().push(tap.device);
    }
    let follows = if links.is_empty() {
        Vec::new()
    } else {
        mods.iter().enumerate().filter_map(|(i, m)| Some((m.hears?, index(i)))).collect()
    };
    let mut c = Compiler { follows, listeners, ..Compiler::new(devices, kinds) };
    c.meter(INPUT_TAG, Buf::SLOT);
    if !links.is_empty() {
        c.program.ops.push(Op::Modulate);
    }
    c.taps(None, Buf::SLOT);
    c.split(&chain.root, Buf::SLOT, Ev(0));
    c.meter(OUTPUT_TAG, Buf::SLOT);
    c.hold_taps();
    let latency = split_latency(&chain.root, devices, kinds);
    let program = Program { mods, links, latency, ..c.program };
    Compiled { program, unplayed: c.unplayed, tapped: c.tapped, targets }
}

/// `i` as an index of a table of a plan.
#[expect(clippy::cast_possible_truncation, reason = "a plan has fewer than 65536 of each item")]
fn index(i: usize) -> u16 {
    i as u16
}

impl Program {
    /// The devices `run` in series, each with its latency.
    fn serial(run: impl IntoIterator<Item = (DeviceSlot, u32)>) -> Self {
        let mut program = Self { meters: vec![INPUT_TAG, OUTPUT_TAG], ..Self::default() };
        program.ops.push(Op::Meter { buf: Buf::SLOT, meter: 0 });
        let mut latencies = Vec::new();
        for (device, latency) in run {
            program.ops.push(Op::Run { device, buf: Buf::SLOT, events: Ev(0) });
            latencies.push(latency);
        }
        program.ops.push(Op::Meter { buf: Buf::SLOT, meter: 1 });
        program.latency = total(latencies.into_iter());
        program
    }

    /// The frames by which the output of the chain is behind its input:
    /// the latencies in series added, and the longest branch of a split.
    pub fn latency(&self) -> u32 {
        self.latency
    }

    /// The plan at `sample_rate`. On the main thread: it allocates
    /// everything the plan will need.
    pub fn plan(&self, sample_rate: f32) -> Box<GraphPlan> {
        let mut lines = 0;
        let rings: Box<[Ring]> = self
            .rings
            .iter()
            .map(|&len| {
                let ring = Ring { start: lines, len, at: 0 };
                lines += 2 * len;
                ring
            })
            .collect();
        let arena_len = self.bufs * 2 * MAX_BLOCK + lines;
        let meters = PlanMeters {
            peaks: self.meters.iter().map(|_| [AtomicF32::new(0.0), AtomicF32::new(0.0)]).collect(),
            loudness: self.meters.iter().map(|_| AtomicF32::new(LOUDNESS_FLOOR)).collect(),
            measuring: AtomicBool::new(false),
            heard: AtomicF32::new(0.0),
            tags: self.meters.clone().into(),
        };
        let modulated = !self.links.is_empty();
        Box::new(GraphPlan {
            ops: self.ops.clone().into(),
            arena: vec![0.0; arena_len].into(),
            bufs: self.bufs,
            events: (0..self.events).map(|_| EventBuf::with_capacity(crate::event::PART_EVENTS)).collect(),
            crossovers: self.crossovers.iter().map(|&freq| Crossover::new(freq, sample_rate)).collect(),
            allpasses: self.allpasses.iter().map(|&freq| Allpass::new(freq, sample_rate)).collect(),
            gains: self.gains.clone().into(),
            rings,
            windows: vec![LoudnessWindow::default(); self.meters.len()].into(),
            meters: Arc::new(meters),
            mods: if modulated { self.mods.iter().map(ModState::new).collect() } else { Box::default() },
            links: sorted_links(&self.links),
            latency: self.latency,
        })
    }
}

/// The links of a plan, side by side for each device and parameter, so
/// that the audio thread adds up the links of one parameter in a row.
fn sorted_links(links: &[ModLink]) -> Box<[ModLink]> {
    let mut out = links.to_vec();
    out.sort_by_key(|l| (l.device.index(), l.param));
    out.into()
}

/// Latencies in series, added, at most [`MAX_PLAN_DELAY`].
fn total(latencies: impl Iterator<Item = u32>) -> u32 {
    latencies.map(|l| l.min(MAX_PLAN_DELAY)).fold(0u32, u32::saturating_add).min(MAX_PLAN_DELAY)
}

/// What the engine plays of `split`: its sound and the branches that play,
/// or why it plays only its first branch. A `select` plays the branch of
/// its index.
fn playing<'a, L>(split: &'a Split<L>, kinds: &SplitKinds) -> (Result<Sound, Unplayed>, &'a [Branch<L>]) {
    let first = || split.branches.first().map_or(&[][..], std::slice::from_ref);
    match kinds.sound(&split.kind) {
        Ok(Sound::Select) => {
            let index = split.values.get("index").and_then(serde_json::Value::as_u64).unwrap_or(0);
            let chosen = usize::try_from(index).ok().and_then(|i| split.branches.get(i));
            (Ok(Sound::Select), chosen.map_or_else(first, std::slice::from_ref))
        }
        Ok(sound) => (Ok(sound), &split.branches),
        Err(why) => (Err(why), first()),
    }
}

/// Call `f` with each split that plays, `split` first, in the order of the
/// signal.
fn each_played<'a, L>(split: &'a Split<L>, kinds: &SplitKinds, f: &mut impl FnMut(&'a Split<L>)) {
    f(split);
    for branch in playing(split, kinds).1 {
        for node in &branch.nodes {
            if let Node::Split(inner) = node {
                each_played(inner, kinds, f);
            }
        }
    }
}

fn series_latency<L>(nodes: &[Node<L>], devices: &dyn Devices, kinds: &SplitKinds) -> u32 {
    total(nodes.iter().map(|node| match node {
        Node::Device(id) => devices.slot(*id).map_or(0, |_| devices.latency(*id)),
        Node::Split(split) => split_latency(split, devices, kinds),
    }))
}

fn split_latency<L>(split: &Split<L>, devices: &dyn Devices, kinds: &SplitKinds) -> u32 {
    playing(split, kinds).1.iter().map(|b| series_latency(&b.nodes, devices, kinds)).max().unwrap_or(0)
}

/// How a split divides its input between its branches.
#[derive(Clone, Debug, PartialEq)]
enum Splitter {
    /// Each branch gets a copy of the input.
    Layer,
    /// Each branch gets a band of frequencies: Linkwitz-Riley crossovers of
    /// 24 dB an octave at these frequencies in Hz, low to high, one fewer
    /// than the branches. The bands sum flat.
    Band(Vec<f32>),
    /// The first branch gets the mid signal, the second the side signal.
    MidSide,
    /// The first branch gets the left channel, the second the right.
    LeftRight,
    /// Each branch gets a copy of the input and the notes of its key zone.
    Keys,
    /// Each branch gets a copy of the input and the notes of its velocity
    /// zone.
    Velocities,
}

impl Splitter {
    /// The splitter of a split that plays `sound` with `bands` branches.
    fn of<L>(sound: Sound, split: &Split<L>, bands: usize) -> Self {
        match sound {
            Sound::Layer | Sound::Select => Self::Layer,
            Sound::Band => Self::Band(crossovers(split, bands)),
            Sound::MidSide => Self::MidSide,
            Sound::LeftRight => Self::LeftRight,
            Sound::Keys => Self::Keys,
            Sound::Velocities => Self::Velocities,
        }
    }
}

/// The crossovers of a band split of `bands` bands in Hz: its value
/// `xover`, or ones spread over the range of music when it has none that
/// fit.
fn crossovers<L>(split: &Split<L>, bands: usize) -> Vec<f32> {
    let given: Option<Vec<f64>> = split.values.get("xover").and_then(|v| serde_json::from_value(v.clone()).ok());
    given
        .filter(|x| x.len() + 1 == bands)
        .unwrap_or_else(|| paw_types::chain::default_crossovers(bands))
        .into_iter()
        .map(narrow)
        .collect()
}

/// The levels of a branch as the engine plays them.
struct Levels {
    /// Linear.
    gain: f32,
    /// -1 (left) to 1 (right).
    pan: f32,
    mute: bool,
    solo: bool,
}

impl Levels {
    fn of<L>(branch: &Branch<L>) -> Self {
        Self { gain: db_to_gain(branch.gain), pan: narrow(branch.pan), mute: branch.mute, solo: branch.solo }
    }

    /// The gain of each channel: equal-power pan, unity in the middle.
    fn gains(&self, silenced: bool) -> [f32; 2] {
        if self.mute || silenced {
            return [0.0, 0.0];
        }
        if self.pan == 0.0 {
            return [self.gain, self.gain];
        }
        let angle = (self.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let scale = self.gain * std::f32::consts::SQRT_2;
        [scale * angle.cos(), scale * angle.sin()]
    }

    #[expect(clippy::float_cmp, reason = "a part at exactly unit gain and center pan needs no mix stage")]
    fn is_unity(&self) -> bool {
        self.gain == 1.0 && self.pan == 0.0 && !self.mute
    }
}

/// What [`compile`] keeps while it walks the chain. Buffers and event
/// lists are taken as a stack: a split takes its own, the splits in its
/// branches take theirs above them, and each gives them back when it is
/// done. So the plan needs as many buffers as the deepest path through the
/// chain.
struct Compiler<'a> {
    devices: &'a dyn Devices,
    kinds: &'a SplitKinds,
    program: Program,
    bufs: usize,
    events: usize,
    /// The followers: the tag of the split each one hears, and its source.
    follows: Vec<(u64, u16)>,
    /// The devices that listen to each node, or (`None`) to the input.
    listeners: HashMap<Option<NodeId>, Vec<DeviceId>>,
    tapped: Vec<DeviceId>,
    /// The frames by which the signal at this place of the walk is behind
    /// the input of the chain.
    latency: u32,
    /// For each device that plays, the latency of the signal it hears.
    heard_at: HashMap<DeviceId, u32>,
    /// The taps that are put in the program: the place of its operation,
    /// its listener, and the latency of the signal at the tap.
    taps_made: Vec<(usize, DeviceId, u32)>,
    unplayed: Vec<UnplayedSplit>,
}

impl<'a> Compiler<'a> {
    fn new(devices: &'a dyn Devices, kinds: &'a SplitKinds) -> Self {
        Self {
            devices,
            kinds,
            program: Program::default(),
            bufs: 0,
            events: 0,
            follows: Vec::new(),
            listeners: HashMap::new(),
            tapped: Vec::new(),
            latency: 0,
            heard_at: HashMap::new(),
            taps_made: Vec::new(),
            unplayed: Vec::new(),
        }
    }

    fn buf(&mut self) -> Buf {
        self.bufs += 1;
        self.program.bufs = self.program.bufs.max(self.bufs);
        Buf(index(self.bufs))
    }

    fn events(&mut self) -> Ev {
        self.events += 1;
        self.program.events = self.program.events.max(self.events);
        Ev(index(self.events))
    }

    fn gain(&mut self, target: [f32; 2]) -> u16 {
        self.program.gains.push(Gain { target, applied: target });
        index(self.program.gains.len() - 1)
    }

    fn meter(&mut self, tag: u64, buf: Buf) {
        let meter = index(self.program.meters.len());
        self.program.meters.push(tag);
        self.program.ops.push(Op::Meter { buf, meter });
    }

    fn delay(&mut self, buf: Buf, frames: u32) {
        if frames > 0 {
            self.program.rings.push(frames.min(MAX_PLAN_DELAY) as usize);
            let ring = index(self.program.rings.len() - 1);
            self.program.ops.push(Op::Delay { buf, ring });
        }
    }

    /// The taps of the devices that listen to `from`, at this place of the
    /// signal. An offline listener has no slot, so it gets no tap.
    fn taps(&mut self, from: Option<NodeId>, buf: Buf) {
        for listener in self.listeners.remove(&from).unwrap_or_default() {
            if let Some(key) = self.devices.slot(listener) {
                self.taps_made.push((self.program.ops.len(), listener, self.latency));
                self.program.ops.push(Op::Tap { buf, key, ring: None });
                self.tapped.push(listener);
            }
        }
    }

    /// Give each tap a delay line for the latency of the devices between
    /// the tap and its listener, so that the key and the signal line up.
    fn hold_taps(&mut self) {
        for (place, listener, at) in std::mem::take(&mut self.taps_made) {
            let behind = self.heard_at.get(&listener).map_or(0, |heard| heard.saturating_sub(at));
            if behind == 0 {
                continue;
            }
            self.program.rings.push(behind.min(MAX_PLAN_DELAY) as usize);
            let held = Some(index(self.program.rings.len() - 1));
            if let Op::Tap { ring, .. } = &mut self.program.ops[place] {
                *ring = held;
            }
        }
    }

    fn series<L>(&mut self, nodes: &[Node<L>], buf: Buf, events: Ev) {
        for node in nodes {
            match node {
                Node::Device(id) => {
                    if let Some(device) = self.devices.slot(*id) {
                        self.heard_at.insert(*id, self.latency);
                        self.program.ops.push(Op::Run { device, buf, events });
                        self.latency = total([self.latency, self.devices.latency(*id)].into_iter());
                    }
                    self.taps(Some((*id).into()), buf);
                }
                Node::Split(split) => {
                    self.split(split, buf, events);
                    self.taps(Some(split.id), buf);
                }
            }
        }
    }

    #[expect(clippy::float_cmp, reason = "a layer at exactly unit mix and gain needs no mix stage")]
    fn split<L>(&mut self, split: &Split<L>, buf: Buf, events: Ev) {
        let tag = split.id.get();
        for &(_, source) in self.follows.iter().filter(|(hears, _)| *hears == tag) {
            self.program.ops.push(Op::Follow { buf, source });
        }
        let (sound, branches) = playing(split, self.kinds);
        let sound = match sound {
            Ok(sound) => sound,
            Err(why) => {
                self.unplayed.push(UnplayedSplit { split: split.id, kind: split.kind.clone(), why });
                if let [first] = branches {
                    self.plain(split, first, buf, events);
                }
                return;
            }
        };
        let [first, ..] = branches else { return };
        let splitter = Splitter::of(sound, split, branches.len());
        let mix = narrow(split.mix.0);
        let gain = db_to_gain(split.gain);
        if splitter == Splitter::Layer && mix == 1.0 && gain == 1.0 && branches.len() == 1 && Levels::of(first).is_unity() {
            self.plain(split, first, buf, events);
            return;
        }
        let (mark_bufs, mark_events) = (self.bufs, self.events);
        let latency = split_latency(split, self.devices, self.kinds);
        let wet = self.buf();
        let branch_buf = self.buf();
        self.program.ops.push(Op::Clear { buf: wet });
        let dry = (mix < 1.0 && latency > 0).then(|| {
            let dry = self.buf();
            self.program.ops.push(Op::Copy { from: buf, to: dry });
            self.delay(dry, latency);
            dry
        });
        let rest = matches!(splitter, Splitter::Band(_)).then(|| {
            let rest = self.buf();
            self.program.ops.push(Op::Copy { from: buf, to: rest });
            rest
        });
        let solo = branches.iter().any(|b| b.solo);
        let count = branches.len();
        let entry = self.latency;
        for (i, branch) in branches.iter().enumerate() {
            self.latency = entry;
            let part = self.source(&splitter, i, count, buf, branch_buf, rest);
            let branch_events = self.branch_events(&splitter, branch, count, events);
            self.series(&branch.nodes, branch_buf, branch_events);
            self.delay(branch_buf, latency - series_latency(&branch.nodes, self.devices, self.kinds));
            self.meter(branch.id.get(), branch_buf);
            let levels = Levels::of(branch);
            let gain = self.gain(levels.gains(solo && !levels.solo));
            self.program.ops.push(Op::Merge { from: branch_buf, to: wet, gain, part });
            if branch_events != events {
                self.events -= 1;
            }
        }
        self.latency = total([entry, latency].into_iter());
        let wet_gain = self.gain([gain * mix; 2]);
        let dry_gain = self.gain([1.0 - mix; 2]);
        if let Some(dry) = dry {
            self.program.ops.push(Op::Copy { from: dry, to: buf });
        }
        self.program.ops.push(Op::Out { wet, to: buf, wet_gain, dry_gain });
        self.meter(tag, buf);
        self.bufs = mark_bufs;
        self.events = mark_events;
    }

    /// A split that changes nothing around its one branch, as a rack at
    /// unity: the nodes of the branch in series.
    fn plain<L>(&mut self, split: &Split<L>, branch: &Branch<L>, buf: Buf, events: Ev) {
        self.series(&branch.nodes, buf, events);
        self.meter(branch.id.get(), buf);
        self.meter(split.id.get(), buf);
    }

    /// Put the input of branch `i` of `count` into `to`: how the branch
    /// goes back into the merge.
    fn source(&mut self, splitter: &Splitter, i: usize, count: usize, from: Buf, to: Buf, rest: Option<Buf>) -> Part {
        match splitter {
            Splitter::Layer | Splitter::Keys | Splitter::Velocities => {
                self.program.ops.push(Op::Copy { from, to });
                Part::Stereo
            }
            Splitter::MidSide => {
                let part = if i == 0 { Part::Mid } else { Part::Side };
                self.program.ops.push(Op::Take { from, to, part });
                part
            }
            Splitter::LeftRight => {
                let part = if i == 0 { Part::Left } else { Part::Right };
                self.program.ops.push(Op::Take { from, to, part });
                part
            }
            Splitter::Band(xovers) => {
                let rest = rest.expect("a band split has a buffer for the rest");
                if i + 1 < count {
                    self.program.crossovers.push(xovers[i]);
                    let xover = index(self.program.crossovers.len() - 1);
                    self.program.ops.push(Op::Band { rest, low: to, xover });
                    for &freq in &xovers[i + 1..count - 1] {
                        self.program.allpasses.push(freq);
                        let filter = index(self.program.allpasses.len() - 1);
                        self.program.ops.push(Op::Allpass { buf: to, filter });
                    }
                } else {
                    self.program.ops.push(Op::Copy { from: rest, to });
                }
                Part::Stereo
            }
        }
    }

    /// The event list of a branch: a copy of the split's, filtered by the
    /// branch's zone, when the branch could change it for the others.
    fn branch_events<L>(&mut self, splitter: &Splitter, branch: &Branch<L>, count: usize, from: Ev) -> Ev {
        let zone = branch.zone.map(|z| (z.low, z.high));
        let filter = match (splitter, zone) {
            (Splitter::Keys, Some((low, high))) => Filter::Keys(low, high),
            (Splitter::Velocities, Some((low, high))) => Filter::Velocities(low, high),
            _ if count > 1 => Filter::All,
            _ => return from,
        };
        let to = self.events();
        self.program.ops.push(Op::Events { from, to, filter });
        to
    }
}

/// The modulation of one chain: the sources that a link reads, the links
/// in the units of their parameters, and the parameters of each device
/// that links move. Only a source that a link reads goes to the plan, so a
/// modulator that moves nothing costs nothing there.
#[derive(Default)]
struct Modulations {
    mods: Vec<Modulation>,
    links: Vec<ModLink>,
    targets: HashMap<DeviceSlot, Vec<ModTarget>>,
}

impl Modulations {
    /// Take the links of `split` whose source, device and parameter the
    /// engine has.
    fn add<L>(&mut self, split: &Split<L>, devices: &dyn Devices) {
        for link in &split.links {
            let Some(source) = self.source(split, link.source) else { continue };
            let (Some(slot), Some(list)) = (devices.slot(link.device), devices.params(link.device)) else { continue };
            let Some(at) = list.iter().position(|p| p.key == link.param.as_str()) else { continue };
            let Ok(param) = u32::try_from(at) else { continue };
            let info = &list[at];
            let span = f64::from(info.max - info.min);
            self.links.push(ModLink { source, device: slot, param, depth: narrow(link.depth * span) });
            let targets = self.targets.entry(slot).or_default();
            if !targets.iter().any(|t| t.param == param) {
                targets.push(ModTarget::new(param, narrow(devices.base(link.device, info)), info.min, info.max));
            }
        }
    }

    /// The index of the source `id` of `split` in the list for the plan,
    /// which takes it when it is not there yet. `None` for a modulator of a
    /// kind that the engine does not run: its links leave the base values.
    fn source<L>(&mut self, split: &Split<L>, id: NodeId) -> Option<usize> {
        let tag = id.get();
        if let Some(at) = self.mods.iter().position(|m| m.tag == tag) {
            return Some(at);
        }
        let (source, hears) = if let Some(m) = split.macros.iter().find(|m| m.id == id) {
            (Source::Macro { value: narrow(m.value.clamp(0.0, 1.0)) }, None)
        } else {
            let m = split.modulators.iter().find(|m| m.id == id)?;
            let source = source_of(m)?;
            let hears = matches!(source, Source::Follower { .. }).then_some(split.id.get());
            (source, hears)
        };
        self.mods.push(Modulation { tag, source, hears });
        Some(self.mods.len() - 1)
    }
}
