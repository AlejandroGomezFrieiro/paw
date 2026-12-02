---
id: TASK-381
title: >-
  Sleeps of the stepped engine: settle_plugins, Settle::wait,
  await_device/await_loads, the io.rs Drop, the MIDI input queue
status: Done
assignee: []
created_date: '2026-11-24T16:08:00Z'
updated_date: '2026-12-02T12:48:00Z'
labels:
  - engine
  - agent:builder
milestone: m-6
dependencies: []
priority: medium
ordinal: 588000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rest of the sweep that the stepped-plugins work started (only device_load lost its sleep). Each wait becomes a wait for an event or a state, as in the read back of plugin state.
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
12-02 TASK-605: the plugins.lua flake does not reproduce (150/150, 60/60 at load 99). The sleeps of the stepped engine stay open.
<!-- SECTION:NOTES:END -->
