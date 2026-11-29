---
id: TASK-435
title: >-
  warp.lua: a stretch bake stalls past the 30 s wall limit when the machine is
  loaded
status: Done
assignee: []
created_date: '2026-11-29T14:37:00Z'
updated_date: '2026-11-29T18:36:00Z'
labels:
  - agent:worker
  - test
  - flake
milestone: m-10
dependencies: []
priority: medium
ordinal: 596000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In a full suite at load average 86, 'a long stretched clip is heard at once' (tests/warp.lua:92, settled at :64) failed with 'stalled: work in flight after 30 s of wall time: [("bakes", 1)]'. It passes alone in 7 s. The stall limit is in wall time, so a slow stretch bake under load trips it. Fix: make the bake in the test small enough, or have the settle wait on the bake's progress and not on wall time. Read the rules for tests in the lua-testing skill: no time, no load.
<!-- SECTION:DESCRIPTION:END -->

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
PO 2026-11-29: built, waiting for the merge (behind the merge chain).

Merged on main in f67978a0 (2026-11-29).
<!-- SECTION:NOTES:END -->
