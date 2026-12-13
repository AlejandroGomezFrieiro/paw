---
id: TASK-733
title: The row map knows when a window shows the master row
status: Done
assignee: []
created_date: '2026-12-09T00:40:00Z'
updated_date: '2026-12-13T18:37:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-702
ordinal: 1001000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-710. In an arrange window too short for its master row, the master takes 0 rows (the layout rule in view:layout). The kernel row map still lists the master, so j and G can put the cursor on a row that is not drawn, and the user sees no cursor. Give the row map a per-window input 'master shown' (with the window height, or the rows the layout gives), held in its stamp, so that the walk of j, k, G and gg leaves the master out, and a cursor on the master moves to the nearest drawn row when a resize hides it. Keep the rule in one place: Lua's layout gives the rows, and the kernel reads them. No global flag: each window has its own. A first try (branch task-710-small-window-master, commit f10174c) used a global flag on paw.cursor and turned off the kernel path; do not take it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 At a height where the master has 0 rows, G then j stay on a part row, with the kernel path (0 key calls, real keys)
- [ ] #2 Two arrange windows of different heights: each walks its own rows
- [ ] #3 A resize that hides the master under the cursor moves the cursor to the nearest drawn row
- [ ] #4 A stamp row for the new input, seen to fail under a mutation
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
12-13: merged after the fix round (master of the project in the mixer), re-review by the orchestrator, merge check all passed. ADR 0168 accepted.
<!-- SECTION:NOTES:END -->
