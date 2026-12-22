//! Whether a render sounds as the render before it of the same time of
//! the same project. Two such renders give the same file, unless a device
//! plays at random or was not ready: the session names the parts whose
//! sound changed, so that the user knows which file to trust.

use serde_json::Value;

use super::{RenderOpts, Returns, Tap};
use crate::model::Id;

/// What a render of a file renders: the options that change the sound or
/// the length of a part. Two renders with the same key, with no change of
/// the project between them, give each part the same sound.
#[derive(Clone, PartialEq)]
pub(crate) struct SpanKey {
    start: u64,
    end: Option<u64>,
    tail: u64,
    sample_rate: Option<u32>,
    sleep: Option<bool>,
    parts: Vec<Id>,
    tap: Option<Tap>,
    master: bool,
    returns: Returns,
    block: Option<Id>,
    freeze: Option<Id>,
    through: Vec<Id>,
}

impl From<&RenderOpts> for SpanKey {
    fn from(opts: &RenderOpts) -> Self {
        Self {
            start: opts.start.to_bits(),
            end: opts.end.map(f64::to_bits),
            tail: opts.tail.to_bits(),
            sample_rate: opts.sample_rate,
            sleep: opts.sleep,
            parts: opts.parts.clone(),
            tap: opts.tap,
            master: opts.master,
            returns: opts.returns,
            block: opts.block,
            freeze: opts.freeze,
            through: opts.through.clone(),
        }
    }
}

/// What of the project a render plays, beside its options: the count of
/// changes of the project, and a hash of the states that its plugins gave
/// last. A state that a person set in the window of a plugin is no change
/// of the project.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Played {
    pub(crate) changes: u64,
    pub(crate) states: u64,
}

/// The sound of each part, by its id.
type Sounds = Vec<(Id, String)>;

/// The sound of the parts in the last render of each key since the last
/// change of what the renders play: an export of stems renders many keys
/// in a row.
#[derive(Default)]
pub(crate) struct Repeats {
    running: Option<SpanKey>,
    /// What the renders of `last` played.
    played: Played,
    last: Vec<(SpanKey, Sounds)>,
}

impl Repeats {
    /// A render of a file with the key `key` starts, and plays `played`.
    pub(crate) fn start(&mut self, played: Played, key: SpanKey) {
        if self.played != played {
            self.last.clear();
            self.played = played;
        }
        self.running = Some(key);
    }

    /// What a render plays changed, and the project does not tell it: a
    /// file was read again, a device got data or started again, another
    /// project opened. The renders before, and one that runs, are not
    /// compared with the next one.
    pub(crate) fn forget(&mut self) {
        self.running = None;
        self.last.clear();
    }

    /// The render that ran ended with the result `info`, or failed (None).
    /// Gives the parts whose sound differs from the render before of the
    /// same key, and keeps the sound of this one. When the project, now at
    /// the count `changes`, changed since the start of the render, it gives
    /// none.
    pub(crate) fn end(&mut self, info: Option<&Value>, changes: u64) -> Vec<Id> {
        let (Some(key), Some(info)) = (self.running.take(), info.filter(|_| changes == self.played.changes)) else {
            return Vec::new();
        };
        let sounds = sounds_of(info);
        let Some((_, last)) = self.last.iter_mut().find(|(last, _)| *last == key) else {
            self.last.push((key, sounds));
            return Vec::new();
        };
        let changed = last
            .iter()
            .filter(|(id, sound)| sounds.iter().any(|(other, now)| other == id && now != sound))
            .map(|(id, _)| *id)
            .collect();
        *last = sounds;
        changed
    }
}

/// The sound of each part of a render's result: its `parts`.
fn sounds_of(info: &Value) -> Sounds {
    info["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|part| Some((part["id"].as_u64()?, part["sound"].as_str()?.to_owned())))
        .collect()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_part_did_not_repeat_only_against_a_render_of_the_same_sound_with_no_change_between() {
        let mix = || RenderOpts { end: Some(4.0), ..Default::default() };
        let stem = |part| RenderOpts { parts: vec![part], ..mix() };
        let played = |changes, states| Played { changes, states };
        let rows: [(&str, Played, RenderOpts, &str, &[Id]); 13] = [
            ("the first mix", played(1, 0), mix(), "a", &[]),
            ("the first stem", played(1, 0), stem(7), "b", &[]),
            ("a stem of another part", played(1, 0), stem(8), "c", &[]),
            ("the mix after the stems, the same", played(1, 0), mix(), "a", &[]),
            ("the stem again, which differs", played(1, 0), stem(7), "d", &[7]),
            ("the stem before its fader", played(1, 0), RenderOpts { tap: Some(Tap::Pre), ..stem(7) }, "e", &[]),
            ("the stem without its returns", played(1, 0), RenderOpts { returns: Returns::Own, ..stem(7) }, "f", &[]),
            ("the mix without the master", played(1, 0), RenderOpts { master: false, ..mix() }, "g", &[]),
            ("the mix with a longer tail", played(1, 0), RenderOpts { tail: 9.0, ..mix() }, "h", &[]),
            ("the mix at another rate", played(1, 0), RenderOpts { sample_rate: Some(44_100), ..mix() }, "i", &[]),
            ("the mix with no sleep", played(1, 0), RenderOpts { sleep: Some(false), ..mix() }, "j", &[]),
            ("the mix after a change of the project", played(2, 0), mix(), "k", &[]),
            ("the mix after a new state of a plugin", played(2, 1), mix(), "l", &[]),
        ];
        let mut repeats = Repeats::default();
        for (what, played, opts, sound, changed) in rows {
            repeats.start(played, SpanKey::from(&opts));
            let info = json!({ "parts": [{ "id": 7, "sound": sound }] });
            assert_eq!(repeats.end(Some(&info), played.changes), changed, "{what}");
        }
    }
}
