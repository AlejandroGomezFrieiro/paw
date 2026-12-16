---
id: TASK-858
title: >-
  The time grammar: how keys move a cursor in continuous time, and how views
  open and return
status: Done
assignee: []
created_date: '2026-12-16T07:54:00Z'
updated_date: '2026-12-16T11:20:00Z'
labels:
  - agent:builder
  - ux
  - design
milestone: m-27
dependencies: []
priority: high
ordinal: 1113000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner 2026-12-16, after the prototype of the audio clip view: the grammar needs more thought. How does continuous time map to discrete cursor moves (grid steps, zoom, hits, edges, marks, counts, fine moves)? And how do views open and return (the prototype used Ctrl-^ and the owner finds it weird)? This decides how all of paw feels, across the arrange view, the piano roll, curve lanes and the audio clip view. Design only: an independent and critical design, a proposed ADR and the spec of a new prototype. No product code. 237.1 waits for it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A design doc compares the options with their trade-offs and gives one recommended grammar for time in every view
- [ ] #2 A proposed ADR states the grammar; it says what changes in the views of today
- [ ] #3 A spec for a browser prototype of the audio clip view under that grammar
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
Owner: think of guitars, voices, pads, not only drums; soft and slow attacks, legato, breaths, sustained notes. Owner finds Ctrl-^ for return weird. Design agent spawned (Opus, xhigh).

Report in: design doc-1 and spec doc-2 on branch task-858-time-grammar; proposed ADR 0188 (number clashes with the mute ADR of 238; renumber at acceptance). Compared with 858.1; a merged prototype with switches for the differences is being built.

Owner 2026-12-16: not convinced by either, leans to B; wants precise movement and selection, and the mouse + snap operations of other DAWs done with the Vim grammar. Round 3 (B as base): inventory of mouse+snap operations, B checked against each, gaps fixed, prototype with B defaults and a clip-level song view.

Owner decision 2026-12-16: follow the grid (the step follows the grid; grid units on tempo-locked material). One rule for each operation at the cursor: the cursor is a point, the drawn block covers one step from it, and S, marks, paste, edge moves act at the left edge of the block. Sent to round 3.

Owner decision 2026-12-16: the audio clip view draws a bipolar waveform (positive and negative halves about a centre line, from min and max per column), as other DAWs do, not a one-sided level.

Round 3 is done (5e22b5e, 2d2f1a2): doc-3 lists 40 mouse and snap operations (B alone: 16 exact, 13 in part, 11 not; round 3: 39 of 40), and adds targets as motions (f F t ; , with s e c), numbers on targets, typed places, the hand (i holds a clip at the point), the rule of the point, a fade curve, the two-sided waveform. ADR 0188 updated with the three owner decisions. Prototype republished (round 3, 16 tasks). Waits for the owner.

ADR 0188 accepted 2026-12-16 with the owner's answers (as recommended: i holds the whole clip, i on a clip is not insert, one edge at a join with O, numbers on). ADR 0189 rejected. Build: TASK-862 (core), TASK-863 (targets and the hand), TASK-864 (fade curve), TASK-865 (curve editor), criteria added to TASK-237.1 and TASK-237.2.
<!-- SECTION:NOTES:END -->
