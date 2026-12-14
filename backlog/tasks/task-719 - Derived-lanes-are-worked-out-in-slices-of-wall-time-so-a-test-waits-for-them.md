---
id: TASK-719
title: Derived lanes are worked out in slices of wall time, so a test waits for them
status: Done
assignee: []
created_date: '2026-12-08T13:11:00Z'
updated_date: '2026-12-14T08:39:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
ordinal: 987000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the review of the kernel's clip lanes. The slices of paw.derived (slices.run with ms) read the wall clock to size each pass. The parity test of the meter waits for derived.busy() to end. That is an event wait, not a flake today, but the number of slices depends on the machine. Give derived work a manual-clock step in tests, so a test steps it to the end with no wait.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test can step the derived work to its end on the manual clock, with no wall-clock read
- [ ] #2 The meter parity case of tests/heads.lua steps the derived work and no longer waits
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
12-08 (TASK-663): a second wall-clock read: runtime/lua/paw/derived.tl about line 1305 shows the job only after 1000 ms of api.real_ms. At load 45 one full suite run failed heads.lua 'the painter of the kernel draws the timelines ... cell for cell' (case meter): the Lua frame showed 'derived 100%' and the kernel frame did not. Take the time from the schedule clock.

12-14: merged (merge check all passed).

12-14: regression found by 677's run: derived.lua share test fails under seeds 41 and 6 (test.stepped node outlives its test). Fix on task-719-derived-share-order.

12-14: order-dependency fix merged.
<!-- SECTION:NOTES:END -->
