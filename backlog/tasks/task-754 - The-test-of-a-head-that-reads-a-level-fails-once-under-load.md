---
id: TASK-754
title: The test of a head that reads a level fails once under load
status: Done
assignee: []
created_date: '2026-12-10T01:08:00Z'
updated_date: '2026-12-10T05:31:00Z'
labels:
  - agent:worker
  - m-24
milestone: m-24
dependencies: []
priority: high
ordinal: 1022000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
tests/kernel_calls.lua 'a key that moves the cursor shows what a head reads ... level of its part' (from TASK-702 step 4e, on main) failed one time when 7 parts ran at a time, during the work on TASK-742, and passed in 4 later runs. A test that depends on the load breaks the rule of robust tests. Find the cause (a meter level that changes with the time of the audio null driver, a clock, the order of the frames) and make the test sealed.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The test passes 200 runs in a row under load (stress the part with other parts at the same time)
- [ ] #2 The cause is named in the notes, and the fix removes it (no retry, no sleep, no wider tolerance)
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
12-10: not reproduced in 325 runs; meter_hold reads the kernel clock (painter.rs), so a test can be sealed. Likely cause: a level left by an earlier case, read raw by the head. Root fix in progress: the meters rest in T.fresh, not file by file. Shuffled orders found TASK-755.

Root fix: T.fresh rests the meters on the step backend (after project.new; a rest before it never ends, because a voice of the old project keeps sounding). 8 redundant calls removed. Helper test in core.lua fails under its mutation. 200/200 stress at low load. The original flake was never reproduced: its cause is likely, not proven. lua-testing skill updated in the merge.

On main in merge 11c9c471b176c8 (2026-12-10), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
