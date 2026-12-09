---
id: TASK-752
title: The mixer runs u and Ctrl-r in the kernel
status: To Do
assignee: []
created_date: '2026-12-09T22:26:00Z'
labels:
  - agent:worker
  - m-18
milestone: m-18
dependencies: []
ordinal: 1020000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-745: u and j typed in one turn send j to Lua in the mixer, because the mixer shape does not take u (Edit::History), so the seat gives the turn to Lua. Correct but slower. ADR 0155 runs the undo in the kernel in the arrange view and the roll; extend it to the mixer shape.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 T.input('uj', {one_turn = true}) in the mixer: 0 key, 0 render, the cells of a whole frame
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
