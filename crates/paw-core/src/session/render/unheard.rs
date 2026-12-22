//! The notes of a part that a span played and did not hear.
//!
//! A musician calls it a fault when notes play and give no sound. A rest,
//! a release that rang out, a note too soft to tell and a clip of another
//! time are no fault. The kernel judges each note that the engine of the
//! span got, so loops, takes, nests and modifiers are as they play. The
//! engine gets only the file of a frozen part: such a part is judged by the
//! notes that it has in the project ([`crate::sync::Mirror::frozen_notes`]).

use std::collections::{BTreeSet, HashMap, HashSet};

use paw_engine::{AudioRegion, ClipSet, MidiEv};
use paw_types::{EventKind, TempoMap};

/// The level under which a part is quiet, in dBFS.
pub(super) const QUIET_DB: f32 = -60.0;
/// The shortest stretch under [`QUIET_DB`] that counts, in seconds.
pub(super) const QUIET_SECONDS: f64 = 4.0;
/// The level under which a part has no sound at all, in dBFS.
pub(super) const SILENT_DB: f64 = -100.0;
/// The seconds that a short note has to give its sound: an instrument
/// with a slow attack, or one that answers late, gives it after the note.
const ANSWER_SECONDS: f64 = 1.0;
/// How far a full note lies over a level, in dB, before the velocity: a
/// softer note can be under the level and no fault.
const HEADROOM_DB: f64 = 30.0;

/// The time of a span: seconds are from its start, and beats of the song.
pub(super) struct Timing<'a> {
    pub(super) tempo: &'a TempoMap,
    /// The beats that the span starts and ends at, without its tail.
    pub(super) beats: (f64, f64),
    /// The length of the span with its tail, in seconds.
    pub(super) seconds: f64,
    /// The seconds that a part can sound before its notes: the engine
    /// plays each part early by the latency of the mix after it.
    pub(super) early: f64,
}

impl Timing<'_> {
    fn seconds_at(&self, beat: f64) -> f64 {
        self.tempo.seconds_between(self.beats.0, beat)
    }

    fn beat_at(&self, seconds: f64) -> f64 {
        self.tempo.beat(self.tempo.seconds(self.beats.0) + seconds)
    }

    /// Whether a bar with none of the two lies between a stretch that ends
    /// at beat `to` and one that starts at beat `from`.
    fn bar_between(&self, to: f64, from: f64) -> bool {
        self.tempo.bar_of(from) > self.tempo.bar_of(to - 1e-6) + 1
    }
}

/// A note as the span played it.
struct Note {
    /// In beats of the song, inside the span.
    from: f64,
    to: f64,
    /// When it is struck and let go, in seconds of the span.
    struck: f64,
    released: f64,
    velocity: f32,
    /// It began before the span: the engine strikes it again at the start.
    held_over: bool,
}

impl Note {
    /// Whether a note of this velocity lies over `level` on an instrument
    /// whose full note has [`HEADROOM_DB`] over it.
    fn clears(&self, level: f64) -> bool {
        40.0 * f64::from(self.velocity).log10() - HEADROOM_DB > level
    }

    /// Whether the note had the time to sound in the `quiet` stretch, and
    /// did not.
    fn unheard_in(&self, quiet: [f64; 2], early: f64) -> bool {
        let [from, to] = quiet;
        let from = if from > 0.0 { from + early } else { from };
        if self.struck < from || self.struck >= to || (self.held_over && self.released < ANSWER_SECONDS) {
            return false;
        }
        let needs = if self.released <= to { ANSWER_SECONDS } else { QUIET_SECONDS };
        to - self.struck >= needs
    }
}

/// What the clips of a part play in a span.
pub(super) struct Score {
    notes: Vec<Note>,
    /// The clips with a note or a recording in the span.
    pub(super) clips: usize,
    /// A recording has sound over [`SILENT_DB`] in the span.
    recording: bool,
}

impl Score {
    /// What `clips` play in the time of `timing`. The recordings are read
    /// only with `listen`.
    pub(super) fn of(clips: &ClipSet, timing: &Timing<'_>, listen: bool) -> Self {
        let switches = switch_keys(clips);
        let mut notes = notes_of(clips.midi.iter().copied(), &switches, timing);
        let mut regions: Vec<&AudioRegion> = clips.audio.iter().filter(|region| in_span(region, timing)).collect();
        let mut playing = BTreeSet::new();
        let listed = !notes.is_empty() || !regions.is_empty();
        for piece in clips.all_pieces() {
            let of_piece = notes_of(piece.events(), &switches, timing);
            let before = regions.len();
            regions.extend(piece.audio().iter().filter(|region| in_span(region, timing)));
            if !of_piece.is_empty() || regions.len() > before {
                playing.insert(piece.id);
            }
            notes.extend(of_piece);
        }
        let recording = listen && regions.iter().any(|region| sounds(region, timing));
        Self { notes, clips: playing.len() + usize::from(listed), recording }
    }

    /// The stretches of the song, in beats, whose notes lie in the `quiet`
    /// stretches of the part (in seconds of the span) and gave no sound. A
    /// held note that sounds later counts up to its sound.
    /// A bar without such a note ends a stretch.
    pub(super) fn unheard(&self, quiet: &[[f64; 2]], timing: &Timing<'_>) -> Vec<[f64; 2]> {
        let mut unheard: Vec<[f64; 2]> = self
            .notes
            .iter()
            .filter(|note| note.clears(f64::from(QUIET_DB)))
            .filter_map(|note| {
                let stretch = quiet.iter().find(|stretch| note.unheard_in(**stretch, timing.early))?;
                Some([note.from, note.to.min(timing.beat_at(stretch[1]))])
            })
            .collect();
        unheard.sort_by(|a, b| a[0].total_cmp(&b[0]));
        let mut out: Vec<[f64; 2]> = Vec::new();
        for [from, to] in unheard {
            match out.last_mut() {
                Some(last) if !timing.bar_between(last[1], from) => last[1] = last[1].max(to),
                _ => out.push([from, to]),
            }
        }
        out
    }

    /// Whether a part with this `peak` in dBFS gave no sound at all, and
    /// has a note or a recording that should.
    pub(super) fn is_silent(&self, peak: f64, timing: &Timing<'_>) -> bool {
        let whole = [0.0, timing.seconds];
        let struck = |note: &Note| {
            let time = if note.held_over { note.released.min(timing.seconds) } else { timing.seconds - note.struck };
            note.struck < whole[1] && time >= ANSWER_SECONDS && note.clears(SILENT_DB)
        };
        peak <= SILENT_DB && (self.recording || self.notes.iter().any(struck))
    }
}

/// A key on a channel.
type Key = (u8, u8);

/// The keys that the attribute map of the part strikes or holds as
/// keyswitches: they make no sound, also when a note of the part has one.
fn switch_keys(clips: &ClipSet) -> HashSet<Key> {
    let key_of = |kind: &EventKind| match *kind {
        EventKind::NoteOn { key, ch, .. } => Some((key, ch)),
        _ => None,
    };
    clips.switches.events.iter().filter_map(key_of).collect()
}

/// The notes of `events` that sound in the beats of `timing`, cut to them,
/// without those on the keys of `switches`.
fn notes_of(events: impl Iterator<Item = MidiEv>, switches: &HashSet<Key>, timing: &Timing<'_>) -> Vec<Note> {
    let (start, end) = timing.beats;
    let mut open: HashMap<Key, (f64, f32)> = HashMap::new();
    let mut out = Vec::new();
    let mut keep = |(from, velocity): (f64, f32), to: f64| {
        if from < end && to > start {
            let struck = timing.seconds_at(from.max(start));
            out.push(Note { from: from.max(start), to: to.min(end), struck, released: timing.seconds_at(to), velocity, held_over: from < start });
        }
    };
    for ev in events {
        match ev.kind {
            EventKind::NoteOn { key, vel, ch, .. } if !switches.contains(&(key, ch)) => {
                if let Some(cut) = open.insert((key, ch), (ev.beat, vel)) {
                    keep(cut, ev.beat);
                }
            }
            EventKind::NoteOff { key, ch } => {
                if let Some(note) = open.remove(&(key, ch)) {
                    keep(note, ev.beat);
                }
            }
            _ => {}
        }
    }
    out
}

fn in_span(region: &AudioRegion, timing: &Timing<'_>) -> bool {
    region.start < timing.beats.1 && region.end > timing.beats.0
}

/// Whether the recording of `region` has sound in the time of the span:
/// silence at a place of a recording is a rest.
#[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss, reason = "a frame of a recording")]
fn sounds(region: &AudioRegion, timing: &Timing<'_>) -> bool {
    let rate = f64::from(region.data.sample_rate);
    let into = |beat: f64| timing.tempo.seconds_between(region.start, beat);
    let length = into(region.end);
    let (from, to) = (into(region.start.max(timing.beats.0)), into(region.end.min(timing.beats.1)));
    let (from, to) = if region.direction.is_backward() { (length - to, length - from) } else { (from, to) };
    let frame = |seconds: f64| ((region.offset + seconds) * rate).max(0.0) as usize;
    let floor = paw_engine::db_to_gain(SILENT_DB);
    let found = region.data.channels.iter().any(|channel| {
        let last = frame(to).min(channel.len());
        channel[frame(from).min(last)..last].iter().any(|sample| (sample * region.gain).abs() > floor)
    });
    region.data.release();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A span of `bars` bars of 2 seconds from bar `first`, with a tail of
    /// one second.
    fn timing(tempo: &TempoMap, first: f64, bars: f64) -> Timing<'_> {
        Timing { tempo, beats: (first * 4.0, (first + bars) * 4.0), seconds: bars * 2.0 + 1.0, early: 0.0 }
    }

    /// A clip set with notes of `(start, end, velocity)` in beats.
    fn clips(notes: &[(f64, f64, f32)]) -> ClipSet {
        let mut set = ClipSet::default();
        for &(start, end, velocity) in notes {
            set.push_note(start, end, 60, velocity);
        }
        set.finish();
        set
    }

    #[test]
    fn only_a_note_that_had_the_time_to_sound_in_a_quiet_stretch_is_unheard() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        type Row = (&'static str, f64, &'static [(f64, f64, f32)], &'static [[f64; 2]], &'static [[f64; 2]]);
        let rows: [Row; 12] = [
            ("a rest before the first note", 0.0, &[(16.0, 20.0, 1.0)], &[[0.0, 8.0]], &[]),
            ("a rest after a release", 0.0, &[(0.0, 4.0, 1.0), (24.0, 28.0, 1.0)], &[[3.0, 12.0]], &[]),
            ("notes in the stretch", 0.0, &[(8.0, 12.0, 1.0), (12.0, 16.0, 1.0)], &[[3.0, 9.0]], &[[8.0, 16.0]]),
            ("two notes with a bar of rest between", 0.0, &[(4.0, 8.0, 1.0), (12.0, 13.0, 1.0)], &[[1.0, 9.0]], &[[4.0, 8.0], [12.0, 13.0]]),
            ("a held note that the end of the stretch answers late", 0.0, &[(8.0, 24.0, 1.0)], &[[0.0, 6.0]], &[]),
            ("a held note with no sound for 4 seconds", 0.0, &[(8.0, 24.0, 1.0)], &[[0.0, 8.0]], &[[8.0, 16.0]]),
            ("a short note at the end of the stretch", 0.0, &[(15.0, 15.5, 1.0)], &[[0.0, 8.0]], &[]),
            ("a note at velocity 1", 0.0, &[(4.0, 8.0, 1.0 / 127.0)], &[[0.0, 8.0]], &[]),
            ("a note that ends just after the start", 4.0, &[(0.0, 16.5, 1.0)], &[[0.0, 8.0]], &[]),
            ("a note held from before the start", 4.0, &[(0.0, 24.0, 1.0)], &[[0.0, 8.0]], &[[16.0, 24.0]]),
            ("a note over the end of the span", 0.0, &[(24.0, 64.0, 1.0)], &[[0.0, 17.0]], &[[24.0, 32.0]]),
            ("a note after the end of the span, in its tail", 0.0, &[(32.0, 33.0, 1.0)], &[[0.0, 17.0]], &[]),
        ];
        for (what, first, notes, quiet, want) in rows {
            let timing = timing(&tempo, first, 8.0);
            assert_eq!(Score::of(&clips(notes), &timing, false).unheard(quiet, &timing), want, "{what}");
        }
    }

    #[test]
    fn a_part_that_sounds_early_for_the_latency_after_it_is_heard() {
        let tempo = TempoMap::constant(120.0, 4, 4);
        let timing = Timing { early: 0.1, ..timing(&tempo, 0.0, 8.0) };
        let score = Score::of(&clips(&[(8.0, 8.01, 1.0)]), &timing, false);
        assert_eq!(score.unheard(&[[3.95, 9.0]], &timing), [[0.0; 2]; 0], "its short sound ended before the note");
        assert_eq!(score.unheard(&[[3.0, 9.0]], &timing), [[8.0, 8.01]]);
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
            assert_eq!(Score::of(&clips(notes), &timing, true).is_silent(peak, &timing), want, "{what}");
        }
    }
}
