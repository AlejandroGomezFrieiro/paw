//! The notes of a part that a span played and did not hear (ADR 0273).
//!
//! A musician calls it a fault when notes play and give no sound. A rest,
//! a release that rang out, a slow attack, a note too soft to tell and a
//! clip of another time are no fault. The instrument judges first, when it
//! tells which notes it does not sound. The level of the part judges the
//! other notes, against how the instrument answered its other notes.

use std::collections::HashMap;

use paw_engine::device::{Silence, SilentNote};
use serde::Serialize;

use super::controllers::{Reach, Volumes};
use super::levels::{Levels, QUIET_DB, Stretch};
use super::score::{Note, Score, Timing, velocity_db};

/// The level under which a part has no sound at all, in dBFS.
pub(super) const SILENT_DB: f64 = -100.0;
/// The quiet stretch that is a fault of a held note, and the shortest one
/// that counts when no note shows how the instrument answers, in seconds.
const QUIET_SECONDS: f64 = 4.0;
/// The seconds that a note has to give its sound in such a stretch: an
/// instrument with a slow attack, or one that answers late, gives it after
/// the note.
const ANSWER_SECONDS: f64 = 1.0;
/// The shortest silence of one note that counts when other notes show how
/// the instrument answers, in seconds.
const SHORT_SECONDS: f64 = 0.4;
/// How far a full note lies over a level, in dB, before the velocity: a
/// softer note can be under the level and no fault.
const HEADROOM_DB: f64 = 30.0;
/// How far the notes of one instrument differ from the level that their
/// velocity gives, in dB.
const SPREAD_DB: f64 = 10.0;
/// How far one reading of the meter is from the time of a sound, in seconds:
/// a block of the span, at the lowest usual sample rate.
const BLOCK_SECONDS: f64 = 0.025;
/// How long the sound of the note before goes on at the most into a note
/// that the level can judge, in seconds.
const TAIL_SECONDS: f64 = 0.03;
/// How far a key is at the most from the keys that sounded, in semitones, to
/// be one of the last notes and not a keyswitch of an instrument that tells
/// nothing.
const NEAR_KEYS: u8 = 12;
/// The length from which a note is no keyswitch, in seconds.
const LONG_SECONDS: f64 = 0.9;

/// What an instrument tells of the notes of its part.
#[derive(Debug, Default)]
pub(super) struct Told {
    /// The notes that it is not sure to sound.
    pub(super) silent: Vec<SilentNote>,
    /// The controllers that turn it up and down.
    pub(super) volumes: Vec<u8>,
}

/// Why notes of a key gave no sound, as the instrument told it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct Cause {
    pub(crate) key: u8,
    /// The words that come after the name of the key.
    pub(crate) why: String,
}

/// What a span heard of the notes of a part.
#[derive(Debug, Default, PartialEq)]
pub(super) struct Verdict {
    /// The part gave no sound at all, and it has a note or a recording that
    /// should.
    pub(super) silent: bool,
    /// The stretches of the song, in beats, whose notes gave no sound. A
    /// held note that sounds later counts up to its sound. A bar without
    /// such a note ends a stretch.
    pub(super) unheard: Vec<[f64; 2]>,
    /// The reasons that the instrument gives for these notes, each once.
    pub(super) causes: Vec<Cause>,
}

/// How the instrument of a part answers its notes, from the notes that
/// start in silence and then sound.
#[derive(Clone, Copy, Debug)]
struct Manner {
    /// The longest time from a note to its sound, in seconds.
    slowest: f64,
    /// The level of a full note, in dBFS: the least that a note shows.
    full: f64,
}

impl Manner {
    fn with(self, other: Self) -> Self {
        Self {
            slowest: self.slowest.max(other.slowest),
            full: self.full.min(other.full),
        }
    }
}

/// The lowest and the highest key that sounded.
#[derive(Clone, Copy, Debug)]
struct Keys(u8, u8);

impl Keys {
    fn with(self, other: Self) -> Self {
        Self(self.0.min(other.0), self.1.max(other.1))
    }

    fn has(self, key: u8) -> bool {
        (self.0..=self.1).contains(&key)
    }

    fn are_near(self, key: u8) -> bool {
        key.saturating_add(NEAR_KEYS) >= self.0 && key <= self.1.saturating_add(NEAR_KEYS)
    }
}

/// The judge of the notes of one part.
struct Judge<'a> {
    score: &'a Score,
    levels: &'a Levels,
    timing: &'a Timing<'a>,
    /// What the instrument told, by the place of the note.
    told: HashMap<usize, &'a SilentNote>,
    volumes: Volumes<'a>,
    manner: Option<Manner>,
    keys: Option<Keys>,
}

/// The sound of a note that starts in silence.
struct Start<'a> {
    /// The seconds from the note to its sound.
    wait: f64,
    sound: &'a Stretch,
}

impl Score {
    /// Judge the notes of a part with this `peak` in dBFS, these `levels`
    /// before its fader and what its instrument `told` of the notes.
    pub(super) fn judge(&self, peak: f64, levels: &Levels, told: &Told, timing: &Timing<'_>) -> Verdict {
        let silent = told.silent.iter().map(|silent| (silent.note, silent)).collect();
        let mut judge = Judge { score: self, levels, timing, told: silent, volumes: Volumes::of(&self.controllers, &told.volumes, &[]), manner: None, keys: None };
        let heard: Vec<Reach> = (0..self.notes.len()).filter_map(|place| judge.heard(place)).collect();
        judge.volumes = Volumes::of(&self.controllers, &told.volumes, &heard);
        judge.manner = (0..self.notes.len()).filter_map(|place| judge.answer(place)).reduce(Manner::with);
        judge.keys = (0..self.notes.len()).filter(|&place| judge.sounds(place)).map(|place| Keys(self.notes[place].key, self.notes[place].key)).reduce(Keys::with);
        if judge.is_silent(peak) {
            let causes = judge.causes((0..self.notes.len()).filter(|&place| !judge.is_switch(place)));
            return Verdict { silent: true, unheard: Vec::new(), causes };
        }
        let faults: Vec<(usize, [f64; 2])> = (0..self.notes.len()).filter_map(|place| Some((place, judge.unheard(place)?))).collect();
        Verdict { silent: false, unheard: joined(faults.iter().map(|fault| fault.1), timing), causes: judge.causes(faults.iter().map(|fault| fault.0)) }
    }
}

impl Judge<'_> {
    fn silence(&self, place: usize) -> Option<Silence> {
        self.told.get(&place).map(|told| told.silent)
    }

    fn is_switch(&self, place: usize) -> bool {
        self.silence(place) == Some(Silence::Switch)
    }

    /// The time from which a note can sound: the engine plays the part
    /// early.
    fn due(&self, note: &Note) -> f64 {
        if note.struck > 0.0 { note.struck - self.timing.early } else { 0.0 }
    }

    /// When the first note after `place` that is no keyswitch can sound, or
    /// the end of the span.
    fn next_due(&self, place: usize) -> f64 {
        let struck = self.score.notes[place].struck;
        let after = (place + 1..self.score.notes.len()).find(|&next| self.score.notes[next].struck > struck && !self.is_switch(next));
        after.map_or(self.timing.seconds, |next| self.due(&self.score.notes[next]))
    }

    /// The note from its start up to `at` in seconds of the span, or up to
    /// its end.
    fn reach(&self, note: &Note, at: f64) -> Reach {
        Reach { channel: note.channel, from: note.from, to: note.to.min(self.timing.beat_at(at)) }
    }

    /// How far a note is under a full one, in dB: at its start, and where it
    /// is loudest.
    fn note_db(&self, note: &Note) -> (f64, f64) {
        let (first, most) = self.volumes.db(self.reach(note, self.timing.seconds));
        (velocity_db(note.velocity) + first, velocity_db(note.velocity) + most)
    }

    /// The sound of the note at `place`: none when the part sounded before
    /// it, or when its sound can be of another note.
    fn start(&self, place: usize) -> Option<Start<'_>> {
        let note = &self.score.notes[place];
        if self.told.contains_key(&place) || note.held_over {
            return None;
        }
        let due = self.due(note);
        if due < BLOCK_SECONDS && let Some(sound) = self.levels.at(0.0).filter(|first| first.peak.is_some()) {
            return Some(Start { wait: 0.0, sound });
        }
        let (_, quiet, sound) = self.levels.quiet_after(due - BLOCK_SECONDS)?;
        let alone = quiet.to <= self.next_due(place) - BLOCK_SECONDS;
        let in_time = quiet.to <= note.released.max(due + 4.0 * BLOCK_SECONDS) && quiet.to - due < QUIET_SECONDS;
        (quiet.from <= due && alone && in_time).then_some(Start { wait: (quiet.to - due).max(0.0), sound: sound? })
    }

    /// Whether another note is struck with the note at `place`.
    fn is_in_chord(&self, place: usize) -> bool {
        let note = &self.score.notes[place];
        self.score.notes.iter().any(|other| other.key != note.key && (other.struck - note.struck).abs() < BLOCK_SECONDS)
    }

    /// Whether the key of the note at `place` is a key that sounds: its
    /// sound started in silence, or the part sounds for all of a long note
    /// that no other note covers. A note of a chord does not show it: one of
    /// them can be a keyswitch.
    fn sounds(&self, place: usize) -> bool {
        let note = &self.score.notes[place];
        let (due, end) = (self.due(note), note.released.min(self.next_due(place)));
        let covers = |other: &Note| other.key != note.key && other.struck < end && other.released > due + LONG_SECONDS;
        let is_covered = || self.score.notes.iter().any(covers);
        let runs_on = || self.levels.at(due).is_some_and(|sound| sound.peak.is_some() && sound.to >= end - BLOCK_SECONDS);
        let is_long = || !self.told.contains_key(&place) && end - due >= LONG_SECONDS;
        !self.is_in_chord(place) && (self.start(place).is_some() || (is_long() && runs_on() && !is_covered()))
    }

    /// The note at `place` up to its sound.
    fn heard(&self, place: usize) -> Option<Reach> {
        self.start(place).map(|start| self.reach(&self.score.notes[place], start.sound.from + BLOCK_SECONDS))
    }

    /// How the instrument answered the note at `place`.
    fn answer(&self, place: usize) -> Option<Manner> {
        let note = &self.score.notes[place];
        let (first, most) = self.note_db(note);
        if first - HEADROOM_DB <= QUIET_DB {
            return None;
        }
        let (due, Start { wait, sound }) = (self.due(note), self.start(place)?);
        let struck = |other: &&Note| (due - BLOCK_SECONDS..sound.to).contains(&self.due(other));
        let loudest = self.score.notes.iter().filter(struck).map(|other| self.note_db(other).1).fold(most, f64::max);
        Some(Manner { slowest: wait, full: sound.peak? - loudest })
    }

    /// The beats of the note at `place` that gave no sound, if it should.
    fn unheard(&self, place: usize) -> Option<[f64; 2]> {
        let note = &self.score.notes[place];
        match self.silence(place) {
            Some(Silence::Always | Silence::Turn) => return Some([note.from, note.to]),
            Some(Silence::Switch) => return None,
            Some(Silence::Sometimes) | None => {}
        }
        let quiet = self.long_silence(note).or_else(|| self.short_silence(place))?;
        Some([note.from, note.to.min(self.timing.beat_at(quiet.to))])
    }

    /// The stretch of [`QUIET_SECONDS`] or more where the note had the time
    /// to sound and did not.
    fn long_silence(&self, note: &Note) -> Option<&Stretch> {
        let answer = self.manner.map_or(ANSWER_SECONDS, |manner| ANSWER_SECONDS.max(2.0 * manner.slowest));
        if velocity_db(note.velocity) - HEADROOM_DB <= QUIET_DB || (note.held_over && note.released < answer) {
            return None;
        }
        self.levels.quiet_for(QUIET_SECONDS).find(|quiet| {
            let from = if quiet.from > 0.0 { quiet.from + self.timing.early } else { 0.0 };
            let needs = if note.released <= quiet.to { answer } else { QUIET_SECONDS.max(answer) };
            let in_time = note.struck >= from && note.struck < quiet.to && quiet.to - note.struck >= needs;
            in_time && !self.is_soft_in(note, quiet)
        })
    }

    /// Whether `note` is too soft to tell in the stretch `quiet`, and can
    /// still give a sound: a controller at 0 for all of that time gives
    /// none. A controller that is a level in some instruments counts when
    /// the held note itself starts to sound as the controller rises.
    fn is_soft_in(&self, note: &Note, quiet: &Stretch) -> bool {
        let reach = self.reach(note, quiet.to);
        let loudest = velocity_db(note.velocity) + self.volumes.db(reach).1;
        let is_soft = |db: f64| db.is_finite() && db <= QUIET_DB + HEADROOM_DB;
        is_soft(loudest) || (self.starts_to_sound(note, quiet) && self.volumes.rise_db(reach).is_some_and(|rise| is_soft(loudest + rise)))
    }

    /// Whether the end of the stretch `quiet` is a sound of the held `note`
    /// and of no note after it.
    fn starts_to_sound(&self, note: &Note, quiet: &Stretch) -> bool {
        let after = self.due(note) + BLOCK_SECONDS..=quiet.to + BLOCK_SECONDS;
        note.released > quiet.to && quiet.to < self.timing.seconds - BLOCK_SECONDS && !self.score.notes.iter().any(|other| after.contains(&self.due(other)))
    }

    /// Whether the note at `place`, which does not sound in the stretch
    /// `quiet`, is a note and no keyswitch: it is in a silent chord, or its
    /// key is between keys that sounded. After the last sound of the part, a
    /// long note on a near key is one too.
    fn is_musical(&self, place: usize, quiet: &Stretch) -> bool {
        let note = &self.score.notes[place];
        let is_last = quiet.to >= self.timing.seconds - BLOCK_SECONDS && note.released - note.struck >= LONG_SECONDS;
        self.is_in_chord(place) || self.keys.is_some_and(|keys| keys.has(note.key) || (is_last && keys.are_near(note.key)))
    }

    /// The stretch where the note at `place` did not sound up to the next
    /// note, for longer than the instrument needs.
    fn short_silence(&self, place: usize) -> Option<&Stretch> {
        let (note, manner) = (&self.score.notes[place], self.manner?);
        let loudest = self.note_db(note).1 + self.volumes.doubt_db(self.reach(note, self.timing.seconds));
        if note.held_over || manner.full.min(QUIET_DB + HEADROOM_DB) + loudest - SPREAD_DB <= QUIET_DB {
            return None;
        }
        let (due, end) = (self.due(note), self.next_due(place));
        let (before, quiet, _) = self.levels.quiet_after(due)?;
        let after_a_tail = before.is_some_and(|sound| sound.from < due - BLOCK_SECONDS) && quiet.from <= due + TAIL_SECONDS;
        let is_quiet = quiet.from <= due || after_a_tail;
        let sounds_late = quiet.to < end - BLOCK_SECONDS;
        let long = quiet.to.min(end) - due >= SHORT_SECONDS.max(2.0 * manner.slowest);
        (is_quiet && !sounds_late && long && self.is_musical(place, quiet)).then_some(quiet)
    }

    /// Whether a part with this `peak` in dBFS gave no sound at all, and
    /// has a note or a recording that should.
    fn is_silent(&self, peak: f64) -> bool {
        let seconds = self.timing.seconds;
        let should = |(place, note): (usize, &Note)| {
            let time = if note.held_over { note.released.min(seconds) } else { seconds - note.struck };
            !self.is_switch(place) && note.struck < seconds && time >= ANSWER_SECONDS && velocity_db(note.velocity) - HEADROOM_DB > SILENT_DB
        };
        peak <= SILENT_DB && (self.score.recording || self.score.notes.iter().enumerate().any(should))
    }

    /// What the instrument told of the notes at `places`, each reason once.
    fn causes(&self, places: impl Iterator<Item = usize>) -> Vec<Cause> {
        let mut causes: Vec<Cause> = Vec::new();
        for told in places.filter_map(|place| self.told.get(&place)).filter(|told| !told.why.is_empty()) {
            let cause = Cause { key: self.score.notes[told.note].key, why: told.why.clone() };
            if !causes.contains(&cause) {
                causes.push(cause);
            }
        }
        causes
    }
}

/// The stretches of beats `faults`, in the order of their starts, as one
/// where less than a bar lies between two.
fn joined(faults: impl Iterator<Item = [f64; 2]>, timing: &Timing<'_>) -> Vec<[f64; 2]> {
    let mut out: Vec<[f64; 2]> = Vec::new();
    for [from, to] in faults {
        match out.last_mut() {
            Some(last) if !timing.bar_between(last[1], from) => last[1] = last[1].max(to),
            _ => out.push([from, to]),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use paw_engine::{ClipSet, MidiEv};
    use paw_types::{Ctl, EventKind, TempoMap};

    use super::*;

    /// A span of `bars` bars of 2 seconds from bar `first`, with a tail of
    /// one second.
    fn timing(tempo: &TempoMap, first: f64, bars: f64) -> Timing<'_> {
        Timing { tempo, beats: (first * 4.0, (first + bars) * 4.0), seconds: bars * 2.0 + 1.0, early: 0.0 }
    }

    /// A clip set with notes of `(start, end, velocity)` in beats.
    fn clips(notes: &[(f64, f64, f32)]) -> ClipSet {
        let notes: Vec<_> = notes.iter().map(|&(start, end, velocity)| (start, end, 60, velocity)).collect();
        keyed(&notes)
    }

    /// A clip set with notes of `(start, end, key, velocity)`.
    fn keyed(notes: &[(f64, f64, u8, f32)]) -> ClipSet {
        let mut set = ClipSet::default();
        for &(start, end, key, velocity) in notes {
            set.push_note(start, end, key, velocity);
        }
        set.finish();
        set
    }

    /// The levels of a part with sounds of `(from, to, peak)` in seconds
    /// and nothing between them, up to `end`.
    fn levels(sounds: &[(f64, f64, f64)], end: f64) -> Levels {
        let mut levels = Levels::default();
        let mut at = 0.0;
        for &(from, to, peak) in sounds {
            if from > at {
                levels.hear(at, from, -120.0);
            }
            levels.hear(from, to, peak);
            at = to;
        }
        if end > at {
            levels.hear(at, end, -120.0);
        }
        levels
    }

    /// The levels of a part with sound everywhere but in `quiet`.
    fn sound_but_in(quiet: [f64; 2], end: f64) -> Levels {
        let around = [(0.0, quiet[0], -10.0), (quiet[1], end, -10.0)];
        levels(&around.into_iter().filter(|(from, to, _)| from < to).collect::<Vec<_>>(), end)
    }

    #[test]
    fn a_note_with_the_time_to_sound_in_a_long_quiet_stretch_is_unheard() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        type Row = (&'static str, f64, &'static [(f64, f64, f32)], [f64; 2], &'static [[f64; 2]]);
        let rows: [Row; 12] = [
            ("a rest before the first note", 0.0, &[(16.0, 20.0, 1.0)], [0.0, 8.0], &[]),
            ("a rest after a release", 0.0, &[(0.0, 4.0, 1.0), (24.0, 28.0, 1.0)], [3.0, 12.0], &[]),
            ("notes in the stretch", 0.0, &[(8.0, 12.0, 1.0), (12.0, 16.0, 1.0)], [3.0, 9.0], &[[8.0, 16.0]]),
            ("two notes with a bar of rest between", 0.0, &[(4.0, 8.0, 1.0), (12.0, 13.0, 1.0)], [1.0, 9.0], &[[4.0, 8.0], [12.0, 13.0]]),
            ("a held note that the end of the stretch answers late", 0.0, &[(8.0, 24.0, 1.0)], [0.0, 6.0], &[]),
            ("a held note with no sound for 4 seconds", 0.0, &[(8.0, 24.0, 1.0)], [0.0, 8.0], &[[8.0, 16.0]]),
            ("a short note at the end of the stretch", 0.0, &[(15.0, 15.5, 1.0)], [0.0, 8.0], &[]),
            ("a note at velocity 1", 0.0, &[(4.0, 8.0, 1.0 / 127.0)], [0.0, 8.0], &[]),
            ("a note that ends just after the start", 4.0, &[(0.0, 16.5, 1.0)], [0.0, 8.0], &[]),
            ("a note held from before the start", 4.0, &[(0.0, 24.0, 1.0)], [0.0, 8.0], &[[16.0, 24.0]]),
            ("a note over the end of the span", 0.0, &[(24.0, 64.0, 1.0)], [0.0, 17.0], &[[24.0, 32.0]]),
            ("a note after the end of the span, in its tail", 0.0, &[(32.0, 33.0, 1.0)], [0.0, 17.0], &[]),
        ];
        for (what, first, notes, quiet, want) in rows {
            let timing = timing(&tempo, first, 8.0);
            let verdict = Score::of(&clips(notes), &timing, false).judge(-10.0, &sound_but_in(quiet, 17.0), &Told::default(), &timing);
            assert_eq!(verdict.unheard, want, "{what}");
        }
    }

    #[test]
    fn one_silent_note_is_unheard_when_the_other_notes_show_how_the_instrument_answers() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        type Notes = &'static [(f64, f64, u8, f32)];
        type Row = (&'static str, Notes, &'static [(f64, f64, f64)], &'static [[f64; 2]]);
        let halves: Notes = &[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 62, 0.8), (4.0, 6.0, 64, 0.8)];
        let rows: [Row; 21] = [
            ("a half note", halves, &[(0.0, 1.02, -12.0), (2.0, 3.0, -12.0)], &[[2.0, 4.0]]),
            ("a whole note", &[(0.0, 4.0, 60, 0.8), (4.0, 8.0, 62, 0.8), (8.0, 12.0, 64, 0.8)], &[(0.0, 2.02, -12.0), (4.0, 6.0, -12.0)], &[[4.0, 8.0]]),
            ("the last note", halves, &[(0.0, 2.0, -12.0)], &[[4.0, 6.0]]),
            ("the last two notes", halves, &[(0.0, 1.0, -12.0)], &[[2.0, 6.0]]),
            ("each note sounds", halves, &[(0.0, 3.0, -12.0)], &[]),
            ("a slow attack", halves, &[(0.3, 1.0, -12.0), (1.45, 2.0, -12.0), (2.4, 3.0, -12.0)], &[]),
            ("a slow attack in a short note", &[(0.0, 2.0, 60, 0.8), (2.0, 3.0, 62, 0.8), (3.0, 6.0, 64, 0.8)], &[(0.3, 1.0, -12.0), (1.8, 3.0, -12.0)], &[]),
            ("a release over the half of a silent note", halves, &[(0.0, 1.5, -12.0), (2.0, 3.0, -12.0)], &[]),
            ("a note too soft for the meter", &[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 62, 0.05), (4.0, 6.0, 64, 0.8)], &[(0.0, 1.0, -12.0), (2.0, 3.0, -12.0)], &[]),
            ("a quiet instrument and a soft note", &[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 62, 0.3), (4.0, 6.0, 64, 0.8)], &[(0.0, 1.0, -45.0), (2.0, 3.0, -45.0)], &[]),
            ("a key far from the others, as a keyswitch", &[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 24, 0.8), (4.0, 6.0, 64, 0.8)], &[(0.0, 1.0, -12.0), (2.0, 3.0, -12.0)], &[]),
            ("a typed keyswitch near the keys, before the note after a rest", &[(0.0, 2.0, 40, 0.8), (2.0, 4.0, 64, 0.8), (7.0, 7.5, 36, 0.8), (8.0, 10.0, 50, 0.8)], &[(0.0, 2.0, -12.0), (4.0, 5.0, -12.0)], &[]),
            ("a silent note between the keys, before the note after a rest", &[(0.0, 2.0, 40, 0.8), (2.0, 4.0, 64, 0.8), (7.0, 8.0, 45, 0.8), (8.0, 10.0, 50, 0.8)], &[(0.0, 2.0, -12.0), (4.0, 5.0, -12.0)], &[[7.0, 8.0]]),
            ("a silent note in a line with no rests", &[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 67, 0.8), (4.0, 6.0, 65, 0.8), (6.0, 8.0, 64, 0.8)], &[(0.0, 2.0, -12.0), (3.0, 4.0, -12.0)], &[[4.0, 6.0]]),
            ("a keyswitch that was struck with a note before", &[(0.0, 2.0, 60, 0.8), (0.0, 2.0, 24, 0.8), (2.0, 4.0, 62, 0.8), (7.0, 7.5, 24, 0.8), (8.0, 10.0, 64, 0.8)], &[(0.0, 2.0, -12.0), (4.0, 5.0, -12.0)], &[]),
            ("a silent chord", &[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 62, 0.8), (2.0, 4.0, 67, 0.8), (4.0, 6.0, 64, 0.8)], &[(0.0, 1.0, -12.0), (2.0, 3.0, -12.0)], &[[2.0, 4.0]]),
            ("a short keyswitch after the last note", &[(8.0, 10.0, 60, 0.8), (10.0, 12.0, 62, 0.8), (13.0, 13.5, 55, 0.8)], &[(4.0, 6.0, -12.0)], &[]),
            ("a last note far from the keys", &[(8.0, 10.0, 60, 0.8), (10.0, 12.0, 62, 0.8), (12.0, 16.0, 36, 0.8)], &[(4.0, 6.0, -12.0)], &[]),
            ("a fast run with a silent note", &[(0.0, 2.0, 60, 0.8), (2.0, 2.5, 62, 0.8), (2.5, 4.0, 64, 0.8)], &[(0.0, 1.0, -12.0), (1.25, 2.0, -12.0)], &[]),
            ("a short sound that ends before its note", halves, &[(0.0, 0.2, -12.0), (1.0, 1.2, -12.0), (2.0, 2.2, -12.0)], &[]),
            ("a rest between two notes", &[(0.0, 2.0, 60, 0.8), (6.0, 8.0, 64, 0.8)], &[(0.0, 1.0, -12.0), (3.0, 4.0, -12.0)], &[]),
        ];
        for (what, notes, sounds, want) in rows {
            let timing = timing(&tempo, 0.0, 4.0);
            let verdict = Score::of(&keyed(notes), &timing, false).judge(-12.0, &levels(sounds, 9.0), &Told::default(), &timing);
            assert_eq!(verdict.unheard, want, "{what}");
        }
    }

    /// The controller `number` at each `(beat, value)`, added to `set`.
    fn moved(mut set: ClipSet, number: u8, points: &[(f64, f64)]) -> ClipSet {
        for &(beat, value) in points {
            set.midi.push(MidiEv { beat, kind: EventKind::Control { ctl: Ctl::Cc(number), value, ch: 0 } });
        }
        set.finish();
        set
    }

    #[test]
    fn a_controller_excuses_a_silent_half_note_only_when_it_can_turn_the_instrument_down() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        let timing = timing(&tempo, 0.0, 4.0);
        let sounds = levels(&[(0.0, 1.0, -12.0), (2.0, 3.0, -12.0)], 9.0);
        let dips: &[(f64, f64)] = &[(0.0, 1.0), (2.0, 0.0), (3.0, 0.1), (4.0, 1.0)];
        let blips: &[(f64, f64)] = &[(0.0, 1.0), (2.0, 0.0), (3.0, 1.0)];
        let silent = &[[2.0, 4.0]][..];
        type Row = (&'static str, u8, &'static [u8], &'static [(f64, f64)], &'static [[f64; 2]]);
        let rows: [Row; 9] = [
            ("the expression goes down", 11, &[], dips, &[]),
            ("the expression goes down for a moment", 11, &[], blips, silent),
            ("the expression is at 0, and the other notes sound", 11, &[], &[(0.0, 0.0)], silent),
            ("the wheel is at rest, and the other notes sound", 1, &[], &[(0.0, 0.0)], silent),
            ("the wheel is low, and the other notes sound", 1, &[], &[(0.0, 0.1)], silent),
            ("the wheel is lower than at each note that sounds", 1, &[], dips, &[]),
            ("the instrument tells that the wheel is a level", 1, &[1], dips, &[]),
            ("a controller that no instrument told", 20, &[], dips, silent),
            ("a controller that the instrument tells as a level", 20, &[20], dips, &[]),
        ];
        for (what, number, volumes, points, want) in rows {
            let set = moved(keyed(&[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 62, 0.8), (4.0, 6.0, 64, 0.8)]), number, points);
            let told = Told { silent: Vec::new(), volumes: volumes.to_vec() };
            assert_eq!(Score::of(&set, &timing, false).judge(-12.0, &sounds, &told, &timing).unheard, want, "{what}");
        }
    }

    #[test]
    fn a_low_wheel_that_starts_after_the_notes_that_sound_does_not_excuse_a_silent_one() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        let timing = timing(&tempo, 0.0, 1.5);
        let sounds = levels(&[(0.0, 0.8, -12.0), (1.0, 1.8, -12.0)], 4.0);
        for number in [1, 2] {
            let set = moved(keyed(&[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 64, 0.8), (4.0, 6.0, 62, 0.8)]), number, &[(4.0, 0.1)]);
            let unheard = Score::of(&set, &timing, false).judge(-12.0, &sounds, &Told::default(), &timing).unheard;
            assert_eq!(unheard, [[4.0, 6.0]], "CC {number}");
        }
    }

    #[test]
    fn a_long_silence_is_no_fault_while_a_controller_swells_the_note() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        let timing = timing(&tempo, 0.0, 8.0);
        let held: &[(f64, f64, f32)] = &[(8.0, 24.0, 1.0)];
        let ended: &[(f64, f64, f32)] = &[(8.0, 14.0, 1.0), (16.0, 24.0, 1.0)];
        let swell: &[(f64, f64)] = &[(8.0, 0.0), (12.0, 0.1), (17.0, 0.6)];
        let silent = &[[8.0, 16.0]][..];
        type Row = (&'static str, u8, &'static [u8], &'static [(f64, f64, f32)], &'static [(f64, f64)], &'static [[f64; 2]]);
        let rows: [Row; 9] = [
            ("the expression swells", 11, &[], held, swell, &[]),
            ("the expression is loud in the silence", 11, &[], held, &[(8.0, 0.0), (12.0, 0.6)], silent),
            ("the expression stays at 0", 11, &[], held, &[(8.0, 0.0)], silent),
            ("the wheel swells, and the held note starts to sound", 1, &[], held, swell, &[]),
            ("the wheel swells, and the next note sounds", 1, &[], ended, swell, &[[8.0, 14.0]]),
            ("the wheel is loud in the silence", 1, &[], held, &[(8.0, 0.0), (12.0, 0.6)], silent),
            ("the wheel is still and low", 1, &[], held, &[(0.0, 0.15)], silent),
            ("the wheel is at rest", 1, &[], held, &[(0.0, 0.0)], silent),
            ("the wheel is still and low, and the instrument tells that it is a level", 1, &[1], held, &[(0.0, 0.15)], &[]),
        ];
        for (what, number, volumes, notes, points, want) in rows {
            let set = moved(clips(notes), number, points);
            let told = Told { silent: Vec::new(), volumes: volumes.to_vec() };
            let verdict = Score::of(&set, &timing, false).judge(-10.0, &sound_but_in([0.0, 8.0], 17.0), &told, &timing);
            assert_eq!(verdict.unheard, want, "{what}");
        }
    }

    #[test]
    fn what_the_instrument_tells_of_a_note_comes_before_its_level() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        let timing = timing(&tempo, 0.0, 4.0);
        let clips = keyed(&[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 62, 0.8), (4.0, 6.0, 64, 0.8)]);
        let ringing = levels(&[(0.0, 8.0, -12.0)], 9.0);
        let gap = levels(&[(0.0, 1.0, -12.0), (2.0, 3.0, -12.0)], 9.0);
        let rows = [
            ("no region under a tail", Silence::Always, &ringing, &[[2.0, 4.0]][..], true),
            ("a gap in the round robin under a tail", Silence::Turn, &ringing, &[[2.0, 4.0]], true),
            ("a note that sounds this time", Silence::Sometimes, &ringing, &[], false),
            ("a note that can sound and did not", Silence::Sometimes, &gap, &[[2.0, 4.0]], true),
            ("a keyswitch in silence", Silence::Switch, &gap, &[], false),
        ];
        for (what, silent, levels, unheard, caused) in rows {
            let told = Told { silent: vec![SilentNote { note: 1, silent, why: "has no region".into() }], volumes: Vec::new() };
            let verdict = Score::of(&clips, &timing, false).judge(-12.0, levels, &told, &timing);
            let causes = if caused { vec![Cause { key: 62, why: "has no region".into() }] } else { Vec::new() };
            assert_eq!(verdict, Verdict { silent: false, unheard: unheard.to_vec(), causes }, "{what}");
        }
    }

    #[test]
    fn a_part_that_sounds_early_for_the_latency_after_it_is_heard() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        let timing = Timing { early: 0.1, ..timing(&tempo, 0.0, 8.0) };
        let score = Score::of(&clips(&[(8.0, 8.01, 1.0)]), &timing, false);
        let unheard = |quiet| score.judge(-10.0, &sound_but_in(quiet, 17.0), &Told::default(), &timing).unheard;
        assert_eq!(unheard([3.95, 9.0]), [[0.0; 2]; 0], "its short sound ended before the note");
        assert_eq!(unheard([3.0, 9.0]), [[8.0, 8.01]]);
    }

    #[test]
    fn a_part_is_silent_only_when_a_note_should_sound_in_the_span() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        type Row = (&'static str, f64, f64, &'static [(f64, f64, f32)], bool);
        let rows: [Row; 6] = [
            ("a note", 0.0, -150.0, &[(4.0, 5.0, 1.0)], true),
            ("a note with sound", 0.0, -99.0, &[(4.0, 5.0, 1.0)], false),
            ("no note", 0.0, -150.0, &[], false),
            ("a note at velocity 1", 0.0, -150.0, &[(4.0, 5.0, 1.0 / 127.0)], false),
            ("a note of another time", 0.0, -150.0, &[(64.0, 68.0, 1.0)], false),
            ("the last moment of a note", 4.0, -150.0, &[(0.0, 16.2, 1.0)], false),
        ];
        for (what, first, peak, notes, want) in rows {
            let timing = timing(&tempo, first, 2.0);
            let verdict = Score::of(&clips(notes), &timing, true).judge(peak, &levels(&[], 5.0), &Told::default(), &timing);
            assert_eq!(verdict.silent, want, "{what}");
        }
    }
}
