---
id: TASK-1056
title: 'Notation: an instrument table and a list of staves make a score'
status: Done
assignee: []
created_date: '2026-12-30T15:10:00Z'
updated_date: '2026-12-31T03:04:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1047
documentation:
  - backlog/docs/designs/professional-notation.md
priority: high
ordinal: 1328000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle 4 of the design of professional notation. ADR 0290. Names in English, Italian, German, French and Spanish. A list in a text buffer makes the parts, clefs, order and brackets. A command does all of its work or none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The composer types the list of the opera scene (18 parts, Italian names) in an empty project.
- [ ] #2 The score has the right clefs, brackets, transposition and order.
- [ ] #3 A viola never gets a treble clef by itself.
- [ ] #4 `:score` shows empty parts, and note entry makes the clip.
- [ ] #5 `:s1,s2 staff.condense` acts on that pair only.
- [ ] #6 An export of parts with Italian names (2 Flauti, Viole) writes them in score order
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
Gate (owner, 2026-12-30): terminal and keys first. Each feature works in cells with no pictures, by operators, text objects, popovers and Ex, with count, . and u, before the engraved page.

Today an export puts parts with Italian names last. notation/gm.lua (names to MIDI programs) can move into the instrument table. The hands of the harp are in TASK-1069 now.

Review 1: HOLD. No music is lost. A :w reads each name again by its neighbours and can change the instrument of a line that nobody touched, a singing bass becomes a double bass, and staff.condense says that it worked when it did not. Sent back.

Repairs done after review 1; second review. A # before a line keeps a part out of the score; hidden staves stay in TASK-1062.

On main in merge a0f07ca26bf867 (2026-12-31), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
