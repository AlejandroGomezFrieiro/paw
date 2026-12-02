//! A device as the audio thread holds it, with its side-chain and further outputs.

use crate::device::{Device, Io, ProcessCtx};
use crate::guard;
use crate::plan::modulation::ModTarget;

use super::MAX_BLOCK;

/// A device's side-chain input: a block of the part it listens to.
pub type KeyBuf = [Vec<f32>; 2];

/// A buffer for a side-chain, made on the main thread.
pub fn key_buf() -> Box<KeyBuf> {
    Box::new([vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]])
}

/// A device's further output pairs: see [`Io::outputs`].
pub type OutBufs = Vec<Option<[Vec<f32>; 2]>>;

/// Buffers for the further output pairs that are routed, by their index
/// (0 for the second pair), made on the main thread.
pub fn out_bufs(routed: &[usize]) -> Box<OutBufs> {
    let count = routed.iter().map(|i| i + 1).max().unwrap_or(0);
    Box::new(
        (0..count)
            .map(|i| {
                routed
                    .contains(&i)
                    .then(|| [vec![0.0; MAX_BLOCK], vec![0.0; MAX_BLOCK]])
            })
            .collect(),
    )
}

pub(super) struct DeviceRt {
    pub(super) device: Box<dyn Device>,
    pub(super) bypass: bool,
    pub(super) host: Option<Box<crate::host::HostPath>>,
    /// Where the part it listens to puts its sound, when it has a side-chain.
    pub(super) key: Option<Box<KeyBuf>>,
    /// Where it puts its further output pairs, when some are routed.
    pub(super) outs: Option<Box<OutBufs>>,
    /// The parameters that links of its chain move, when some do.
    pub(super) mods: Option<Box<[ModTarget]>>,
    /// It panicked: it is not run again, and what comes in goes on as it is.
    pub(super) failed: bool,
    /// Its output held NaN or infinity, and that has been reported.
    pub(super) flagged: bool,
    /// The short-term loudness of its output, over about the last 3 s.
    pub(super) loudness: Box<crate::plan::LoudnessWindow>,
}

impl DeviceRt {
    /// Whether a silent block with no events can go by without running
    /// the device: it is at rest, and so is the host's mix around it.
    pub(super) fn rests(&self) -> bool {
        match self.host.as_deref() {
            Some(host) => {
                host.settled(self.bypass) && (host.dry_only(self.bypass) || self.device.resting())
            }
            None => self.bypass || self.device.resting(),
        }
    }

    /// Let a silent block go by without running the device.
    pub(super) fn skip(&mut self, n: usize) {
        if let Some(host) = self.host.as_deref_mut() {
            host.skip(n);
        }
    }

    /// A parameter of the device, or of the host's mix after the device's
    /// own: its base value. A parameter that links move plays the base and
    /// their offset.
    pub(super) fn set_param(&mut self, index: u32, value: f32) {
        let target = self.mods.as_deref_mut().and_then(|m| m.iter_mut().find(|t| t.param == index));
        let played = match target {
            Some(t) => {
                t.base = value;
                if t.native { value } else { t.value() }
            }
            None => value,
        };
        self.give(index, played);
    }

    /// Give the device (or the host's mix) a value as it is.
    fn give(&mut self, index: u32, value: f32) {
        if !self
            .host
            .as_mut()
            .is_some_and(|h| h.set_param(index, value))
        {
            self.device.set_param(index, value);
        }
    }

    /// Move the parameter `index` by `offset` from its base: the links of
    /// one block added up. A device that moves the parameter itself (a
    /// CLAP plugin) gets the offset, the others the base and the offset.
    /// Nothing happens for a parameter that is not a target, or when the
    /// offset is the one of the last block.
    pub(super) fn modulate(&mut self, index: u32, offset: f32) {
        let Some(t) = self.mods.as_deref_mut().and_then(|m| m.iter_mut().find(|t| t.param == index)) else {
            return;
        };
        if t.offset.to_bits() == offset.to_bits() {
            return;
        }
        t.offset = offset;
        let own = self.host.as_ref().is_none_or(|h| index < h.base);
        let native = own && self.device.modulate(index, offset);
        t.native = native;
        if !native {
            let value = t.value();
            self.give(index, value);
        }
    }

    /// Put `targets` in place of the parameters that links move, and give
    /// back the old ones. A parameter that stays a target keeps its base
    /// and offset; one that leaves goes back to its base.
    pub(super) fn take_mods(&mut self, targets: Option<Box<[ModTarget]>>) -> Option<Box<[ModTarget]>> {
        let old = std::mem::replace(&mut self.mods, targets);
        for gone in old.iter().flat_map(|o| o.iter()) {
            let kept = self.mods.as_deref_mut().and_then(|m| m.iter_mut().find(|t| t.param == gone.param));
            match kept {
                Some(t) => {
                    t.base = gone.base;
                    t.offset = gone.offset;
                    t.native = gone.native;
                }
                None if gone.native => {
                    self.device.modulate(gone.param, 0.0);
                }
                None => self.give(gone.param, gone.base),
            }
        }
        old
    }

    /// Run the device with the host's mix around it. False if it panicked.
    pub(super) fn process(&mut self, ctx: &ProcessCtx, io: &mut Io) -> bool {
        match self.host.as_mut() {
            Some(host) => host.process(&mut *self.device, self.bypass, ctx, io),
            None if !self.bypass => guard::process(&mut *self.device, ctx, io),
            None => true,
        }
    }
}
