---
id: TASK-1070
title: >-
  Notation in cells: the staff of the cursor is always on the screen, and a
  dynamic never covers a syllable
status: Done
assignee: []
created_date: '2026-12-30T17:12:00Z'
updated_date: '2026-12-30T20:39:00Z'
labels:
  - bug
  - ux
  - extensions
  - agent:worker
milestone: m-29
dependencies: []
priority: high
ordinal: 1342000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-1048 (2026-12-30), seen in cells at 80x24, also on main. A score of four staves does not show the staff of the cursor when it is the last one. A dynamic on the last row of the panel can cover a syllable (b-vocal bar 3, the O under p). The terminal is the main frontend, so this comes before new signs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 At 80x24, with 4, 18 and 25 staves, each motion between staves keeps the staff of the cursor on the screen
- [ ] #2 No sign covers a syllable or a note in cells at 80x24 and 120x40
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
Review done (three rounds). Ready to merge: the staff of the cursor stays on the screen, the row of bar numbers and tempo is pinned, a text with no room ends in an ellipsis and K gives it in full. A key costs no more than before.

On main in merge dca6bf7aa6e278 (2026-12-30), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
