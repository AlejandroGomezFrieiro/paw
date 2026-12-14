---
id: TASK-805
title: A parameter lane under the notes of the piano roll
status: Done
assignee: []
created_date: '2026-12-14T10:18:00Z'
updated_date: '2026-12-14T20:48:00Z'
labels:
  - agent:builder
  - roll
  - lanes
milestone: m-25
dependencies:
  - TASK-803
priority: medium
ordinal: 1060000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Step 3 of 6. Vocal editor plan (ADR 0172, accepted 12-14). The design, the keys and the tests are in .orchestrator/reports/TASK-794.md part 6 and ADR 0172. Owner 12-14: c stays the change operator on a sung clip (lyrics on \w); a phoneme start moves in ticks (not ms).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A device parameter shows as a lane under the notes and its curve edits with the curve keys (real keys \l, A, +, )e, u)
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
12-14 merged after a review round: param lane kind, \l picker lists every automatable parameter, A/o/+/u curve keys, )e (e through the kind's choices, default lanes after velocity and CC; device reads cached per project edit (test: 0 reads per move). Lane drawn in Lua: TASK-808 moves it to the kernel painter.
<!-- SECTION:NOTES:END -->
