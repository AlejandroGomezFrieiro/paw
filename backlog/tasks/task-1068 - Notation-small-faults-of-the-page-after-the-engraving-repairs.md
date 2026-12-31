---
id: TASK-1068
title: 'Notation: small faults of the page after the engraving repairs'
status: To Do
assignee: []
created_date: '2026-12-30T16:40:00Z'
updated_date: '2026-12-31T04:18:00Z'
labels:
  - bug
  - extensions
  - agent:worker
milestone: m-29
dependencies: []
priority: medium
ordinal: 1340000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the reviews of TASK-1048 (2026-12-30). 1: with 40 staves on A4 the page is 1443 px wide at the smallest zoom, a view of 1053 px cuts its right side, and the page view has no sideways scroll. 2: two arpeggios at one place overlap, and an arpeggio touches the flag of a grace note (also before). 3: in the terminal, the row of a second verse or voice can go into the room of the next staff (also before). 4: a warning key or time signature at the end of the system before a change is absent. 5: a syllable on a tied note from a file with no extend has no line (opera, bars 76-77 and 81-82).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each of the five has a test that fails before the repair
- [ ] #2 The message of an import is not longer than the message line, and the quickfix list names each thing that paw left out
- [ ] #3 With I=8 before a quintuplet or a septuplet, the later music moves by 2 beats
- [ ] #4 A change of clef stands before the barline, and a clef change at the start of a line shows a small one at the end of the line before
- [ ] #5 An arpeggio over both staves of a piano is one sign, and it reads and writes as one in MusicXML
- [ ] #6 A score of a project with no title does not print the name of the open clip as its title
- [ ] #7 A trill line of the second voice keeps its voice on the page, in MusicXML and in LilyPond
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

AC 2 and 3 are from the import and the note entry work (2026-12-30). Today :messages shows the long import message. The formats have a losses list for the quickfix list.
<!-- SECTION:NOTES:END -->
