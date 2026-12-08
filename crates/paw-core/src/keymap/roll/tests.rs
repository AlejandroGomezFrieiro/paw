use std::sync::Arc;

use serde_json::json;

use super::*;
use crate::model::{Clip, Part, Project};
use crate::rows::pitch::{PitchInputs, build};
use crate::view_state::{FoldMode, PitchFolds};

const BEAT: i64 = crate::clipfile::TPQ as i64;

/// A song: the clip 10 from beat 4, four beats long, with notes on 72 and
/// 48, on the part 1.
fn song() -> Project {
    let notes = json!([
        { "start": 0.0, "length": 1.0, "pitch": 72, "velocity": 100, "id": 1 },
        { "start": 1.0, "length": 1.0, "pitch": 48, "velocity": 100, "id": 2 },
    ]);
    let clip: Clip = serde_json::from_value(json!({
        "id": 10, "name": "c", "start": 4.0, "length": 4.0, "muted": false, "content": { "kind": "midi", "notes": notes },
    }))
    .expect("a clip");
    let mut part = Part::new(1);
    part.clips = vec![Arc::new(clip)].into();
    let mut project = Project::default();
    project.parts.push(Arc::new(part));
    project
}

/// The grid lines of a beat from beat 4 to beat 8, all of the grid.
fn grid() -> RollNative {
    RollNative { lines: (4..=8).map(|beat| beat * BEAT).collect(), first: true, last: true, velocity: 100.0 }
}

fn at(pitch: i64, tick: i64, want: i64, folded: bool) -> RollWindow {
    let folds = folded.then(|| PitchFolds { mode: FoldMode::Bare, hidden: (0..=127).collect() });
    RollWindow { clip: Some(10), pitch, tick, want, folds, ..RollWindow::default() }
}

/// A motion from a window, and the pitch, tick and want after it, with the
/// pitch that sounds.
type Row = (&'static str, RollMotion, Option<u32>, RollWindow, (i64, i64, i64), Option<i64>);

#[test]
fn each_motion_of_the_roll_moves_the_cursor_as_its_command_does() {
    let project = song();
    let played = |_, _| Vec::new();
    let rows: [Row; 9] = [
        ("j: a row down, back to the tick it wants", RollMotion::Rows { up: false }, None, at(60, 5 * BEAT, 6 * BEAT, false), (59, 6 * BEAT, 6 * BEAT), Some(59)),
        ("3k", RollMotion::Rows { up: true }, Some(3), at(60, 4 * BEAT, 4 * BEAT, false), (63, 4 * BEAT, 4 * BEAT), Some(63)),
        ("k at the top: no pitch sounds", RollMotion::Rows { up: true }, None, at(127, 4 * BEAT, 4 * BEAT, false), (127, 4 * BEAT, 4 * BEAT), None),
        ("j over the folds: to the next row that shows", RollMotion::Rows { up: false }, None, at(72, 4 * BEAT, 4 * BEAT, true), (48, 4 * BEAT, 4 * BEAT), Some(48)),
        ("j from the last row that shows stays", RollMotion::Rows { up: false }, None, at(48, 4 * BEAT, 4 * BEAT, true), (48, 4 * BEAT, 4 * BEAT), None),
        ("the tick it wants stops at the end of the clip", RollMotion::Rows { up: true }, None, at(60, 8 * BEAT, 20 * BEAT, false), (61, 8 * BEAT, 20 * BEAT), Some(61)),
        ("l: the next line", RollMotion::Lines { later: true }, None, at(60, 4 * BEAT + 10, 0, false), (60, 5 * BEAT, 5 * BEAT), None),
        ("9l stops at the last line", RollMotion::Lines { later: true }, Some(9), at(60, 4 * BEAT, 0, false), (60, 8 * BEAT, 8 * BEAT), None),
        ("Ctrl-d: an octave down", RollMotion::Octave { up: false }, None, at(60, 4 * BEAT, 4 * BEAT, true), (48, 4 * BEAT, 4 * BEAT), Some(48)),
    ];
    for (what, motion, count, roll, (pitch, tick, want), sounds) in rows {
        let map = build(&PitchInputs { project: &project, roll: &roll, levels: &[], played: &played });
        let moved = motion.run(count, &roll, &map, &grid()).expect(what);
        assert_eq!((moved.roll.pitch, moved.roll.tick, moved.roll.want), (pitch, tick, want), "{what}");
        assert_eq!(moved.sounds, sounds, "{what}: the pitch that sounds");
    }
}

#[test]
fn a_motion_goes_to_lua_with_no_clip_or_past_the_lines_that_lua_gave() {
    let project = song();
    let played = |_, _| Vec::new();
    let open = at(60, 4 * BEAT, 4 * BEAT, false);
    let map = build(&PitchInputs { project: &project, roll: &open, levels: &[], played: &played });
    let short = RollNative { last: false, ..grid() };
    assert_eq!(RollMotion::Lines { later: true }.run(Some(9), &open, &map, &short), None, "the grid has more lines");
    let closed = RollWindow::default();
    let none = build(&PitchInputs { project: &project, roll: &closed, levels: &[], played: &played });
    assert_eq!(RollMotion::Rows { up: false }.run(None, &closed, &none, &grid()), None, "no clip open");
}
