//! What a take recorded, as data ([`TakeRecord`]). A stop makes the clips
//! of the take from it. A safety copy keeps it, and a recovery makes the
//! clips from it with the same code.
#![expect(clippy::cast_possible_truncation, reason = "debt: pay down")]
#![expect(clippy::cast_precision_loss, reason = "debt: pay down")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use paw_types::{EventKind, TempoMap};
use serde::{Deserialize, Serialize};

use super::SHORTEST;
use super::log::Log;
use crate::model::nest::Place;
use crate::model::{Control, Id, LaneId, Note, NoteAttr, Velocity};

/// Seconds by which what is recorded is behind the song it was played to:
/// sound, and notes (which arrive with no delay of the input).
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(super) struct Behind {
    pub(super) audio: f64,
    pub(super) notes: f64,
}

/// The range that a take is punched into, in beats of the song: only what
/// was played there is captured.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Punch {
    from: f64,
    /// None for a take that only starts at a playhead after a pre-roll.
    to: Option<f64>,
}

impl Punch {
    pub(super) fn new((from, to): (f64, f64)) -> Self {
        Self { from, to: to.is_finite().then_some(to) }
    }

    fn end(self) -> f64 {
        self.to.unwrap_or(f64::INFINITY)
    }
}

/// The file of one armed audio lane.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct RecordedFile {
    pub(super) part: Id,
    pub(super) lane: LaneId,
    pub(super) file: PathBuf,
}

/// A message that an armed part heard: the beat of the song, and which
/// time round the loop it came in.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Heard {
    pub(super) part: Id,
    pub(super) beat: f64,
    pub(super) pass: u32,
    pub(super) kind: EventKind,
}

/// One time round the loop of a take, or the whole of a take that never
/// went round: where it lies on the timeline and where its sound begins in
/// the take's files.
#[derive(Debug, PartialEq)]
pub(super) struct Pass {
    /// Its number among the take's passes, from 0.
    pub(super) index: u32,
    pub(super) start: f64,
    pub(super) end: f64,
    /// Seconds into the files, before the latency is taken off.
    pub(super) seconds: f64,
}

/// What a take recorded up to a beat of the song: all that its clips are
/// made from, but for the sound, which is in its files.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::session) struct TakeRecord {
    /// The number of the take among the takes begun, from 1.
    pub(super) number: u32,
    /// The frames in a second of its files.
    pub(super) rate: f64,
    /// The beat of the song where the engine captured the first block. None
    /// while it captured nothing.
    pub(super) start: Option<f64>,
    /// The beat of the song where the capture was to begin when the take
    /// began.
    pub(super) begins: f64,
    /// The beat of the song that the take got to.
    pub(super) end: f64,
    /// The loop the take goes round, if the loop was on when it began.
    pub(super) looped: Option<(f64, f64)>,
    /// The punch range, if punching was on when it began.
    pub(super) punch: Option<Punch>,
    /// The frames captured each time the loop jumped back.
    pub(super) wrapped: Vec<u64>,
    /// How far behind the song what it records is, read when it began, so
    /// that a device added while it records does not move all of it.
    pub(super) behind: Behind,
    /// The take joins no clip on the timeline.
    pub(super) apart: bool,
    /// The notes merge into the clips under them.
    pub(super) merge: bool,
    pub(super) files: Vec<RecordedFile>,
    /// The armed MIDI lane of each part that records notes.
    pub(super) midi_lanes: BTreeMap<Id, LaneId>,
    /// Where each armed part of a subproject is in the song, read when the
    /// take began: an edit of a block, or a window that leaves the
    /// subproject, does not move the take.
    pub(super) places: BTreeMap<Id, Place>,
    pub(super) heard: Log<Heard>,
}

impl TakeRecord {
    /// Whether the take was punched into a range that ends. A take that
    /// only starts at a playhead after a pre-roll has no end to cover.
    pub(super) fn is_punched(&self) -> bool {
        self.punch.is_some_and(|punch| punch.to.is_some())
    }

    /// The name of the clips of the take.
    pub(super) fn name(&self) -> String {
        format!("take {}", self.number)
    }

    /// Whether the take has something to lose: a message or a file.
    pub(super) fn holds_work(&self) -> bool {
        self.heard.len() > 0 || !self.files.is_empty()
    }

    /// How much there is to lose: the messages that the take heard, and
    /// one for the known start of the sound in its files.
    pub(super) fn weight(&self) -> usize {
        self.heard.len() + usize::from(self.start.is_some() && !self.files.is_empty())
    }

    /// The notes and the controller moves of the messages. A note that is
    /// still held ends where the take got to.
    pub(super) fn played(&self) -> Played {
        let mut listening = Listening { looped: self.looped, held: BTreeMap::new(), played: Played::default() };
        for heard in self.heard.iter() {
            listening.hear(heard);
        }
        listening.end_held(self.end, self.wrapped.len() as u32)
    }

    /// The record as it would be at the end of a file of the take that
    /// holds `seconds` of sound. The file grows after a safety copy keeps
    /// the record, and the writer is behind the record while it records.
    /// A capture that was to begin after its range begins the next time
    /// round.
    pub(super) fn at_seconds(&self, seconds: f64, map: &TempoMap) -> Self {
        let frames = seconds * self.rate;
        let begins = self.start.unwrap_or(self.begins);
        let Some((loop_start, loop_end)) = self.looped.filter(|(_, loop_end)| begins < *loop_end) else {
            return Self { start: Some(begins), end: map.beat(map.seconds(begins) + seconds), ..self.clone() };
        };
        let punch = self.punch.filter(|punch| punch.to.is_some());
        let again = punch.map_or(loop_start, |punch| punch.from.max(loop_start));
        let stop = punch.map_or(loop_end, |punch| map.beat(map.seconds(punch.end()) + self.behind.audio).min(loop_end));
        let start = if self.start.is_none() && begins >= stop { again } else { begins };
        let mut out = Self { start: Some(start), ..self.clone() };
        out.wrapped.retain(|&wrap| self.start.is_some() && (wrap as f64) < frames);
        let mut before = out.wrapped.last().map_or(0.0, |&wrap| wrap as f64);
        let mut from = if out.wrapped.is_empty() { start } else { again };
        loop {
            let round = (map.seconds_between(from, stop.max(from)) * self.rate).max(0.0);
            let endless = round < 1.0 && !out.wrapped.is_empty();
            if endless || before + round >= frames {
                out.end = map.beat(map.seconds(from) + (frames - before) / self.rate);
                return out;
            }
            before += round;
            out.wrapped.push(before.round() as u64);
            from = again;
        }
    }

    /// The passes of the take, and the range of the clip that holds them as
    /// takes when there are several: the loop, or the punch range. A take
    /// that captured nothing has none.
    pub(super) fn passes(&self, map: &TempoMap) -> (Vec<Pass>, Option<(f64, f64)>) {
        let Some(start) = self.start else {
            return (Vec::new(), None);
        };
        let (end, rate) = (self.end, self.rate);
        if let Some(punch) = self.punch {
            let passes = self.punched_passes(punch, start, map);
            // Several times round the punch range are takes of one clip
            // over it, as several times round the loop are over the loop.
            let over = (passes.len() > 1).then(|| {
                let stop = self.looped.map_or(punch.end(), |(_, loop_end)| punch.end().min(loop_end));
                let begin = match self.looped {
                    Some((loop_start, _)) if !self.is_punched() => loop_start,
                    _ => punch.from,
                };
                (begin, stop)
            });
            return (passes, over);
        }
        let Some((loop_start, loop_end)) = self.looped.filter(|_| !self.wrapped.is_empty()) else {
            return (vec![Pass { index: 0, start, end, seconds: 0.0 }], None);
        };
        // The first time round runs from where the take began to the loop's
        // end; each later one from the loop's start, the last to the end.
        let mut passes = vec![Pass { index: 0, start, end: loop_end, seconds: 0.0 }];
        for (i, frames) in self.wrapped.iter().enumerate() {
            let last = i + 1 == self.wrapped.len();
            passes.push(Pass {
                index: i as u32 + 1,
                start: loop_start,
                end: if last { end.min(loop_end) } else { loop_end },
                seconds: *frames as f64 / rate,
            });
        }
        (passes, Some((loop_start, loop_end)))
    }

    /// The times a punched take went through its range: one pass for each
    /// time round the loop that captured anything, each with where its
    /// sound begins in the take's files. Capturing began at `start`.
    fn punched_passes(&self, punch: Punch, start: f64, map: &TempoMap) -> Vec<Pass> {
        let (from, to, end, rate) = (punch.from, punch.end(), self.end, self.rate);
        // Capturing stops at the loop's end if that comes first, and after
        // a jump back starts again where the loop does if that is later.
        let (stop, again) = match self.looped {
            Some((loop_start, loop_end)) if to.is_finite() => (to.min(loop_end), from.max(loop_start)),
            Some((loop_start, loop_end)) => (loop_end, loop_start),
            None => (to, from),
        };
        // A block cut at the punch in may start a hair after it.
        let first = if map.seconds_between(from, start).abs() * rate < 1.5 { from } else { start.max(from) };
        let mut out = Vec::new();
        let mut before = 0u64;
        for round in 0..=self.wrapped.len() {
            let last = round == self.wrapped.len();
            let seconds = before as f64 / rate;
            let floor = if round == 0 { from } else { again };
            let captured = if last { end > floor + 1e-9 } else { self.wrapped[round] > before };
            if !last {
                before = self.wrapped[round];
            }
            if !captured {
                continue;
            }
            let begin = if out.is_empty() { first } else { again };
            let finish = if last { end.min(stop) } else { stop };
            if finish - begin > 1e-9 {
                out.push(Pass { index: round as u32, start: begin, end: finish, seconds });
            }
        }
        out
    }
}

/// The notes and the controller moves of a take, by part and time round
/// the loop, with `start` in beats of the song.
#[derive(Default)]
pub(super) struct Played {
    notes: BTreeMap<(Id, u32), Vec<Note>>,
    controls: BTreeMap<(Id, u32), Vec<Control>>,
}

impl Played {
    /// The parts that something was played into.
    pub(super) fn parts(&self) -> BTreeSet<Id> {
        self.notes.keys().chain(self.controls.keys()).map(|(part, _)| *part).collect()
    }

    /// Take out the notes and controller moves played into `part` in the
    /// time round `pass`.
    pub(super) fn take(&mut self, part: Id, pass: u32) -> (Vec<Note>, Vec<Control>) {
        let notes = self.notes.remove(&(part, pass)).unwrap_or_default();
        let controls = self.controls.remove(&(part, pass)).unwrap_or_default();
        (notes, controls)
    }
}

/// A note still held: the beat it began on, its velocity, which time round
/// the loop it began in, and its attribute.
struct Held {
    start: f64,
    velocity: Velocity,
    pass: u32,
    attr: Option<NoteAttr>,
}

/// The messages of a take becoming notes.
struct Listening {
    looped: Option<(f64, f64)>,
    /// Notes still held, by part and key.
    held: BTreeMap<(Id, u8), Held>,
    played: Played,
}

impl Listening {
    fn hear(&mut self, &Heard { part, beat, pass, kind }: &Heard) {
        match kind {
            EventKind::NoteOn { key, vel, attr, .. } => {
                // A key struck again ends the note it held.
                self.end_note(part, key, beat, pass);
                let held = Held { start: beat, velocity: Velocity::from_unit(vel), pass, attr: NoteAttr::of(attr) };
                self.held.insert((part, key), held);
            }
            EventKind::NoteOff { key, .. } => self.end_note(part, key, beat, pass),
            EventKind::Control { .. } | EventKind::NoteControl { .. } | EventKind::Program { .. } => {
                if let Some(control) = Control::from_event(beat, kind) {
                    self.played.controls.entry((part, pass)).or_default().push(control);
                }
            }
            EventKind::AllNotesOff => {
                let keys: Vec<u8> = self.held.keys().filter(|(t, _)| *t == part).map(|(_, k)| *k).collect();
                for key in keys {
                    self.end_note(part, key, beat, pass);
                }
            }
        }
    }

    /// End a held note at `at`, played in pass `pass`. A note still held
    /// when the loop jumps back ends at the loop's end.
    fn end_note(&mut self, part: Id, key: u8, at: f64, pass: u32) {
        if let Some(held) = self.held.remove(&(part, key)) {
            let at = match self.looped {
                Some((_, end)) if pass > held.pass => end,
                _ => at,
            };
            self.played.notes.entry((part, held.pass)).or_default().push(Note {
                start: held.start,
                length: (at - held.start).max(SHORTEST),
                pitch: key,
                velocity: held.velocity,
                meta: Default::default(),
                lyric: None,
                id: 0,
                attr: held.attr,
            });
        }
    }

    /// End every note still held at `end`, in the time round `pass`.
    fn end_held(mut self, end: f64, pass: u32) -> Played {
        let held: Vec<(Id, u8)> = self.held.keys().copied().collect();
        for (part, key) in held {
            self.end_note(part, key, end, pass);
        }
        self.played
    }
}

#[cfg(test)]
mod tests;
