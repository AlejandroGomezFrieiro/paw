---
id: TASK-1075
title: >-
  Notation: each staff has its own key, and a transposing part reads and prints
  in its written key
status: To Do
assignee: []
created_date: '2026-12-30T23:40:00Z'
labels:
  - extensions
  - agent:builder
milestone: m-29
dependencies:
  - TASK-1055
  - TASK-1056
priority: high
ordinal: 1347000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A score has one key for all parts. A classical overture has three flats for the strings and none for horns, trumpets and timpani: paw prints one flat on every staff, so nearly each note of the strings gets an accidental. MuseScore prints it right. The key of a clip exists (bars.key in the meta of notation), but an import, the full score and the song share one key. Wanted: the key of the song is the usual one, and a part or a staff can have its own (no key signature at all, a different key, a key change in one part only), written by the same popover \k with the part or the whole score as its target. A transposing part (clarinet in Bb, horn in F) has the key of its transposition when the score is as written, and the key of the song when the score is in C (the score in C is its own ticket). It works in cells first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A file with a different key for some parts opens, prints and exports with the key of each part, and the message names nothing lost
- [ ] #2 By keys: a part gets no key signature, or its own key, from a bar on; + - and } { change it, u takes it back, and K says whose key it is
- [ ] #3 An accidental on the page and the spelling of an entered note follow the key of its own staff
- [ ] #4 A transposing part shows its written key, and a change of the key of the song moves it with the transposition
- [ ] #5 In cells at 80x24 each staff of the score shows its own key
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
