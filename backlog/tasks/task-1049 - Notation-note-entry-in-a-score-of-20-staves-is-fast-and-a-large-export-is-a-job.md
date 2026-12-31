---
id: TASK-1049
title: >-
  Notation: note entry in a score of 20 staves is fast, and a large export is a
  job
status: To Do
assignee: []
created_date: '2026-12-30T14:35:00Z'
updated_date: '2026-12-31T04:03:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1046
  - TASK-1047
  - TASK-1048
  - TASK-1057
priority: high
type: bug
ordinal: 1321000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the copyist's review (2026-12-30), debug build, load 7 to 18: a note in insert mode takes 40 ms in one clip, 255 ms in 50 bars of 20 staves and 1.2 s in 200 bars. The goal is well under 100 ms. The PDF of the 200 bars says 'could not write ... ran for more than 2 s' and yet the file is complete; :staff.export all stops after 2 of 20 parts. Find what an edit does for the staves that did not change. An export shows its progress, can be cancelled, and says what it wrote.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The instructions for one entered note in 200 bars of 20 staves are less than 3 times those in one clip
- [ ] #2 The PDF and all 20 parts of that score are written, with progress, and the message is true
- [ ] #3 A cancelled export leaves no part of a file and says so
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
From the opera scene (2026-12-30): :25,44 s1,s19 notation.transpose -2 was stopped after 2 s with 47 of 368 notes moved, while the arrange view moves the same notes in 69 ms. A command that is stopped must change nothing. A dynamic on six staves takes 2 s.

Cause, measured by the design (2026-12-30): the view keeps 8 derived scores (derived_count > 8 in notation's init.lua), so a score of more staves makes all of them again at each key. One key in 20 staves of 200 bars is 20,402 M instructions, and 3,389 M with 64 kept. Keep one for each staff on the screen, and engrave only the pages that show. Memory: 20 staves of 200 bars, engraved, use 564 MiB of the 1 GiB of the Lua heap.

From a review (2026-12-30): a key change in the opera score (18 parts) takes 421 ms after the shared signs are redrawn on each staff, one run.

Measured 2026-12-30 in the opera score (18 clips, busy machine): a key change 484 to 1177 ms, a barline 457 to 1299 ms, u about 240 ms, now that the shared signs go into each clip. The limit is 100 ms.

TASK-1047 (a5aa360d6c2571) made a key change about 10 times cheaper. Left: P.score_layout lays out all bars of all staves again for one changed bar (its report, part After the review).

Gate (owner, 2026-12-30): terminal and keys first. Each feature works in cells with no pictures, by operators, text objects, popovers and Ex, with count, . and u, before the engraved page.

TASK-1047 at a5aa360d6c2571 in the opera score (busy machine, compare the columns only): a key change 394 to 1048 ms, main 167 to 450; a barline 127 to 1340, main 110 to 336. Still over 100 ms.

From the last check of the table of signs: the search for the largest staff that fits (P.fitted) tries each 0.1 mm. With 40 staves it costs 4.0 G instructions for the first page (16 bars) and 4.9 G for an edit that no longer fits (160 bars), in one piece. An edit must search in slices.
<!-- SECTION:NOTES:END -->
