---
id: TASK-788
title: >-
  Grab mode in the piano roll: hold the notes that are there and move their
  edges
status: Done
assignee: []
created_date: '2026-12-13T18:07:00Z'
updated_date: '2026-12-14T07:23:00Z'
labels:
  - agent:builder
  - ux
  - pianoroll
milestone: m-25
dependencies:
  - TASK-786
  - TASK-787
priority: high
ordinal: 1043000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
ADR 0170 (design: .orchestrator/reports/ROLL-MODES-DESIGN.md and architecture/decisions/0170). i on a note holds its start, a its end, 3a that note and the next two of its voice; visual I and A hold the starts or ends of the notes that start in the selection; o swaps the edge. h l move the held edge a grid step (z[ z] finer or coarser), k j and + - move pitch a semitone, K J an octave, < > move in time, [ ] velocity; bend on <A-k> <A-j> (owner 2026-12-13: k j move pitch in every pencil variant). All held notes move together; the first that hits a neighbour of its pitch stops all, with a message naming the pitch; a held note keeps one grid step at least; only x removes. Esc writes one undo step and says what changed (changed 3 notes: end +2 steps), no step if nothing changed; <BS> takes back the last key, <C-u> puts every held note back; . replays the grab as relative steps; a draw key (Enter Space . c C) keeps the held notes and goes to INSERT. After TASK-786 and TASK-787. Do not run at the same time as TASK-774.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 About 20 real-key rows in tests/roll_grab.lua cover entry, edges, o, counts, visual I A, chords, collisions, Esc, <C-u>, <BS>, ., and the switch to INSERT, each with a mutation
- [ ] #2 k j move pitch and <A-k> <A-j> bend in INSERT, GRAB and STEP
- [ ] #3 A bench row: grab 200 notes then l stays well under 100 ms (AGENTS.md rule 7); if not, report it for the painter follow-up
- [ ] #4 docs/reference/keys.md, insert-mode.md and the key rule page tell grab mode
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

12-13 from TASK-787: return "GRAB" (short GRB) from the piano roll's view:mode_name().

12-13: the key bar of the pencil and the GIF tui-pianoroll still say 'k bend'; with k j on pitch, change the key bar, keys.md and remake the GIF (paw-gifs).

12-14: merged (review MERGE + round: notation, redo rows, velocity read; merge check all passed). Bench grab 200 notes: median 21 ms, max 33 ms. Frame with 200 held: ~8 ms. Decided: i<Esc> that changes nothing gives no refusal. 08-concepts and ADR 0170 updated.
<!-- SECTION:NOTES:END -->
