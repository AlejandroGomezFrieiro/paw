---
id: TASK-685
title: p, P, x, c and char regions run in Rust
status: Done
assignee: []
created_date: '2026-12-07T04:08:00Z'
updated_date: '2026-12-07T17:30:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-642
  - TASK-641
ordinal: 953000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the Rust operators (ADR 0139): d and y on whole parts run in the kernel; p P x c, char regions (dw) and the master row still run once in Lua. They need the registers in Rust and a Rust port of the clip cut (paw.edit.arrange.clear, piece).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 dd then p, x on a clip, cw: 0 key calls (tests/kernel_calls.lua); one undo step and one message each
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
12-07: built (b1f16c6, 7e9cb41; ADR 0148 proposed); under review. Owner questions decided (orchestrator): c gives no message (the open editor is the feedback); "ax fills register a (Vim rule, kept); 3x count stays ignored (out of scope).

12-07 review: sent back once (x/p lose the shift of a subproject open in place; sections keeps a second cut rule; Native.time/origin twice; messages twice; restore JSON {} gaps).

12-07 round 2 (fc30979): za shift by Native.places, sections uses clip_piece, one WindowTime, words.rs; x 20->14 ms, p 19->9 ms. Re-review spawned.

12-07 re-review: round 3 (paste shift at a block's end; time map of a part open in place).

12-07 round 3 (3eb0c20): lens replaces shift_of; InPlace carries the block clip; 4 new rows. Narrow re-review spawned.

12-07 re-review: round 4 (one lens at the cursor for each edit; no lens = no edit + a message; clamp to the block). Last round on the in-place path; TASK-702 replaces it.

12-07 round 4 (c1b20ee): one lens at the cursor; no block = no edit + a message; clamp. Narrow check spawned (hard = silent wrong edits only).

12-07 narrow check: one hard (Lua motions and operators on a part open in place edit the wrong beats; old on main) -> refuse with a warning; round 5.

12-07 round 5 (0cbedf8): Lua keys on a part in place refused with a warning. Ready to merge (after 703, 682).

On main in merge 0d60d15d68bba (2026-12-07), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
