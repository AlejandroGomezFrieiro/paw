---
id: TASK-952
title: >-
  Design: bulk note entry by keys (step input, chord and rhythm patterns over
  bars, . for every change)
status: Done
assignee: []
created_date: '2026-12-19T14:14:00Z'
updated_date: '2026-12-22T07:18:00Z'
labels:
  - agent:builder
  - design
  - roll
milestone: m-25
dependencies: []
priority: high
ordinal: 1224000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the symphonic review (top change 1): the reviewer typed one bar of bass by keys in 30 minutes and wrote a 600-line Lua score for 10 710 notes instead (about 8 hours). Design, no code: step input (a key per note with the length and the next step), a chord or rhythm pattern applied over a range of bars and parts, . that repeats every change (the articulation popover too), counts in insert mode (7. makes seven notes), i =8 draws an eighth note. Study Vim, Dorico's note input, REAPER's step input and the roll prototype. Output: a proposed ADR and a UX page with the keys, for the owner.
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
Design done and accepted 2026-12-19: backlog/docs/designs/note-entry.md. Build tickets come from part 5 of the page when the owner says go.

2026-12-22 board clean-up: the design is done and accepted. Bundle A of its part 5 (steps 1 to 5) is built: TASK-960 and TASK-970, and TASK-994 for the range. Bundle B (steps 6 to 12, written chords and fills) has its own ticket now.
<!-- SECTION:NOTES:END -->
