---
id: TASK-710
title: >-
  Arrange view: a window too small for its master row draws the playhead the
  same in a live frame and a whole frame
status: In Progress
assignee: []
created_date: '2026-12-08T03:30:00Z'
updated_date: '2026-12-09T00:41:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 978000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the fix round of TASK-702 step 3a-3. At 120x19 with the default layout and the mixer, the arrange window draws the master row over the row of the first part. When the kernel paints the window, a live frame leaves the playhead on that row at its old column, and a whole frame draws it at the new one. The window is already malformed: at 18 rows the master head also covers the ruler head. Decide the layout of a window too small for its rows (the master row needs its own row), then make the live and whole frames equal.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 At 120x19 and 120x18 with the mixer, a live frame equals a whole frame (tests/frames.lua)
- [ ] #2 The master row never covers a part row or the ruler head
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
12-09: merged the layout part (9eed452, 48c677a): the master takes min(2, h - ruler - 1) rows, live == whole at 19/18/16/13, never covers. The cursor part (f10174c, a global flag on paw.cursor that turns off the kernel path) is not taken: the root fix is the row map input of TASK-733.
<!-- SECTION:NOTES:END -->
