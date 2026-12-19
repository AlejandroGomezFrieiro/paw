---
id: TASK-938
title: >-
  Undo of a change in the editor of a plugin that has no host parameters (MODO
  BASS 2)
status: In Progress
assignee: []
created_date: '2026-12-18T22:52:00Z'
updated_date: '2026-12-19T08:19:00Z'
labels:
  - agent:builder
  - plugins
  - undo
milestone: m-25
dependencies: []
priority: high
ordinal: 1210000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Second evaluation, session 17: MODO BASS 2 gives a host no parameters (only MIDI CC parameters, hidden), so model, style and muting changes in its window make no undo step: undo of editor gestures works only through parameter gestures. Make an undo step from the plugin state: when the editor of a device with no shown parameters was used (input to its window, or the plugin tells the host its state changed: VST3 restartComponent / IComponentHandler2 setDirty, CLAP state mark_dirty), read the state at the end of the gesture (bounded, as the state read of the editor undo), and if it differs from the last kept state, push one step 'change in the window of MODO BASS 2' that restores the old state with setState. Test with the stub plugin: a state change from its editor is one undo step, u puts the old state back.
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
