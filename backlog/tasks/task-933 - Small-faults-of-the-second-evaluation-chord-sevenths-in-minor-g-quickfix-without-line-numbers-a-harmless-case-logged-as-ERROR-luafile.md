---
id: TASK-933
title: >-
  Small faults of the second evaluation: chord sevenths in minor, :g quickfix
  without line numbers, a harmless case logged as ERROR, :luafile
status: In Progress
assignee: []
created_date: '2026-12-18T21:36:00Z'
updated_date: '2026-12-19T08:20:00Z'
labels:
  - agent:worker
  - ux
  - bug
milestone: m-25
dependencies: []
priority: low
ordinal: 1205000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
(1) Chord picker in A minor: bIII7 is C4 E4 G4 A#4 and bVI7 is F3 A3 C4 D#4 (C7 and F7, spelled as sharps); in a list of the key's chords give Cmaj7 and Fmaj7, spelled with the key's letters. (2) :g/Pad/ in paw://parts makes a quickfix list whose entries have no line numbers. (3) 'no notes in bars 105–120 on Lead Low' is logged as ERROR and shows the <Space>fl error hint; it is a warning. (4) :luafile does not exist (Vim has it); add it or say :lua dofile.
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
review-2: 'Adim A C D#' has the same sharp spelling problem.
<!-- SECTION:NOTES:END -->
