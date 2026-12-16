//! The edit list of an audio clip: changes to its sound that leave its file
//! as it is.
//!
//! The cheap changes are the clip's own settings, which the engine applies
//! as it plays: where it starts in the file and how long it is (a cut), its
//! gain, its fades, its stretch and shift. The others are kept as a list,
//! in order ([`AudioEdit`]): play backwards, a gain on a part of the file,
//! samples drawn over the file's (a pencil fix). The clip then plays a
//! version of its file made with them, on a worker thread, as a stretched
//! clip does (`stretched.rs`), and kept in the disk store when it is large.
//! The version is made again from the file and the list when it is not
//! there, so deleting the store loses nothing.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::cast_precision_loss, reason = "debt: pay down"))]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]
#![cfg_attr(test, expect(clippy::float_cmp, reason = "debt: pay down"))]

use crate::model::AudioEdit;

/// Make the edits in `channels`, a sound at `sample_rate`, in order. The
/// length stays the same.
pub(crate) fn apply(sample_rate: u32, channels: &mut [Vec<f32>; 2], edits: &[AudioEdit]) {
    let rate = f64::from(sample_rate);
    let frames = channels[0].len();
    let at = |seconds: f64| ((seconds * rate).round().max(0.0) as usize).min(frames);
    for edit in edits {
        match edit {
            AudioEdit::Reverse => {
                for channel in channels.iter_mut() {
                    channel.reverse();
                }
            }
            AudioEdit::Gain { from, to, db } => {
                let factor = paw_types::gain::db_to_gain(*db);
                for channel in channels.iter_mut() {
                    for s in &mut channel[at(*from)..at(*to)] {
                        *s *= factor;
                    }
                }
            }
            AudioEdit::Pencil { at: start, channel, values } => {
                let from = at(*start);
                for (c, samples) in channels.iter_mut().enumerate() {
                    if channel.is_some_and(|only| only as usize != c) {
                        continue;
                    }
                    for (s, v) in samples[from..].iter_mut().zip(values) {
                        *s = *v;
                    }
                }
            }
        }
    }
}

/// A short text that tells one list from another, for the name a version
/// is kept under.
pub(crate) fn text(edits: &[AudioEdit]) -> String {
    serde_json::to_string(edits).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(n: usize) -> [Vec<f32>; 2] {
        let left: Vec<f32> = (0..n).map(|i| i as f32 / n as f32).collect();
        let right: Vec<f32> = left.iter().map(|s| -s).collect();
        [left, right]
    }

    #[test]
    fn edits_are_made_in_order_and_keep_the_length() {
        let mut out = sound(10);
        apply(
            10,
            &mut out,
            &[
                AudioEdit::Reverse,
                AudioEdit::Gain { from: 0.0, to: 0.2, db: -120.0 },
                AudioEdit::Pencil { at: 0.5, channel: Some(1), values: vec![0.25, 0.5] },
            ],
        );
        assert_eq!(out[0].len(), 10);
        assert!(out[0][0].abs() < 1e-5, "the gain after the reverse silences its start");
        assert_eq!(out[0][2], 0.7, "reversed");
        assert_eq!(&out[1][5..7], &[0.25, 0.5], "drawn in the right channel");
        assert_eq!(out[0][5], 0.4, "and not in the left");
        let mut same = out.clone();
        apply(10, &mut same, &[]);
        assert_eq!(same, out, "no edits, the same sound");
    }
}
