---
id: TASK-206.9
title: >-
  Untangle U9: visible start-up order, a command with its key, a grab stack,
  redraw on change
status: Done
assignee: []
created_date: '2026-12-16T13:57:00Z'
updated_date: '2026-12-18T00:44:00Z'
labels:
  - agent:builder
  - untangle
  - size-L
  - runtime
milestone: m-22
dependencies:
  - TASK-206.8
parent_task_id: TASK-206
priority: high
ordinal: 1133000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Part U9 of the untangle run (wave 2). The decision log and the area lists are in .orchestrator/untangle (absolute path in the brief): decisions.md and the area file named here. Do the fixes: area-runtime.md F3, F4, F5, F8, F10, F11. Behavior stays the same, except bugs that the refactor fixes; no backward compatibility. The paw.command key options and the grab stack change contracts: write proposed ADRs in .orchestrator/pending-arch. Keys stay well under 100 ms.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Each named fix is done, or the report gives the reason to keep it
- [x] #2 The full checks of the merge pass; paw-gui is not changed
- [x] #3 The docs, ADRs and architecture lines of each changed contract are updated; Vale 0 alerts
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
From U8 (206.8): after F8 and F3, also split layout.tl, ui.tl and scope.tl (area-runtime.md F12): their sections read each other's internals. Scope, Fold, Window and LayoutBuffer stay in contracts.tl until lower layers stop naming them.

Checkpoint 1 reviewed: F8 (one grab stack per seat), F3 part (turn.tl steps, no late injections), F4 part (paw.command key/mode/hint, 49 commands; 1899 mappings identical before and after). ADRs 0202, 0203, 0204 accepted. Decided: paw.command keeps the hint option. Second round: F5, F10, F11, F12, F3 (K.startup list, defaults.lua order), F4 (keys of views, rest of keys.lua).

Checkpoint 1 flake check failed: paw-mcp protocol test chain_apply calls a nil 'say' (MCP tests need PAW_BIN, the Lua suite does not run them). Sent back as checkpoint 1b.

From 808 (for F10 in round 2): the curve editor motions (runtime/lua/paw/views/curve.lua M.move, M.climb, M.to_point) call api.ui_redraw(), so h/l in a controller or parameter lane draw a whole frame. Make them a move request (as paw.cursor.move_tick) with the curve cursor in RollMoved. The new RollMoved.lanes field goes with view:moved.

12-17: F10 (redraw follows state, and the curve editor move request from 808) moves to U16 (206.16), so that two builders run in parallel. U9 round 2 keeps F5, F11, F12, F3 rest and F4 rest; do F12 (the splits) last, after U16 merges, to keep conflicts small.

12-17: checkpoint 1b merged (3a2060f). Round 2 starts.

12-17: checkpoint 2 merged (F5, F3, F4; ADR 0210 accepted). Next F11, then F12 after U16.

12-18: checkpoint 3 (F11: paw.gestures, format_value gone) reviewed: merge; queued after U16. Owner skill edit: .claude/skills/paw-code/layers.md:130 row of paw.frontend (format_value gone, gestures in paw.gestures, recount). Decided for the owner: the window keeps calling paw.frontend.act (same table). F12: rename the local 'as Frontend' casts in textbuf.tl:2740 and diagnostic.tl:1260 to Gestures.

12-18 final part merged (17e1aa2): F12 moved the commands and keys of layout.tl to layout_commands.tl (3903 -> 3278 lines); key dump identical. Splits not made, with measures: TASK-881 (m-18). F10 was done by U16. ADRs 0202, 0203, 0204, 0210 accepted.
<!-- SECTION:NOTES:END -->
