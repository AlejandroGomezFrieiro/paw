//! A rearrange of the sections of a song keeps each note and each clip:
//! a permutation of the sections keeps each one exactly once, at the new
//! place of its section. A duplicate of a section keeps the notes of the
//! section twice, and a delete keeps them no more.

use std::collections::BTreeMap;

use paw_engine::Registry;
use paw_engine::backend::BackendChoice;
use proptest::collection::vec;
use proptest::prelude::*;
use serde_json::{Value, json};

use super::*;
use crate::document::PartOpts;
use crate::model::rearrange::Piece;
use crate::model::{ClipContent, Id};
use crate::session::ClipOpts;

/// One section: its length in beats, and its clips as (start, length)
/// in sixteenths of its length, each with up to three notes.
#[derive(Clone, Debug)]
struct Section {
    beats: u32,
    clips: Vec<(u32, u32, Vec<u32>)>,
}

fn section() -> impl Strategy<Value = Section> {
    let clip = (0u32..12, 1u32..4, vec(0u32..4, 1..4));
    (prop::sample::select(vec![4u32, 8, 12]), vec(clip, 0..3)).prop_map(|(beats, clips)| Section { beats, clips })
}

/// A song of the sections on two parts. Each section's clips are inside
/// it, and a long clip on the second part crosses each edge. Each note
/// has a pitch of its own, and each starts a sixteenth after a beat of
/// the grid of an eighth, so that no note is at an edge.
struct Song {
    session: Session,
    starts: Vec<f64>,
    end: f64,
    /// For each pitch, its section and its beat in the song.
    notes: BTreeMap<u8, (usize, f64)>,
}

fn note(pitch: u8, start: f64) -> Value {
    json!({ "start": start, "length": 0.0625, "pitch": pitch, "velocity": 100 })
}

fn song(sections: &[Section]) -> Song {
    let mut session = Session::for_test(BackendChoice::Null, Registry::with_builtins());
    let mut part = |name: &str| session.doc.part_add(PartOpts { name: Some(name.into()), ..PartOpts::default() }).expect("a part");
    let (a, b) = (part("A"), part("B"));
    let add = |session: &mut Session, part: Id, start: f64, length: f64, notes: Vec<Value>| {
        let opts: ClipOpts = serde_json::from_value(json!({ "start": start, "length": length, "notes": notes })).expect("clip options");
        session.doc.clip_add(part, opts, None, |_| Ok(0.0)).expect("a clip");
    };
    let (mut starts, mut beat, mut notes, mut pitch) = (Vec::new(), 0.0, BTreeMap::new(), 20u8);
    let mut long = Vec::new();
    for (n, s) in sections.iter().enumerate() {
        starts.push(beat);
        let length = f64::from(s.beats);
        for (start, span, at) in &s.clips {
            let start = (f64::from(*start) / 16.0 * length).floor();
            let span = (f64::from(*span)).min(length - start);
            if span < 1.0 {
                continue;
            }
            let mut list = Vec::new();
            for &a in at {
                let offset = (f64::from(a) * 0.25).min(span - 0.5) + 0.0625;
                list.push(note(pitch, offset));
                notes.insert(pitch, (n, beat + start + offset));
                pitch += 1;
            }
            add(&mut session, a, beat + start, span, list);
        }
        long.push(note(pitch, beat + 0.5 + 0.0625));
        notes.insert(pitch, (n, beat + 0.5 + 0.0625));
        pitch += 1;
        beat += length;
    }
    add(&mut session, b, 0.0, beat, long);
    Song { session, starts, end: beat, notes }
}

/// Each visible note of the song as (pitch, beat), and the count of clips.
fn read(session: &Session) -> (Vec<(u8, f64)>, usize) {
    let mut out = Vec::new();
    let mut clips = 0;
    for part in session.doc.project.parts.iter().map(|p| p.id()) {
        for clip in session.doc.clips_in_order(part).expect("the clips") {
            clips += 1;
            let ClipContent::Midi { notes, .. } = &clip.content else { continue };
            for n in notes.iter().filter(|n| n.start >= -EPS && n.start < clip.length - EPS) {
                out.push((n.pitch, ((clip.start + n.start) * 1e6).round() / 1e6));
            }
        }
    }
    out.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)));
    (out, clips)
}

fn rearrange(session: &mut Session, plan: &Plan) {
    let timeline = Timeline { nest: None, time: WindowTime::default() };
    session.rearrange(plan, &Carry::Parts(None), timeline).expect("the rearrange").expect("no refusal");
}

/// The notes that `places` gives: for each pitch, each new beat of its
/// section, with the note at the same place in it.
fn placed(song: &Song, places: &[Vec<f64>]) -> Vec<(u8, f64)> {
    let mut out = Vec::new();
    for (&pitch, &(section, beat)) in &song.notes {
        for at in &places[section] {
            out.push((pitch, ((beat - song.starts[section] + at) * 1e6).round() / 1e6));
        }
    }
    out.sort_by(|x, y| x.0.cmp(&y.0).then(x.1.total_cmp(&y.1)));
    out
}

fn spans(song: &Song) -> Vec<(f64, f64)> {
    song.starts.iter().zip(song.starts.iter().skip(1).copied().chain([song.end])).map(|(&a, b)| (a, b)).collect()
}

proptest! {
    #![proptest_config(paw_test_support::proptest_config())]

    #[test]
    fn a_permutation_of_sections_keeps_each_note_and_clip_once(
        sections in vec(section(), 2..5),
        order in Just((0..4usize).collect::<Vec<_>>()).prop_shuffle(),
        pick in any::<prop::sample::Index>(),
    ) {
        let mut song = song(&sections);
        let spans = spans(&song);
        let (_, clips_before) = read(&song.session);
        let order: Vec<usize> = order.into_iter().filter(|&i| i < spans.len()).collect();
        let pieces = order.iter().map(|&i| Piece { from: spans[i].0, to: spans[i].1 }).collect();
        let plan = Plan::new(0.0, song.end, pieces).expect("a plan");
        let mut places = vec![Vec::new(); spans.len()];
        for placed in plan.placed() {
            let i = spans.iter().position(|s| (s.0 - placed.piece.from).abs() < EPS).expect("a section");
            places[i].push(placed.at);
        }
        rearrange(&mut song.session, &plan);
        let (notes, clips) = read(&song.session);
        prop_assert_eq!(notes, placed(&song, &places), "each note once, in its section at its new place");
        let cuts = plan.cuts().iter().filter(|&&c| c > EPS && c < song.end - EPS).count();
        prop_assert_eq!(clips, clips_before + cuts, "each clip once, and the long clip in a piece for each cut");

        let i = pick.index(spans.len());
        let (from, to) = spans[i];
        for (plan, copies) in [(Plan::new(to, to, vec![Piece { from, to }]).expect("a duplicate"), 2usize), (Plan::new(from, to, vec![]).expect("a delete"), 0)] {
            let mut song = self::song(&sections);
            let mut places: Vec<Vec<f64>> = spans.iter().map(|s| vec![s.0]).collect();
            for place in places.iter_mut().skip(i + 1) {
                place[0] += plan.by();
            }
            places[i] = [from, to].into_iter().take(copies).collect();
            rearrange(&mut song.session, &plan);
            let (notes, _) = read(&song.session);
            prop_assert_eq!(notes, placed(&song, &places), "the section's notes {} times", copies);
        }
    }
}
