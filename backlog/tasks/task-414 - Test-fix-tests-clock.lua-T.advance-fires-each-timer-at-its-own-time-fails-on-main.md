---
id: TASK-414
title: >-
  Test fix: tests/clock.lua 'T.advance fires each timer at its own time' fails
  on main
status: Done
assignee: []
created_date: '2026-11-29T08:38:00Z'
updated_date: '2026-11-29T08:53:00Z'
labels:
  - agent:worker
  - tests
  - bug
milestone: m-6
dependencies: []
priority: high
ordinal: 483000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-10.1: tests/clock.lua 'T.advance fires each timer at its own time...' fails with 'nothing is due: got 1, want 0' on main (dbf26733, Rust stamp 7007826b349099f9). A red test on main hides real failures. Find the cause (a timer left by an earlier step, or a change of the agenda in EL2) and fix the cause, not the assertion.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The test passes on main, and still fails if a timer fires early or late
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
On main in merge 5639bde4 (2026-11-29), set Done by tools/board-sync.sh.

Cause: paw.api.pending().timers_due counted idle timers (paw.slices idle jobs such as the collector), which the agenda (reactor.rs agenda, ready) does not count as work. Fix: count only !idle timers (api/timers.rs). Assertion unchanged; a mutation (10 ms -> 11 ms) still fails the test. Merged 5639bde4 after clippy, apidoc check and the timer tests on the merged tree.
<!-- SECTION:NOTES:END -->
