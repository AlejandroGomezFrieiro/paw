---
id: TASK-1030
title: A crash while a MIDI take records does not lose its notes
status: To Do
assignee: []
created_date: '2026-12-24T10:12:00Z'
labels:
  - agent:builder
milestone: m-25
dependencies: []
priority: high
ordinal: 1302000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Read in the code by a builder (2026-12-24), not run. The safety copy that paw writes while it records does not hold the notes of a MIDI take that still records, in the song and in a subproject. A crash or a kill then loses what was played. An audio take has its file. Show it first with a kill of paw during a take.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A run on the old code shows what a kill during a MIDI take loses
- [ ] #2 After a kill, the recovery gives the notes up to the last safety copy, at the place where they were played
- [ ] #3 The audio thread takes no lock, no allocation and no wait for it, and the write of the copy does not grow with the length of the song
- [ ] #4 The user page on recovery is true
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
