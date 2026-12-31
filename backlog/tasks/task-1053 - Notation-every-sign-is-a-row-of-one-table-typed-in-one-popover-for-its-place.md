---
id: TASK-1053
title: 'Notation: every sign is a row of one table, typed in one popover for its place'
status: Done
assignee: []
created_date: '2026-12-30T15:10:00Z'
updated_date: '2026-12-31T04:57:00Z'
labels:
  - agent:builder
  - extensions
milestone: m-29
dependencies:
  - TASK-1046
  - TASK-1047
  - TASK-1048
documentation:
  - backlog/docs/designs/professional-notation.md
priority: high
ordinal: 1325000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle 1 of the design of professional notation. ADR 0286. Design part 1, 3, 8. A command does all of its work or none.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The signs of today are rows, and no other file names one.
- [ ] #2 At least 25 rows are new, from the list of features of the ticket.
- [ ] #3 One test types each row, undoes it, finds it in cells, and reads it back from MusicXML.
- [ ] #4 `]a`, `+ -`, `} {`, `x` and `K` work on a sign.
- [ ] #5 The cursor and note entry are right under an octave line.
- [ ] #6 After an export and an open, a grace note keeps its slur to its main note, and stacked grace notes keep their order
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

AC 6 is from the import and export work (2026-12-30): the file c-piano loses the slur, and three test files play stacked grace notes in a different order.

Review 1: HOLD. The shape of a row must hold signs of the song (repeats, voltas, directions over all staves), values of text and of words, and the staff of the end. Also: the slur of a grace note, accidentals under an octave line, LilyPond text, a message for ornaments of an older project, a fermata on a rest. Sent back.

Review 2: HOLD for one short round. A sign on a rest that a note fills is kept two times; two wrong lines in the golden list. Decision: a span of the song is a start mark and an end mark, so that a deleted bar inside a volta makes it shorter.

On main in merge 8a9e8297a3ef9e (2026-12-31), set Done by tools/board-sync.sh.
<!-- SECTION:NOTES:END -->
