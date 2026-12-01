//! The built-in live converters (ADR 0028): `mono` sums two channels to
//! one, and `stereo` makes two channels of one. The engine keeps one
//! channel of sound on both sides of a pair, so `stereo` passes the pair
//! on as it is. Neither allocates or keeps a state.

use crate::device::{Device, Io, ProcessCtx};

/// A converter as a device of the inserts of a strip.
pub(super) struct Convert(pub(super) Converter);

/// What a converter does to a pair.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Converter {
    Mono,
    Stereo,
}

impl Converter {
    /// Convert the pair in place.
    pub(crate) fn run(self, left: &mut [f32], right: &mut [f32]) {
        if self == Self::Stereo {
            return;
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            let one = 0.5 * (*l + *r);
            *l = one;
            *r = one;
        }
    }
}

/// The `mono` converter at the input of a part of one channel, which
/// fades in and out when the part changes its count of channels, so that
/// the change does not click. It keeps three numbers and allocates nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct MonoSum {
    /// The sum is on, or fades in: the end of a fade.
    on: bool,
    /// How much of the sum the pair gets now: 0 is the pair as it is, 1 is
    /// the sum on both sides.
    amount: f32,
    /// The frames left in the fade.
    left: u32,
}

impl MonoSum {
    /// Sum the pair, or stop to sum it, over `frames` frames from the next
    /// frame. A part that has not played yet takes the change at once.
    pub(crate) fn set(&mut self, on: bool, frames: u32, at_once: bool) {
        if on == self.on {
            return;
        }
        self.on = on;
        self.left = if at_once { 0 } else { frames.max(1) };
        if at_once {
            self.amount = self.end();
        }
    }

    fn end(&self) -> f32 {
        if self.on { 1.0 } else { 0.0 }
    }

    /// Sum the pair in place, to the amount of each frame.
    pub(crate) fn run(&mut self, left: &mut [f32], right: &mut [f32]) {
        if !self.on && self.left == 0 {
            return;
        }
        for (l, r) in left.iter_mut().zip(right.iter_mut()) {
            if self.left > 0 {
                self.amount += (self.end() - self.amount) / self.left as f32;
                self.left -= 1;
            }
            let one = 0.5 * (*l + *r);
            *l += self.amount * (one - *l);
            *r += self.amount * (one - *r);
        }
    }
}

impl Device for Convert {
    fn resting(&self) -> bool {
        true
    }

    fn process(&mut self, _ctx: &ProcessCtx, io: &mut Io) {
        self.0.run(io.left, io.right);
    }

    fn set_param(&mut self, _index: u32, _value: f32) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mono_sums_the_two_channels_to_both_and_stereo_passes_them_on() {
        let (mut left, mut right) = ([1.0, 0.5, 0.0], [0.0, 0.5, -1.0]);
        Converter::Mono.run(&mut left, &mut right);
        assert_eq!((left, right), ([0.5, 0.5, -0.5], [0.5, 0.5, -0.5]));
        let (mut left, mut right) = ([0.25, -0.25], [0.25, -0.25]);
        Converter::Stereo.run(&mut left, &mut right);
        assert_eq!((left, right), ([0.25, -0.25], [0.25, -0.25]), "one channel on both sides is two channels already");
    }

    #[test]
    fn the_mono_sum_of_a_part_fades_in_and_out_over_its_frames() {
        let mut sum = MonoSum::default();
        sum.set(true, 4, false);
        let (mut left, mut right) = ([1.0; 6], [0.0; 6]);
        sum.run(&mut left, &mut right);
        let faded = ([0.875, 0.75, 0.625, 0.5, 0.5, 0.5], [0.125, 0.25, 0.375, 0.5, 0.5, 0.5]);
        assert_eq!((left, right), faded, "a step of a quarter each frame");
        sum.set(false, 2, false);
        let (mut left, mut right) = ([1.0; 3], [0.0; 3]);
        sum.run(&mut left, &mut right);
        assert_eq!((left, right), ([0.75, 1.0, 1.0], [0.25, 0.0, 0.0]), "back to the pair in two frames");
        sum.set(true, 100, true);
        let (mut left, mut right) = ([1.0], [0.0]);
        sum.run(&mut left, &mut right);
        assert_eq!((left, right), ([0.5], [0.5]), "a part that has not played takes the sum at once");
    }
}
