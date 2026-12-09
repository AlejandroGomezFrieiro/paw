---
id: TASK-649
title: Surfaces and animation (levels 2 and 3)
status: Done
assignee: []
created_date: '2026-12-06T07:58:00Z'
updated_date: '2026-12-09T11:14:00Z'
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
- [ ] #1 paw.surface.set and a maker with boxes. The kernel keeps the last good surface of each window and draws it with no Lua call a frame
- [ ] #2 Box motions in the kernel (box.* and surface.scroll), the scope surface with h j k l w b 0 $ ^ e gg G K Esc, and the hit test of the mouse. A Lua map of a mouse key and a mouse listener still get their events
- [ ] #3 Level 3: paw.surface.animate under paw.opt.animate_ms (4 ms) with the strike rule. It stops while hidden
- [ ] #4 Guard: T.input('jkhlwbGgg') and a wheel in a surface window give 0 Lua calls. A click on a box gives 1 call. A hidden animated window gives 0 calls in 30 frames. A failed maker keeps the last good surface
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

12-08 design: ADR 0154 accepted (review accepted with changes, applied). Split: this ticket builds steps 1 to 5. Step 6 is TASK-725, step 7 (the graph half of D9) is TASK-726. The devices half of D9 is TASK-727.

On main in merge d1e3228570c709 (2026-12-09), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
