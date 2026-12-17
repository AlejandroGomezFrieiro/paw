---
id: TASK-808
title: The kernel painter draws the phoneme row and the parameter lane
status: Done
assignee: []
created_date: '2026-12-14T10:18:00Z'
updated_date: '2026-12-17T13:43:00Z'
labels:
  - agent:builder
  - perf
  - painter
milestone: m-25
dependencies:
  - TASK-806
priority: medium
ordinal: 1063000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Step 6 of 6. Vocal editor plan (ADR 0172, accepted 12-14). The design, the keys and the tests are in .orchestrator/reports/TASK-794.md part 6 and ADR 0172. Owner 12-14: c stays the change operator on a sung clip (lyrics on \w); a phoneme start moves in ticks (not ms).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A cursor move in a sung clip of 2000 notes draws no whole frame (bench row; profile first)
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
Reviewed: lanes described as data (along, here), drawn by the kernel; a move asks Lua only for here; pitch lines are RollPaint data. Bench roll_sung 2000 notes: j 35.7 -> 14.8 M instr, l 20.7 -> 13.3 (median), no whole frame. ADR 0209 accepted; 0164 and 0172 amended. Curve editor redraw goes to U9 F10. Groma rescan needed (bar moved to lanes.tl, noteline.here).

Merged (bd00f6a).
<!-- SECTION:NOTES:END -->
