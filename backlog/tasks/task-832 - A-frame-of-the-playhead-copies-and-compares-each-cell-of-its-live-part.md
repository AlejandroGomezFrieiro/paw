---
id: TASK-832
title: A frame of the playhead copies and compares each cell of its live part
status: Done
assignee: []
created_date: '2026-12-15T05:47:00Z'
updated_date: '2026-12-15T18:32:00Z'
labels:
  - agent:builder
  - performance
milestone: m-25
dependencies: []
priority: medium
ordinal: 1087000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
While the song plays, the live part of the playhead covers the whole timeline. Each playback frame copies and compares all of its cells: equal_same_length takes 35 % and memmove 6.6 % of the kernel thread, about 11 M instructions/s on the large song of bench/profile. The cost was the same at 473cd9c, so it is not a regression. Profile first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A frame of the playhead copies and compares only the cells that the playhead and the meters change
- [x] #2 The kernel thread on the large song while it plays runs at least 25 % fewer instructions/s than after the fix of the 12-14 regression, measured by bench/profile with 3 runs
- [x] #3 A test counts the cells that a frame of the playhead compares, and fails when that count is the whole live part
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
12-15 PO: first ticket of the speed part of m-25 after the stability items. Profile first with bench/profile (3 runs). Run before TASK-764.

Report in. Kernel thread while the large song plays: 560.4/565.9/565.1 M instructions in 20 s at base 31013b3, 314.5/321.0/314.7 M on the branch (-44 %, 15.7-16.0 M/s). Frames/s and bytes/s unchanged. Test: painter::overlay::tests::a_frame_of_the_playhead_compares_only_the_columns_that_it_leaves_and_takes (fails on the old path: 326 copied, 160 compared). Proposed ADR 0179. Reviewed: the other direct cell writes are on paw-scene Cells, not on Grid. Queued after 825.

Merged. ADR 0179 accepted; 08-concepts updated. Follow-up 839.
<!-- SECTION:NOTES:END -->
