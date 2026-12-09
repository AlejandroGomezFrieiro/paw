//! Where a clip plays its content from when its start moves: the offset
//! of the sound of an audio clip in its file, through its stretch, its
//! warp markers and its bend along the tempo, and where the loop of a
//! looped clip begins (`paw.stretch`). The cut of a clip
//! (`session/cut.rs`) and the Lua of the stretch read these rules here.

use serde::Deserialize;
use serde_json::{Map, Value, json};

use paw_types::TempoMap;

use crate::model::{Clip, ClipContent};

/// Two beats closer than this are one place.
pub(crate) const EPS: f64 = 1e-9;

/// The seconds of `beats` beats from the beat `at`, in the time of the
/// window: `seconds(beats, at)`.
pub(crate) type Seconds<'a> = &'a dyn Fn(f64, f64) -> f64;

/// A warp marker: a moment of the file (`source`) and its time in the
/// clip before the stretch (`target`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Deserialize)]
pub(crate) struct Marker {
    pub source: f64,
    pub target: f64,
}

/// The fields of a clip that say how it plays, as `clip_get` gives them
/// or a Lua table of the same shape holds them (a take, a snapshot).
/// Other fields are not read.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub(crate) struct ClipTime {
    pub start: f64,
    pub kind: Option<String>,
    pub offset: Option<f64>,
    pub stretch: Option<f64>,
    pub source_tempo: Option<f64>,
    pub warp: Vec<Marker>,
    /// The clip bends along a tempo that changes in it (`warp::is_bent`).
    pub bent: bool,
    #[serde(rename = "loop")]
    pub looped: bool,
    pub loop_length: Option<f64>,
    pub loop_start: Option<f64>,
    pub timebase: Option<Value>,
    pub pitch: Option<Value>,
    pub stretch_mode: Option<Value>,
    pub formants: bool,
}

/// Where a piece that starts `by` beats into a clip plays from
/// (`paw.stretch.moved`): how far its notes move (from the new start), the
/// offset of its sound, and where its loop begins.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, schemars::JsonSchema)]
#[schemars(rename = "ClipMoved")]
pub(crate) struct Moved {
    pub shift: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loop_start: Option<f64>,
}

/// `warp` as a map from the time of a file to its time before the
/// stretch, through each marker, at the speed of the file past the first
/// and the last; with `back`, the other way.
fn unstretched(warp: &[Marker], x: f64, back: bool) -> f64 {
    let pick = |marker: Marker| if back { (marker.target, marker.source) } else { (marker.source, marker.target) };
    let (Some(&first), Some(&last)) = (warp.first(), warp.last()) else { return x };
    let (from, to) = pick(first);
    if x <= from {
        return to + x - from;
    }
    for pair in warp.windows(2) {
        let ((a_from, a_to), (b_from, b_to)) = (pick(pair[0]), pick(pair[1]));
        if x <= b_from {
            return a_to + (x - a_from) * (b_to - a_to) / (b_from - a_from);
        }
    }
    let (from, to) = pick(last);
    to + x - from
}

impl ClipTime {
    /// The time of the clip `clip` of the project, as `clip_get` gives it,
    /// along the tempo `map`.
    pub(crate) fn of(clip: &Clip, map: &TempoMap) -> Self {
        let offset = match &clip.content {
            ClipContent::Audio { offset, .. } => Some(*offset),
            _ => None,
        };
        ClipTime {
            start: clip.start,
            kind: Some(clip.content.kind().to_owned()),
            offset,
            stretch: Some(clip.stretch.0),
            source_tempo: clip.source_tempo,
            warp: clip.warp.iter().map(|marker| Marker { source: marker.source, target: marker.target }).collect(),
            bent: crate::warp::is_bent(clip, map),
            looped: clip.looped,
            loop_length: clip.loop_length,
            loop_start: Some(clip.loop_start),
            ..ClipTime::default()
        }
    }

    fn is_audio(&self) -> bool {
        self.kind.as_deref() == Some("audio")
    }

    fn stretch(&self) -> f64 {
        self.stretch.unwrap_or(1.0)
    }

    fn offset(&self) -> f64 {
        self.offset.unwrap_or(0.0)
    }

    /// True when the clip plays its file at an even speed: no marker and
    /// no bend.
    fn is_even(&self) -> bool {
        self.warp.is_empty() && !self.bent
    }

    /// The length of the loop of a looped clip.
    fn loop_length(&self) -> Option<f64> {
        self.looped.then_some(self.loop_length).flatten()
    }

    /// The time of the file that plays `by` beats after the start
    /// (`paw.stretch.file_at`).
    pub(crate) fn file_at(&self, seconds: Seconds, by: f64) -> f64 {
        if self.is_even() {
            return self.offset() + seconds(by, self.start) / self.stretch();
        }
        let played = match self.source_tempo {
            Some(tempo) if self.bent => by * 60.0 / tempo,
            _ => seconds(by, self.start) / self.stretch(),
        };
        if self.warp.is_empty() {
            return self.offset() + played;
        }
        unstretched(&self.warp, unstretched(&self.warp, self.offset(), false) + played, true)
    }

    /// The seconds of the file that `beats` beats from the beat `at` (the
    /// start when none) play (`paw.stretch.file_seconds`).
    pub(crate) fn file_seconds(&self, seconds: Seconds, beats: f64, at: Option<f64>) -> f64 {
        let at = at.unwrap_or(self.start);
        if self.is_even() {
            return seconds(beats, at) / self.stretch();
        }
        let from = at - self.start;
        self.file_at(seconds, from + beats) - self.file_at(seconds, from)
    }

    /// The seconds that the clip would play before its start if it were
    /// longer at the start: the part of the first `offset` seconds of the
    /// file that plays (`paw.stretch.lead`).
    pub(crate) fn lead(&self, seconds: Seconds) -> f64 {
        let offset = self.offset();
        let unplayed = if self.warp.is_empty() {
            offset
        } else {
            unstretched(&self.warp, offset, false) - unstretched(&self.warp, 0.0, false)
        };
        match self.source_tempo {
            Some(tempo) if self.bent => {
                let beats = unplayed * tempo / 60.0;
                seconds(beats, self.start - beats)
            }
            _ => unplayed * self.stretch(),
        }
    }

    /// Where a piece that starts `by` beats into the clip plays from, as
    /// its sound stays at the same time (`paw.stretch.moved`). A looped
    /// clip keeps its loop start in one repeat.
    pub(crate) fn moved(&self, seconds: Seconds, by: f64) -> Moved {
        let mut out = Moved { shift: -by, ..Moved::default() };
        let mut turns = 0.0;
        if let Some(length) = self.loop_length() {
            let from = self.loop_start.unwrap_or(0.0) - by;
            turns = (-from / length + EPS).floor();
            out.loop_start = Some(from + turns * length);
            out.shift += turns * length;
        }
        if self.is_audio() {
            let back = turns * self.loop_length.unwrap_or(0.0);
            out.offset = Some((self.offset() + self.file_seconds(seconds, by - back, None)).max(0.0));
        }
        out
    }

    /// The fields of how the clip plays that a piece of it from `by`
    /// beats into it holds: its stretch and shift, its timebase and its
    /// loop from the start of the piece (`paw.stretch.carry`). Gives them
    /// with [`ClipTime::moved`].
    pub(crate) fn carry(&self, seconds: Seconds, by: f64) -> (Map<String, Value>, Moved) {
        let moved = self.moved(seconds, by);
        let mut fields = Map::new();
        let mut put = |key: &str, value: Option<Value>| {
            if let Some(value) = value.filter(|value| !value.is_null()) {
                fields.insert(key.to_owned(), value);
            }
        };
        if self.is_audio() {
            put("timebase", self.timebase.clone());
            put("stretch", self.stretch.map(|stretch| json!(stretch)));
            put("pitch", self.pitch.clone());
            put("stretch_mode", self.stretch_mode.clone());
            put("source_tempo", self.source_tempo.map(|tempo| json!(tempo)));
            let markers = self.warp.iter().map(|m| json!({ "source": m.source, "target": m.target })).collect::<Vec<_>>();
            put("warp", (!markers.is_empty()).then_some(Value::Array(markers)));
            put("formants", self.formants.then_some(Value::Bool(true)));
        }
        put("loop", self.looped.then_some(Value::Bool(true)));
        put("loop_length", self.loop_length.map(|length| json!(length)));
        put("loop_start", moved.loop_start.or(self.loop_start).map(|start| json!(start)));
        (fields, moved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seconds at 120 beats a minute: half a second a beat.
    fn at_120(beats: f64, _at: f64) -> f64 {
        beats / 2.0
    }

    fn audio(fields: serde_json::Value) -> ClipTime {
        let mut base = json!({ "kind": "audio", "start": 4.0, "offset": 1.0 });
        base.as_object_mut().unwrap().extend(fields.as_object().unwrap().clone());
        serde_json::from_value(base).unwrap()
    }

    #[test]
    fn a_piece_of_an_audio_clip_starts_where_its_sound_played() {
        let cases = [
            (json!({}), 2.0, 2.0, "even speed: 2 beats are 1 second"),
            (json!({ "stretch": 2.0 }), 2.0, 1.5, "stretched twice as long: half the file"),
            (json!({ "warp": [{ "source": 0.0, "target": 0.0 }, { "source": 4.0, "target": 2.0 }] }), 2.0, 3.0, "a marker plays the file twice as fast"),
            (json!({ "bent": true, "source_tempo": 60.0 }), 2.0, 3.0, "bent at 60: a beat is a second of the file"),
        ];
        for (fields, by, offset, what) in cases {
            assert_eq!(audio(fields).moved(&at_120, by).offset, Some(offset), "{what}");
        }
    }

    #[test]
    fn a_piece_of_a_looped_clip_keeps_its_loop_start_in_one_repeat() {
        let clip: ClipTime = serde_json::from_value(json!({ "kind": "midi", "loop": true, "loop_length": 4.0, "loop_start": 0.0 })).unwrap();
        let moved = clip.moved(&at_120, 6.0);
        assert_eq!((moved.loop_start, moved.shift, moved.offset), (Some(-2.0), -2.0, None), "6 beats in is 2 beats into the second repeat");
    }

    #[test]
    fn the_lead_of_an_audio_clip_is_the_offset_as_it_plays() {
        let lead = audio(json!({ "stretch": 2.0 })).lead(&at_120);
        assert!((lead - 2.0).abs() < 1e-12, "a second of the file plays for two, not {lead}");
    }
}
