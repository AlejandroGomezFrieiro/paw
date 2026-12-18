---
id: TASK-206.16
title: >-
  Untangle U16: redraw follows state changes; handlers stop calling
  api.ui_redraw by hand (F10)
status: Done
assignee: []
created_date: '2026-12-17T20:16:00Z'
updated_date: '2026-12-17T22:37:00Z'
labels:
  - agent:builder
  - untangle
milestone: m-22
dependencies: []
parent_task_id: TASK-206
priority: high
ordinal: 1152000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Split from U9 (206.9) round 2 so that two builders run in parallel. Plan: .orchestrator/untangle/area-runtime.md F10 and the timer list above it (F9 leftovers that wait for state with a timer). 264 calls of api.ui_redraw; a forgotten call leaves an old screen. A setter of state says what changed, and the frame follows (ADR 0183: a move frame paints only the rows it changes). Also from 808: the curve editor motions (views/curve.lua M.move, M.climb, M.to_point) become a move request, as paw.cursor.move_tick, with the curve cursor in RollMoved. Not in scope: F5, F11, F12, F3 and F4 (U9 keeps them); the raw api.part_get reads (F1).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Handlers of keys and commands call no api.ui_redraw; the count before and after is in the notes, and each call that stays has a written reason
- [x] #2 h and l in a controller or parameter lane of the roll draw a move frame, not a whole frame (instruction count before and after, layers bench, 3 runs)
- [x] #3 No stale screen: the tests that compare a move frame with a whole frame pass, and a test with real keys covers each changed kind of handler
- [x] #4 A proposed ADR names the rule of redraw on state change, if the paw.view state API changes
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
12-17 review: sent back for one fix. MIDI learn run_bound_command (learn.tl) asks no frame after the removal of hand redraws; plus tests of the unasked-key rule and docs lines.

12-18 merged (c54fbaa). ADR 0211 accepted (amends 0183 point 4). api.ui_redraw: runtime 262 -> 162, extensions 92 -> 48; no call left in key, command, on_key or on_mouse handlers. h/l in a roll lane: 24-44 M -> 16-25 M, no whole frame. Groma: rescan paw-init (screen_kept, screen_moved gone).
<!-- SECTION:NOTES:END -->
