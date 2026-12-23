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
/// be a note and not a keyswitch of an instrument that tells nothing.
const NEAR_KEYS: u8 = 12;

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
    /// The lowest and the highest key that sounded.
    keys: (u8, u8),
}

impl Manner {
    fn with(self, other: Self) -> Self {
        Self {
            slowest: self.slowest.max(other.slowest),
            full: self.full.min(other.full),
            keys: (self.keys.0.min(other.keys.0), self.keys.1.max(other.keys.1)),
        }
    }

    fn is_near(&self, key: u8) -> bool {
        key.saturating_add(NEAR_KEYS) >= self.keys.0 && key <= self.keys.1.saturating_add(NEAR_KEYS)
    }
}

/// The judge of the notes of one part.
struct Judge<'a> {
    score: &'a Score,
    levels: &'a Levels,
    timing: &'a Timing<'a>,
    /// What the instrument told, by the place of the note.
    told: HashMap<usize, &'a SilentNote>,
    manner: Option<Manner>,
}

impl Score {
    /// Judge the notes of a part with this `peak` in dBFS, these `levels`
    /// before its fader and what its instrument `told` of the notes.
    pub(super) fn judge(&self, peak: f64, levels: &Levels, told: &[SilentNote], timing: &Timing<'_>) -> Verdict {
        let told = told.iter().map(|silent| (silent.note, silent)).collect();
        let mut judge = Judge { score: self, levels, timing, told, manner: None };
        judge.manner = (0..self.notes.len()).filter_map(|place| judge.answer(place)).reduce(Manner::with);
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

    /// How the instrument answered the note at `place`: none when the part
    /// sounded before it, or when its sound can be of another note.
    fn answer(&self, place: usize) -> Option<Manner> {
        let note = &self.score.notes[place];
        if self.told.contains_key(&place) || note.held_over || note.first_db - HEADROOM_DB <= QUIET_DB {
            return None;
        }
        let due = self.due(note);
        let (_, quiet, sound) = self.levels.quiet_after(due - BLOCK_SECONDS)?;
        let sound = sound?;
        let alone = quiet.to <= self.next_due(place) - BLOCK_SECONDS;
        let in_time = quiet.to <= note.released.max(due + 4.0 * BLOCK_SECONDS);
        let slowest = (quiet.to - due).max(0.0);
        if quiet.from > due || !alone || !in_time || slowest >= QUIET_SECONDS {
            return None;
        }
        let struck = |other: &&Note| (due - BLOCK_SECONDS..sound.to).contains(&self.due(other));
        let loudest = self.score.notes.iter().filter(struck).map(|other| other.loudest_db).fold(note.loudest_db, f64::max);
        Some(Manner { slowest, full: sound.peak? - loudest, keys: (note.key, note.key) })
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
            in_time && !self.score.is_soft_up_to(note, self.timing.beat_at(quiet.to), -(QUIET_DB + HEADROOM_DB))
        })
    }

    /// The stretch where the note at `place` did not sound up to the next
    /// note, for longer than the instrument needs.
    fn short_silence(&self, place: usize) -> Option<&Stretch> {
        let (note, manner) = (&self.score.notes[place], self.manner?);
        if note.held_over || !manner.is_near(note.key) || manner.full.min(QUIET_DB + HEADROOM_DB) + note.loudest_db - SPREAD_DB <= QUIET_DB {
            return None;
        }
        let (due, end) = (self.due(note), self.next_due(place));
        let (before, quiet, _) = self.levels.quiet_after(due)?;
        let after_a_tail = before.is_some_and(|sound| sound.from < due - BLOCK_SECONDS) && quiet.from <= due + TAIL_SECONDS;
        let is_quiet = quiet.from <= due || after_a_tail;
        let sounds_late = quiet.to < end - BLOCK_SECONDS;
        let long = quiet.to.min(end) - due >= SHORT_SECONDS.max(2.0 * manner.slowest);
        (is_quiet && !sounds_late && long).then_some(quiet)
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
            let verdict = Score::of(&clips(notes), &timing, false).judge(-10.0, &sound_but_in(quiet, 17.0), &[], &timing);
            assert_eq!(verdict.unheard, want, "{what}");
        }
    }

    #[test]
    fn one_silent_note_is_unheard_when_the_other_notes_show_how_the_instrument_answers() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        type Notes = &'static [(f64, f64, u8, f32)];
        type Row = (&'static str, Notes, &'static [(f64, f64, f64)], &'static [[f64; 2]]);
        let halves: Notes = &[(0.0, 2.0, 60, 0.8), (2.0, 4.0, 62, 0.8), (4.0, 6.0, 64, 0.8)];
        let rows: [Row; 14] = [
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
            ("a fast run with a silent note", &[(0.0, 2.0, 60, 0.8), (2.0, 2.5, 62, 0.8), (2.5, 4.0, 64, 0.8)], &[(0.0, 1.0, -12.0), (1.25, 2.0, -12.0)], &[]),
            ("a short sound that ends before its note", halves, &[(0.0, 0.2, -12.0), (1.0, 1.2, -12.0), (2.0, 2.2, -12.0)], &[]),
            ("a rest between two notes", &[(0.0, 2.0, 60, 0.8), (6.0, 8.0, 64, 0.8)], &[(0.0, 1.0, -12.0), (3.0, 4.0, -12.0)], &[]),
        ];
        for (what, notes, sounds, want) in rows {
            let timing = timing(&tempo, 0.0, 4.0);
            let verdict = Score::of(&keyed(notes), &timing, false).judge(-12.0, &levels(sounds, 9.0), &[], &timing);
            assert_eq!(verdict.unheard, want, "{what}");
        }
    }

    #[test]
    fn a_note_that_its_volume_controller_keeps_down_is_no_fault() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        let timing = timing(&tempo, 0.0, 4.0);
        let notes = [(0.0, 2.0, 60, 0.8), (2.0, 4.0, 62, 0.8), (4.0, 6.0, 64, 0.8)];
        let sounds = levels(&[(0.0, 1.0, -12.0), (2.0, 3.0, -12.0)], 9.0);
        for (most, want) in [(0.1, &[][..]), (1.0, &[[2.0, 4.0]])] {
            let mut set = keyed(&notes);
            for (beat, value) in [(0.0, 1.0), (2.0, 0.0), (3.0, most), (4.0, 1.0)] {
                set.midi.push(MidiEv { beat, kind: EventKind::Control { ctl: Ctl::Cc(11), value, ch: 0 } });
            }
            set.finish();
            assert_eq!(Score::of(&set, &timing, false).judge(-12.0, &sounds, &[], &timing).unheard, want, "up to {most}");
        }
    }

    #[test]
    fn a_swell_from_silence_is_no_fault_and_a_controller_at_zero_is() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        let timing = timing(&tempo, 0.0, 8.0);
        type Row = (&'static str, [(f64, f64); 3], &'static [[f64; 2]]);
        let rows: [Row; 3] = [
            ("one that rises after the silence", [(8.0, 0.0), (12.0, 0.1), (17.0, 0.6)], &[]),
            ("one that is loud in the silence", [(8.0, 0.0), (12.0, 0.6), (17.0, 0.6)], &[[8.0, 16.0]]),
            ("one at zero", [(8.0, 0.0), (12.0, 0.0), (17.0, 0.0)], &[[8.0, 16.0]]),
        ];
        for (what, points, want) in rows {
            let mut set = clips(&[(8.0, 24.0, 1.0)]);
            for (beat, value) in points {
                set.midi.push(MidiEv { beat, kind: EventKind::Control { ctl: Ctl::Cc(11), value, ch: 0 } });
            }
            set.finish();
            let verdict = Score::of(&set, &timing, false).judge(-10.0, &sound_but_in([0.0, 8.0], 17.0), &[], &timing);
            assert_eq!(verdict.unheard, want, "a controller {what}");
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
            let told = [SilentNote { note: 1, silent, why: "has no region".into() }];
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
        let unheard = |quiet| score.judge(-10.0, &sound_but_in(quiet, 17.0), &[], &timing).unheard;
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
            let verdict = Score::of(&clips(notes), &timing, true).judge(peak, &levels(&[], 5.0), &[], &timing);
            assert_eq!(verdict.silent, want, "{what}");
        }
    }
}
