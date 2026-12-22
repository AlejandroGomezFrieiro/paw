//! Whether a render sounds as the render before it of the same time of
//! the same project. Two such renders give the same file, unless a device
//! plays at random or was not ready: the session names the parts whose
//! sound changed, so that the user knows which file to trust.

use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use super::words::LONG_SETTLE;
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
/// changes of the project, and a hash of the state that each plugin gave
/// last. A state that a person set in the window of a plugin is no change
/// of the project. A restless plugin, which gives another state at each
/// read, has no hash: its state tells of no change.
#[derive(Clone, Default)]
pub(crate) struct Played {
    pub(crate) changes: u64,
    pub(crate) states: BTreeMap<Id, Option<u64>>,
}

impl Played {
    /// Take out the hash of each device whose state differs in `again`,
    /// the same states read again with no edit between.
    pub(crate) fn drop_restless(&mut self, again: &Played) {
        for (id, state) in &mut self.states {
            if again.states.get(id) != Some(&*state) {
                *state = None;
            }
        }
    }

    fn same_states(&self, other: &Played) -> bool {
        let same = |(a, b): (&Option<u64>, &Option<u64>)| a.is_none() || b.is_none() || a == b;
        self.states.keys().eq(other.states.keys()) && self.states.values().zip(other.states.values()).all(same)
    }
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
    /// The longest wait in seconds, of [`LONG_SETTLE`] or more, that did
    /// not make a device ready.
    in_vain: HashMap<Id, f64>,
}

impl Repeats {
    /// A render of a file with the key `key` starts, and plays `played`.
    pub(crate) fn start(&mut self, played: Played, key: SpanKey) {
        if self.played.changes != played.changes || !self.played.same_states(&played) {
            self.last.clear();
        }
        self.played = played;
        self.running = Some(key);
    }

    /// Whether `played` differs from what the renders before played only
    /// in the states of the plugins.
    pub(crate) fn only_states_differ(&self, played: &Played) -> bool {
        !self.last.is_empty() && self.played.changes == played.changes && !self.played.same_states(played)
    }

    /// Device `id` was still busy after a wait of `seconds`. Gives the
    /// longest wait that did not help, when it was long enough to say so.
    pub(crate) fn waited(&mut self, id: Id, seconds: f64) -> Option<f64> {
        if seconds >= LONG_SETTLE {
            let longest = self.in_vain.entry(id).or_default();
            *longest = longest.max(seconds);
        }
        self.in_vain.get(&id).copied()
    }

    /// What a render plays changed, and the project does not tell it: a
    /// file was read again, a device got data or started again, another
    /// project opened. The renders before, and one that runs, are not
    /// compared with the next one.
    pub(crate) fn forget(&mut self) {
        self.running = None;
        self.last.clear();
        self.in_vain.clear();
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
        let played = |changes, state| Played { changes, states: [(1, Some(state))].into() };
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
            let changes = played.changes;
            repeats.start(played, SpanKey::from(&opts));
            let info = json!({ "parts": [{ "id": 7, "sound": sound }] });
            assert_eq!(repeats.end(Some(&info), changes), changed, "{what}");
        }
    }

    #[test]
    fn a_change_during_a_render_or_of_what_it_plays_compares_nothing() {
        type Change = fn(&mut Repeats) -> u64;
        let rows: [(&str, Change, &[Id]); 3] = [
            ("nothing changed", |_| 1, &[7]),
            ("an edit during the render", |_| 2, &[]),
            ("another project opened", |repeats| { repeats.forget(); 1 }, &[]),
        ];
        for (what, change, changed) in rows {
            let mut repeats = Repeats::default();
            let sounds = |sound| json!({ "parts": [{ "id": 7, "sound": sound }] });
            let played = || Played { changes: 1, ..Default::default() };
            repeats.start(played(), SpanKey::from(&RenderOpts::default()));
            repeats.end(Some(&sounds("a")), 1);
            repeats.start(played(), SpanKey::from(&RenderOpts::default()));
            let changes = change(&mut repeats);
            assert_eq!(repeats.end(Some(&sounds("b")), changes), changed, "{what}");
        }
    }
}
