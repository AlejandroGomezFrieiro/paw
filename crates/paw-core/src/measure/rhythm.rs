//! The onsets and the tempo of a sound file or of an audio clip's file:
//! `paw.api.measure_onsets` and `paw.api.measure_tempo`. The file is
//! decoded and measured in a job, as a measurement of a file is, and
//! `measure_poll` gives the result.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]
#![expect(clippy::cast_sign_loss, reason = "debt: pay down")]

use std::cell::RefCell;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use paw_engine::AudioData;
use paw_measure::{DEFAULT_SENSITIVITY, Onset, OnsetFinder, Tempo, TempoRange, estimate_tempo};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::model::{ClipContent, Id};
use crate::session::Session;
use super::in_pieces;
use crate::session::render::Progress;

/// What `measure_onsets` and `measure_tempo` take. `from` and `to` are
/// seconds of the file. `min_bpm` and `max_bpm` are for the tempo only.
#[derive(Default, Deserialize, schemars::JsonSchema)]
#[serde(default, deny_unknown_fields)]
#[schemars(rename = "RhythmOptions")]
pub(super) struct RhythmOpts {
    file: Option<PathBuf>,
    clip: Option<Id>,
    from: f64,
    to: Option<f64>,
    sensitivity: Option<f64>,
    min_bpm: Option<f64>,
    max_bpm: Option<f64>,
}

/// What a measurement of the rhythm finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Find {
    Onsets,
    Tempo,
}

/// The checked request of a job: what to read, which stretch of it, and
/// what to find.
pub(super) struct Request {
    file: PathBuf,
    clip: Option<Id>,
    from: f64,
    to: Option<f64>,
    sensitivity: f64,
    tempo: Option<TempoRange>,
}

impl Request {
    /// Check `opts`, and find the file of a clip. The errors name the option.
    pub(super) fn new(session: &RefCell<Session>, find: Find, opts: RhythmOpts) -> Result<Self> {
        let file = match (opts.file, opts.clip) {
            (Some(file), None) => file,
            (None, Some(clip)) => clip_file(&session.borrow(), clip)?,
            (Some(_), Some(_)) => bail!("give `file` or `clip`, not both"),
            (None, None) => bail!("give the `file` or the `clip` to measure"),
        };
        if !(opts.from.is_finite() && opts.from >= 0.0) {
            bail!("`from` must be 0 or more seconds");
        }
        if let Some(to) = opts.to
            && !(to.is_finite() && to > opts.from)
        {
            bail!("`to` must be after `from`");
        }
        let sensitivity = opts.sensitivity.unwrap_or(DEFAULT_SENSITIVITY);
        if !(0.0..=1.0).contains(&sensitivity) {
            bail!("`sensitivity` must be from 0 to 1");
        }
        let tempo = match find {
            Find::Onsets if opts.min_bpm.is_some() || opts.max_bpm.is_some() => {
                bail!("`min_bpm` and `max_bpm` are options of measure_tempo")
            }
            Find::Onsets => None,
            Find::Tempo => Some(tempo_range(opts.min_bpm, opts.max_bpm)?),
        };
        Ok(Self { file, clip: opts.clip, from: opts.from, to: opts.to, sensitivity, tempo })
    }

    /// Decode the file and measure it, piece by piece, until the end or
    /// a cancel of `progress`.
    pub(super) fn run(&self, progress: &Progress) -> Result<Value> {
        let data = AudioData::load(&self.file)?;
        let rate = f64::from(data.sample_rate);
        let frames = data.frames();
        let first = ((self.from * rate) as usize).min(frames);
        let last = self.to.map_or(frames, |to| ((to * rate) as usize).clamp(first, frames));
        let [left, right] = &data.channels;
        let mut finder = OnsetFinder::new(rate);
        in_pieces(&left[first..last], &right[first..last], progress, |l, r| finder.push(l, r))?;
        let start = first as f64 / rate;
        let onsets = finder.finish(self.sensitivity);
        let tempo = self.tempo.and_then(|range| estimate_tempo(&onsets, range)).map(|tempo| Tempo {
            first_beat: tempo.first_beat + start,
            ..tempo
        });
        let found = Found {
            sample_rate: rate,
            from: start,
            to: last as f64 / rate,
            sensitivity: self.sensitivity,
            onsets: onsets.into_iter().map(|onset| Onset { at: onset.at + start, foot: onset.foot + start, ..onset }).collect(),
            tempo,
        };
        Ok(serde_json::to_value(found)?)
    }

    /// What the result says of the request beside what the job found.
    pub(super) fn context(&self) -> Value {
        json!({ "file": self.file, "clip": self.clip })
    }
}

/// The result of a job: the onsets in seconds of the file, and for
/// `measure_tempo` the fields of the tempo when the onsets give one.
#[derive(Serialize)]
struct Found {
    sample_rate: f64,
    from: f64,
    to: f64,
    sensitivity: f64,
    onsets: Vec<Onset>,
    #[serde(flatten)]
    tempo: Option<Tempo>,
}

fn tempo_range(min_bpm: Option<f64>, max_bpm: Option<f64>) -> Result<TempoRange> {
    let default = TempoRange::default();
    let (slowest, fastest) = (min_bpm.unwrap_or(default.slowest()), max_bpm.unwrap_or(default.fastest()));
    TempoRange::new(slowest, fastest).with_context(|| format!("`min_bpm` ({slowest}) must be above 0 and below `max_bpm` ({fastest})"))
}

/// The file that an audio clip plays.
fn clip_file(session: &Session, id: Id) -> Result<PathBuf> {
    let clip = session.doc.project.need_clip(id)?;
    match clip.playable() {
        Some(ClipContent::Audio { file, .. }) => Ok(file.clone()),
        _ => bail!("clip {id} is not an audio clip"),
    }
}

#[cfg(test)]
mod tests {
    use paw_engine::Registry;
    use paw_engine::backend::BackendChoice;
    use serde_json::json;

    use super::*;
    use crate::session::{ClipOpts, PartOpts};

    /// A session with one MIDI clip, and its id.
    fn session_with_a_midi_clip() -> (RefCell<Session>, Id) {
        let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
        session.project_new_at(None);
        let part = session.doc.part_add(PartOpts::default()).expect("a part");
        let opts: ClipOpts = serde_json::from_value(json!({ "start": 0.0, "length": 4.0 })).expect("clip options");
        let clip = session.clip_add(part, opts).expect("a clip");
        session.flush();
        (RefCell::new(session), clip)
    }

    #[test]
    fn a_request_names_the_option_that_is_wrong() {
        let (session, midi) = session_with_a_midi_clip();
        let cases = [
            (Find::Onsets, json!({}), "give the `file` or the `clip` to measure"),
            (Find::Onsets, json!({ "file": "a.wav", "clip": midi }), "give `file` or `clip`, not both"),
            (Find::Onsets, json!({ "clip": midi }), "is not an audio clip"),
            (Find::Onsets, json!({ "clip": 999_999 }), "no clip 999999"),
            (Find::Onsets, json!({ "file": "a.wav", "from": -1.0 }), "`from` must be 0 or more seconds"),
            (Find::Onsets, json!({ "file": "a.wav", "from": 2.0, "to": 1.0 }), "`to` must be after `from`"),
            (Find::Onsets, json!({ "file": "a.wav", "sensitivity": 2.0 }), "`sensitivity` must be from 0 to 1"),
            (Find::Onsets, json!({ "file": "a.wav", "min_bpm": 90.0 }), "`min_bpm` and `max_bpm` are options of measure_tempo"),
            (Find::Tempo, json!({ "file": "a.wav", "min_bpm": 150.0, "max_bpm": 100.0 }), "must be above 0 and below `max_bpm` (100)"),
        ];
        for (find, opts, expected) in cases {
            let opts: RhythmOpts = serde_json::from_value(opts.clone()).expect("options");
            let Err(error) = Request::new(&session, find, opts) else { panic!("{find:?} took {expected:?}") };
            assert!(error.to_string().contains(expected), "{find:?}: {error}, expected {expected:?}");
        }
    }
}
