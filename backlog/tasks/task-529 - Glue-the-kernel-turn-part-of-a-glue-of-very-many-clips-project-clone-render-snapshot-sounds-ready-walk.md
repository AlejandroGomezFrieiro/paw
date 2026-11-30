---
id: TASK-529
title: >-
  Glue: the kernel-turn part of a glue of very many clips (project clone, render
  snapshot, sounds-ready walk)
status: To Do
assignee: []
created_date: '2026-11-30T23:27:00Z'
labels:
  - agent:builder
  - follow-up
  - perf
milestone: m-18
dependencies: []
priority: low
ordinal: 797000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-449 review. A glue still clones the project and builds the render engine on the kernel turn, O(clips). Measure it for a glue of hundreds of clips and move it off the turn if a key can feel it.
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
