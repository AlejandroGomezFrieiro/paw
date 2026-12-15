---
id: TASK-831
title: A frontend scene sends meters only for views that draw them
status: To Do
assignee: []
created_date: '2026-12-15T02:26:00Z'
labels:
  - agent:worker
  - performance
milestone: m-18
dependencies: []
priority: low
ordinal: 1086000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
While the song plays, scene.live and frontend.state send the meters of every part to a frontend (53 kB/s for 8 parts in bench/idle.lua), also when no shown view draws a meter. Send the meters of the parts that a shown view draws. The window is paused, so test with the scene protocol.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 bench/idle.lua shows the scene bytes during playback fall when no meter view shows, and a test proves a shown meter still updates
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
