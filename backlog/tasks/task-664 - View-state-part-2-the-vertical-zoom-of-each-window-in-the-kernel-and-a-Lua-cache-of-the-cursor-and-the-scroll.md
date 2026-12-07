---
id: TASK-664
title: >-
  View state part 2: the vertical zoom of each window in the kernel, and a Lua
  cache of the cursor and the scroll
status: Done
assignee: []
created_date: '2026-12-06T14:01:00Z'
updated_date: '2026-12-07T06:13:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-637
priority: medium
ordinal: 932000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of D1a (TASK-637, ADR 0131). The vertical zoom of each window (win.vzoom) is still in Lua, in the layout that the project screen saves; it moves to ViewStates. One key in arrange still makes about 50 reads of the cursor and 42 of the scroll from the kernel: add a Lua cache that stays coherent with the kernel (review S2 of TASK-637).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 z+ z- z= change the zoom in ViewStates, and the project screen saves and restores it
- [ ] #2 T.input('j') in arrange makes at most 2 kernel reads of the cursor and 2 of the scroll (a guard with the kernel call count)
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
On main in merge c6b365429e732 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
