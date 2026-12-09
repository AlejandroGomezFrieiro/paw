---
id: TASK-744
title: >-
  The status component derived reads the wall clock, so a screen test can see
  derived 100%
status: Done
assignee: []
created_date: '2026-12-09T12:53:00Z'
updated_date: '2026-12-09T21:18:00Z'
labels:
  - agent:worker
  - m-24
milestone: m-24
dependencies: []
ordinal: 1012000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The status component derived (runtime/lua/paw/statusline.tl, derived.tl) reads api.real_ms(). Under load it can put 'derived 100%' in a frame of a test that compares a whole screen. One full suite failed once on it (heads.lua, the window of a subproject); a T.settle() in heads.lua hid it there. Tests must not depend on time: the component reads the clock of the kernel (the manual clock in tests), and the settle goes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The derived component reads no wall clock; under the manual clock of a test its text depends only on the advance of the test
- [x] #2 A test that advances the manual clock past the threshold sees the component change, and one that does not sees no change, under load
- [x] #3 The T.settle() added after the freeze rows of tests/heads.lua is removed, and heads.lua passes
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
12-09: derived.tl reads api.now() (commit d167dd7 on task-744-derived-clock); new test in tests/derived.lua NOT RUN (cargo queue full 40 min). Left: run the test + mutations (real_ms back; after), remove the T.settle() of heads.lua after TASK-702 step 4 lands, checks. Other screen risks: limit.tl 'slow:' messages, doctor report seconds.

derived.tl reads api.now(); test 'derived: the status component shows a job after one second of the clock of the kernel' (999 ms: none, 1000 ms: derived 66%); mutation back to real_ms fails it; heads.lua settle after the freeze rows removed. Full suite passed. Reviewed by the orchestrator (3 lines of code).

On main in merge 1323513ed862ec (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
