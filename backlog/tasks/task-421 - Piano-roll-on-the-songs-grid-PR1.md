---
id: TASK-421
title: Piano roll on the song's grid (PR1)
status: Done
assignee: []
created_date: '2026-11-29T11:39:00Z'
updated_date: '2026-11-29T12:48:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-15
dependencies: []
priority: high
ordinal: 490000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle PR1 of the piano roll design (backlog/docs/designs/piano-roll.md, part 18 "The roll on the song's grid"; the owner approved the design and its recommendations on 2026-11-29). Bundle PR1, the roll part of TM3. Milestone m-15. Label `agent:builder`. Size M. Read the design first: its golden screens are the targets, blessed in tests/roll_ux.lua with a real-key test beside each.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The roll's cursor is a tick on the song's axis, with a wanted tick. The roll converts to clip beats only to write notes.
- [ ] #2 The grid of the roll comes from `paw.timegrid` (the setting of `note_grid`, the meter, the swing, the folds). Lines start at the bars of the song.
- [ ] #3 The motions, operators and moves of the roll go through `paw.motion` and obey the 16 rules of ADR 0036.
- [ ] #4 The off-grid cursor is one column in `CursorOff`, and the status line gives the offset. A note that starts in the second half of its cell starts with `▐`.
- [ ] #5 `K` gives time in bars and the offset from the grid, and the length as a note value and in beats ("1 beat", not "1 beats").
- [ ] #6 Each criterion of "Acceptance criteria from TM3 for the roll" has a test with real keys.
- [ ] #7 Golden screens `offgrid-80` and `offgrid-after-l-80`.
- [ ] #8 `bench/roll.lua` with the scenarios of Speed, and a first row in `bench/RESULTS.md`.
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
Merged on main 2026-11-29 (dc926bae). Review: MERGE. The soft findings are in the notes of TASK-422.
<!-- SECTION:NOTES:END -->
