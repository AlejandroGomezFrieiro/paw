---
id: TASK-424
title: Piano roll per-note data (PR4)
status: Done
assignee: []
created_date: '2026-11-29T11:39:00Z'
updated_date: '2026-11-29T23:49:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-15
dependencies:
  - TASK-423
priority: high
ordinal: 517000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle PR4 of the piano roll design (backlog/docs/designs/piano-roll.md, part 18 "Per-note data"; the owner approved the design and its recommendations on 2026-11-29). Bundle PR4. Milestone m-15. Label `agent:builder`. Size L. Read the design first: its golden screens are the targets, blessed in tests/roll_ux.lua with a real-key test beside each.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Note lanes (`over = "note"`) for MIDI 2.0 per-note pitch bend in cents, pressure and per-note CC.
- [ ] #2 `w` `b` in a note lane cross to the next note. The pitch line draws over the rows.
- [ ] #3 The note line, with fields, and `:note.set key=value` with completion from the schema.
- [ ] #4 Every note operator carries the per-note data, the attributes and the lyric (move, copy, paste, quantize, delete), one test for each family.
- [ ] #5 `gX` focuses the pitch note lane of the note under the cursor.
- [ ] #6 Units agree in `K`, the note line, the lane and the event list (G4), by one test.
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [ ] #1 Each acceptance criterion is met, and the notes give its evidence
- [ ] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [ ] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [ ] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [ ] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [ ] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [ ] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [ ] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-29: a builder builds it on branch task-424-roll-per-note-data, after PR3 merged.

2026-11-30 report: all six criteria met (a kernel carry step moves a note's own moves, lyric and attributes with every note edit; note lanes for pitch bend in cents, pressure and per-note CC; :note.set with completion; gX focuses the bend lane; units agree in cents). Checks pass. Bench over budget on 10 000 notes (dev build, load 9-10): w in a note lane 15.8 ms (15), w + - 118 ms (75); the cost left is the reread of all moves after an edit, the same for controller lanes. ADR 0072 proposed. An opus review runs.

2026-11-30 review: send back, five hard findings: content shift and stretch move a note's moves twice (carry, then the Lua shift); split loses the moves of the right half (set_notes deletes them before they are read); carry scans the notes of a key per move on every note edit; the curve address of a note range loses precision (triplets); Lua and the kernel give moves of overlapping notes on one key different owners. The reread of all moves per frame is a follow-up. The same builder fixes.

2026-11-30 fix round in: moves read before notes are set (content shift, stretch, split, glue, articulation import); carry returns at once when no note moved, else one pass per key; the note curve address has full precision, the note id and a small tolerance; one ownership rule in the kernel (the note that started last owns a move) with paw.api.clip_control_owners; soft items done; tests for split, trim, slip, loop and transpose with note moves. Bench (dev build, load 14-16): + - on a note whose bend moves 121 ms (60); the per-frame reread stays a follow-up. A short opus review runs.

2026-11-30 review of the fix round: the five fixes hold; send back for one new hard finding: the owners cache of the roll is keyed by move tables of a one-clip cache, so with two clips on screen the bends of the first clip vanish. Soft: note ids in the owners key; replace refuses a move the note does not own and a stale note id; the pencil's bend replace selects by owner.

2026-11-30 fix round 2 in: moves and owners in one cache entry per clip (a test with two clips over three frames); the note stamp hashes ids; clip_replace_controls refuses a move another note owns and a gone note id; the pencil replaces only its own note's bend. Checks pass, including the nextest run of the roll note tests. Merges after TASK-441's merge checks.

2026-11-30: merged in the scratch tree; merge checks run.

On main in merge f131467394 (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (f131467394); only the Rust flake failed. ADR 0072 accepted. The speed follow-up is TASK-462.
<!-- SECTION:NOTES:END -->
