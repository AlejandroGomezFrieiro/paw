---
id: TASK-861
title: 'Engine: the mute of a send fades per frame as the mute of a part does'
status: To Do
assignee: []
created_date: '2026-12-16T09:55:00Z'
labels:
  - agent:builder
  - engine
milestone: m-18
dependencies: []
priority: low
ordinal: 1117000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The mute of a part fades over 5 ms frame by frame (fade_mute). The mute of a send still ramps over one block, because its gain moves with the delay line. Give the mute of a send the same fade per frame, with no allocation on the audio thread.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Engine test: no step from one frame to the next of a send mute is larger than one fade step, at any block size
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
