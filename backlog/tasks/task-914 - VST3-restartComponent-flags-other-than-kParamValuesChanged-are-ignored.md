---
id: TASK-914
title: VST3 restartComponent flags other than kParamValuesChanged are ignored
status: To Do
assignee: []
created_date: '2026-12-18T15:37:00Z'
updated_date: '2026-12-18T20:54:00Z'
labels:
  - agent:worker
  - plugins
milestone: m-18
dependencies: []
priority: low
ordinal: 1186000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
kLatencyChanged, kReloadComponent and kIoChanged arrive in the atomic but nothing acts on them. Act on them on the main thread.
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
May be the cause of TASK-923 (MODO BASS 2 shows no parameters).

Not the cause of 923: MODO BASS 2's parameters are MIDI controller parameters that paw hides.
<!-- SECTION:NOTES:END -->
