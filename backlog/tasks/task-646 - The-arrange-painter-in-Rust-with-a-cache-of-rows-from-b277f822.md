---
id: TASK-646
title: The arrange painter in Rust with a cache of rows (from b277f822)
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-07T06:17:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-637
  - TASK-638
  - TASK-639
  - TASK-640
  - TASK-644
  - TASK-645
priority: high
ordinal: 914000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D4b of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size L. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Rust draws arrange from its description in any window: lanes, folds, groups, subprojects, selection, cursor, playhead, marks; rows kept by revision; golden screens pass. Conditions: no clamp and cast under `expect(clippy::cast_possible_truncation)` (arrange.rs:175-179), a checked conversion; one axis, `paw_scene::Axis`, no third copy of the math of `axis.tl`, and a test that their columns agree while both exist; a `VecDeque` for the loud turns, not `Vec::remove(0)` (native.rs:186-187); a named struct for the tuple `Place` (native.rs:130).
- [ ] #2 Guard: `T.input("jkwbGgg")` in arrange: 0 `key`, 0 `render`; Rust test: kept rows equal a whole frame; bench: moves under 1 M and 0 kB, `G` under 0.5 M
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
Base: the prototype commit b277f822 on branch task-617-rust-draws-lua-describes (not merged to main). Port from it; do not merge it as is.

From the TASK-645 review: add ViewRows variants for lanes, folds, groups and subprojects; keys and gestures name actions.

From TASK-590: after the change list, dd on the large project costs about 124 M and 5.1 MB of Lua; the floor is the arrange frame (view:arrange, cells, the clip_list of the view). :%quantize on 50 000 notes: the command alone 386 kB of Lua, the whole key 5.5 MB with the frame. D4b should take both below its targets.

12-07 round 1: the hybrid looks are not merged. Kept for a part merge: c249460 (part revision, paw.api.part_revision) and 0f353c6 (hl_set link targets redraw). The RowPainter is split into TASK-688 (head of a part row), TASK-689 (clip bodies, grid, loop), TASK-690 (kernel overlays, 0 Lua for a move), TASK-691 (harder parity test). Decision: exact parity with the approved Lua look. The cache key holds row index and a song revision too (solo dims, renumbering).

12-07: closed as split. No code merged: the hybrid looks were refused (they slow edits). The design is ADR 0140 (pending, rewritten in round 1); the work is TASK-688 to TASK-691. Kept commits on the branch: c249460 (part revision) for TASK-688.
<!-- SECTION:NOTES:END -->
