---
id: TASK-1058
title: 'Notation: opera text, and one lyric for the page and the singer'
status: To Do
assignee: []
created_date: '2026-12-30T15:10:00Z'
updated_date: '2026-12-30T20:31:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1053
  - TASK-1057
  - TASK-1052
documentation:
  - backlog/docs/designs/professional-notation.md
priority: high
ordinal: 1330000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle 6 of the design of professional notation. Design part 5. The lyric follows the core grammar (ADR 0172). A command does all of its work or none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 One typed line of the libretto is right for the singer and the page: hyphens, extender, elision.
- [ ] #2 No clean-up macro is necessary before an export.
- [ ] #3 Names stand over entries.
- [ ] #4 A recitative of 11 beats prints with no meter.
- [ ] #5 Cells show the lyrics of each singer.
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

Limits from the singing work (2026-12-30): anhelo splits as a- nhelo. An export to OpenUtau loses the _ of two words on one note. MuseScore writes no stop for an extender, so a line can be too long.
<!-- SECTION:NOTES:END -->
