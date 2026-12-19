---
id: TASK-929
title: >-
  utau on a large song: handlers and timers over 2 s, the Problems list fails, a
  per-note phonemizer gives silence, phonemizer names
status: In Progress
assignee: []
created_date: '2026-12-18T21:36:00Z'
updated_date: '2026-12-19T06:51:00Z'
labels:
  - agent:builder
  - utau
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1201000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second evaluation, sessions 16 and 18 (six vocal parts, 51 parts). (1) On open and after edits: 'a timer ran for more than 2 s without returning, and was stopped' (utau/init.lua:64, traceback in problems.tl refresh), 26 in ten minutes, and 'a handler of device.changed / part.changed ran for more than 2 s'. These errors replace the 'undid …' message. Make the work incremental or off the main loop; no stopped handler on this song. (2) Spanish lyrics (Latin letters) on a part with the English phonemizer: sung as English phonemes, no warning. (3) :note.set po=Spanish refuses a short name (lists class names, cut); with the full class name the engine then says notes 'sing nothing', the phoneme row keeps the old en/ phonemes after gR, and the Problems list does not list those notes. (4) :utau.phonemizer lists nothing and Tab completes nothing. (5) Five u over the change ran one by one over 30 s.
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
review-2: warn when a lyric's language does not match the phonemizer, not only its script (Spanish read as English).
<!-- SECTION:NOTES:END -->
