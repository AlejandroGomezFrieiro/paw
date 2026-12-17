//! Playing a part's audio regions into its block.
#![expect(clippy::cast_lossless, reason = "debt: pay down")]
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::ops::Range;

use paw_types::TempoMap;

use crate::clip::{AudioRegion, ClipSet};
use crate::device::ProcessCtx;

use super::clock::Clock;

pub(super) const DECLICK_SECONDS: f64 = 0.003;

/// Gain a fraction `x` of the way into a short fade that hides a cut or a
/// gap: a quarter sine. The fades of a clip have a curve (`fade_power`).
pub(super) fn fade_curve(x: f64) -> f32 {
    (x.clamp(0.0, 1.0) * std::f64::consts::FRAC_PI_2).sin() as f32
}

/// The power of a fade of `curve` from -1 to 1: a fade `x` of the way from
/// its silent end has the gain `x` to this power. At 0 the gain is a
/// straight line. At 1 it is `x²`, and the level moves slowly near the
/// silent end, which is the edge of the clip. At -1 it is `√x`, and the
/// level moves fast there: two such fades across each other keep their
/// power. A curve out of the range counts as its nearest end.
fn fade_power(curve: f64) -> f64 {
    curve.clamp(-1.0, 1.0).exp2()
}

/// Add every audio region overlapping beats `start..end` into the block.
/// Regions keep to time: a region plays its file at its own rate from the
/// moment its start beat falls on, whatever the tempo does meanwhile.
///
/// The frames a region sounds on, and where in it each frame is, come from
/// the clock that gives the block's beats: they do not depend on where the
/// blocks fall. With one tempo throughout, its fades and length are in
/// beats per frame, as before there were tempo maps; else in seconds.
pub(super) fn mix_audio(
    clips: &ClipSet,
    left: &mut [f32],
    right: &mut [f32],
    (start, end): (f64, f64),
    map: &TempoMap,
    clock: &Clock,
    ctx: &ProcessCtx,
) {
    let n = left.len();
    let sr = ctx.sample_rate as f64;
    // Beats per frame, when the map has one tempo throughout.
    let constant = map.is_constant().then(|| ctx.tempo / (60.0 * sr));
    for region in clips.regions(start, end) {
        if region.end <= start || region.start >= end {
            continue;
        }
        // The frames of the block whose beats are in the region, and how
        // many frames into the region the block's first frame is.
        let first = clock.first_frame_at(region.start).min(n);
        let last = clock.first_frame_at(region.end).min(n);
        let at = clock.frames_into(region.start);
        let src_rate = region.data.sample_rate as f64;
        // Fades, in frames. An edge cut into the middle of a recording gets
        // a few milliseconds of one even when none was asked for, or it clicks.
        let declick = DECLICK_SECONDS * sr;
        let (fade_in, fade_out, length) = match constant {
            Some(bpf) => (
                region.fade_in / bpf,
                region.fade_out / bpf,
                (region.end - region.start) / bpf,
            ),
            None => {
                let (rs, re) = (map.seconds(region.start), map.seconds(region.end));
                (
                    (map.seconds(region.start + region.fade_in) - rs) * sr,
                    (re - map.seconds(region.end - region.fade_out)) * sr,
                    (re - rs) * sr,
                )
            }
        };
        let span = Span {
            frames: first..last,
            origin: (at / sr + region.offset) * src_rate,
            step: src_rate / sr,
            fade_in: Fade::new(fade_in, region.fade_in_curve, region.declick_in.then_some(declick)),
            fade_out: Fade::new(fade_out, region.fade_out_curve, region.declick_out.then_some(declick)),
            length,
            at,
        };
        span.play(region, left, right);
    }
}

/// Audio regions for one tempo throughout, in beats per frame from the
/// block's start beat: for a launched slot, which plays from its own phase
/// and not on the song's clock.
pub(crate) fn mix_audio_constant(
    clips: &ClipSet,
    left: &mut [f32],
    right: &mut [f32],
    (start, end): (f64, f64),
    ctx: &ProcessCtx,
) {
    let n = left.len();
    let sr = ctx.sample_rate as f64;
    let beats_per_frame = ctx.tempo / (60.0 * sr);
    for region in clips.regions(start, end) {
        if region.end <= start || region.start >= end {
            continue;
        }
        let first = if region.start > start {
            ((region.start - start) / beats_per_frame).ceil() as usize
        } else {
            0
        };
        let last = (((region.end - start) / beats_per_frame).ceil() as usize).min(n);
        let src_rate = region.data.sample_rate as f64;
        let declick = DECLICK_SECONDS * sr;
        let span = Span {
            frames: first..last,
            origin: ((start - region.start) * 60.0 / ctx.tempo + region.offset) * src_rate,
            step: src_rate / sr,
            fade_in: Fade::new(region.fade_in / beats_per_frame, region.fade_in_curve, region.declick_in.then_some(declick)),
            fade_out: Fade::new(region.fade_out / beats_per_frame, region.fade_out_curve, region.declick_out.then_some(declick)),
            length: (region.end - region.start) / beats_per_frame,
            at: (start - region.start) / beats_per_frame,
        };
        span.play(region, left, right);
    }
}

/// One fade of a region, in frames. A fade shorter than the declick of a
/// cut gives way to the declick, which is a quarter sine.
#[derive(Clone, Copy)]
struct Fade {
    frames: f64,
    shape: Shape,
}

/// How the gain of a [`Fade`] rises from its silent end.
#[derive(Clone, Copy)]
enum Shape {
    /// The curve of the clip, as the power of [`fade_power`].
    Power(f64),
    /// The quarter sine of [`fade_curve`].
    Declick,
}

impl Fade {
    fn new(frames: f64, curve: f64, declick: Option<f64>) -> Self {
        match declick {
            Some(declick) if frames < declick => Self { frames: declick, shape: Shape::Declick },
            _ => Self { frames, shape: Shape::Power(fade_power(curve)) },
        }
    }

    /// The gain `from_edge` frames from the silent end of the fade.
    fn gain(self, from_edge: f64) -> f32 {
        let x = from_edge / self.frames;
        match self.shape {
            Shape::Power(power) => x.clamp(0.0, 1.0).powf(power) as f32,
            Shape::Declick => fade_curve(x),
        }
    }
}

/// Where one region sounds in a block, worked out for the tempo by the
/// caller: all that playing it frame by frame needs.
struct Span {
    /// The block's frames it sounds on.
    frames: Range<usize>,
    /// Source position, in source frames, of the block's first frame, as
    /// if it played forward, and how far the source moves each frame.
    origin: f64,
    step: f64,
    /// Fades, and the region's length, in frames.
    fade_in: Fade,
    fade_out: Fade,
    length: f64,
    /// Where in the region, in frames, the block's first frame is.
    at: f64,
}

impl Span {
    fn play(&self, region: &AudioRegion, left: &mut [f32], right: &mut [f32]) {
        let complete = region.data.complete();
        if !region.direction.is_backward() {
            self.play_forward(region, complete, left, right);
        } else if complete {
            // Only sound that is all there plays backwards (see
            // `AudioRegion::reversed`): one still being made would be
            // read from where it is not yet.
            self.play_backward(region, left, right);
        }
    }

    /// `gain` through the region's fades, `from_start` frames into it.
    fn fades(&self, mut gain: f32, from_start: f64) -> f32 {
        if from_start < self.fade_in.frames {
            gain *= self.fade_in.gain(from_start);
        }
        let to_end = self.length - from_start;
        if to_end < self.fade_out.frames {
            gain *= self.fade_out.gain(to_end);
        }
        gain
    }

    fn play_forward(&self, region: &AudioRegion, complete: bool, left: &mut [f32], right: &mut [f32]) {
        // Sound still being made is played as far as it is there.
        let frames = region.data.frames();
        let watched = region.hold.watched(complete);
        let hold_fade = DECLICK_SECONDS * region.data.sample_rate as f64;
        let [src_l, src_r] = &region.data.channels;
        for i in self.frames.clone() {
            let pos = self.origin + i as f64 * self.step;
            if pos < 0.0 {
                continue;
            }
            let index = pos as usize;
            if index + 1 >= frames {
                if !complete {
                    region.hold.starve();
                }
                break;
            }
            let frac = (pos - index as f64) as f32;
            let mut gain = region.gain;
            if watched {
                gain *= region
                    .hold
                    .gain(pos, frames, complete, hold_fade, fade_curve);
            }
            gain = self.fades(gain, self.at + i as f64);
            left[i] += (src_l[index] + (src_l[index + 1] - src_l[index]) * frac) * gain;
            right[i] += (src_r[index] + (src_r[index + 1] - src_r[index]) * frac) * gain;
        }
    }

    /// The region's source window read from its end: the frame `k` frames
    /// into the region plays what the forward region plays `k` frames
    /// before its end. Fades keep to the region's time, not the source's.
    fn play_backward(&self, region: &AudioRegion, left: &mut [f32], right: &mut [f32]) {
        let frames = region.data.frames();
        let [src_l, src_r] = &region.data.channels;
        // The source position the forward region plays on its first frame.
        let begins = self.origin - self.at * self.step;
        let last = frames as f64 - 1.0;
        for i in self.frames.clone() {
            let from_start = self.at + i as f64;
            let pos = begins + (self.length - 1.0 - from_start) * self.step;
            // Past the source's end: silent, as the forward region is there.
            if pos >= last {
                continue;
            }
            let pos = pos.max(0.0);
            let index = pos as usize;
            let frac = (pos - index as f64) as f32;
            let gain = self.fades(region.gain, from_start);
            left[i] += (src_l[index] + (src_l[index + 1] - src_l[index]) * frac) * gain;
            right[i] += (src_r[index] + (src_r[index + 1] - src_r[index]) * frac) * gain;
        }
    }
}
