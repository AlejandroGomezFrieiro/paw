---
id: TASK-627
title: The Lua memory cap stops the callback, with a reserve
status: Done
assignee: []
created_date: '2026-12-02T19:09:00Z'
updated_date: '2026-12-07T18:05:00Z'
labels:
  - agent:builder
milestone: m-24
dependencies:
  - TASK-626
priority: high
ordinal: 895000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0123 point 4 (TASK-615). paw.opt.lua_memory 1 GiB (owner 12-02), soft size half. An atomic over-the-cap flag that the hook, each limit_watch and the end of each outside() scope read; the watchdog stops the callback at its next hook; a 64 MB reserve lets the report and a save run; one message when live data stays over the cap. The cap bounds Lua code, not one C call.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With a small cap, a key that allocates past it is stopped with an error naming it, then j moves and :w saves (a test)
- [ ] #2 A cap passed outside a watched callback stops the next callback (a test)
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
12-07: built (abcf071, 28ccce8; ADR 0147 proposed); under review.

12-07 review: sent back once (a stopped slices timer blocks its job; checking stays true; decided: reserve ceiling = cap + 64 MiB with save/quit allowed in it; cap independent of lua_limit).

12-07 round 2 (637317d): ceiling = heap at first stop + 64 MiB (accepted: bounded, a C call can pass cap+64 before the hook); one start check paw.limit.refused; reserve of save/quit/screen. Re-review spawned.

12-07 re-review: send back round 3 (a second stop escapes paw.try and leaves the deadline; reserve shared with the screen; silent refused keys; refused defers dropped). Design rules given: stop state cleared in Rust; screen runs no Lua while full (kernel rows); a message at each refused key; refused timers stay queued.

12-07 round 3 (8b752d0): CallScope clears in Rust; kernel frame while full; message at each refused key; held timers; reserve min(64 MiB, cap/4). Re-review spawned.

12-07 re-review: round 4 (message again only at keys; reserve only for the command line grabber; one collect per key).

12-07 round 4 (571f4f4): message again only for typed input; reserve only for the command line; one collect per key; full in Rust. Narrow check spawned.

12-07 narrow check: round 5 (a grabber that : drops must get Esc first: step.learn and the menu stayed set).

12-07 round 5 (84fdde9): Esc to dropped grabbers; of_input; paste reserved. Ready to merge.

On main in merge 37c4f2b6d0823 (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
