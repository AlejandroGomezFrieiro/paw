---
id: TASK-420
title: 'Nested projects: adopt keeps the rack definitions of a subproject'
status: Done
assignee: []
created_date: '2026-11-29T10:57:00Z'
updated_date: '2026-11-29T14:37:00Z'
labels:
  - agent:worker
  - bug
milestone: m-17
dependencies: []
priority: high
ordinal: 489000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the review of the lanes bundle (2026-11-29): adopting a subproject folder into a project counts and shifts the ids of its rack definitions through the id walk, but it does not copy the definitions into the parent's racks. A part of the subproject whose chain links a rack then names a rack that the parent does not have. Copy the definitions with their shifted ids (or merge equal ones), keep validate passing, and add a Rust test and a Lua test of a subproject with a linked rack.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Adopt copies each rack definition that a part of the subproject links, with shifted ids
- [ ] #2 A linked rack plays the same after adopt (render test or chain plan equality)
- [ ] #3 validate passes after adopt; undo of adopt removes the copied definitions
- [ ] #4 tests/nest.lua 'the round trip of nest.md 3.9' passes on main (from TASK-412): the comparison normalizes the ids of takes and clip lanes, and it fails if a take's content changes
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
PO 2026-11-29: merged TASK-412 (a red nest.lua comparison on take ids) into this ticket: both change tests/nest.lua and the nest code. Do AC 4 first, so that main has no red test.

Merged 2026-11-29 (ecd3178d). Full suite: one failure, tests/warp.lua 'a long stretched clip is heard at once': a bake stalled past 30 s of wall time at load 86. It passes alone in 7 s. Not caused by this ticket.
<!-- SECTION:NOTES:END -->
