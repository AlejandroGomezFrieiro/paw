---
id: TASK-1016
title: >-
  Leaving a subproject with its own tempo puts the cursor at the right time of
  the song
status: Done
assignee: []
created_date: '2026-12-23T20:14:00Z'
updated_date: '2026-12-24T14:09:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: medium
type: bug
ordinal: 1288000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found at the work on TASK-1010 (2026-12-23), present on main. zw out of a subproject that has its own tempo puts the cursor of the arrange view at the wrong time: at 60 bpm in a song of 120 bpm it gives beat 24, not 32. paw.scope.song_beat (runtime/lua/paw/scope.tl) adds beats and does not use the two tempos. Check each caller of it, and the way in (the cursor of the subproject from the cursor of the song).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 zw out of a subproject with its own tempo, also with a tempo change in it, puts the cursor at the time that it had in the subproject
- [x] #2 The way in is the inverse of the way out
- [x] #3 Each other caller of paw.scope.song_beat is right with an own tempo, or uses another function
<!-- AC:END -->

## Definition of Done
<!-- DOD:BEGIN -->
- [x] #1 Each acceptance criterion is met, and the notes give its evidence
- [x] #2 Tests: each change of behavior has a test (real keys for a UX change); tests are sealed and do not depend on time; prune-tests is applied
- [x] #3 Checks pass: clippy 0 warnings, tlcheck, luacheck, fmtcheck, testlint, layers, apidoc check, Vale 0 alerts on changed Markdown
- [x] #4 Docs: each page the change made untrue is fixed; the notes give the stale-docs search; generated files are generated, not edited
- [x] #5 Architecture: a contract change is in the architecture documentation; a design change has a proposed ADR
- [x] #6 Report: it starts with Changes for the orchestrator (file, place, exact edit), then commits, evidence, tests to run after the build, before and after screens for a UX change, owner questions
- [x] #7 Hygiene: no ticket ids or backlog paths in tracked files; commit trailer; no process left running; paw-gui not touched
- [x] #8 Orchestrator: merged on main; affected tests and the full suite pass; the changes for the orchestrator are applied
<!-- DOD:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Merged on main (2026-12-24). Merge checks, the plugin suite and nix flake check pass. ADR 0281. Left: TASK-1028, TASK-1029, TASK-1031, TASK-1032.
<!-- SECTION:NOTES:END -->
