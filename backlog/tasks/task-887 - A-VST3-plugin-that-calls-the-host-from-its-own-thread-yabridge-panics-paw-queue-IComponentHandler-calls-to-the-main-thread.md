---
id: TASK-887
title: >-
  A VST3 plugin that calls the host from its own thread (yabridge) panics paw:
  queue IComponentHandler calls to the main thread
status: Done
assignee: []
created_date: '2026-12-18T13:03:00Z'
updated_date: '2026-12-18T15:37:00Z'
labels:
  - agent:builder
  - plugins
  - bug
milestone: m-25
dependencies: []
priority: high
ordinal: 1159000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in a user evaluation of 2026-12-18: an agent made a 51-part song with real plugins as a musician. MODO BASS 2, Loki Bass 2 and MIDI Guitar 3 (yabridge VST3) fail to load: the plugin host panics in debug_assert_main_thread (crates/paw-plugins/src/lib.rs:55), 'a call that only the main thread may make came from another thread', in restartComponent of paw_plugins::vst3::host::Host, called from yabridge's Vst3PluginBridge thread. :device.restart fails the same way. With --plugins-in-process paw itself crashed while it opened the project. The release build has no assert, but the call still runs on the wrong thread. The VST3 host must accept IComponentHandler calls (restartComponent, performEdit, beginEdit, endEdit, setDirty) from any thread and run the work on the main thread.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A test double plugin that calls restartComponent and performEdit from another thread loads and plays in a debug build; the work runs on the main thread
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
The evaluation also saw Surge XT Effects (CLAP) abort with the same main-thread panic of lib.rs:55. Check it after the merge.

Merged. ADR 0216 accepted. Check after the merge: Surge XT Effects (CLAP) abort seen in the evaluation.
<!-- SECTION:NOTES:END -->
