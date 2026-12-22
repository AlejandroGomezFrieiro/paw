---
id: TASK-1002
title: >-
  Written chords, and :fill puts a chord or rhythm pattern over a range of bars
  and parts
status: To Do
assignee: []
created_date: '2026-12-22T07:19:00Z'
labels:
  - agent:builder
milestone: m-27
dependencies: []
priority: medium
ordinal: 1274000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Bundle B of the accepted design backlog/docs/designs/note-entry.md, part 5, steps 6 to 12. The first symphonic review wrote a 600-line Lua score for 10 710 notes because the keys were too slow; step input (bundle A) is built, and patterns over bars are not. Written chords are a new kind of data in the model: read the architecture first. Split it at the start into the model and chords (steps 6 to 8) and the fills (steps 9 to 12).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Chords typed with :chords or mc are kept in the project, shown in the ruler and used by the harmony
- [ ] #2 :fill writes a named pattern over a range of bars for the selected parts as one undo step, and :adjust changes it
- [ ] #3 The how-to 'fill a section from a chord chart' has its test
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
