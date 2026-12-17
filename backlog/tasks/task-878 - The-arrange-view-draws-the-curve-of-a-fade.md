---
id: TASK-878
title: The arrange view draws the curve of a fade
status: To Do
assignee: []
created_date: '2026-12-17T09:06:00Z'
labels:
  - agent:builder
  - ux
  - terminal-first
milestone: m-18
dependencies: []
ordinal: 1149000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A fade has a curve (ADR 0207), but the scene props of a clip carry only fade_in and fade_out, so the arrange view draws each fade the same. Give the scene the curve and draw it in the terminal (the cells of the fade rise fast or slow). Changes paw-scene: say so for the paused paw-gui.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A golden screen of the kernel shows a fade with the curve -1, 0 and 1 as three different shapes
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
