---
id: TASK-535
title: >-
  Lane heads: join draw_lane and draw_lane_row, one ground and stripe, and a
  fallback head
status: Done
assignee: []
created_date: '2026-12-01T06:20:00Z'
updated_date: '2026-12-06T09:15:00Z'
labels:
  - agent:builder
  - follow-up
milestone: m-18
dependencies: []
priority: low
ordinal: 803000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of TASK-532. The ground and the stripe of a lane row are drawn in two places: heads.draw_lane_row and the lane_header of arrange.tl. paw.heads.draw_lane (derived clip lanes) and paw.heads.draw_lane_row (curve and tempo lanes) have near names. A curve or tempo head that fails leaves the row with its ground only and one message.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 One function draws the ground and the stripe of every lane row; arrange.tl keeps no copy
- [ ] #2 draw_lane and draw_lane_row are one entry of paw.heads, or their names say the difference; the docs and the api reference follow
- [ ] #3 A failed curve or tempo head draws a fallback head, with a test and a golden screen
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
12-06 triage: overtaken by TASK-646 and TASK-647 (D4b, D4c): the Lua lane-head draw code goes.
<!-- SECTION:NOTES:END -->
