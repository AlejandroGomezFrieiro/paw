use serde_json::{Value, json};

use super::*;

/// A MIDI clip `id` from `start`, four beats long, with a note of each
/// pitch of `pitches` and the stack `modifiers`.
fn clip(id: Id, start: f64, pitches: &[u8], modifiers: Value) -> Arc<Clip> {
    let notes: Vec<Value> =
        pitches.iter().enumerate().map(|(n, pitch)| json!({ "start": n, "length": 1.0, "pitch": pitch, "velocity": 100, "id": n + 1 })).collect();
    let clip = json!({
        "id": id, "name": "c", "start": start, "length": 4.0, "muted": false,
        "content": { "kind": "midi", "notes": notes }, "modifiers": modifiers,
    });
    Arc::new(serde_json::from_value(clip).expect("a clip"))
}

/// A song: Lead (1) holds the clip 10 at beat 4 (90 and 40), the clip 11
/// at beat 8 (62, transposed up 2) and the empty clip 12 at beat 0. Keys
/// (2) holds the clip 20 (70, quantized).
fn song() -> Project {
    let mut project = Project::default();
    let mut lead = Part::new(1);
    lead.clips = vec![
        clip(10, 4.0, &[90, 40], json!([])),
        clip(11, 8.0, &[62], json!([{ "kind": "transpose", "params": { "semitones": 2 } }])),
        clip(12, 0.0, &[], json!([])),
    ]
    .into();
    let mut keys = Part::new(2);
    keys.clips = vec![clip(20, 0.0, &[70], json!([{ "kind": "quantize" }]))].into();
    project.parts.push(Arc::new(lead));
    project.parts.push(Arc::new(keys));
    project
}

/// The stacks of the song play the clip 20 a semitone up.
fn played(id: Id, _ink: usize) -> Vec<u8> {
    if id == 20 { vec![71] } else { Vec::new() }
}

fn folds(mode: FoldMode, hidden: impl IntoIterator<Item = u8>) -> Option<PitchFolds> {
    Some(PitchFolds { mode, hidden: hidden.into_iter().collect() })
}

fn roll(clip: Id, edited: &[Id], folds: Option<PitchFolds>, look: Option<Look>) -> RollWindow {
    RollWindow { clip: Some(clip), edited: edited.to_vec(), folds, look, ..RollWindow::default() }
}

/// The rows as text: each run of open rows as `high-low` (or one pitch),
/// each gap row as `[high:low]`.
fn rows_text(map: &PitchMap) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut run: Option<(u8, u8)> = None;
    let flush = |run: &mut Option<(u8, u8)>, out: &mut Vec<String>| {
        if let Some((high, low)) = run.take() {
            out.push(if high == low { high.to_string() } else { format!("{high}-{low}") });
        }
    };
    for row in &map.rows {
        match run {
            Some((_, low)) if row.count == 1 && row.pitch + 1 == low => run = run.map(|(high, _)| (high, row.pitch)),
            _ if row.count == 1 => {
                flush(&mut run, &mut out);
                run = Some((row.pitch, row.pitch));
            }
            _ => {
                flush(&mut run, &mut out);
                out.push(format!("[{}:{}]", row.pitch, row.pitch + 1 - row.count));
            }
        }
    }
    flush(&mut run, &mut out);
    out.join(" ")
}

fn map_of(project: &Project, roll: &RollWindow) -> PitchMap {
    build(&PitchInputs { project, roll, levels: &[], played: &played })
}

#[test]
fn a_pitch_map_shows_the_rows_of_the_folds_and_the_pitches_of_the_clips_edited() {
    let every = || 0..=127;
    let rows: [(&str, RollWindow, &str, &[u8]); 9] = [
        ("no clip open: each row, no note", RollWindow::default(), "127-0", &[]),
        ("each row open", roll(10, &[], None, None), "127-0", &[90, 40]),
        ("a fit folds a run into a gap row", roll(10, &[], folds(FoldMode::Fit, 41..=89), None), "127-90 [89:41] 40-0", &[90, 40]),
        ("a run of two hidden rows is no row", roll(10, &[], folds(FoldMode::Fit, [89, 88]), None), "127-90 87-0", &[90, 40]),
        ("zM hides each empty row with no gap row", roll(10, &[], folds(FoldMode::Bare, every()), None), "90 40", &[90, 40]),
        ("a transpose moves the pitches", roll(11, &[], folds(FoldMode::Bare, every()), None), "64", &[64]),
        ("two clips edited", roll(10, &[11, 12], folds(FoldMode::Bare, every()), None), "90 64 40", &[90, 64, 40]),
        ("an empty clip shows the row of C4", roll(12, &[], folds(FoldMode::Bare, every()), None), "60", &[]),
        ("what a quantize plays shows", roll(20, &[], folds(FoldMode::Bare, every()), None), "71-70", &[71, 70]),
    ];
    let project = song();
    for (what, roll, want_rows, want_used) in rows {
        let map = map_of(&project, &roll);
        assert_eq!(rows_text(&map), want_rows, "{what}: the rows");
        assert_eq!(map.used, want_used, "{what}: the pitches with a note");
    }
    let notes_only = map_of(&project, &roll(20, &[], folds(FoldMode::Bare, every()), Some(Look::Notes)));
    assert_eq!(notes_only.used, [70], "the look of the notes alone shows no played pitch");
}

#[test]
fn a_pitch_map_gives_the_clips_edited_with_their_offsets_and_span() {
    let map = map_of(&song(), &roll(10, &[11, 12, 20, 99], None, None));
    let clips: Vec<(Id, f64, i64)> = map.clips.iter().map(|clip| (clip.id, clip.offset, clip.shift)).collect();
    assert_eq!(clips, [(10, 0.0, 0), (11, 4.0, 2), (12, -4.0, 0), (20, -4.0, 0)], "a clip that is gone is not edited");
    assert_eq!(map.span(), Some((-4.0, 8.0)), "from the first start to the last end");
    let target = |beat| map.target(beat).map(|clip| clip.id);
    assert_eq!([target(1.0), target(5.0), target(-10.0)], [Some(10), Some(11), Some(10)], "the clip that a note at a beat goes into");
    assert_eq!(map_of(&song(), &RollWindow::default()).span(), None, "no clip open");
}

#[test]
fn a_move_over_the_rows_steps_over_a_gap_row_and_stops_at_the_edges() {
    let map = map_of(&song(), &roll(10, &[], folds(FoldMode::Fit, 41..=89), None));
    let rows = [("down a row", 90, 1, 89), ("over the gap row", 89, 1, 40), ("up from 60 in the gap", 60, -1, 90), ("past the top", 126, -5, 127), ("past the bottom", 1, 5, 0)];
    for (what, from, n, want) in rows {
        assert_eq!(map.moved(from, n), want, "{what}");
    }
    assert!(map.folded(), "a folded map");
    assert!(!map_of(&song(), &roll(10, &[], None, None)).folded(), "an open map");
}

#[test]
fn a_read_builds_the_map_again_only_when_its_inputs_change() {
    let mut project = song();
    let mut maps = PitchMaps::default();
    let mut state = roll(10, &[11], None, None);
    let mut read = |project: &Project, roll: &RollWindow| maps.read(0, 1, &PitchInputs { project, roll, levels: &[], played: &played }).built;
    assert!(read(&project, &state), "the first read");
    state.pitch = 30;
    state.tick = 960;
    state.scroll = 4.0;
    assert!(!read(&project, &state), "a move and a scroll keep the map");
    let mut keys = (*project.parts[1]).clone();
    keys.clips = vec![clip(20, 0.0, &[72], json!([]))].into();
    project.parts[1] = Arc::new(keys);
    assert!(!read(&project, &state), "an edit of a clip that is not edited keeps the map");
    let mut lead = (*project.parts[0]).clone();
    lead.clips = vec![clip(10, 4.0, &[91], json!([])), clip(11, 8.0, &[62], json!([]))].into();
    project.parts[0] = Arc::new(lead);
    assert!(read(&project, &state), "an edit of a clip edited builds it");
    state.folds = folds(FoldMode::Bare, [1]);
    assert!(read(&project, &state), "a fold builds it");
}

/// A song of one part that holds the clip 10 with a note of `pitch`.
fn lead(pitch: u8) -> Arc<Part> {
    let mut lead = Part::new(1);
    lead.clips = vec![clip(10, 4.0, &[pitch], json!([]))].into();
    Arc::new(lead)
}

#[test]
fn two_edits_of_a_clip_edited_between_two_reads_build_the_map_again() {
    let mut project = Project::default();
    project.parts.push(lead(90));
    let mut maps = PitchMaps::default();
    let state = roll(10, &[], folds(FoldMode::Bare, 0..=127), None);
    let mut used = |project: &Project| maps.read(0, 1, &PitchInputs { project, roll: &state, levels: &[], played: &played }).map.used.clone();
    assert_eq!(used(&project), [90], "the first read");
    project.parts[0] = lead(91);
    project.parts[0] = lead(92);
    assert_eq!(used(&project), [92], "the second edit can take the memory of the clip of the first read");
}
