---
id: TASK-815
title: Playback gives back the pages of a long file behind the playhead
status: To Do
assignee: []
created_date: '2026-12-14T20:09:00Z'
labels:
  - agent:builder
  - performance
  - engine
  - memory
milestone: m-18
dependencies: []
priority: low
ordinal: 1070000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of the render memory work (12-14). A render and the overview now give back read pages of a mapped sound (AudioData::release_past). Normal playback does not: a 25-minute stereo clip played through keeps about 576 MB resident (about 23 MB per minute). Release behind the playhead off the audio thread (the audio thread must not call madvise), for example from the kernel's upkeep, with a margin for a loop or a seek back.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Playing a 25-minute stereo clip through keeps resident memory near the idle paw plus a window, measured by bench/memory.lua; the audio thread makes no new call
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
