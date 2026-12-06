---
id: TASK-649
title: Surfaces and animation (levels 2 and 3)
status: To Do
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-06T10:45:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-640
  - TASK-644
  - TASK-645
priority: high
ordinal: 917000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
D6 of the plan of TASK-617 (ADR 0127, Rust draws and Lua describes). Size L. Read architecture/decisions/0127-rust-draws-and-lua-describes.md and the plan in TASK-617's notes. Guards are count tests with D0 (T.input, paw.api.kernel_calls); a bench row is an extra check, never time in a test.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `paw.surface.set` with boxes; kernel box motions and hit tests; `paw.canvas` paint becomes a surface maker; level 3 under a budget, stopped when hidden; one view of the repository as proof.
- [ ] #2 Guard: box motion and scroll: 0 Lua calls; a click: 1 call; a hidden animated window: 0 a frame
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
From TASK-645: the Teal record SceneNode (types/schema.tl) has the fields of the kinds run, fill and role, but not of picture and plane: tools/apidoc/read/schema.tl merges only the properties of each variant, and these two are newtype variants (Kind::Picture(Picture)). paw.surface.set needs them: give the variants their fields, or make the reader follow the $ref of a variant. Also from the 645 review: keys, gestures and status components that name actions, and rows other than parts, are for TASK-646 and this ticket.
<!-- SECTION:NOTES:END -->
