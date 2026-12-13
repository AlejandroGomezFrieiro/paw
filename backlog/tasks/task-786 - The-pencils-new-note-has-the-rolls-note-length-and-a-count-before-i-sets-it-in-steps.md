---
id: TASK-786
title: >-
  The pencil's new note has the roll's note length, and a count before i sets it
  in steps
status: Done
assignee: []
created_date: '2026-12-13T18:07:00Z'
updated_date: '2026-12-13T20:05:00Z'
labels:
  - agent:worker
  - ux
  - pianoroll
milestone: m-25
dependencies: []
priority: high
ordinal: 1041000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-12-13, ADR 0170 decisions 7 and 9 (design: .orchestrator/reports/ROLL-MODES-DESIGN.md and architecture/decisions/0170). A new note from i or a on an empty place starts with the roll's note length (one grid step until the user sets one), not length 0 (runtime/lua/paw/roll_draw.tl fresh). i then Esc writes a note; il gives two steps; 4i draws four steps. A pen of no length stays only as the caret of step input and after x and Ctrl-u. The tutor lesson of the piano roll, docs/reference/keys.md and the tui-pianoroll GIF change with it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Real keys on a 16th grid: i<Esc> writes one 16th, il two, 4i four, i4l five
- [ ] #2 With a note length set (the roll's step), i uses it
- [ ] #3 Step input I still starts at a caret of no length; . repeats the last kept shape
- [ ] #4 The tutor lesson, keys.md and the GIF tell the new length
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
12-13 owner tried the browser prototype of the roll modes and approved it ('precisely this'). Reference: .orchestrator/prototypes/roll-modes.html (keys, messages, stop-together, BS, C-u, dot, visual I/A, step). Match its behaviour; paw's own look and messages win where they differ.

12-13 report: i/a on an empty place start at the roll's note length, count = steps (4i = 1 beat, i4l = 1.25); table test + mutation; docs, tutor lesson, course, GIFs tui-pianoroll and tui-tour remade (check by eye). Sent back: <CR>/next note also starts at one step (owner-approved prototype), and one full suite run.

12-13: merged (orchestrator review; <CR>/Space next note also one step; merge check all passed; doc comment rewrapped).
<!-- SECTION:NOTES:END -->
