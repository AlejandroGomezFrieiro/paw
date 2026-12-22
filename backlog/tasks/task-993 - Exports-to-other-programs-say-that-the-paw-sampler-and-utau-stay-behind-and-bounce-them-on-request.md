---
id: TASK-993
title: >-
  Exports to other programs say that the paw sampler and utau stay behind, and
  bounce them on request
status: To Do
assignee: []
created_date: '2026-12-22T00:01:00Z'
labels:
  - agent:builder
  - interop
milestone: m-25
dependencies: []
priority: medium
ordinal: 1265000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The steps are in the third symph review (2026-12-22), section 4, items 7, 9 and the last line of 18. An RPP has 27 tracks with a paw sampler plugin that no other program has, and the list does not say so. The utau parts go out as notes with no voice. A subproject is already written as audio.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The list names each part whose instrument exists only in paw, with the path of its instrument file
- [ ] #2 A choice of the export writes those parts as audio, in RPP and DAWproject
- [ ] #3 A MIDI file has the notes of a subproject block, and a program for each part that has one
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
