---
id: TASK-858
title: >-
  The time grammar: how keys move a cursor in continuous time, and how views
  open and return
status: In Progress
assignee: []
created_date: '2026-12-16T07:54:00Z'
updated_date: '2026-12-16T08:40:00Z'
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
<!-- SECTION:NOTES:END -->
