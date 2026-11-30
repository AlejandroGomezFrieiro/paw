---
id: TASK-329
title: >-
  Note editors on the song's grid: piano roll, score, drums, vocal, patterns
  (TM3)
status: Done
assignee: []
created_date: '2026-11-23T19:52:00Z'
updated_date: '2026-11-30T06:37:00Z'
labels:
  - agent:builder
  - ux
  - bundle
milestone: m-15
dependencies:
  - TASK-327
references:
  - backlog/docs/designs/time-motions.md
  - architecture/decisions/0036-time-motions.md
priority: high
ordinal: 511000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Design: backlog/docs/designs/time-motions.md sections 3.1, 8 (TM3). The roll's grid and cursor in song ticks (today its grid starts at the active clip); the score, drum grid, vocal editor and pattern view on paw.timegrid; cell views mark an off-grid thing in its cell. Fold into PR1 as criteria if PR1 has not started.
<!-- SECTION:DESCRIPTION:END -->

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
PO 2026-11-23: TASK-307 (PR) is design only and has not started. Its build bundle is TASK-75.5 (M5). Keep TM3 as its own bundle after TM1; it gives criteria to PR's design. Add criteria after the owner answers ADR 0036.

ADR 0036 accepted 2026-11-23 with Q1-Q9 as recommended; take the criteria from backlog/docs/designs/time-motions.md section 8.

From TM1: the roll and the vocal editor cursors keep a tick and want (they still keep float beats).

2026-11-29: the roll part of TM3 moved to TASK-421 (PR1, piano-roll.md part 6.4). This ticket keeps the score, the drum grid, the vocal editor and the pattern view.

2026-11-30: a builder takes the score, the drum grid, the vocal editor and the pattern view on paw.timegrid, on branch task-329-note-editors-on-the-grid; it writes the criteria from time-motions.md section 8 first.

2026-11-30 report: the drum grid and the vocal editor keep the cursor as a song tick on paw.timegrid (off-grid marks in the cell, the offset in the status line); the score's h and l use the song's grid; no pattern view exists. Real-key tests and golden screens; full suite passed; keys 9-15 ms on a 256-bar clip. Follow-up proposed: score off-grid marks and a tick cursor (Rust port). A review runs.

2026-11-30 review: send back, one hard finding: in the score of several clips, h at the start of a clip no longer goes into the clip before (the grid is scoped to one clip); no test covered it. Soft: tests for a meter change, swing and undo at an off-grid cursor; gs with song swing in drums; known gaps in the notes. tui-drums.gif needs no remake. The same builder fixes.

2026-11-30 fix round in: in the score of several clips h and l cross clip borders again (real-key test that fails with the old scope); tests for a meter change, swing and undo at an off-grid cursor; the drums README on gs with swing. Merged in the scratch tree; merge checks run.

On main in merge 4fb7565b686 (2026-11-30), set Done by tools/board-sync.sh.

2026-11-30 merged (4fb7565b686), merge checks passed. Criteria (from time-motions.md section 8): drums cells from the song's bars in a clip off a line; an off-grid hit shows a dot in its cell and its keys reach it; vocal editor h and l on the song's lines, w to the exact note, the offset in the status line; score h and l on the chosen value's lines from the song's bars, across clips in a multi-clip score. No pattern view exists. Known gap: the cursor does not follow a clip that moves. Follow-up TASK-466 (score marks, in the notation Rust port).
<!-- SECTION:NOTES:END -->
