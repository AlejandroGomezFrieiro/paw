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
}
