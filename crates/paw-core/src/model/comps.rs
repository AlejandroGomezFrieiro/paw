//! How far the notes of a piece of a comp play (ADR 0026, ADR 0063).
//!
//! A comp cuts a clip with takes into pieces, and each piece keeps the id
//! of the comp (`Clip::comp`). A note that starts in a piece plays whole
//! across an edge where the piece meets the next piece of the same comp,
//! end to start, with no gap. It stops at the end of the run of such
//! pieces. The run is found from the clips as they are now, so a trim, a
//! delete, a move or a paste needs no step that sets it again.

use rustc_hash::FxHashMap;

use super::{Clip, Clips, Id};

/// Beats under which an end and a start count as the same beat.
const SAME_BEAT: f64 = 1e-9;

/// For each MIDI piece of a comp in `clips` that a note can play past:
/// the beat on the timeline where its run of joined pieces ends. A clip
/// that is not in the map stops its notes at its own end.
pub(crate) fn reach(clips: &Clips) -> FxHashMap<Id, f64> {
    let mut by_comp: FxHashMap<Id, Vec<&Clip>> = FxHashMap::default();
    for clip in clips.iter() {
        if let Some(comp) = clip.comp {
            by_comp.entry(comp).or_default().push(clip);
        }
    }
    let mut out = FxHashMap::default();
    for pieces in by_comp.values_mut().filter(|pieces| pieces.len() > 1) {
        pieces.sort_by(|a, b| a.start.total_cmp(&b.start));
        let mut run_end = f64::NEG_INFINITY;
        for (i, piece) in pieces.iter().enumerate().rev() {
            let end = piece.start + piece.length;
            let joined = pieces.get(i + 1).is_some_and(|next| (next.start - end).abs() < SAME_BEAT);
            run_end = if joined { run_end.max(end) } else { end };
            if run_end > end + SAME_BEAT {
                out.insert(piece.id, run_end);
            }
        }
    }
    out
}

/// How many beats after its start the notes of clip `clip` of `clips`
/// play: to the end of its run of joined pieces of a comp, else its length.
pub(crate) fn notes_reach(clips: &Clips, clip: &Clip) -> f64 {
    reach(clips).get(&clip.id).map_or(clip.length, |end| end - clip.start)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use serde_json::json;

    use super::*;

    fn piece(id: Id, start: f64, length: f64, comp: Option<Id>) -> Arc<Clip> {
        Arc::new(
            serde_json::from_value(json!({ "id": id, "name": "", "start": start, "length": length,
                "muted": false, "comp": comp, "content": { "kind": "midi", "notes": [] } }))
            .unwrap(),
        )
    }

    fn reach_of(pieces: &[Arc<Clip>]) -> Vec<(Id, f64)> {
        let mut clips = Clips::new();
        clips.extend(pieces.iter().cloned());
        let mut out: Vec<(Id, f64)> = reach(&clips).into_iter().collect();
        out.sort_by_key(|(id, _)| *id);
        out
    }

    #[test]
    fn a_note_plays_to_the_end_of_the_run_of_joined_pieces() {
        let pieces = [piece(1, 0.0, 2.0, Some(1)), piece(2, 2.0, 2.0, Some(1)), piece(3, 4.0, 2.0, Some(1))];
        assert_eq!(reach_of(&pieces), [(1, 6.0), (2, 6.0)], "the last piece stops at its own end");
    }

    #[test]
    fn a_gap_a_delete_or_another_comp_ends_the_run() {
        let gap = [piece(1, 0.0, 2.0, Some(1)), piece(2, 2.0, 2.0, Some(1)), piece(3, 5.0, 3.0, Some(1))];
        assert_eq!(reach_of(&gap), [(1, 4.0)], "the start of the next piece trimmed from 4 to 5");
        let deleted = [piece(1, 0.0, 2.0, Some(1))];
        assert_eq!(reach_of(&deleted), [], "a piece alone stops at its end");
        let other = [piece(1, 0.0, 2.0, Some(1)), piece(2, 2.0, 2.0, Some(9))];
        assert_eq!(reach_of(&other), [], "a piece of another comp is no part of the run");
        let plain = [piece(1, 0.0, 2.0, None), piece(2, 2.0, 2.0, None)];
        assert_eq!(reach_of(&plain), [], "clips of no comp");
    }
}
