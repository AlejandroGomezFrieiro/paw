---
id: TASK-750
title: The heads of lane rows give no press hits in the Lua whole frame
status: To Do
assignee: []
created_date: '2026-12-09T22:21:00Z'
labels:
  - agent:worker
  - m-18
milestone: m-18
dependencies: []
ordinal: 1018000
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
From the fixes of the review of TASK-702 step 4e: heads.draw_lane_row drops ctx.hits, so a whole frame drawn by Lua has no hits for the heads of lane rows, while the kernel painter gives them. Make the Lua path give the same hits (one source if possible), or remove the hits from the painter and document that lane heads take no press.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A click on the head of a lane row does the same in a frame that Lua draws whole and in a frame that the kernel paints (a test with real mouse events)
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
