---
id: TASK-730
title: >-
  tests/flow.lua: the time limit test of kernel work in a callback fails under
  load
status: Done
assignee: []
created_date: '2026-12-08T23:53:00Z'
updated_date: '2026-12-09T03:21:00Z'
labels:
  - agent:worker
milestone: m-24
dependencies: []
ordinal: 998000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The test 'work of the kernel inside a callback takes none of its time limit' measures paw.opt.lua_limit (50 ms) against real work: a measure of 128 beats, 4000 engine blocks and 160 timers. Under the load of a shared machine it failed once in a full suite (2026-12-09), and it passes alone. A test must not depend on time or load. Prove the rule with a count: the limit clock must not advance while the kernel works inside the callback (for example a counter of the time the limit counted, or a fake clock), not with a wall-time margin.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The test asserts the rule with no wall time and no load margin
- [ ] #2 A mutation that counts kernel work against the limit fails the test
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
On main in merge 017d97f2e827fa (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
