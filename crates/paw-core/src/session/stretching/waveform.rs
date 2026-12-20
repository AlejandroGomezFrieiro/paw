//! The waveform of a stretched, warped or looped clip: where each point of
//! it plays from, and the points made of the peaks of those pieces.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]

use crate::model::{Clip, ClipContent};
use crate::peaks::{self, Span};
use crate::stretched::Key;
use crate::sync::PlayedKey;

impl PlayedKey {
    /// What the waveform of the audio clip `clip` depends on: its file and
    /// the fields that change what it plays, and not its name or `meta`, so
    /// that the key is cheap to make on each draw.
    pub(super) fn of(
        clip: &Clip,
        render: Option<Key>,
        source: Option<crate::model::SourceHash>,
        tempo: u64,
        ready: bool,
        n: usize,
        beats: (f64, f64),
    ) -> Self {
        let (file, offset) = match clip.playable() {
            Some(ClipContent::Audio { file, offset, .. }) => (file.clone(), *offset),
            _ => Default::default(),
        };
        Self {
            file,
            source,
            tempo,
            render,
            ready,
            place: [clip.start.to_bits(), clip.length.to_bits(), offset.to_bits()],
            repeat: clip.repeat().map(|(from, length)| (from.to_bits(), length.to_bits())),
            n,
            beats: (beats.0.to_bits(), beats.1.to_bits()),
        }
    }
}

/// Where in time each moment of a clip plays from: in seconds of what it
/// plays (its file, or the version made of it), as the engine plays it.
pub(super) struct Played<'m> {
    map: &'m paw_types::TempoMap,
    start: f64,
    /// Seconds of the clip.
    length: f64,
    /// Where in what it plays the clip's start is.
    begin: f64,
    /// For a looped clip: seconds into the clip where a repeat starts, and
    /// the seconds of a repeat.
    repeat: Option<(f64, f64)>,
}

/// A stretch of what a clip plays, for point `point` of its waveform.
pub(super) struct Piece {
    point: usize,
    pub(super) span: Span,
}

impl<'m> Played<'m> {
    pub(super) fn new(clip: &Clip, map: &'m paw_types::TempoMap, begin: f64) -> Self {
        let seconds = |beats: f64| map.seconds_between(clip.start, clip.start + beats);
        let repeat = clip.repeat().and_then(|(from, beats)| {
            let period = seconds(beats);
            (period > 1e-9).then(|| (from / beats * period, period))
        });
        Self { map, start: clip.start, length: seconds(clip.length), begin, repeat }
    }

    /// Seconds from the clip's start to beat `beat` of it.
    fn at(&self, beat: f64) -> f64 {
        self.map.seconds_between(self.start, self.start + beat)
    }

    /// What `n` equal stretches of the beats `from..to` of the clip play:
    /// none for a stretch outside the clip, two for one across the end of a
    /// repeat.
    pub(super) fn pieces(&self, (from, to): (f64, f64), n: usize) -> Vec<Piece> {
        let mut out = Vec::with_capacity(n);
        for (point, (a, b)) in peaks::even(from, to, n).enumerate() {
            let width = self.at(b) - self.at(a);
            let mut push = |from: f64, to: f64| out.push(Piece { point, span: Span { from, to, width } });
            let (s0, s1) = (self.at(a).max(0.0), self.at(b).min(self.length));
            if s1 <= s0 {
                continue;
            }
            let Some((lead, period)) = self.repeat else {
                push(self.begin + s0, self.begin + s1);
                continue;
            };
            let base = self.begin + lead;
            if s1 - s0 >= period {
                push(base, base + period);
                continue;
            }
            let into = (s0 - lead).rem_euclid(period);
            let u0 = if into < period { into } else { 0.0 };
            let u1 = u0 + (s1 - s0);
            if u1 <= period {
                push(base + u0, base + u1);
            } else {
                push(base + u0, base + period);
                push(base, base + u1 - period);
            }
        }
        out
    }
}

/// The waveform of `n` points from the peaks `found` of each piece: a
/// point of two pieces has the range of both and their mean loudness, and a
/// point of none is silent.
pub(super) fn merge(n: usize, pieces: &[Piece], found: &[[f32; 3]]) -> Vec<[f32; 3]> {
    let mut out = vec![[0.0f32; 3]; n];
    let mut seconds = vec![0.0f64; n];
    for (piece, peak) in pieces.iter().zip(found) {
        let (point, length) = (piece.point, piece.span.to - piece.span.from);
        let squares = |rms: f32, seconds: f64| f64::from(rms) * f64::from(rms) * seconds;
        let total = seconds[point] + length;
        let p = &mut out[point];
        if seconds[point] == 0.0 {
            *p = *peak;
        } else if total > 0.0 {
            let mean = (squares(p[2], seconds[point]) + squares(peak[2], length)) / total;
            *p = [p[0].min(peak[0]), p[1].max(peak[1]), mean.sqrt() as f32];
        }
        seconds[point] = total;
    }
    out
}

#[cfg(test)]
mod tests {
    use paw_types::TempoMap;

    use super::*;

    fn clip(fields: serde_json::Value) -> Clip {
        let mut clip = serde_json::json!({
            "id": 1, "name": "c", "start": 0.0, "length": 4.0, "muted": false,
            "content": { "kind": "audio", "file": "/x.wav", "offset": 0.0, "gain": 0.0 },
        });
        clip.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        serde_json::from_value(clip).unwrap()
    }

    fn spans(pieces: &[Piece]) -> Vec<(usize, f64, f64)> {
        pieces.iter().map(|p| (p.point, p.span.from, p.span.to)).collect()
    }

    #[test]
    fn a_point_across_the_end_of_a_repeat_plays_both_ends_of_it() {
        let map = TempoMap::constant(120.0, 4, 4);
        let looped = clip(serde_json::json!({ "loop": true, "loop_start": 1.0, "loop_length": 2.0 }));
        let played = Played::new(&looped, &map, 0.0);
        assert_eq!(
            spans(&played.pieces((0.5, 1.5), 1)),
            [(0, 1.25, 1.5), (0, 0.5, 0.75)],
            "the repeat, a second from half a second into the file, starts at its middle and again at beat 1"
        );
        assert_eq!(spans(&played.pieces((0.0, 4.0), 1)), [(0, 0.5, 1.5)], "a point wider than a repeat plays all of it");
    }

    #[test]
    #[expect(clippy::float_cmp, reason = "debt: pay down")]
    fn a_point_that_starts_a_hair_before_a_repeat_starts_it_and_reads_no_further() {
        let map = TempoMap::constant(120.0, 4, 4);
        let lead = 0.3f64.next_up();
        let played = Played { map: &map, start: 0.0, length: 4.0, begin: 0.0, repeat: Some((lead, 1.0)) };
        let pieces = played.pieces((0.6, 0.8), 1);
        assert_eq!(pieces.len(), 1, "one piece: {:?}", spans(&pieces));
        let p = &pieces[0].span;
        assert_eq!(p.from, lead, "from the start of the repeat");
        assert!(p.to > p.from && p.to <= lead + 1.0, "inside the repeat: {p:?}");
    }

    #[test]
    fn a_kept_waveform_outlives_a_change_of_meta_but_not_of_offset() {
        let key = |clip: &Clip| PlayedKey::of(clip, None, None, 7, false, 100, (0.0, 4.0));
        let before = clip(serde_json::json!({}));
        let tagged = clip(serde_json::json!({ "name": "other", "meta": { "notes": "x".repeat(10_000) } }));
        let moved = clip(serde_json::json!({
            "content": { "kind": "audio", "file": "/x.wav", "offset": 0.25, "gain": 0.0 },
        }));
        assert!(key(&before) == key(&tagged), "a new name or meta keeps the waveform");
        assert!(key(&before) != key(&moved), "a new offset draws it again");
    }
}
