---
id: TASK-898
title: ge on a plugin that failed to load says it has no window of its own
status: Done
assignee: []
created_date: '2026-12-18T14:02:00Z'
updated_date: '2026-12-18T19:34:00Z'
labels:
  - agent:worker
  - plugins
  - feedback
milestone: m-25
dependencies: []
priority: medium
ordinal: 1170000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen on 2026-12-18: MODO BASS 2 and SINE Player failed to load (the host crashed), and ge then said 'MODO BASS 2 has no window of its own: its parameters are in the panel'. Both plugins have a window. When the device is not loaded, ge must say that it is not loaded and why, and point to :device.restart.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Test: ge on a device that failed to load says it is not loaded, with the cause, and names :device.restart
- [ ] #2 The message 'has no window of its own' comes only for a loaded plugin that has no editor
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
Merged 2026-12-18 with the evaluation fixes (owner: merge without the flake check to start the second evaluation).
<!-- SECTION:NOTES:END -->
