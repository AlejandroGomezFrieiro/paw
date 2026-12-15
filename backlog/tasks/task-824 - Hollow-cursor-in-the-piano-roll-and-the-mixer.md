---
id: TASK-824
title: Hollow cursor in the piano roll and the mixer
status: Done
assignee: []
created_date: '2026-12-14T22:13:00Z'
updated_date: '2026-12-15T22:06:00Z'
labels:
  - agent:worker
  - ui
milestone: m-25
dependencies: []
priority: medium
ordinal: 1079000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The arrange view draws a hollow cursor where it lacks the keys; the piano roll and the mixer still draw a filled one. One focus rule for all windows (owner 12-13).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A real-key golden with the roll beside the arrange view, each with and without the keys, shows one filled cursor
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
12-15 PO: start after TASK-762 is on main. Both change the piano roll painter.

Roll done on the branch (rule in Lua, runtime/lua/paw/cursor_focus.tl). Sent back: skills, prune-tests, a counted one-filled-cursor assertion. The mixer part goes to 842 (builder).

Fix round in: skills loaded, counted assertion in tests/focus_cursor.lua (one window filled, the other hollow, in four states), mutation of cursor_focus.tl fails it. In the merge queue.

Merged. The mixer part is 842.
<!-- SECTION:NOTES:END -->
