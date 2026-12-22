---
id: TASK-999
title: Arming a lane never waits for the sound server on the thread of the keys
status: To Do
assignee: []
created_date: '2026-12-22T02:15:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: medium
ordinal: 1271000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-978: arm opens the sound input in the key. It takes 4 to 13 ms on virtual devices, but when PipeWire does not answer, paw does not react for up to 4 s. Open off the thread of the keys, and tell the result when it comes. Part 1 of the report of TASK-978 has the details.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 With a sound server that does not answer, each key still answers under 100 ms, and paw says that the input could not open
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
