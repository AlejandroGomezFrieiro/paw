---
id: TASK-450
title: >-
  Roll window: one map of pitches to rows, and the window owns its note grid
  (DP4, DP5)
status: Done
assignee: []
created_date: '2026-11-29T17:52:00Z'
updated_date: '2026-12-01T02:32:00Z'
labels:
  - agent:builder
  - roll
  - deepening
milestone: m-10
dependencies:
  - TASK-422
priority: high
ordinal: 714000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Deepening review candidates 4 and 5. Deepening review 2026-11-29: https://claude.ai/artifact/BA73QsK4AiRK7GWpSBTYz9. On top of the roll frame (TASK-422). Today the click, drag, scroll bar, ghost, key strip and draw each map pitch and row; 77 callers of timegrid.step pick their own grid; the draw writes the zoom and the cursor; a motion that misses its grid uses the arrange grid. Make one module of the roll window: the map of pitches to rows (folds, rows per pitch, top, clamp, gap rows) and the window's zoom and note grid. Callers ask the window. The hook timegrid.note_zoom goes.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every path that turns a row into a pitch or a pitch into a row (hit test, drag, scroll bar, ghost, key strip, draw) asks one map. A grep finds no other such arithmetic.
- [ ] #2 Motions, quantize, insert and the stretch of notes get the note grid from the window that they act in. timegrid.note_zoom and the global read of paw.opt.note_zoom by those paths go; paw.opt.note_zoom is only the default zoom.
- [ ] #3 The draw of the roll writes no state (fit, zoom, cursor). A test renders twice and finds the state the same.
- [ ] #4 Tests check the map alone (fold, scroll, clamp, gap rows) without a render.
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
2026-11-30 PO: not a duplicate of TASK-462 (the moves cache of the roll, in merge). This ticket is the map of pitches to rows and the note grid of the window. Start after TASK-462 merges: both change roll_draw.tl and pianoroll.tl.

2026-12-01: builder started.

2026-12-01: reported; ADR 0106 proposed. Decided: keep paw.vzoom.key_rows as API; a zoom per utau editor window goes to m-18 (with the utau row arithmetic). In review.

2026-12-01: review: merge (one test of a key after a wheel over the other window; unused Map methods). Merge queue after SS1b.

2026-12-01: review fixes done (test of keys after a wheel; no Map:count). Merge queue.

On main in merge d9932d93d4d5 (2026-12-01), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
