---
id: TASK-865
title: The curve editor moves on paw.timegrid and ticks
status: Done
assignee: []
created_date: '2026-12-16T11:19:00Z'
updated_date: '2026-12-18T06:02:00Z'
labels:
  - agent:builder
  - ux
  - size-M
milestone: m-27
dependencies:
  - TASK-862
priority: medium
ordinal: 1121000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Design: ADR 0188 and doc-1 change C6. The curve editor (views/curve.lua) has its own time steps. Move it onto paw.timegrid and ticks, so its h l, its grid and its cursor follow the same rule as the other views: auto follows the zoom, the point is the left edge of the block. Port views/curve.lua to Teal in the same work (rule 8).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Lua tests with real keys: in the curve editor l moves one auto step at two zooms, and a point added with the cursor lands at the left edge of the block
- [x] #2 The curve editor tests pass with no assertion weakened; views/curve is a .tl file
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
12-18 merged (99b2030, 4cf13b0). views/curve is Teal; the curve editor moves on paw.timegrid and ticks. Fixed: z[ made the auto grid coarser (roll too). zw in a curve window and a roll row for z[: TASK-883.
<!-- SECTION:NOTES:END -->
