//! The note objects `in` and `an` of the piano roll, and the rule of the
//! voices that they follow. `paw.note_objects.voice` calls [`voice`]
//! through `paw.api.note_voice`, so the rule has one owner.

use anyhow::Result;
use schemars::JsonSchema;
use serde::Deserialize;

use super::{Chosen, ChosenNotes, NoteRegion, NoteShape, RollClip, Session, EPS};
use crate::model::Id;

/// A note that started before another and sounds less than this (beats)
/// after it starts is legato, not a second voice under it.
const LEGATO: f64 = 0.125;

/// A note as the rule of the voices reads it: its start and length in
/// beats, and its pitch.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, JsonSchema)]
#[schemars(rename = "VoiceNote")]
pub(crate) struct VoiceNote {
    pub start: f64,
    pub length: f64,
    pub pitch: i64,
}

impl VoiceNote {
    fn finish(self) -> f64 {
        self.start + self.length
    }
}

/// Where a note is in the texture: `rank` from the top (1 is the highest
/// of the notes that sound when it starts), the lowest of two or more
/// (`bass`), or a note that sounds alone.
#[derive(Clone, Copy, Debug)]
struct Place {
    rank: usize,
    bass: bool,
    alone: bool,
}

/// The place of each note of `notes`, which are in the order that they
/// start.
fn places(notes: &[VoiceNote]) -> Vec<Place> {
    let longest = notes.iter().map(|n| n.length).fold(0.0, f64::max);
    let mut first = 0;
    let mut out = Vec::with_capacity(notes.len());
    for (i, n) in notes.iter().enumerate() {
        while first < i && notes[first].start + longest < n.start - EPS {
            first += 1;
        }
        let (mut above, mut below) = (0, 0);
        for (j, m) in notes.iter().enumerate().skip(first).take_while(|(_, m)| m.start <= n.start + EPS) {
            let with = (m.start - n.start).abs() < EPS || m.finish() > n.start + LEGATO;
            if j == i || !with {
                continue;
            }
            match m.pitch.cmp(&n.pitch) {
                std::cmp::Ordering::Greater => above += 1,
                std::cmp::Ordering::Less => below += 1,
                std::cmp::Ordering::Equal => {}
            }
        }
        out.push(Place { rank: above + 1, bass: below == 0 && above > 0, alone: above == 0 && below == 0 });
    }
    out
}

/// The places in `notes` of the voice of the note at place `of`: the line
/// of notes at its place in the texture. The lowest of the notes that
/// sound together is the bass. Else the n-th from the top is voice n. A
/// note that sounds alone is in the top voice and in the bass. Empty when
/// `of` is no place of `notes`.
pub(crate) fn voice(notes: &[VoiceNote], of: usize) -> Vec<usize> {
    let all = places(notes);
    let Some(mine) = all.get(of).copied() else { return Vec::new() };
    all.iter()
        .enumerate()
        .filter(|(_, p)| if mine.bass { p.bass || p.alone } else { p.rank == mine.rank && !p.bass })
        .map(|(i, _)| i)
        .collect()
}

/// A note of the clips that the roll edits, its start in the beats of the
/// first clip: its clip, its place among the notes of its clip and its id.
#[derive(Clone, Copy, Debug)]
struct RollNote {
    clip: Id,
    place: usize,
    id: u64,
    note: VoiceNote,
}

/// What `in` or `an` names: the region, and the notes when they are a
/// selection of notes (`only`).
pub(crate) struct NoteObject {
    pub region: NoteRegion,
    pub only: Option<Chosen>,
    /// The members of the set that the object makes: one for a plain
    /// block, else one for each note. An undo step names two or more.
    pub members: usize,
}

/// The block that `notes` span, its end at `to` when that is later.
fn block(notes: &[RollNote], to: Option<f64>) -> NoteRegion {
    let (mut r0, mut r1, mut c0, mut c1) = (127, 0, f64::INFINITY, f64::NEG_INFINITY);
    for n in notes {
        (r0, r1) = (r0.min(n.note.pitch), r1.max(n.note.pitch));
        (c0, c1) = (c0.min(n.note.start), c1.max(n.note.start + n.note.length.max(0.0)));
    }
    let to = to.unwrap_or(c1);
    NoteRegion { kind: NoteShape::Block, r0: Some(pitch_of(r0)), r1: Some(pitch_of(r1)), c0, c1: c1.max(to) }
}

#[expect(clippy::cast_precision_loss, reason = "a pitch of the roll is far under 2^52")]
fn pitch_of(pitch: i64) -> f64 {
    pitch as f64
}

/// The notes of `picked` as the chosen notes of an edit.
fn chosen(picked: &[RollNote]) -> Chosen {
    let mut list: Vec<ChosenNotes> = Vec::new();
    for n in picked {
        match list.iter_mut().find(|chosen| chosen.clip == n.clip) {
            Some(chosen) => chosen.notes.push(n.id),
            None => list.push(ChosenNotes { clip: n.clip, notes: vec![n.id] }),
        }
    }
    Chosen::of(&list)
}

impl Session {
    /// The notes of `clips` in the order of the roll: by start, lower
    /// pitches first in a chord, then by clip.
    fn roll_ordered(&self, clips: &[RollClip]) -> Result<Vec<RollNote>> {
        let all = NoteRegion { kind: NoteShape::Line, r0: None, r1: None, c0: 0.0, c1: 0.0 };
        let mut out = Vec::new();
        for clip in clips {
            for shown in self.roll_notes(clip, all, None)? {
                let note = VoiceNote { start: shown.note.start + clip.offset, length: shown.note.length, pitch: i64::from(shown.note.pitch) };
                out.push(RollNote { clip: clip.clip, place: shown.place, id: shown.note.id, note });
            }
        }
        if clips.len() > 1 {
            out.sort_by(|a, b| {
                let start = if (a.note.start - b.note.start).abs() > EPS { a.note.start.total_cmp(&b.note.start) } else { std::cmp::Ordering::Equal };
                start.then(a.note.pitch.cmp(&b.note.pitch)).then(a.clip.cmp(&b.clip))
            });
        }
        Ok(out)
    }

    /// The clip and the place of the note on `pitch` that sounds at `beat`
    /// (beats of the first clip): the first such note of `clips`.
    fn roll_note_under(&self, clips: &[RollClip], pitch: i64, beat: f64) -> Result<Option<(Id, usize)>> {
        for clip in clips {
            let Ok(stored) = u8::try_from(pitch - i64::from(clip.shift)) else { continue };
            if let Some((place, _)) = self.doc.clip_note_at(clip.clip, stored, beat - clip.offset)? {
                return Ok(Some((clip.clip, place)));
            }
        }
        Ok(None)
    }

    /// What `in` names in the roll whose clips are `clips`, with the cursor
    /// on `pitch` at `beat`: the note under the cursor and the next
    /// `count - 1` notes of its voice, as a selection of notes. `an` (with
    /// `around`) goes on to where the next note of the voice starts, and
    /// is a plain block when the block holds no other note. None when no
    /// note is under the cursor.
    pub(crate) fn note_object(&self, clips: &[RollClip], pitch: i64, beat: f64, count: u32, around: bool) -> Result<Option<NoteObject>> {
        let Some((clip, place)) = self.roll_note_under(clips, pitch, beat)? else { return Ok(None) };
        let notes = self.roll_ordered(clips)?;
        let Some(at) = notes.iter().position(|n| n.clip == clip && n.place == place) else { return Ok(None) };
        let line: Vec<VoiceNote> = notes.iter().map(|n| n.note).collect();
        let voice = voice(&line, at);
        let first = voice.iter().position(|&i| i == at).unwrap_or(0);
        let last = (first + usize::try_from(count.max(1)).unwrap_or(1) - 1).min(voice.len().saturating_sub(1));
        let picked: Vec<RollNote> = voice[first..=last].iter().map(|&i| notes[i]).collect();
        let after = voice.get(last + 1).filter(|_| around).map(|&i| notes[i].note.start);
        let spanned = block(&picked, None);
        if around {
            let region = block(&picked, after);
            let inside = notes.iter().filter(|n| u8::try_from(n.note.pitch).is_ok_and(|pitch| region.holds(pitch, n.note.start))).count();
            if inside == picked.len() {
                return Ok(Some(NoteObject { region, only: None, members: 1 }));
            }
        }
        Ok(Some(NoteObject { region: spanned, only: Some(chosen(&picked)), members: picked.len() }))
    }
}

#[cfg(test)]
mod tests;
