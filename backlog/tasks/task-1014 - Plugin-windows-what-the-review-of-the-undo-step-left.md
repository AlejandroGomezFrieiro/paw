---
id: TASK-1014
title: 'Plugin windows: what the review of the undo step left'
status: To Do
assignee: []
created_date: '2026-12-23T19:38:00Z'
labels:
  - agent:builder
milestone: m-18
dependencies: []
priority: low
type: bug
ordinal: 1286000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Left from TASK-947 (2026-12-23). (1) A CLAP or VST3 plugin whose state bytes change at each read gets an undo step and an unsaved mark for each click in its window: an open window counts as in use, so paw learns no noise during the visit (clap/controller.rs, ADR 0251). (2) A popup of a plugin that takes a grab can close with the pointer outside the window: a later click elsewhere can then count as a use. (3) The window of Loki opens half off the screen. (4) Clicks in the window of MODO BASS 2 are not checked with the real plugin (needs Wine). (5) LV2 windows do not use the visit rule. (6) No automatic test opens a real X window and takes the change back with u.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A click that changes nothing makes no step for a plugin whose state bytes change at each read
- [ ] #2 A window of a plugin opens fully on the screen when it fits
- [ ] #3 The window of MODO BASS 2 takes clicks, or the report names the cause
- [ ] #4 A change in an LV2 window makes one step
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
