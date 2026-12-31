---
id: TASK-1081
title: >-
  Roll and notation: dl, yl, cl, >l and =l act on the note at the cursor, also
  when it plays early or late
status: To Do
assignee: []
created_date: '2026-12-31T06:48:00Z'
labels:
  - core
  - agent:builder
milestone: m-29
dependencies:
  - TASK-1066
priority: high
ordinal: 1353000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the last review of written and playing time. With the cursor on a note that plays a little early (0.98 for beat 1), dl, yl, cl, >l and =l do nothing, and yl then P pastes an older register. The probable cause is NoteRegion::standing in roll_notes.rs: the start of the region goes to the line at its end, and the region is empty. Before that work dl was right there. With the cursor on a grid line and the note 0.02 late, x, L, dih and >ih do not find the note, before that work too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 dl, yl, cl, >l and =l act on the note at the cursor when it plays up to 1/8 beat early or late, in the roll and in notation, with swing 50, 58 and 66
- [ ] #2 x, L, dih and >ih find the note that is written at the line of the cursor
- [ ] #3 An operator that finds no note says so, and leaves the register
- [ ] #4 The property of written and playing time has these motions and phrases of plain rhythms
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
