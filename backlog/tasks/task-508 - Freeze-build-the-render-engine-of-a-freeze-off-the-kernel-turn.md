---
id: TASK-508
title: 'Freeze: build the render engine of a freeze off the kernel turn'
status: To Do
assignee: []
created_date: '2026-11-30T19:11:00Z'
labels:
  - agent:builder
  - performance
milestone: m-18
dependencies: []
priority: medium
ordinal: 776000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by TASK-316.3. Plugin instantiation, await_loads, decodes and stretches of a freeze's render engine run in the kernel turn, so a heavy plugin can make :freeze noticeable (limits.md says so). Move the build to a worker; the key stays fast.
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
