---
id: TASK-467
title: >-
  Piano roll: keep the bends of a note small on a clip with dense CC, and one
  cache size for the kernel and Lua
status: Done
assignee: []
created_date: '2026-11-30T09:34:00Z'
updated_date: '2026-11-30T11:53:00Z'
labels:
  - agent:worker
  - follow-up
milestone: m-15
dependencies: []
ordinal: 731000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-462. roll_draw.tl bend_in and pianoroll.tl note_data.own now scan every move inside the span of each drawn note, not only the bends with a key; on a clip with dense CC (CC1 each 1/64 beat) the cost of a frame can go up. Keep a subset of own bends in paw.clip_moves and bench a dense-CC row. clip_moves.tl keeps 64 clips and the kernel 16: align them or write the relation. view:change calls note_at twice. The kernel's carry finds the owners of all moves twice for each edit (about 3 ms on 27 500 moves).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A clip with dense CC (CC1 each 1/64 beat) draws a frame of the roll in the same time as a clip with few CC, within the spread. Evidence: a new dense-CC row in bench/roll.lua with before and after numbers
- [ ] #2 paw.clip_moves keeps a subset of own bends for the notes that it draws, and the scan of moves in the span of each note is gone from roll_draw.tl and pianoroll.tl. Evidence: git grep of the old scan, and the roll tests pass
- [ ] #3 The cache sizes of the kernel (16) and of clip_moves.tl (64) are one value, or the file says why they differ. view:change reads note_at once. Evidence: a test of the single read, or a count of reads
- [ ] #4 The carry of the kernel finds the owners of all moves once for each edit, not twice. Evidence: a Rust test or a bench number (3 ms on 27 500 moves before)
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
2026-11-30: a worker takes it on branch task-467-roll-dense-cc (dev-build bench with spread and a count of moves scanned).

2026-11-30 report: dense CC frame from about 211 ms to 21 ms median (dev build, shared machine); moves scanned per frame 7650 to 482; own bends and used controller kinds kept in paw.clip_moves; both caches 16; view:change reads note_at once; carry's second owner pass covers only the moves of lost notes. A review runs (carry ownership).

2026-11-30 review: merge, no hard findings (the owner pass gives the same result where it is read; caches follow the control stamp). Merge checks run.

On main in merge ff7789f9258 (2026-11-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
