---
id: TASK-742
title: A kernel frame after an edit in the arrange view
status: Done
assignee: []
created_date: '2026-12-09T06:04:00Z'
updated_date: '2026-12-10T02:38:00Z'
labels:
  - agent:builder
milestone: m-23
dependencies:
  - TASK-702
ordinal: 1010000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-723. After x, dd, p, P or u in the arrange view, render_view is 1: Lua draws the whole frame. Check in Rust that the row map still matches the kept paint, and draw only the changed rows. This needs the painter of TASK-702.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 x, dd, p, P and u in the arrange view: render_view 0, and the frame is the same as a whole frame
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
12-10: first build (an edit frame drawn by a Lua after_edit) sent back: the cost of a key did not drop (x 55 to 56 M), dd/p/P still drew whole frames on the bench project, and it added a second Lua drawing path against ADR 0127. Proposed ADR 0161 not accepted. New scope: find the turn timer that asks whole frames, profile x and dd, and cut the largest cost at its root. The edit frame waits for TASK-702 step 5 (the ruler and the column in Rust).

Rescoped build: the hint timer of a key that waits asked a whole frame 501 ms later even when the keys had run; now Fire::Hint asks only while the seat still waits (kernel) and redraw_hint_of checks hint_at (Lua). p and P -26% (73 to 54 M), dd loses its extra whole frame. Profile of x and dd: the whole frame is 3/4 of the cost; the ruler (15-19%) is the largest part with a clear cause: TASK-706. The original goal (render_view 0 after an edit) moves to TASK-702 step 5. Reviewed by the orchestrator.

On main in merge bd92ca432fde18 (2026-12-10), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
