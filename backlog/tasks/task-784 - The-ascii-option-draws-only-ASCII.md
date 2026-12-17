---
id: TASK-784
title: The ascii option draws only ASCII
status: Done
assignee: []
created_date: '2026-12-13T15:40:00Z'
updated_date: '2026-12-17T10:21:00Z'
labels:
  - agent:worker
  - ux
  - terminal
milestone: m-25
dependencies: []
priority: low
ordinal: 1039000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the UI review of 12-13: with ascii on, paw still draws ▏ ◆ ↳ ‹ › • ▶ · ─ │.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A frame of a dense song with ascii on: every cell is at most U+007E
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
Review 1: fold by shape in paw-scene plain.rs accepted as the one place (decided). Sent back: wide chars must keep their width, load rust-skills/teal/lua-testing, full suite after regen.

Review 2: wide characters keep their columns (plain::stand_ins, tests in plain.rs and tests/ui.lua); skills checked; full suite passed. paw-scene changed (paused paw-gui may be affected).

Merged (aa381cc).
<!-- SECTION:NOTES:END -->
