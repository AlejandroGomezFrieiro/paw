---
id: TASK-883
title: >-
  zw in a curve window goes up to the arrange view at the tick of the window,
  and a roll test pins the direction of z[ z] on auto
status: To Do
assignee: []
created_date: '2026-12-18T05:17:00Z'
labels:
  - agent:worker
milestone: m-18
dependencies: []
priority: low
ordinal: 1155000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the curve editor on the time grid (12-18). zw zW ]z [z are not mapped in a curve window, because paw.editor.scope_keys needs a view with clip() and edit(), and a curve window shows a lane of the song. Give zw a path of its own: up to the arrange view at the tick of the window. Also: the fix of the direction of z[ z] (z[ finer) has a curve test only; add one roll row with a literal density.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A real-key test: zw in a curve window gives the arrange cursor the tick of the window
- [ ] #2 A roll test with real keys: z[ makes the auto grid finer (a literal density)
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
