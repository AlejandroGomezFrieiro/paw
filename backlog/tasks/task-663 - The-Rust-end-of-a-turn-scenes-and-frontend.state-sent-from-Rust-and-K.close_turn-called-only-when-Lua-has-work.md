---
id: TASK-663
title: >-
  The Rust end of a turn: scenes and frontend.state sent from Rust, and
  K.close_turn called only when Lua has work
status: Done
assignee: []
created_date: '2026-12-06T14:01:00Z'
updated_date: '2026-12-08T19:13:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-644
  - TASK-646
priority: high
ordinal: 931000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D3d of ADR 0127 (part 4, the end of a turn). The kernel sends the scenes of the views that Rust draws and the state of the frontend (frontend.watch) from Rust, and closes the undo step. Lua runs only for events with a listener, edit hooks, and the views that Lua still draws. It needs the Rust painters of D4b (TASK-646), because the scenes of Lua views come from Lua today.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A turn with no listener, no hook and no changed Lua view gives 0 close_turn calls (a guard with the kernel call count)
- [ ] #2 A connection that watches frontend.state gets the move of the cursor in a turn with no Lua
- [ ] #3 A scroll made during a frame reaches its listener at the end of the same turn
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
From TASK-637 (ADR 0131): a stamp for each kept window of its own cursor and scroll; today a scroll made during a frame reaches the listener at the end of the next turn.

From the kernel bars merge: K.close_turn runs in each turn even with no work (about 57 k instructions in a dev build, 3 turns a frame on the manual clock); ADR 0127 says the Lua part runs only when it has work.

12-08: merged (merge of part of TASK-663): close_turn only when Lua has work, and the kernel finds the key scope of the row; j -55 %, w -41 % warm instructions. The rest of D3d, frontend.state and the scenes from Rust while a connection watches, is TASK-722.
<!-- SECTION:NOTES:END -->
