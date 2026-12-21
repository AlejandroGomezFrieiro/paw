//! Whether a render sounds as the render before it of the same time of
//! the same project. Two such renders give the same file, unless a device
//! plays at random or was not ready: the session names the parts whose
//! sound changed, so that the user knows which file to trust.

use serde_json::Value;

use super::RenderOpts;
use crate::model::Id;

/// What a render of a file renders: the project at one count of its
/// changes, and the options that change the sound of a part.
#[derive(Clone, PartialEq)]
pub(crate) struct SpanKey {
    changes: u64,
    start: u64,
    end: Option<u64>,
    sample_rate: Option<u32>,
    parts: Vec<Id>,
    block: Option<Id>,
    freeze: Option<Id>,
    through: Vec<Id>,
}

impl SpanKey {
    pub(crate) fn new(changes: u64, opts: &RenderOpts) -> Self {
        Self {
            changes,
            start: opts.start.to_bits(),
            end: opts.end.map(f64::to_bits),
            sample_rate: opts.sample_rate,
            parts: opts.parts.clone(),
            block: opts.block,
            freeze: opts.freeze,
            through: opts.through.clone(),
        }
    }
}

/// The sound of each part of the last render of a file, by its key.
#[derive(Default)]
pub(crate) struct Repeats {
    running: Option<SpanKey>,
    last: Option<(SpanKey, Vec<(Id, String)>)>,
}

impl Repeats {
    /// A render of a file with the key `key` starts.
    pub(crate) fn start(&mut self, key: SpanKey) {
        self.running = Some(key);
    }

    /// The render that ran ended with the result `info`, or failed (None).
    /// Gives the parts whose sound differs from the render before of the
    /// same key, and keeps the sound of this one.
    pub(crate) fn end(&mut self, info: Option<&Value>) -> Vec<Id> {
        let (Some(key), Some(info)) = (self.running.take(), info) else {
            return Vec::new();
        };
        let sounds = sounds_of(info);
        let changed = match &self.last {
            Some((last_key, last)) if *last_key == key => last
                .iter()
                .filter(|(id, sound)| sounds.iter().any(|(other, now)| other == id && now != sound))
                .map(|(id, _)| *id)
                .collect(),
            _ => Vec::new(),
        };
        self.last = Some((key, sounds));
        changed
    }
}

/// The sound of each part of a render's result: its `parts`.
fn sounds_of(info: &Value) -> Vec<(Id, String)> {
    info["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|part| Some((part["id"].as_u64()?, part["sound"].as_str()?.to_owned())))
        .collect()
}
