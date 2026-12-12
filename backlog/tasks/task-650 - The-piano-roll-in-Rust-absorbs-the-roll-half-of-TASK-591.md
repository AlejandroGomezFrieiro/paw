---
id: TASK-650
title: The piano roll in Rust (absorbs the roll half of TASK-591)
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-12T21:46:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-642
  - TASK-646
priority: high
ordinal: 918000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D7 of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size L. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Rust draws notes, lanes, strip, takes and stack from the description. Roll golden screens and key tests unchanged.
- [ ] #2 Guard: Enter on a clip: 0 `clip_played`, 0 `clip_list`, 0 `render`; `j` `l`: 0 `key`, 0 `render`; bench: Enter under 20 M (167 M today)
- [ ] #3 j and l in the roll cost at most the 12-02 count (29 M and 26 M instructions, bench keys --counters); on 12-07 main they cost 60 M and 54 M, twice 12-02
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
From TASK-637: the scroll of the piano roll moves to ViewStates with its painter here (its top is nil before the first draw).

12-07 bundle: absorbs TASK-686 (the kernel keeps the operator in the piano roll). Plan reviewed before the build; uses the row map and overlays of TASK-702 as the template.

12-08: plan phase (with the cause of the 2x roll moves) while TASK-702 builds the overlays.

12-08: plan at .orchestrator reports (TASK-650-plan.md); ADR 0153 accepted. Cause of the 2x roll moves: the bars were described on each live frame since the bars moved to the kernel; step 0 (bar stamps) fixes most: j 61.5 -> 38.3 M, l 55.2 -> 33.9 M, Enter 237 -> 186 M. Next: steps 1, 2, 3, 5; then 4; 6 and 7 wait for the overlays of TASK-702.

12-08: steps 1-3 merged (dd8be9f). Warm, release: j 36.8 M (AC 29, not met: the Lua draw, steps 6-7), l 22.2 M (met). Steps 5 and 4 building.

12-08: step 5 merged (fa79a3f): Enter 217.8 -> 70.4 M, 0 clip_played and clip_list; the kernel resolves the context colours. Step 4 split: 4a rules to session/notes.rs behind facades, 4b d y in the kernel, 4c x p P in. 4a building.

12-08: step 4a merged (748340f): note rules in session/roll_notes.rs behind facades; a locked clip refuses the whole edit; one LastPaste per seat. 4b building (d y in the kernel).

12-08: step 4b merged (bc5f1c6): the kernel runs d and y in the roll, with registers, macros and the dot repeat; a replaced refusal hook gives the delete to Lua. 4c building (x p P in an).

12-10 step 6c part 1 fixes done: clip_plays (one source for ghosts and velocity), labels cut by cells, the plays kept by a key, cursor_over redraws later overlapping notes. Left: instructions of the kept path not measured. Merging as a part. Part 2 (takes bands, articulations, lane declines) waits: budget freeze.

12-12: step 7 (delete the Lua render of the roll) moved to TASK-774 (m-13, as ADR 0163). Step 6c part 2 started on task-650-roll-6c-p2 at 4e3e750.

12-12: step 6c part 2 merged (a57607f, 553fd3c, 97f4499; main 97f4499). The kernel paints takes, articulations and known lanes; refusals articulation 15, lane 11, band 6, derived take 5, take 2 -> 0. AC1 met (no golden changed, 10 parity rows). AC3 met: j 24.3 M, l first 23.6 M, l 12.9 M. AC2: the counts are met (Enter 0 clip_played, 0 clip_list; j l 0 key 0 render); the bench Enter is 38.9 M (main 53.9 M), the 20 M goal moved to TASK-775 (m-25). ADR 0164 accepted. Step 7 is TASK-774 (m-13). Review: MERGE, soft notes in 775, 776, 777.
<!-- SECTION:NOTES:END -->
