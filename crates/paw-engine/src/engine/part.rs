//! A part as the audio thread holds it, and the connections between parts.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use paw_types::EventKind;

use crate::automation::Automation;
use crate::clip::ClipSet;
use crate::devices::convert::MonoSum;
use crate::{event::Event, event::EventBuf};
use crate::launch::Launcher;
use crate::plan::GraphPlan;
use crate::slot::{DeviceSlot, PartSlot};

use super::MAX_BLOCK;

#[expect(clippy::struct_excessive_bools, reason = "independent flags of the engine; one bitflags type for them is open work")]
pub struct PartRt {
    pub(super) buf: [Vec<f32>; 2],
    /// The plan of its chain, which it runs on `buf`.
    pub(super) plan: Box<GraphPlan>,
    /// A plan of another shape, which takes over when `plan` has faded out.
    pub(super) next: Option<Box<GraphPlan>>,
    /// The plan it ran before, kept until a message lets the engine free it.
    pub(super) spent: Option<Box<GraphPlan>>,
    pub(super) swap: Swap,
    pub(super) clips: Box<ClipSet>,
    pub(super) automation: Box<Automation>,
    pub(super) gain: f32,
    pub(super) pan: f32,
    pub(super) mute: bool,
    /// The `mono` converter on what plays into the part, before its
    /// devices: on for a part of one channel.
    pub(super) input: MonoSum,
    /// Silenced because another part is soloed: not heard, but what
    /// listens to it as a side-chain still hears it.
    pub(super) quiet: bool,
    /// Per-channel gain actually applied at the end of the last block.
    pub(super) applied: [f32; 2],
    /// The same for what is sent on before the fader: 0 when muted, else 1.
    pub(super) applied_pre: f32,
    /// The gain that the mute gives at the end of the last block: it moves
    /// to 0 or 1 by one step each frame, from the frame where `mute`
    /// changes.
    pub(super) open: f32,
    /// The same for what is heard of it after the fader: 0 when quiet.
    pub(super) applied_heard: f32,
    /// Whether the part has produced a block yet. Until then a fader change
    /// takes effect at once rather than ramping from the default.
    pub(super) started: bool,
    pub(super) events: EventBuf,
    pub(super) live: Vec<EventKind>,
    pub(super) peak: [f32; 2],
    /// The held peak before the fader and the mute, the larger channel.
    pub(super) pre_fader_peak: f32,
    /// What the meter reads in the modes other than the peak.
    pub(super) levels: super::strip_meter::StripLevels,
    /// First input channel and how many channels (0, 1 or 2) the part takes.
    pub(super) input_first: usize,
    pub(super) input_channels: usize,
    /// Whether the input is heard.
    pub(super) monitor: bool,
    /// Whether the part records its audio input.
    pub(super) armed: bool,
    /// Whether the part plays MIDI input.
    pub(super) midi_heard: bool,
    /// Whether the part records MIDI input.
    pub(super) midi_armed: bool,
    /// Which MIDI input it takes when armed: a port's key from
    /// [`crate::midi::port_key`], or 0 for every port; and a channel from 1
    /// to 16, or 0 for every channel.
    pub(super) midi_port: u32,
    pub(super) midi_channel: u8,
    /// Keys held down through MIDI input, released if the part is disarmed.
    pub(super) held: u128,
    /// The MIDI output port it sends what it plays to, by its key (0 for
    /// none), the channel (1 to 16, or 0 for each message's own), and the
    /// form it goes in.
    pub(super) midi_out: u32,
    pub(super) midi_out_channel: u8,
    pub(super) midi_out_form: paw_types::midi_form::Form,
    /// What it played this block, on its way to the port.
    pub(super) sent: Vec<Event>,
    /// The part's clips were replaced: stop its notes, and start again those
    /// the new clips hold at the play position. Other parts play on.
    pub(super) flush: bool,
    pub(super) chase: bool,
    /// The clips in its slots, and which of them plays.
    pub(super) launcher: Launcher,
    /// Its own time, which its devices see instead of the song's: a
    /// subproject's bars.
    pub(super) local: Option<Box<crate::LocalTime>>,
}

impl PartRt {
    pub fn new() -> Box<Self> {
        Box::new(Self {
            buf: [vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]],
            plan: GraphPlan::serial(&[]),
            next: None,
            spent: None,
            swap: Swap::Steady,
            clips: Box::default(),
            automation: Box::default(),
            gain: 1.0,
            pan: 0.0,
            mute: false,
            input: MonoSum::default(),
            quiet: false,
            applied: [1.0, 1.0],
            applied_pre: 1.0,
            open: 1.0,
            applied_heard: 1.0,
            started: false,
            events: EventBuf::with_capacity(crate::event::PART_EVENTS),
            live: Vec::with_capacity(256),
            peak: [0.0; 2],
            pre_fader_peak: 0.0,
            levels: Default::default(),
            input_first: 0,
            input_channels: 0,
            monitor: false,
            armed: false,
            midi_heard: false,
            midi_armed: false,
            midi_port: 0,
            midi_channel: 0,
            held: 0,
            midi_out: 0,
            midi_out_channel: 0,
            midi_out_form: paw_types::midi_form::Form::Auto,
            sent: Vec::with_capacity(1024),
            flush: false,
            chase: false,
            launcher: Launcher::default(),
            local: None,
        })
    }

    /// Whether the part plays MIDI input.
    pub(super) fn takes_midi(&self) -> bool {
        self.midi_heard
    }

    /// Whether a message from MIDI input on `port` is for this part.
    pub(super) fn hears(&self, port: u32, kind: &EventKind) -> bool {
        self.takes_midi()
            && (self.midi_port == 0 || self.midi_port == port)
            && (self.midi_channel == 0
                || kind.channel().is_none_or(|ch| ch + 1 == self.midi_channel))
    }

    /// Whether `kind` lets go of a key this part holds from MIDI input.
    pub(super) fn releases(&self, kind: &EventKind) -> bool {
        matches!(*kind, EventKind::NoteOff { key, .. } if self.held & (1 << (key & 127)) != 0)
    }

    /// The gains of the fader and the pan; the mute fades on its own frame
    /// ([`PartRt::open`]).
    pub(super) fn target_gains(&self) -> [f32; 2] {
        // Equal-power pan, scaled so that centre is unity gain.
        let angle = (self.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
        let scale = self.gain * std::f32::consts::SQRT_2;
        [scale * angle.cos(), scale * angle.sin()]
    }
}

/// Where a change of the plan is: a plan of another shape fades the old
/// one out, takes over, and fades in, so that the change does not click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Swap {
    Steady,
    /// The old plan fades out: `left` of `len` frames to go.
    Out { left: u32, len: u32 },
    /// The new plan fades in.
    In { left: u32, len: u32 },
}

impl PartRt {
    /// Stop the notes that sound, and start again those that the clips hold
    /// at the play position: after a change of the clips, a sounding note
    /// can have no note-off any more.
    pub(super) fn restart_notes(&mut self) {
        self.flush = true;
        self.chase = true;
    }

    /// Fade the block of `n` frames as the swap of plans asks, and take the
    /// next plan on when the old one has faded out.
    pub(super) fn fade(&mut self, n: usize) {
        let n32 = n as u32;
        let (from, to) = match self.swap {
            Swap::Steady => return,
            Swap::Out { left, len } => {
                let after = left.saturating_sub(n32);
                self.swap = Swap::Out { left: after, len };
                (left as f32 / len as f32, after as f32 / len as f32)
            }
            Swap::In { left, len } => {
                let after = left.saturating_sub(n32);
                self.swap = if after == 0 { Swap::Steady } else { Swap::In { left: after, len } };
                (1.0 - left as f32 / len as f32, 1.0 - after as f32 / len as f32)
            }
        };
        let step = (to - from) / n.max(1) as f32;
        for ch in &mut self.buf {
            for (i, s) in ch[..n].iter_mut().enumerate() {
                *s *= (from + step * (i + 1) as f32).clamp(0.0, 1.0);
            }
        }
        if let Swap::Out { left: 0, len } = self.swap {
            self.swap = match self.next.take() {
                Some(next) => {
                    self.spent = Some(std::mem::replace(&mut self.plan, next));
                    Swap::In { left: len, len }
                }
                None => Swap::Steady,
            };
        }
    }
}

/// The longest a connection can be held back to wait for a slower one.
pub const MAX_DELAY: usize = 1 << 17;

/// A fixed delay on one connection between parts. Devices that look ahead
/// report how late their output is; the connections of the parts that are
/// not late are held back by the difference, so that everything arrives at a
/// mix point together. Empty, and free, when there is nothing to wait for.
#[derive(Default)]
pub struct Delay {
    pub(super) ring: [Vec<f32>; 2],
    pub(super) at: usize,
}

impl Delay {
    pub fn new(frames: usize) -> Self {
        let frames = frames.min(MAX_DELAY);
        Self {
            ring: [vec![0.0; frames], vec![0.0; frames]],
            at: 0,
        }
    }

    pub fn frames(&self) -> usize {
        self.ring[0].len()
    }

    pub(super) fn clear(&mut self) {
        self.ring[0].fill(0.0);
        self.ring[1].fill(0.0);
    }

    /// Add `src`, this much later, into a pair of buffers, with a gain that
    /// moves from `from` to `to` over the block.
    pub(super) fn mix(&mut self, src: [&[f32]; 2], dst: [&mut [f32]; 2], from: f32, to: f32) {
        let n = src[0].len();
        let len = self.ring[0].len();
        let step = (to - from) / n.max(1) as f32;
        for (ch, (src, dst)) in src.into_iter().zip(dst).enumerate() {
            if len == 0 {
                // Nothing to wait for: a plain sum, which vectorises.
                if step == 0.0 {
                    let gain = from + step;
                    for (d, s) in dst[..n].iter_mut().zip(src) {
                        *d += s * gain;
                    }
                } else {
                    for (i, (d, s)) in dst[..n].iter_mut().zip(src).enumerate() {
                        *d += s * (from + step * (i + 1) as f32);
                    }
                }
                continue;
            }
            let mut at = self.at;
            let ring = &mut self.ring[ch];
            for (i, (d, s)) in dst[..n].iter_mut().zip(src).enumerate() {
                let gain = from + step * (i + 1) as f32;
                *d += ring[at] * gain;
                ring[at] = *s;
                at += 1;
                if at == len {
                    at = 0;
                }
            }
        }
        if len > 0 {
            self.at = (self.at + n) % len;
        }
    }
}

/// A send from one part into another.
pub struct SendRt {
    pub target: PartSlot,
    pub gain: f32,
    /// Taken after the devices but before the fader, pan and mute.
    pub pre: bool,
    pub delay: Delay,
    /// The name of the send for the lanes of its part
    /// ([`AutoTarget::Send`](crate::AutoTarget::Send)); 0 for a send that
    /// no lane names.
    pub tag: u64,
    /// The gain of the last block, from which the next block moves:
    /// NaN before the first block.
    pub applied: f32,
}

impl SendRt {
    pub fn new(target: PartSlot, gain: f32) -> Self {
        Self {
            target,
            gain,
            pre: false,
            delay: Delay::default(),
            tag: 0,
            applied: f32::NAN,
        }
    }

    /// The gain of the send for this block, from the lanes of its part,
    /// and the gain of the block before, from which it moves.
    pub(crate) fn gains(&mut self, lanes: &[crate::AutoLane]) -> (f32, f32) {
        if self.tag == 0 {
            return (self.gain, self.gain);
        }
        let now = crate::automation::send_gain(lanes, self.tag, self.gain);
        let from = if self.applied.is_nan() { now } else { self.applied };
        self.applied = now;
        (from, now)
    }
}

/// A side-chain: a part's sound taken to a device on another part that
/// listens to it, such as a compressor ducking under a kick.
pub struct KeyRt {
    /// The device that listens, and the part it is on.
    pub device: DeviceSlot,
    pub part: PartSlot,
    /// Taken after the devices but before the fader, pan and mute, so that
    /// a muted part can still key.
    pub pre: bool,
    /// Lines the key up with the sound the device is processing.
    pub delay: Delay,
}

/// One of a device's further output pairs, played into another part.
/// It is taken from the device as it is: the fader, pan and mute of the
/// device's own part do not act on it, the target's do.
pub struct OutRt {
    /// The device, and which of its further pairs: 0 for its second.
    pub device: DeviceSlot,
    pub pair: usize,
    pub target: PartSlot,
    pub delay: Delay,
}

/// Queue a note-off for every key a part holds through MIDI input.
pub(super) fn release_held(t: &mut PartRt) {
    while t.held != 0 {
        let key = t.held.trailing_zeros() as u8;
        t.held &= !(1 << key);
        if t.live.len() < t.live.capacity() {
            t.live.push(EventKind::NoteOff { key, ch: 0 });
        }
    }
}
