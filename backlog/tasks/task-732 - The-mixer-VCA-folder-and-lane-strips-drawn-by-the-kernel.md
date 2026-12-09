---
id: TASK-732
title: 'The mixer: VCA, folder and lane strips drawn by the kernel'
status: To Do
assignee: []
created_date: '2026-12-08T23:56:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies:
  - TASK-651
ordinal: 1000000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From TASK-651. One VCA, folder or lane strip, or a diagnostic or annotation layer, makes every mixer window draw in Lua. Port each to the kernel painter, with parity rows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A project with a VCA, a folder and a lane strip: j in the mixer gives 0 key and 0 render
- [ ] #2 Parity rows for each, cell for cell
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
