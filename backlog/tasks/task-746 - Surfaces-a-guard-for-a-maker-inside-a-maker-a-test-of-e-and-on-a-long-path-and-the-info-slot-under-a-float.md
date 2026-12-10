---
id: TASK-746
title: >-
  Surfaces: a guard for a maker inside a maker, a test of e and ^ on a long
  path, and the info slot under a float
status: Done
assignee: []
created_date: '2026-12-09T15:52:00Z'
updated_date: '2026-12-10T00:11:00Z'
labels:
  - agent:worker
milestone: m-23
dependencies: []
ordinal: 1014000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Soft findings of the TASK-726 review. 1) Nothing limits a maker that calls view:go or paw.surface.ready: it calls itself until the Lua stack overflows (ADR 0159, Target). 2) graph_keys.tl along (e and ^) is a Lua copy of the follow rule; its only test is a path of one node, so any walk passes. 3) describe_80: the K float cuts the info row and leaves the tail of the value beside it. 4) surface_make and ready have no test of their own.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A make inside a make is refused with a message, and a Rust or Lua test fails without the guard
- [x] #2 e and ^ on a path of three or more nodes, with a send, give the node that Lua gave before (a test that fails under a reversed walk)
- [x] #3 The info slot is clipped under an overlay: describe_80 shows no tail of the value beside the K float
- [x] #4 A test calls a box action right after the view opens and fails when surface_make is a no-op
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
Guard in made_for (begin_make/end_make); mutation: the maker ran 872 times. e and ^: the Lua walk stays and is tested on a path of three nodes with a send; the port to the kernel is TASK-753. The info slot is drawn after the windows and stops at the first cover; describe_80 shows no tail. surface_make has a test of its own. Reviewed by the orchestrator.

On main in merge b7e95df7b4b07b (2026-12-10), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
